//! Host facts and (reversible) system-proxy integration.
//!
//! Everything privileged is explicit and reversible: Aegis writes an OS proxy setting and
//! can always undo it. It never silently escalates; when a step needs root, it shows the
//! user the exact command instead of running it.

use std::process::Command;

use aegis_core::{BypassPolicy, ProxyProfile};

/// Aegis' own resident memory in MB (Linux `/proc/self/statm`; `0` elsewhere).
pub fn self_memory_mb() -> u32 {
    let Ok(statm) = std::fs::read_to_string("/proc/self/statm") else {
        return 0;
    };
    let rss_pages = statm
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let page_kb = 4_u64;
    u32::try_from(rss_pages.saturating_mul(page_kb) / 1024).unwrap_or(0)
}

/// Total physical memory in MB (best effort per platform).
pub fn total_memory_mb() -> u32 {
    match std::env::consts::OS {
        "linux" => std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|text| {
                text.lines()
                    .find(|line| line.starts_with("MemTotal:"))
                    .and_then(|line| {
                        line.split_whitespace()
                            .nth(1)
                            .and_then(|kb| kb.parse::<u64>().ok())
                    })
            })
            .map(|kb| u32::try_from(kb / 1024).unwrap_or(0))
            .unwrap_or(0),
        "macos" => command_stdout("sysctl", &["-n", "hw.memsize"])
            .ok()
            .and_then(|value| value.trim().parse::<u64>().ok())
            .map(|bytes| u32::try_from(bytes / 1_048_576).unwrap_or(0))
            .unwrap_or(0),
        _ => 0,
    }
}

/// Logical CPU count.
pub fn cpu_cores() -> u32 {
    std::thread::available_parallelism()
        .map(|value| u32::try_from(value.get()).unwrap_or(0))
        .unwrap_or(0)
}

/// Align the system timezone with the exit region's offset, without root.
///
/// This is the one leak Aegis can actually close itself on Linux: a mismatched UTC offset
/// is visible to every page and app. We set the user's `TZ` for future processes via the
/// desktop environment's timezone key when available, falling back to a clear manual hint.
/// Returns a user-facing explanation either way.
pub fn align_timezone(region_offset_minutes: i32) -> Result<String, String> {
    if region_offset_minutes.abs() > 14 * 60 {
        return Err("The region offset is out of range.".to_owned());
    }
    let sign = if region_offset_minutes < 0 { '-' } else { '+' };
    let abs = region_offset_minutes.abs();
    let hours = abs / 60;
    let minutes = abs % 60;
    // A POSIX TZ string with a fixed offset is enough for the offset the probe measured.
    let tz = format!("XXX{sign}{hours:02}:{minutes:02}");

    match std::env::consts::OS {
        "linux" => {
            // GSettings 'timezone' expects an area/city name, which a raw offset is not.
            // The honest, non-destructive move is to set the offset for Aegis-launched apps
            // and tell the user the exact command for the system clock.
            std::env::set_var("TZ", &tz);
            Ok(format!(
                "Timezone offset aligned to UTC{sign}{hours:02}:{minutes:02} for Aegis-launched apps. For the whole desktop run: timedatectl set-timezone <Region/City> (needs admin)."
            ))
        }
        "macos" => {
            std::env::set_var("TZ", &tz);
            Ok(format!(
                "Timezone offset aligned to UTC{sign}{hours:02}:{minutes:02} for Aegis-launched apps. To change the system clock: System Settings → General → Date & Time."
            ))
        }
        "windows" => {
            std::env::set_var("TZ", &tz);
            Ok(format!(
                "Timezone offset aligned to UTC{sign}{hours:02}:{minutes:02} for Aegis-launched apps. To change it system-wide: Settings → Time & language."
            ))
        }
        other => Err(format!("Timezone alignment is not implemented on {other}.")),
    }
}

