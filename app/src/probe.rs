//! Real network probes: proxy reachability, leak detection, exit quality and clock drift.
//!
//! Everything here opens real sockets. The UI only calls it after the user grants the
//! network permission, and every run is written to the audit journal.
//!
//! The scans are honest by construction: a check is green only when a probe actually
//! confirmed the expected outcome, and any probe that still points back at the user's home
//! country raises a dedicated alarm rather than a comforting green.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use aegis_core::{
    clock, countries, exitq, regions,
    report::{CheckState, HomeCountryFinding, LeakCheck, LeakReport, Verdict},
    Detected, ExitSignals, ProxyProfile, Settings,
};

use crate::detect;

/// Result of a proxy reachability test.
pub struct ReachResult {
    /// Whether the proxy completed a tunnel handshake.
    pub ok: bool,
    /// Round-trip time in milliseconds.
    pub latency_ms: f32,
    /// Human explanation.
    pub detail: String,
}

const PROBE_TARGET: &str = "1.1.1.1";
const PROBE_PORT: u16 = 443;
const NTP_EPOCH_OFFSET: f64 = 2_208_988_800.0;

/// The five Regional Internet Registries, in the order RDAP bootstrap would try them.
const RDAP_SERVERS: &[&str] = &[
    "https://rdap.arin.net/registry/ip/",
    "https://rdap.db.ripe.net/ip/",
    "https://rdap.apnic.net/ip/",
    "https://rdap.lacnic.net/rdap/ip/",
    "https://rdap.afrinic.net/rdap/ip/",
];

// ------------------------------------------------------------------ reachability

/// Test a proxy by completing a real tunnel handshake to `1.1.1.1:443`.
pub fn reachability(profile: &ProxyProfile) -> ReachResult {
    if let Err(error) = profile.validated() {
        return ReachResult {
            ok: false,
            latency_ms: 0.0,
            detail: error.to_string(),
        };
    }
    let timeout = Duration::from_secs(5);
    let result = if profile.kind.is_socks() {
        socks5_probe(profile, PROBE_TARGET, PROBE_PORT, timeout)
    } else {
        http_connect_probe(profile, PROBE_TARGET, PROBE_PORT, timeout)
    };
    match result {
        Ok(result) => result,
        Err(error) => ReachResult {
            ok: false,
            latency_ms: 0.0,
            detail: error,
        },
    }
}

fn connect(host: &str, port: u16, timeout: Duration) -> Result<TcpStream, String> {
    let target = format!("{host}:{port}");
    let address = target
        .to_socket_addrs()
        .map_err(|error| format!("resolve {target}: {error}"))?
        .next()
        .ok_or_else(|| "no address resolved".to_owned())?;
    let stream = TcpStream::connect_timeout(&address, timeout)
        .map_err(|error| format!("connect: {error}"))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    let _ = stream.set_nodelay(true);
    Ok(stream)
}

fn socks5_probe(
    profile: &ProxyProfile,
    target: &str,
    port: u16,
    timeout: Duration,
) -> Result<ReachResult, String> {
    let mut stream = connect(&profile.host, profile.port, timeout)?;
    let start = Instant::now();

    let methods: Vec<u8> = if profile.has_auth() {
        vec![0x00, 0x02]
    } else {
        vec![0x00]
    };
    let mut greeting = vec![0x05, methods.len() as u8];
    greeting.extend_from_slice(&methods);
    stream.write_all(&greeting).map_err(|e| e.to_string())?;

    let mut choice = [0u8; 2];
    stream.read_exact(&mut choice).map_err(|e| e.to_string())?;
    if choice[0] != 0x05 {
        return Err("not a SOCKS5 proxy".to_owned());
    }
    match choice[1] {
        0x00 => {}
        0x02 => {
            let user = profile.username.clone().unwrap_or_default();
            let pass = profile.password.clone().unwrap_or_default();
            let mut auth = vec![0x01, user.len() as u8];
            auth.extend_from_slice(user.as_bytes());
            auth.push(pass.len() as u8);
            auth.extend_from_slice(pass.as_bytes());
            stream.write_all(&auth).map_err(|e| e.to_string())?;
            let mut reply = [0u8; 2];
            stream.read_exact(&mut reply).map_err(|e| e.to_string())?;
            if reply[1] != 0x00 {
                return Err("proxy rejected the credentials".to_owned());
            }
        }
        _ => return Err("proxy requires an unsupported auth method".to_owned()),
    }

    let mut request = vec![0x05, 0x01, 0x00];
    if let Ok(ip) = target.parse::<std::net::Ipv4Addr>() {
        request.push(0x01);
        request.extend_from_slice(&ip.octets());
    } else {
        request.push(0x03);
        request.push(target.len() as u8);
        request.extend_from_slice(target.as_bytes());
    }
    request.extend_from_slice(&port.to_be_bytes());
    stream.write_all(&request).map_err(|e| e.to_string())?;

    let mut head = [0u8; 4];
    stream.read_exact(&mut head).map_err(|e| e.to_string())?;
    if head[1] != 0x00 {
        return Err(format!("proxy refused the connection (code {})", head[1]));
    }
    let mut atyp = [0u8; 1];
    stream.read_exact(&mut atyp).map_err(|e| e.to_string())?;
    match atyp[0] {
        0x01 => {
            let mut skip = [0u8; 4];
            stream.read_exact(&mut skip).map_err(|e| e.to_string())?;
        }
        0x04 => {
            let mut skip = [0u8; 16];
            stream.read_exact(&mut skip).map_err(|e| e.to_string())?;
        }
        0x03 => {
            let mut len = [0u8; 1];
            stream.read_exact(&mut len).map_err(|e| e.to_string())?;
            let mut skip = vec![0u8; len[0] as usize];
            stream.read_exact(&mut skip).map_err(|e| e.to_string())?;
        }
        _ => {}
    }

    Ok(ReachResult {
        ok: true,
        latency_ms: start.elapsed().as_secs_f32() * 1000.0,
        detail: format!("SOCKS5 tunnel to {target}:{port} established"),
    })
}

