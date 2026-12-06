//! Host facts and (reversible) system-proxy integration.

use std::process::Command;

use aegis_core::ProxyProfile;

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

/// A short, honest statement of what this OS build can and cannot enforce.
pub fn platform_note() -> &'static str {
    match std::env::consts::OS {
        "linux" => "Linux: system proxy via GNOME gsettings. A real fail-closed kill switch needs nftables + root (see roadmap).",
        "macos" => "macOS: system proxy via networksetup on the active service. Per-app tunneling needs a signed Network Extension.",
        "windows" => "Windows: system proxy via WinINET (HKCU). A real per-app tunnel needs WFP + a signed helper.",
        _ => "This platform is not fully supported yet.",
    }
}

/// Apply the profile as the OS proxy. Reversible via [`revert_system_proxy`].
pub fn apply_system_proxy(profile: &ProxyProfile) -> Result<String, String> {
    profile.validated().map_err(|error| error.to_string())?;
    match std::env::consts::OS {
        "linux" => apply_linux(profile),
        "macos" => apply_macos(profile),
        "windows" => apply_windows(profile),
        other => Err(format!("system proxy is not implemented on {other}")),
    }
}

/// Revert any Aegis-applied system proxy.
pub fn revert_system_proxy() -> Result<String, String> {
    match std::env::consts::OS {
        "linux" => {
            gsettings(&["set", "org.gnome.system.proxy", "mode", "none"])?;
            Ok("System proxy disabled (gsettings mode=none).".to_owned())
        }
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

// ------------------------------------------------------------------------ linux

fn apply_linux(profile: &ProxyProfile) -> Result<String, String> {
    let port = profile.port.to_string();
    gsettings(&["set", "org.gnome.system.proxy", "mode", "manual"])?;
    for schema in [
        "org.gnome.system.proxy.http",
        "org.gnome.system.proxy.https",
        "org.gnome.system.proxy.socks",
    ] {
        gsettings(&["set", schema, "host", &profile.host])?;
        gsettings(&["set", schema, "port", &port])?;
    }
    if profile.bypass_local {
        let _ = gsettings(&[
            "set",
            "org.gnome.system.proxy",
            "ignore-hosts",
            "['localhost', '127.0.0.0/8', '::1', '10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16']",
        ]);
    }
    Ok(format!(
        "System proxy set to {} (gsettings). Credentials are not written to the OS.",
        profile.endpoint()
    ))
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

fn apply_windows(profile: &ProxyProfile) -> Result<String, String> {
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
/// that honours `*_PROXY` / `ALL_PROXY`. `NO_PROXY` keeps loopback and the LAN direct.
pub fn proxy_env(profile: &ProxyProfile) -> Vec<(String, String)> {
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
    let bypass = if profile.bypass_local {
        "localhost,127.0.0.1,::1,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16"
    } else {
        ""
    };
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
    env.push(("NO_PROXY".to_owned(), bypass.to_owned()));
    env.push(("no_proxy".to_owned(), bypass.to_owned()));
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
) -> Result<u32, String> {
    profile.validated().map_err(|error| error.to_string())?;
    let exe = exe.trim();
    if exe.is_empty() {
        return Err("Choose an executable to launch.".to_owned());
    }
    let mut command = Command::new(exe);
    command.args(args);
    for (key, value) in proxy_env(profile) {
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
        let env = proxy_env(&profile);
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
            bypass_local: false,
            ..Default::default()
        };
        let env = proxy_env(&profile);
        let all = env.iter().find(|(k, _)| k == "ALL_PROXY").unwrap();
        assert_eq!(all.1, "http://user:pw@127.0.0.1:1080");
        let no_proxy = env.iter().find(|(k, _)| k == "NO_PROXY").unwrap();
        assert!(no_proxy.1.is_empty());
    }
}
