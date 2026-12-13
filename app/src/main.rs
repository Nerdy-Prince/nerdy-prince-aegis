//! Nerdy Prince Aegis — lightweight pure-Rust desktop shell.
//!
//! On Windows the release build is a GUI application (no console window). The diagnostic
//! flags (`--selftest`, `--scan`, `--detect`) print to a console; on Windows run the
//! debug build (or a console-attached build) to see their output.
#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod brand;
mod detect;
mod paint;
mod privhelper;
mod probe;
mod procscan;
mod screens;
mod state;
mod system;
mod theme;
mod widgets;

use eframe::egui;

fn main() -> eframe::Result {
    // The elevated child re-executes this same binary with `--helper`; it must be handled
    // before anything GUI-related so no window is ever created as root.
    if privhelper::is_helper_invocation() {
        if let Err(error) = privhelper::run_helper() {
            eprintln!("aegis helper: {error}");
            std::process::exit(2);
        }
        return Ok(());
    }
    if std::env::args().any(|arg| arg == "--selftest") {
        selftest();
        return Ok(());
    }
    if std::env::args().any(|arg| arg == "--scan") {
        scan_families();
        return Ok(());
    }
    if std::env::args().any(|arg| arg == "--detect") {
        detect_env();
        return Ok(());
    }
    if std::env::args().any(|arg| arg == "--print-rules") {
        print_rules();
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: {
            let mut vp = egui::ViewportBuilder::default()
                .with_inner_size([1280.0, 840.0])
                .with_min_inner_size([720.0, 520.0])
                .with_title("Nerdy Prince Aegis");
            // The window/taskbar icon comes from the Aegis brand mark (the
            // indigo shield), rendered at 64x64 by scripts/make_app_icons.py
            // into app/assets/window_icon_64.rgba (raw RGBA, unmultiplied).
            // IconData needs exactly width*height*4 bytes; a missing or
            // truncated file just leaves the default icon, never a panic.
            if let Some(icon) = window_icon() {
                vp = vp.with_icon(egui::IconData {
                    rgba: icon,
                    width: 64,
                    height: 64,
                });
            }
            vp
        },
        ..Default::default()
    };

    eframe::run_native(
        "Nerdy Prince Aegis",
        options,
        Box::new(|cc| Ok(Box::new(state::AegisApp::new(cc)))),
    )
}

/// Load the 64x64 RGBA window-icon asset, if it is present and well-formed.
/// Embedded at compile time so a packaged binary carries its icon without any
/// runtime file path to get wrong.
fn window_icon() -> Option<Vec<u8>> {
    const ICON: &[u8] = include_bytes!("../assets/window_icon_64.rgba");
    if ICON.len() == 64 * 64 * 4 {
        Some(ICON.to_vec())
    } else {
        None
    }
}

/// Headless probe self-test (`--selftest`): runs the real reachability and leak checks
/// and prints them. Used to verify the network code without the GUI.
///
/// Reads the persisted settings from the data directory when present, so the scan runs
/// against the proxy the user actually configured.
fn selftest() {
    use aegis_core::Settings;
    let data_dir = state::data_dir();
    let mut settings = state::read_settings(&data_dir);
    settings.allow_network = true;
    settings = settings.validated().unwrap_or_default();

    println!(
        "host: os={} arch={} mem={}MB cores={}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        system::total_memory_mb(),
        system::cpu_cores()
    );
    println!("data: {}", data_dir.display());
    println!("proxy: {}", settings.proxy.uri());

    let reach = probe::reachability(&settings.proxy);
    println!(
        "reachability: ok={} latency={:.0}ms detail={}",
        reach.ok, reach.latency_ms, reach.detail
    );

    let signals = detect::observe();
    let detected = aegis_core::env::detect(&signals);
    println!(
        "detected: kind={:?} target={:?}",
        detected.kind, detected.target
    );

    // Exercise the split-tunnel engine for a couple of representative hosts.
    for host in ["digikala.ir", "google.com", "localhost"] {
        let decision = settings.bypass.decide(host, None);
        println!(
            "route {host} -> {} ({})",
            decision.route.label(),
            decision.reason
        );
    }

    let report = probe::leak_scan(&settings, Some(detected));
    println!(
        "{}",
        serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".to_owned())
    );
    let _ = Settings::default();
}

/// Headless process-family scan (`--scan`): prints detected families as a table.
fn scan_families() {
    let families = procscan::scan_families();
    println!(
        "process family scan — {} families (os={})",
        families.len(),
        std::env::consts::OS
    );
    for family in families.iter().take(40) {
        println!(
            "{:>5} MB · {:>3} procs · {:<24} {}",
            family.total_mb(),
            family.count(),
            family.name,
            family.launch_exe.as_deref().unwrap_or("(no exe)")
        );
    }
}

/// Headless ruleset preview (`--print-rules`): shows exactly what Aegis would install.
///
/// Lets the user (and reviewers) read the firewall rules before granting admin rights.
fn print_rules() {
    let signals = detect::observe();
    // Mirror exactly how the app chooses interfaces: the detected tunnel's names.
    let detected = aegis_core::env::detect(&signals);
    let ifaces: Vec<String> = if detected.tunnel_ifaces.is_empty() {
        signals.tun_ifaces.clone()
    } else {
        detected.tunnel_ifaces.clone()
    };
    // A real fail-closed ruleset must also let the tunnel's own transport reach its
    // server. Without a known server address, Aegis refuses `Tunnel` mode rather than
    // emit a ruleset that would cut the tunnel down (see state::enforce_containment).
    let settings = state::read_settings(&state::data_dir());
    let endpoints: Vec<String> = settings
        .tunnel_endpoints
        .iter()
        .filter(|endpoint| aegis_core::contain::endpoint_is_safe(endpoint))
        .cloned()
        .collect();
    for (label, mode) in [
        (
            "IPv6-only (no tunnel / proxy mode)",
            aegis_core::ContainmentMode::Ipv6Only,
        ),
        ("fail-closed tunnel", aegis_core::ContainmentMode::Tunnel),
    ] {
        let c = aegis_core::Containment {
            mode,
            tunnel_ifaces: ifaces.clone(),
            proxy_host: Some("127.0.0.1".to_owned()),
            proxy_port: Some(14986),
            exit_endpoints: endpoints.clone(),
        };
        println!("=== {label} ===");
        match aegis_core::contain::ruleset(&c) {
            Ok(rules) => {
                println!("{rules}");
                println!("# note: {}", aegis_core::contain::limitation(&c));
            }
            Err(error) => println!("# unavailable: {error}"),
        }
        println!(
            "=== teardown ===\nnft -f - <<< \"{}\"\n",
            aegis_core::contain::teardown_command()
        );
    }
}

/// Headless environment detection (`--detect`): prints the smart-mode verdict.
fn detect_env() {
    let signals = detect::observe();
    println!(
        "{}",
        serde_json::to_string_pretty(&signals).unwrap_or_else(|_| "{}".to_owned())
    );
    let detected = aegis_core::env::detect(&signals);
    println!(
        "{}",
        serde_json::to_string_pretty(&detected).unwrap_or_else(|_| "{}".to_owned())
    );
}