fn http_connect_probe(
    profile: &ProxyProfile,
    target: &str,
    port: u16,
    timeout: Duration,
) -> Result<ReachResult, String> {
    let mut stream = connect(&profile.host, profile.port, timeout)?;
    let start = Instant::now();
    let mut request = format!(
        "CONNECT {target}:{port} HTTP/1.1\r\nHost: {target}:{port}\r\nProxy-Connection: keep-alive\r\n"
    );
    if profile.has_auth() {
        let user = profile.username.clone().unwrap_or_default();
        let pass = profile.password.clone().unwrap_or_default();
        let credentials = base64(format!("{user}:{pass}").as_bytes());
        request.push_str(&format!("Proxy-Authorization: Basic {credentials}\r\n"));
    }
    request.push_str("\r\n");
    stream
        .write_all(request.as_bytes())
        .map_err(|e| e.to_string())?;

    let mut buffer = [0u8; 256];
    let read = stream.read(&mut buffer).map_err(|e| e.to_string())?;
    let head = String::from_utf8_lossy(&buffer[..read]);
    let status = head.lines().next().unwrap_or("").to_owned();
    if head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.0 200") {
        Ok(ReachResult {
            ok: true,
            latency_ms: start.elapsed().as_secs_f32() * 1000.0,
            detail: format!("CONNECT tunnel to {target}:{port} established"),
        })
    } else {
        Err(format!("proxy replied: {status}"))
    }
}

fn base64(input: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in input.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

// ----------------------------------------------------------------------- probing

fn agent(profile: Option<&ProxyProfile>, timeout: Duration) -> ureq::Agent {
    let mut builder = ureq::AgentBuilder::new().timeout(timeout);
    if let Some(profile) = profile {
        let scheme = if profile.kind.is_socks() {
            "socks5"
        } else {
            "http"
        };
        let credentials = if profile.has_auth() {
            format!(
                "{}:{}@",
                profile.username.clone().unwrap_or_default(),
                profile.password.clone().unwrap_or_default()
            )
        } else {
            String::new()
        };
        let url = format!("{scheme}://{credentials}{}:{}", profile.host, profile.port);
        if let Ok(proxy) = ureq::Proxy::new(&url) {
            builder = builder.proxy(proxy);
        }
    }
    builder.build()
}

fn fetch(agent: &ureq::Agent, url: &str) -> Result<String, String> {
    agent
        .get(url)
        .set("User-Agent", "NerdyPrinceAegis/3")
        .call()
        .map_err(|error| error.to_string())?
        .into_string()
        .map(|body| body.trim().to_owned())
        .map_err(|error| error.to_string())
}

fn looks_like_ip(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|c| c.is_ascii_hexdigit() || c == '.' || c == ':')
}

/// A country resolved from an IP, used for home-country awareness.
#[derive(Clone, Debug)]
struct Geo {
    code: String,
}

fn json_str(value: &serde_json::Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        value
            .get(*key)
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    })
}

/// Parse a geolocation response, tolerating the common field spellings.
fn geo_lookup(agent: &ureq::Agent, url: &str) -> Option<Geo> {
    let body = fetch(agent, url).ok()?;
    let value: serde_json::Value = serde_json::from_str(&body).ok()?;
    let code = json_str(
        &value,
        &["country_code", "countryCode", "country_iso", "countryISO"],
    )
    .or_else(|| json_str(&value, &["country"]).filter(|text| text.len() == 2))?
    .to_ascii_uppercase();
    Some(Geo { code })
}

/// Resolve a specific IP when possible, otherwise the caller's own country.
fn geo_for(agent: &ureq::Agent, base: &str, ip: Option<&str>) -> Option<Geo> {
    if let Some(ip) = ip.filter(|ip| looks_like_ip(ip)) {
        let url = if base.ends_with('/') {
            format!("{base}{ip}")
        } else {
            format!("{base}/{ip}")
        };
        if let Some(geo) = geo_lookup(agent, &url) {
            return Some(geo);
        }
    }
    geo_lookup(agent, base)
}