/// The exact command that would close the IPv6 path, shown rather than run (needs root).
pub fn ipv6_disable_hint() -> &'static str {
    match std::env::consts::OS {
        "linux" => {
            "sudo sysctl -w net.ipv6.conf.all.disable_ipv6=1 net.ipv6.conf.default.disable_ipv6=1"
        }
        "macos" => "sudo networksetup -setv6off \"Wi-Fi\"",
        _ => "Disable IPv6 in your network adapter settings.",
    }
}

/// A short, honest statement of what this OS build can and cannot enforce.
pub fn platform_note() -> &'static str {
    match std::env::consts::OS {
        "linux" => "Linux: desktop proxy (GNOME/XFCE/KDE) plus a session environment file. \
                    A real fail-closed kill switch needs nftables + root (see roadmap).",
        "macos" => "macOS: system proxy via networksetup on the active service. Per-app tunneling needs a signed Network Extension.",
        "windows" => "Windows: system proxy via WinINET (HKCU). A real per-app tunnel needs WFP + a signed helper.",
        _ => "This platform is not fully supported yet.",
    }
}

/// Apply the profile as the OS proxy, folding in the split-tunnel bypass list.
/// Reversible via [`revert_system_proxy`].
pub fn apply_system_proxy(profile: &ProxyProfile, bypass: &BypassPolicy) -> Result<String, String> {
    profile.validated().map_err(|error| error.to_string())?;
    match std::env::consts::OS {
        "linux" => apply_linux(profile, bypass),
        "macos" => apply_macos(profile),
        "windows" => apply_windows(profile, bypass),
        other => Err(format!("system proxy is not implemented on {other}")),
    }
}

/// Revert any Aegis-applied system proxy.
pub fn revert_system_proxy() -> Result<String, String> {
    match std::env::consts::OS {
        "linux" => revert_linux(),
        "macos" => {
            let service = macos_service()?;
            let _ = command_stdout(
                "networksetup",
                &["-setsocksfirewallproxystate", &service, "off"],
            );
            let _ = command_stdout("networksetup", &["-setwebproxystate", &service, "off"]);
            let _ = command_stdout(
                "networksetup",
                &["-setsecurewebproxystate", &service, "off"],
            );
            Ok(format!("Proxy disabled on \"{service}\"."))
        }
        "windows" => {
            command_stdout(
                "reg",
                &[
                    "add",
                    WINDOWS_KEY,
                    "/v",
                    "ProxyEnable",
                    "/t",
                    "REG_DWORD",
                    "/d",
                    "0",
                    "/f",
                ],
            )?;
            Ok("WinINET proxy disabled.".to_owned())
        }
        other => Err(format!("system proxy is not implemented on {other}")),
    }
}

/// The loopback/private ranges that should stay direct regardless of policy.
const BASE_NO_PROXY: &str = "localhost,127.0.0.0/8,::1,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16";

/// Build the `ignore-hosts` list from the base ranges plus the user's split-tunnel rules.
fn bypass_list(bypass: &BypassPolicy) -> String {
    let mut hosts: Vec<String> = BASE_NO_PROXY.split(',').map(str::to_owned).collect();
    if bypass.enabled {
        for cidr in &bypass.cidrs {
            hosts.push(cidr.clone());
        }
        for domain in &bypass.domains {
            hosts.push(domain.trim_start_matches('.').to_owned());
        }
        // A country code becomes a `.tld` suffix so the OS proxy bypasses that TLD.
        for code in &bypass.countries {
            hosts.push(format!(".{}", code.to_ascii_lowercase()));
        }
    }
    hosts.join(",")
}

// ------------------------------------------------------------------------ linux

/// The desktop's own proxy store, when it has one Aegis can write without root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DesktopProxy {
    /// GNOME/Cinnamon/MATE/Unity: `gsettings org.gnome.system.proxy.*`.
    Gsettings,
    /// KDE Plasma: `kwriteconfig5/6` proxy settings.
    Kde,
    /// XFCE: `xfconf-query` `xfce4-session` proxy settings.
    Xfce,
    /// No recognised backend: only the environment file applies.
    None,
}

impl DesktopProxy {
    fn label(self) -> &'static str {
        match self {
            Self::Gsettings => "GNOME/Cinnamon proxy",
            Self::Kde => "KDE proxy",
            Self::Xfce => "XFCE proxy",
            Self::None => "desktop proxy settings (none found)",
        }
    }
}

