//! Nerdy Prince Aegis — lightweight pure-Rust desktop shell.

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

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1120.0, 720.0])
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
fn selftest() {
    use aegis_core::Settings;
    let settings = Settings {
        allow_network: true,
        ..Default::default()
    };

    println!(
        "host: os={} arch={} mem={}MB cores={}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        system::total_memory_mb(),
        system::cpu_cores()
    );
    println!("proxy: {}", settings.proxy.uri());

    let reach = probe::reachability(&settings.proxy);
    println!(
        "reachability: ok={} latency={:.0}ms detail={}",
        reach.ok, reach.latency_ms, reach.detail
    );

    let report = probe::leak_scan(&settings);
    println!(
        "{}",
        serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".to_owned())
    );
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