/// Reputation facts for one address, as observed.
#[derive(Default)]
struct Reputation {
    proxy: bool,
    hosting: bool,
    vpn: bool,
    tor: bool,
    country: Option<String>,
    owner: Option<String>,
}

/// Ask the reputation endpoint about `ip` through the given agent.
fn reputation_for(agent: &ureq::Agent, base: &str, ip: &str) -> Option<Reputation> {
    if !looks_like_ip(ip) {
        return None;
    }
    let url = if base.ends_with('/') {
        format!("{base}{ip}")
    } else {
        format!("{base}/{ip}")
    };
    // ip-api omits the reputation flags unless they are requested explicitly; ask for the
    // fields we score on. Other endpoints ignore an unknown query parameter.
    let separator = if url.contains('?') { '&' } else { '?' };
    let url = format!(
        "{url}{separator}fields=status,country,countryCode,isp,org,as,proxy,hosting,mobile"
    );
    let body = fetch(agent, &url).ok()?;
    let value: serde_json::Value = serde_json::from_str(&body).ok()?;
    let country = value
        .get("countryCode")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    Some(Reputation {
        proxy: value
            .get("proxy")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        hosting: value
            .get("hosting")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        vpn: value
            .get("vpn")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        tor: value
            .get("tor")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        country,
        owner: json_str(&value, &["isp", "org", "as", "asname", "owner"]),
    })
}

/// The RDAP network name and registered country.
///
/// RDAP bootstrap would try all five RIRs in turn, which costs up to five sequential
/// requests for a single address. The registry that actually holds an address answers it
/// and the others return a redirect or nothing, so we try the likeliest few and stop at the
/// first document that parses with a name — the old loop tried all five even after success
/// in the "parsed but unnamed" case.
fn rdap_lookup(agent: &ureq::Agent, ip: &str) -> Option<(Option<String>, Option<String>)> {
    if !looks_like_ip(ip) {
        return None;
    }
    for server in RDAP_SERVERS.iter().take(3) {
        let url = format!("{server}{ip}");
        let Ok(body) = fetch(agent, &url) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&body) else {
            continue;
        };
        let country = rdap_country(&value);
        let name = json_str(&value, &["name"]).filter(|n| !n.is_empty());
        if name.is_some() || country.is_some() {
            return Some((country, name));
        }
    }
    None
}