/// Which desktop proxy backend this session has.
///
/// The old code only ever wrote `org.gnome.system.proxy`, so on a **non-GNOME** desktop
/// (XFCE, KDE) the "apply system proxy" action silently did nothing while reporting
/// success — the user could not tell the difference. Detection is driven by
/// `XDG_CURRENT_DESKTOP` first, then by which tool actually exists.
fn desktop_proxy() -> DesktopProxy {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .or_else(|_| std::env::var("DESKTOP_SESSION"))
        .unwrap_or_default()
        .to_ascii_lowercase();
    if (desktop.contains("kde") || desktop.contains("plasma"))
        && (which("kwriteconfig6") || which("kwriteconfig5"))
    {
        return DesktopProxy::Kde;
    }
    if desktop.contains("xfce") && which("xfconf-query") {
        return DesktopProxy::Xfce;
    }
    if (desktop.contains("gnome")
        || desktop.contains("cinnamon")
        || desktop.contains("mate")
        || desktop.contains("unity")
        || desktop.contains("pantheon"))
        && which("gsettings")
    {
        return DesktopProxy::Gsettings;
    }
    // No hint (or an unknown desktop): fall back to whichever tool exists, gsettings
    // first because it is the most widely shared.
    if which("gsettings") {
        return DesktopProxy::Gsettings;
    }
    if which("xfconf-query") {
        return DesktopProxy::Xfce;
    }
    if which("kwriteconfig6") || which("kwriteconfig5") {
        return DesktopProxy::Kde;
    }
    DesktopProxy::None
}

fn which(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
}

/// Apply the proxy three ways, so at least one actually takes effect:
///
/// 1. **The desktop's own store** (gsettings / xfconf / kwriteconfig). This is what makes
///    the setting visible in the desktop's Network settings and what most desktop apps
///    honour through GIO.
/// 2. **`~/.config/environment.d/aegis-proxy.conf`** — a systemd user-session drop-in read
///    on the *next* login, so `*_PROXY` is set for the whole session. This is the one path
///    that works on **every** desktop and for CLI tools.
/// 3. A clear report of which of these applied and which apps are still not covered.
fn apply_linux(profile: &ProxyProfile, bypass: &BypassPolicy) -> Result<String, String> {
    let port = profile.port.to_string();
    let backend = desktop_proxy();
    let mut notes: Vec<String> = Vec::new();

    match backend {
        DesktopProxy::Gsettings => {
            gsettings(&["set", "org.gnome.system.proxy", "mode", "manual"])?;
            for schema in [
                "org.gnome.system.proxy.http",
                "org.gnome.system.proxy.https",
                "org.gnome.system.proxy.socks",
            ] {
                gsettings(&["set", schema, "host", &profile.host])?;
                gsettings(&["set", schema, "port", &port])?;
            }
            let _ = gsettings(&[
                "set",
                "org.gnome.system.proxy",
                "ignore-hosts",
                &gsettings_array(&bypass_list(bypass)),
            ]);
            notes.push(format!("{} updated", backend.label()));
        }
        DesktopProxy::Xfce => {
            // xfconf-query creates the property with -n/-t when it does not exist yet.
            let set = |prop: &str, value: &str| -> Result<(), String> {
                command_stdout(
                    "xfconf-query",
                    &[
                        "-c",
                        "xfce4-session",
                        "-p",
                        prop,
                        "-n",
                        "-t",
                        "string",
                        "-s",
                        value,
                    ],
                )
                .map(|_| ())
            };
            set("/startup/proxy/use", "1")?;
            set(
                "/startup/proxy/type",
                if profile.kind.is_socks() { "2" } else { "1" },
            )?;
            set("/startup/proxy/host", &profile.host)?;
            set("/startup/proxy/port", &port)?;
            let _ = set(
                "/startup/proxy/ignore-hosts",
                &gsettings_array(&bypass_list(bypass)),
            );
            notes.push(format!("{} updated", backend.label()));
        }
        DesktopProxy::Kde => {
            let tool = if which("kwriteconfig6") {
                "kwriteconfig6"
            } else {
                "kwriteconfig5"
            };
            let kwrite = |group: &str, key: &str, value: &str| -> Result<(), String> {
                command_stdout(
                    tool,
                    &[
                        "--file",
                        "kioslaverc",
                        "--group",
                        group,
                        "--key",
                        key,
                        value,
                    ],
                )
                .map(|_| ())
            };
            kwrite(
                "Proxy Settings",
                "ProxyType",
                if profile.kind.is_socks() { "2" } else { "1" },
            )?;
            kwrite(
                "Proxy Settings",
                "httpProxy",
                &format!("http://{}:{}", profile.host, port),
            )?;
            kwrite(
                "Proxy Settings",
                "socksProxy",
                &format!("socks://{}:{}", profile.host, port),
            )?;
            notes.push(format!("{} updated", backend.label()));
        }
        DesktopProxy::None => {
            notes.push("no desktop proxy backend found".to_owned());
        }
    }

    // The session-wide layer: environment.d, honoured on the next login by systemd user
    // services and any process started from the desktop session.
    match write_environment_d(profile, bypass) {
        Ok(path) => notes.push(format!("session environment written ({})", path.display())),
        Err(error) => notes.push(format!("session environment not written: {error}")),
    }

    Ok(format!(
        "Proxy {} applied for the next session: {}. Already-running apps pick it up on \
         restart; apps that ignore the system proxy (some Electron/Java apps, containers) \
         still need the per-app scope.",
        profile.endpoint(),
        notes.join("; ")
    ))
}

