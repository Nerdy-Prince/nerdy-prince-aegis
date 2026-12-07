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
mod probe;
mod procscan;
mod screens;
mod state;
mod system;
mod theme;
mod widgets;

use eframe::egui;

fn main() -> eframe::Result {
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

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 840.0])
            .with_min_inner_size([720.0, 520.0])
            .with_title("Nerdy Prince Aegis"),
        ..Default::default()
    };

    eframe::run_native(
        "Nerdy Prince Aegis",
        options,
        Box::new(|cc| Ok(Box::new(state::AegisApp::new(cc)))),
    )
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