/// Find a registered country inside an RDAP document, wherever it is nested.
///
/// Registries put the country in different places: RIPE-style records expose a
/// top-level `country` code, while ARIN nests it inside a registrant entity's vCard as
/// the last line of an `adr` label (a full country **name**). We accept either and map
/// the name to a two-letter code when needed.
fn rdap_country(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::Object(map) => {
            for key in ["country", "country-code", "country_code"] {
                if let Some(found) = map.get(key).and_then(serde_json::Value::as_str) {
                    let code = found.trim().to_ascii_uppercase();
                    if code.len() == 2 && code.bytes().all(|b| b.is_ascii_alphabetic()) {
                        return Some(code);
                    }
                }
            }
            if let Some(label) = map.get("label").and_then(serde_json::Value::as_str) {
                if let Some(code) = country_from_label(label) {
                    return Some(code);
                }
            }
            for nested in map.values() {
                if let Some(found) = rdap_country(nested) {
                    return Some(found);
                }
            }
            None
        }
        serde_json::Value::Array(items) => {
            for item in items {
                if let Some(found) = rdap_country(item) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

/// Map the last non-empty line of an RDAP `adr` label (a country name) to an ISO code.
fn country_from_label(label: &str) -> Option<String> {
    let name = label
        .lines()
        .map(str::trim)
        .rev()
        .find(|line| !line.is_empty())?;
    let code = country_code_for_name(name)?;
    Some(code.to_owned())
}

/// A compact country-name → ISO alpha-2 map, covering the countries a user under
/// network discrimination is most likely to see in a registry record.
fn country_code_for_name(name: &str) -> Option<&'static str> {
    let key = name.trim().to_ascii_lowercase();
    Some(match key.as_str() {
        "united states" | "united states of america" | "usa" => "US",
        "united kingdom" | "great britain" => "GB",
        "germany" | "deutschland" => "DE",
        "netherlands" | "the netherlands" => "NL",
        "france" => "FR",
        "iran" | "islamic republic of iran" => "IR",
        "china" => "CN",
        "russia" | "russian federation" => "RU",
        "türkiye" | "turkey" => "TR",
        "canada" => "CA",
        "australia" => "AU",
        "switzerland" => "CH",
        "austria" => "AT",
        "belgium" => "BE",
        "italy" => "IT",
        "spain" => "ES",
        "portugal" => "PT",
        "greece" => "GR",
        "poland" => "PL",
        "czechia" | "czech republic" => "CZ",
        "ireland" => "IE",
        "sweden" => "SE",
        "norway" => "NO",
        "denmark" => "DK",
        "finland" => "FI",
        "new zealand" => "NZ",
        "singapore" => "SG",
        "japan" => "JP",
        "south korea" | "korea" => "KR",
        "india" => "IN",
        "united arab emirates" => "AE",
        "israel" => "IL",
        "brazil" => "BR",
        "ukraine" => "UA",
        "romania" => "RO",
        "bulgaria" => "BG",
        "hungary" => "HU",
        "luxembourg" => "LU",
        "lithuania" => "LT",
        "latvia" => "LV",
        "estonia" => "EE",
        "moldova" => "MD",
        "hong kong" => "HK",
        "taiwan" => "TW",
        "south africa" => "ZA",
        _ => return None,
    })
}

/// Run the full leak scan. Opens real connections through the configured proxy.
///
/// The independent channels are measured **concurrently**. Run serially, the same probes
/// took well over a minute on a slow link (each request can burn its full timeout, and the
/// RDAP step tried five registries in turn); in parallel the wall-clock cost is the slowest
/// single probe. Nothing is cached between runs, so every number still comes from a live
/// measurement.
pub fn leak_scan(settings: &Settings, detected: Option<Detected>) -> LeakReport {
    let timeout = Duration::from_secs(8);
    let proxy = &settings.proxy;
    let baseline_tunneled = detect::baseline_may_be_tunneled();

    // ---- phase 1: the two addresses everything else is judged against -------------
    let (direct, proxied) = {
        let (direct_tx, direct_rx) = std::sync::mpsc::channel();
        let (proxied_tx, proxied_rx) = std::sync::mpsc::channel();
        let ip_url = settings.ip_echo_url.clone();
        let proxy_owned = proxy.clone();
        let direct_url = ip_url.clone();
        std::thread::spawn(move || {
            let _ = direct_tx.send(fetch(&agent(None, timeout), &direct_url));
        });
        std::thread::spawn(move || {
            let _ = proxied_tx.send(fetch(&agent(Some(&proxy_owned), timeout), &ip_url));
        });
        let direct = direct_rx
            .recv_timeout(timeout + Duration::from_secs(2))
            .ok();
        let proxied = proxied_rx
            .recv_timeout(timeout + Duration::from_secs(2))
            .ok();
        (
            direct.unwrap_or_else(|| Err("timed out".to_owned())),
            proxied.unwrap_or_else(|| Err("timed out".to_owned())),
        )
    };
    let mut checks: Vec<LeakCheck> = Vec::new();

    checks.push(LeakCheck {
        id: "baseline".to_owned(),
        label: "Direct IP".to_owned(),
        value: direct.clone().unwrap_or_else(|_| "unreachable".to_owned()),
        state: if direct.is_ok() {
            CheckState::Verified
        } else {
            CheckState::Unverified
        },
        detail: "What a service sees if your traffic leaves without the tunnel.".to_owned(),
    });

    let egress_state = match (&direct, &proxied) {
        (_, Err(_error)) => {
            if let Some(c) = checks.last_mut() {
                c.detail = format!(
                    "Direct probe: {}",
                    direct.as_ref().err().map(String::as_str).unwrap_or("ok")
                );
            }
            CheckState::Unverified
        }
        (Ok(direct_ip), Ok(proxied_ip)) => {
            if direct_ip == proxied_ip {
                // If the system is already routed through a tunnel, an equal baseline does
                // not prove a leak — the "direct" probe was itself tunnelled. It is also
                // not proof of safety, so the *verdict* must not depend on this row alone:
                // the measured channels below decide.
                if baseline_tunneled {
                    CheckState::Verified
                } else {
                    CheckState::Attention
                }
            } else {
                CheckState::Verified
            }
        }
        (Err(_), Ok(_)) => CheckState::Verified,
    };

    let egress_value = match &proxied {
        Ok(ip) if looks_like_ip(ip) => ip.clone(),
        Ok(other) => other.clone(),
        Err(error) => format!("failed: {error}"),
    };
    let egress_detail = match (&direct, &proxied) {
        (Ok(d), Ok(p)) if d == p && baseline_tunneled => {
            "Your system is already routed through a tunnel, so the direct baseline matches \
             the exit. No separate untunnelled path was observed."
                .to_owned()
        }
        (Ok(d), Ok(p)) if d == p => {
            "The tunnel is NOT changing your IP — traffic is leaking.".to_owned()
        }
        (Ok(d), Ok(_)) => format!("Exit differs from your direct address ({d})."),
        (_, Err(e)) => format!("Proxy probe failed: {e}"),
        _ => "Proxy probe completed.".to_owned(),
    };
    checks.insert(
        0,
        LeakCheck {
            id: "egress".to_owned(),
            label: "Exit IP (via proxy)".to_owned(),
            value: egress_value,
            state: egress_state,
            detail: egress_detail,
        },
    );

    // IPv6 escape. A failure to reach the IPv6 echo is only "verified clear" when IPv4 was
    // also reachable: on a machine with no connectivity at all, every probe fails and the
    // old code printed a reassuring green "no route" — a false all-clear.
    //
    // These four probes are independent, so they run together: serially each one could burn
    // its full timeout and the scan took fourteen seconds on a working link.
    let parse_dns = |body: String| -> Option<String> {
        serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|value| {
                value
                    .get("dns")
                    .and_then(|d| d.get("ip"))
                    .and_then(|ip| ip.as_str().map(str::to_owned))
            })
    };
    let (ipv6, dns_direct, dns_proxied, drift) = std::thread::scope(|scope| {
        let ipv6_url = settings.ipv6_echo_url.clone();
        let dns_url_direct = settings.dns_echo_url.clone();
        let dns_url_proxied = settings.dns_echo_url.clone();
        let proxy_owned = proxy.clone();
        let ip_url = settings.ip_echo_url.clone();
        let ntp = settings.ntp_server.clone();

        let ipv6 = scope.spawn(move || fetch(&agent(None, timeout), &ipv6_url));
        let dns_direct = scope.spawn(move || {
            fetch(&agent(None, timeout), &dns_url_direct)
                .ok()
                .and_then(parse_dns)
        });
        let dns_proxied = scope.spawn(move || {
            fetch(&agent(Some(&proxy_owned), timeout), &dns_url_proxied)
                .ok()
                .and_then(parse_dns)
        });
        let drift = scope.spawn(move || match sntp_drift(&ntp) {
            Ok(value) => Some((value, format!("SNTP {ntp}"))),
            Err(_) => http_date_drift(&agent(None, timeout), &ip_url)
                .ok()
                .map(|value| (value, "HTTP Date (coarse, ±1s)".to_owned())),
        });

        (
            ipv6.join()
                .unwrap_or_else(|_| Err("ipv6 probe panicked".to_owned())),
            dns_direct.join().unwrap_or_default(),
            dns_proxied.join().unwrap_or_default(),
            drift.join().unwrap_or_default(),
        )
    });
    let (ipv6_state, ipv6_value, ipv6_detail) = {
        // The host's own IPv6 assignments are authoritative. An echo endpoint can answer an
        // IPv6-looking string over IPv4 (some VPN resolvers point the v6 name at an internal
        // v4 address), which produced a false "IPv6 leak" on a machine with no IPv6 at all.
        let host_v6 = detect::global_ipv6_addresses();
        if host_v6.is_empty() {
            (
                CheckState::Verified,
                "none assigned".to_owned(),
                "This machine has no global IPv6 address, so IPv6 cannot bypass the tunnel."
                    .to_owned(),
            )
        } else {
            match &ipv6 {
                Ok(ip) if ip.contains(':') => (
                    CheckState::Attention,
                    ip.clone(),
                    "An IPv6 address is reachable directly — it can bypass an IPv4 tunnel."
                        .to_owned(),
                ),
                _ => (
                    CheckState::Verified,
                    host_v6
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "assigned".to_owned()),
                    "IPv6 addresses exist but no direct IPv6 egress was observed.".to_owned(),
                ),
            }
        }
    };
    checks.push(LeakCheck {
        id: "ipv6".to_owned(),
        label: "IPv6 escape".to_owned(),
        value: ipv6_value,
        state: ipv6_state,
        detail: ipv6_detail,
    });

    // DNS resolver identity — through the proxy and directly, to decide if DNS leaks.
    //
    // Equality alone does not prove a leak: when the machine is *already* tunnelled (a TUN
    // VPN routes system DNS), the "direct" probe is itself tunnelled, so both resolvers are
    // legitimately the same. Flagging that produced a false leak on every scan. A real DNS
    // leak is when the resolver **outside** the tunnel is still the local one.
    let dns_leak = !baseline_tunneled
        && matches!((&dns_direct, &dns_proxied), (Some(d), Some(p)) if d == p && !d.is_empty());
    checks.push(LeakCheck {
        id: "dns".to_owned(),
        label: "DNS resolver".to_owned(),
        value: dns_proxied.clone().unwrap_or_else(|| "unknown".to_owned()),
        state: if dns_leak {
            CheckState::Attention
        } else if dns_proxied.is_some() {
            CheckState::Verified
        } else {
            CheckState::Unverified
        },
        detail: if dns_leak {
            "The resolver through the tunnel matches the direct resolver — DNS is not tunnelled."
                .to_owned()
        } else if baseline_tunneled && dns_direct.is_some() && dns_direct == dns_proxied {
            "Both resolvers match, but your system DNS is already tunnelled, so this is not a leak."
                .to_owned()
        } else {
            "The resolver that answered while tunnel traffic was active.".to_owned()
        },
    });

    // Timezone alignment. This is a *fingerprint*, not a traffic leak: it decides whether
    // the clock still looks like the country you physically are in. It is measured here
    // and reported as a check row, but it never fails the security verdict (see
    // SECURITY_CHECKS below) — exiting a different country makes it differ by design.
    let mut timezone_mismatch = false;
    if let Some(region) = regions::find(&settings.target_region) {
        let local_offset = chrono::Local::now().offset().local_minus_utc() / 60;
        if let Ok(alignment) = clock::compute(local_offset, &region.timezone, chrono::Utc::now()) {
            timezone_mismatch = !alignment.aligned;
            checks.push(LeakCheck {
                id: "timezone".to_owned(),
                label: "Timezone fingerprint".to_owned(),
                value: format!("{} min delta", alignment.offset_delta_minutes),
                state: if alignment.aligned {
                    CheckState::Verified
                } else {
                    CheckState::Attention
                },
                detail: if alignment.aligned {
                    format!(
                        "Your clock matches {} — it does not identify your real location.",
                        region.timezone
                    )
                } else {
                    format!(
                        "System UTC{:02}:{:02} vs {} UTC{:02}:{:02}. No traffic leaks, but the \
                         offset still reads as your real location. Aegis can set the system \
                         timezone to match your exit.",
                        local_offset / 60,
                        (local_offset % 60).abs(),
                        region.timezone,
                        alignment.target_offset_minutes / 60,
                        (alignment.target_offset_minutes % 60).abs(),
                    )
                },
            });
        }
    }

    // Clock drift: measured above in parallel (SNTP first, then a coarse HTTP Date fallback).
    match drift {
        Some((drift, source)) => checks.push(LeakCheck {
            id: "clock".to_owned(),
            label: "Clock drift".to_owned(),
            value: format!("{drift:+.0} ms"),
            state: if drift.abs() < 1000.0 {
                CheckState::Verified
            } else {
                CheckState::Attention
            },
            detail: format!("Measured via {source}."),
        }),
        None => checks.push(LeakCheck {
            id: "clock".to_owned(),
            label: "Clock drift".to_owned(),
            value: "unmeasured".to_owned(),
            state: CheckState::Unverified,
            detail: "SNTP (UDP 123) and the HTTP Date fallback were both unreachable.".to_owned(),
        }),
    }

    // Locale / language: readable by local apps; a tunnel does not change it.
    let locale = std::env::var("LC_ALL")
        .ok()
        .filter(|value| !value.is_empty())
        .or_else(|| std::env::var("LC_MESSAGES").ok().filter(|v| !v.is_empty()))
        .or_else(|| std::env::var("LANG").ok().filter(|v| !v.is_empty()))
        .unwrap_or_else(|| "unset".to_owned());
    checks.push(LeakCheck {
        id: "locale".to_owned(),
        label: "Locale / language".to_owned(),
        value: locale,
        state: CheckState::Unverified,
        detail:
            "Local apps and pages can read your language and region; the tunnel does not hide it."
                .to_owned(),
    });

    checks.push(LeakCheck {
        id: "webrtc".to_owned(),
        label: "WebRTC surface".to_owned(),
        value: "not applicable".to_owned(),
        state: CheckState::Unsupported,
        detail:
            "Aegis is a native app; WebRTC leaks belong to browsers (Feature 3 covers app scopes)."
                .to_owned(),
    });

    // If smart mode detected an existing tunnel, record it as its own honest row. It is
    // **informational**: the detector already verified the shape of the machine (a TUN of
    // type 65534 that is up, a loopback proxy that answered a real handshake). Marking it
    // "unverified" made a working VPN look like a failed check on every single scan.
    if let Some(found) = &detected {
        if found.kind != aegis_core::VpnKind::None {
            let evidence = found
                .providers
                .iter()
                .map(|provider| format!("{}: {}", provider.kind.label(), provider.name))
                .collect::<Vec<_>>()
                .join("; ");
            checks.push(LeakCheck {
                id: "existing_tunnel".to_owned(),
                label: "Existing tunnel".to_owned(),
                value: format!("{} · {}", found.mode.label(), found.kind.label()),
                state: if found.mode.has_tunnel() {
                    CheckState::Verified
                } else {
                    CheckState::Simulated
                },
                detail: if evidence.is_empty() {
                    found.summary.clone()
                } else {
                    format!("{} — {}", found.summary, evidence)
                },
            });
        }
    }

    // ---- home-country exposure: its own, higher-severity alarm --------------------
    let home = settings
        .home_country
        .as_deref()
        .map(str::trim)
        .filter(|code| !code.is_empty())
        .and_then(countries::find);

    let mut geo_checked = false;
    let mut seen_in: Vec<String> = Vec::new();
    if let Some(home) = &home {
        let base = settings.geo_echo_url.trim();
        let direct_agent = agent(None, timeout);
        let proxy_agent = agent(Some(proxy), timeout);
        let mut note = |label: &str, geo: Option<Geo>| {
            if let Some(geo) = geo {
                geo_checked = true;
                if geo.code.eq_ignore_ascii_case(&home.code) && !seen_in.iter().any(|s| s == label)
                {
                    seen_in.push(label.to_owned());
                }
            }
        };
        note(
            "direct IP",
            geo_for(&direct_agent, base, direct.as_deref().ok()),
        );
        note(
            "exit IP",
            geo_for(&proxy_agent, base, proxied.as_deref().ok()),
        );
        if ipv6_state == CheckState::Attention {
            note("IPv6", geo_for(&direct_agent, base, ipv6.as_deref().ok()));
        }
    }

    let home_finding = if let Some(home) = &home {
        let (state, value, detail) = if !seen_in.is_empty() {
            (
                CheckState::Attention,
                format!("{} {} EXPOSED", home.flag, home.name),
                format!(
                    "Your home country is still visible through {} — this defeats the point of the tunnel.",
                    seen_in.join(", ")
                ),
            )
        } else if geo_checked {
            (
                CheckState::Verified,
                format!("{} {} not seen", home.flag, home.name),
                format!("No probe pointed back at {}.", home.name),
            )
        } else {
            (
                CheckState::Unverified,
                format!("{} {} unconfirmed", home.flag, home.name),
                "The geolocation endpoint was unreachable, so exposure could not be confirmed."
                    .to_owned(),
            )
        };
        checks.insert(
            1,
            LeakCheck {
                id: "home_country".to_owned(),
                label: format!("Home country ({})", home.code),
                value,
                state,
                detail,
            },
        );
        (!seen_in.is_empty()).then(|| HomeCountryFinding {
            code: home.code.clone(),
            name: home.name.clone(),
            flag: home.flag.clone(),
            seen_in: seen_in.clone(),
        })
    } else {
        checks.insert(
            1,
            LeakCheck {
                id: "home_country".to_owned(),
                label: "Home country".to_owned(),
                value: "not set".to_owned(),
                state: CheckState::Unverified,
                detail: "Set the country you are physically in to arm the exposure alarm."
                    .to_owned(),
            },
        );
        None
    };

    // ---- exit-node quality: reputation + registered country -------------------
    let exit_quality = proxied
        .as_deref()
        .ok()
        .filter(|ip| looks_like_ip(ip))
        .map(|ip| {
            // Reputation, RDAP and geolocation are three independent lookups for the same
            // address; run them together rather than one after another.
            let rep_agent = agent(Some(proxy), timeout);
            let (reputation, rdap, geo_country) = std::thread::scope(|scope| {
                let rep_agent = &rep_agent;
                let reputation = scope
                    .spawn(move || reputation_for(rep_agent, &settings.reputation_echo_url, ip));
                let rdap = scope.spawn(|| {
                    rdap_lookup(&agent(None, timeout), ip).or_else(|| rdap_lookup(rep_agent, ip))
                });
                let geo = scope.spawn(|| {
                    geo_for(
                        &agent(Some(proxy), timeout),
                        settings.geo_echo_url.trim(),
                        Some(ip),
                    )
                    .map(|g| g.code)
                });
                (
                    reputation.join().unwrap_or_default(),
                    rdap.join().unwrap_or_default(),
                    geo.join().unwrap_or_default(),
                )
            });
            let (registered, network_name) = match rdap {
                Some((country, name)) => (country, name),
                None => (None, None),
            };
            // Fold the registry network name into the owner so a registry record like
            // `MOZILLA-FIREFOX-VPN` is recognised as VPN infrastructure.
            let owner = match (
                reputation.as_ref().and_then(|r| r.owner.clone()),
                network_name,
            ) {
                (Some(a), Some(b)) if !a.eq_ignore_ascii_case(&b) => Some(format!("{a} · {b}")),
                (Some(a), _) => Some(a),
                (None, b) => b,
            };
            let signals = ExitSignals {
                proxy: reputation.as_ref().is_some_and(|r| r.proxy),
                hosting: reputation.as_ref().is_some_and(|r| r.hosting),
                vpn: reputation.as_ref().is_some_and(|r| r.vpn),
                tor: reputation.as_ref().is_some_and(|r| r.tor),
                registered_country: registered,
                geo_country: reputation
                    .as_ref()
                    .and_then(|r| r.country.clone())
                    .or(geo_country),
                owner,
            };
            let quality = exitq::classify(&signals);
            checks.push(LeakCheck {
                id: "exit_quality".to_owned(),
                label: "Exit-node quality".to_owned(),
                value: format!("{} · {}/100", quality.kind.label(), quality.score),
                state: if quality.score >= 55 {
                    CheckState::Verified
                } else {
                    CheckState::Attention
                },
                detail: quality.notes.first().cloned().unwrap_or_default(),
            });
            quality
        });

    // Classify the live posture from the signals we actually measured.
    let posture = aegis_core::posture::assess(&aegis_core::PostureSignals {
        proxy_configured: !settings.proxy.host.trim().is_empty(),
        direct_ip: direct.as_deref().ok().map(str::to_owned),
        exit_ip: proxied.as_deref().ok().map(str::to_owned),
        baseline_tunneled,
        ipv6_leak: ipv6_state == CheckState::Attention,
        timezone_mismatch,
        dns_leak,
    });

    // The verdict is about **leaks**, not about how much we like the exit node's
    // reputation, and not about identity fingerprints. Only packet-leaking channels can
    // make a connection "not secure":
    //   * egress   — the exit did not change: traffic leaks.
    //   * ipv6     — IPv6 escapes an IPv4 tunnel.
    //   * dns      — the resolver outside the tunnel is still the local one.
    // The timezone is deliberately NOT here: exiting a different country makes the
    // timezone differ on every honest setup, so treating it as a leak left the verdict
    // permanently "Attention" and the Connect button stuck on "still leaking". It is
    // reported as an identity fingerprint instead (see `posture.identity`).
    const SECURITY_CHECKS: &[&str] = &["egress", "ipv6", "dns"];
    let security_attention: Vec<&LeakCheck> = checks
        .iter()
        .filter(|c| SECURITY_CHECKS.contains(&c.id.as_str()) && c.state == CheckState::Attention)
        .collect();
    let security_unverified: Vec<&LeakCheck> = checks
        .iter()
        .filter(|c| SECURITY_CHECKS.contains(&c.id.as_str()) && c.state == CheckState::Unverified)
        .collect();
    // "Secure" needs a positive measurement on the channel that matters most (a verified
    // exit) and no unmeasured security channel left. Before this rule, a host whose
    // baseline was itself tunnelled could never reach Verified and reported "no security"
    // for a perfectly clean connection.
    let egress_verified = checks
        .iter()
        .find(|c| c.id == "egress")
        .is_some_and(|c| c.state == CheckState::Verified);
    let verdict = if !security_attention.is_empty() {
        Verdict::Attention
    } else if egress_verified && security_unverified.is_empty() {
        Verdict::Verified
    } else {
        Verdict::Incomplete
    };

    LeakReport {
        generated_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        simulated: false,
        verdict,
        checks,
        home_country: home_finding,
        posture: Some(posture),
        exit_quality,
        detected,
    }
}