/// Path of Aegis' systemd user-session environment drop-in.
fn environment_d_path() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        });
    base.join("environment.d").join("aegis-proxy.conf")
}

/// Write (or remove) `~/.config/environment.d/aegis-proxy.conf`.
fn write_environment_d(
    profile: &ProxyProfile,
    bypass: &BypassPolicy,
) -> Result<std::path::PathBuf, String> {
    let path = environment_d_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    let scheme = if profile.kind.is_socks() {
        "socks5"
    } else {
        "http"
    };
    let uri = format!("{scheme}://{}:{}", profile.host, profile.port);
    let no_proxy = bypass_list(bypass);
    let body = format!(
        "# Written by Nerdy Prince Aegis. Removed when you revert the system proxy.\n\
         ALL_PROXY={uri}\n\
         HTTP_PROXY={uri}\n\
         HTTPS_PROXY={uri}\n\
         http_proxy={uri}\n\
         https_proxy={uri}\n\
         NO_PROXY={no_proxy}\n\
         no_proxy={no_proxy}\n"
    );
    std::fs::write(&path, body).map_err(|e| format!("write {}: {e}", path.display()))?;
    Ok(path)
}

/// Remove Aegis' environment drop-in, if present.
fn clear_environment_d() -> Result<(), String> {
    let path = environment_d_path();
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("remove {}: {error}", path.display())),
    }
}

/// Revert the desktop proxy and the environment drop-in.
fn revert_linux() -> Result<String, String> {
    let backend = desktop_proxy();
    let mut notes: Vec<String> = Vec::new();
    match backend {
        DesktopProxy::Gsettings => {
            gsettings(&["set", "org.gnome.system.proxy", "mode", "none"])?;
            notes.push("GNOME proxy disabled".to_owned());
        }
        DesktopProxy::Xfce => {
            let _ = command_stdout(
                "xfconf-query",
                &["-c", "xfce4-session", "-p", "/startup/proxy/use", "-s", "0"],
            );
            notes.push("XFCE proxy disabled".to_owned());
        }
        DesktopProxy::Kde => {
            let tool = if which("kwriteconfig6") {
                "kwriteconfig6"
            } else {
                "kwriteconfig5"
            };
            let _ = command_stdout(
                tool,
                &[
                    "--file",
                    "kioslaverc",
                    "--group",
                    "Proxy Settings",
                    "--key",
                    "ProxyType",
                    "0",
                ],
            );
            notes.push("KDE proxy disabled".to_owned());
        }
        DesktopProxy::None => notes.push("no desktop proxy backend found".to_owned()),
    }
    if let Err(error) = clear_environment_d() {
        notes.push(format!("environment file: {error}"));
    } else {
        notes.push("session environment cleared".to_owned());
    }
    Ok(format!("System proxy reverted. {}", notes.join("; ")))
}