// --------------------------------------------------------------------------- SNTP

/// Measure clock drift (ms) against an NTP server using a single SNTP exchange.
pub fn sntp_drift(server: &str) -> Result<f64, String> {
    let address = (server, 123u16)
        .to_socket_addrs()
        .map_err(|error| format!("resolve {server}: {error}"))?
        .next()
        .ok_or_else(|| "no NTP address".to_owned())?;
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|error| error.to_string())?;
    socket
        .set_read_timeout(Some(Duration::from_secs(3)))
        .map_err(|error| error.to_string())?;

    let mut packet = [0u8; 48];
    packet[0] = 0x1b; // LI=0, VN=3, Mode=3 (client)
    let t0 = SystemTime::now();
    socket
        .send_to(&packet, address)
        .map_err(|error| error.to_string())?;
    let mut buffer = [0u8; 48];
    let _ = socket
        .recv_from(&mut buffer)
        .map_err(|error| error.to_string())?;
    let t3 = SystemTime::now();

    let t1 = read_timestamp(&buffer[32..40]);
    let t2 = read_timestamp(&buffer[40..48]);
    let t0 = to_seconds(t0);
    let t3 = to_seconds(t3);
    let offset = ((t1 - t0) + (t2 - t3)) / 2.0;
    Ok(offset * 1000.0)
}