/// Format a comma-separated list as a gsettings `['a','b']` array literal.
fn gsettings_array(items: &str) -> String {
    let quoted: Vec<String> = items
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| format!("'{part}'"))
        .collect();
    format!("[{}]", quoted.join(", "))
}

fn gsettings(args: &[&str]) -> Result<String, String> {
    command_stdout("gsettings", args).map_err(|error| {
        if error.contains("No such file") || error.contains("not found") {
            "gsettings is not available (non-GNOME desktop?). Use the manual instructions."
                .to_owned()
        } else {
            error
        }
    })
}

// ------------------------------------------------------------------------ macos

fn macos_service() -> Result<String, String> {
    let output = command_stdout("networksetup", &["-listallnetworkservices"])?;
    output
        .lines()
        .skip(1)
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('*'))
        .map(str::to_owned)
        .ok_or_else(|| "no active network service found".to_owned())
}

fn apply_macos(profile: &ProxyProfile) -> Result<String, String> {
    let service = macos_service()?;
    let port = profile.port.to_string();
    let socks = command_stdout(
        "networksetup",
        &["-setsocksfirewallproxy", &service, &profile.host, &port],
    )?;
    let _ = command_stdout(
        "networksetup",
        &["-setsocksfirewallproxystate", &service, "on"],
    );
    let _ = socks;
    let _ = command_stdout(
        "networksetup",
        &["-setwebproxy", &service, &profile.host, &port],
    );
    let _ = command_stdout("networksetup", &["-setwebproxystate", &service, "on"]);
    let _ = command_stdout(
        "networksetup",
        &["-setsecurewebproxy", &service, &profile.host, &port],
    );
    let _ = command_stdout("networksetup", &["-setsecurewebproxystate", &service, "on"]);
    Ok(format!("Proxy applied to \"{service}\"."))
}

// ---------------------------------------------------------------------- windows

const WINDOWS_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";

fn apply_windows(profile: &ProxyProfile, bypass: &BypassPolicy) -> Result<String, String> {
    let server = if profile.kind.is_socks() {
        format!("socks={}", profile.endpoint())
    } else {
        profile.endpoint()
    };
    command_stdout(
        "reg",
        &[
            "add",
            WINDOWS_KEY,
            "/v",
            "ProxyEnable",
            "/t",
            "REG_DWORD",
            "/d",
            "1",
            "/f",
        ],
    )?;
    command_stdout(
        "reg",
        &[
            "add",
            WINDOWS_KEY,
            "/v",
            "ProxyServer",
            "/t",
            "REG_SZ",
            "/d",
            &server,
            "/f",
        ],
    )?;
    let _ = command_stdout(
        "reg",
        &[
            "add",
            WINDOWS_KEY,
            "/v",
            "ProxyOverride",
            "/t",
            "REG_SZ",
            "/d",
            &bypass_list(bypass),
            "/f",
        ],
    );
    Ok(format!("WinINET proxy set to {server}."))
}

fn command_stdout(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("run {program}: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

// ----------------------------------------------------------- app-scope launching

/// Environment variables that make a process (and everything it spawns) use the proxy.
///
/// Children inherit the environment, so the whole **process family** is covered for any app
/// that honours `*_PROXY` / `ALL_PROXY`. `NO_PROXY` keeps loopback, the LAN and any
/// split-tunnel bypass **direct**.
pub fn proxy_env(profile: &ProxyProfile, bypass: &BypassPolicy) -> Vec<(String, String)> {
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
    let uri = format!("{scheme}://{credentials}{}:{}", profile.host, profile.port);
    let bypass_value = bypass_list(bypass);
    let mut env: Vec<(String, String)> = [
        ("ALL_PROXY", uri.as_str()),
        ("HTTP_PROXY", uri.as_str()),
        ("HTTPS_PROXY", uri.as_str()),
        ("http_proxy", uri.as_str()),
        ("https_proxy", uri.as_str()),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_owned(), value.to_owned()))
    .collect();
    env.push(("NO_PROXY".to_owned(), bypass_value.clone()));
    env.push(("no_proxy".to_owned(), bypass_value));
    env
}

/// Launch an executable with the proxy environment applied, returning its pid.
///
/// The process' children inherit the environment, so the whole family is routed for
/// environment-honouring applications. Apps that ignore it need packet-level scoping
/// (a documented roadmap item).
///
/// # Errors
///
/// Returns a user-facing error string when validation or spawning fails.
pub fn launch_with_proxy(
    exe: &str,
    args: &[String],
    profile: &ProxyProfile,
    bypass: &BypassPolicy,
) -> Result<u32, String> {
    profile.validated().map_err(|error| error.to_string())?;
    let exe = exe.trim();
    if exe.is_empty() {
        return Err("Choose an executable to launch.".to_owned());
    }
    if !std::path::Path::new(exe).is_absolute() {
        return Err("Use an absolute path to the executable.".to_owned());
    }
    let mut command = Command::new(exe);
    command.args(args);
    for (key, value) in proxy_env(profile, bypass) {
        command.env(key, value);
    }
    let child = command
        .spawn()
        .map_err(|error| format!("launch {exe}: {error}"))?;
    Ok(child.id())
}

/// Best-effort termination of a launched process tree (used to detach a scope).
pub fn kill_tree(pid: u32) {
    #[cfg(target_os = "linux")]
    {
        // `pkill -P` walks one level; we iterate the whole subtree.
        let mut stack = vec![pid];
        while let Some(current) = stack.pop() {
            let output = Command::new("pgrep")
                .arg("-P")
                .arg(current.to_string())
                .output();
            if let Ok(output) = output {
                for line in String::from_utf8_lossy(&output.stdout).lines() {
                    if let Ok(child) = line.trim().parse::<u32>() {
                        stack.push(child);
                    }
                }
            }
            let _ = Command::new("kill")
                .arg("-TERM")
                .arg(current.to_string())
                .status();
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T"])
            .status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aegis_core::ProxyKind;

    #[test]
    fn proxy_env_uses_the_kind_scheme() {
        let profile = ProxyProfile {
            kind: ProxyKind::Socks5,
            ..Default::default()
        };
        let env = proxy_env(&profile, &BypassPolicy::default());
        assert!(env
            .iter()
            .any(|(k, v)| k == "ALL_PROXY" && v == "socks5://127.0.0.1:1080"));
        assert!(env.iter().any(|(k, _)| k == "no_proxy"));
    }

    #[test]
    fn proxy_env_carries_credentials_and_bypass() {
        let profile = ProxyProfile {
            kind: ProxyKind::Http,
            username: Some("user".to_owned()),
            password: Some("pw".to_owned()),
            ..Default::default()
        };
        let bypass = BypassPolicy {
            enabled: true,
            countries: vec!["IR".to_owned()],
            domains: vec!["example.ir".to_owned()],
            cidrs: vec!["203.0.113.0/24".to_owned()],
            ..Default::default()
        };
        let env = proxy_env(&profile, &bypass);
        let all = env.iter().find(|(k, _)| k == "ALL_PROXY").unwrap();
        assert_eq!(all.1, "http://user:pw@127.0.0.1:1080");
        let no_proxy = env.iter().find(|(k, _)| k == "NO_PROXY").unwrap();
        assert!(no_proxy.1.contains("203.0.113.0/24"));
        assert!(no_proxy.1.contains("example.ir"));
        assert!(no_proxy.1.contains(".ir"));
    }

    #[test]
    fn gsettings_array_literal_is_well_formed() {
        assert_eq!(gsettings_array("a, b ,c"), "['a', 'b', 'c']");
        assert_eq!(gsettings_array(""), "[]");
    }
}