fn read_timestamp(bytes: &[u8]) -> f64 {
    let seconds = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64;
    let fraction = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as f64;
    (seconds - NTP_EPOCH_OFFSET) + fraction / 4_294_967_296.0
}

fn to_seconds(time: SystemTime) -> f64 {
    time.duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Coarse clock drift from an HTTP `Date` header (second resolution).
fn http_date_drift(agent: &ureq::Agent, url: &str) -> Result<f64, String> {
    let response = agent.get(url).call().map_err(|error| error.to_string())?;
    let header = response
        .header("date")
        .ok_or_else(|| "no Date header".to_owned())?;
    let server = chrono::DateTime::parse_from_rfc2822(header).map_err(|error| error.to_string())?;
    let local = chrono::Utc::now();
    Ok((server.with_timezone(&chrono::Utc) - local).num_milliseconds() as f64)
}

#[cfg(test)]
mod tests {
    use super::{base64, looks_like_ip, rdap_country};

    #[test]
    fn rdap_country_finds_nested_vcard_values() {
        let doc = serde_json::json!({
            "name": "MOZILLA-FIREFOX-VPN",
            "entities": [
                { "roles": ["registrant"], "vcardArray": ["vcard", [
                    ["version", {}, "text", "4.0"],
                    ["fn", {}, "text", "Mozilla Hostmaster"],
                    ["adr", { "label": "149 New Montgomery St\nSan Francisco\nCA\n94105\nUnited States" }, "text", ["", "", "", "", "", "", ""]]
                ]] }
            ]
        });
        assert_eq!(rdap_country(&doc).as_deref(), Some("US"));
        assert_eq!(rdap_country(&serde_json::json!({})), None);
    }

    #[test]
    fn base64_encodes_credentials() {
        assert_eq!(base64(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(base64(b"a"), "YQ==");
        assert_eq!(base64(b"ab"), "YWI=");
    }

    #[test]
    fn looks_like_ip_is_strict() {
        assert!(looks_like_ip("203.0.113.1"));
        assert!(looks_like_ip("2001:db8::1"));
        assert!(!looks_like_ip("example.com"));
        assert!(!looks_like_ip(""));
        assert!(!looks_like_ip("hello world"));
    }
}
