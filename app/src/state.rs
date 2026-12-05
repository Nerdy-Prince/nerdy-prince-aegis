//! Application state: settings, audit journal, background jobs and the shell layout.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use aegis_core::{
    audit::{AuditActor, AuditKind, AuditSeverity, AuditStore, NewAuditEvent},
    clock, features, regions, settings as core_settings, PermissionState, ProxyKind, ProxyProfile,
    RegionProfile, Settings,
};
use eframe::egui::{self, Rounding, Stroke};

use crate::widgets::{HoldState, Tone};
use crate::{paint, probe, system, theme, widgets};

/// Top-level screens.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// Command center.
    Command,
    /// Tunnel / proxy.
    Tunnel,
    /// Clock & identity.
    Identity,
    /// Leak proof.
    Proof,
    /// Audit journal.
    Audit,
    /// Consent & settings.
    Doors,
}

impl Screen {
    /// Navigation entries: (screen, label, glyph).
    pub const ALL: [(Screen, &'static str, &'static str); 6] = [
        (Screen::Command, "Command", "[>]"),
        (Screen::Tunnel, "Tunnel", "[=]"),
        (Screen::Identity, "Identity", "[@]"),
        (Screen::Proof, "Proof", "[#]"),
        (Screen::Audit, "Audit", "[~]"),
        (Screen::Doors, "Doors", "[+]"),
    ];
}

/// Overall protection state shown in the strip and on the dial.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Protection {
    /// Network is closed or a leak was found.
    Unprotected,
    /// Network is open but nothing is verified yet.
    Partial,
    /// A verification run passed.
    Protected,
}

impl Protection {
    /// Label for the strip.
    pub fn label(self) -> &'static str {
        match self {
            Protection::Unprotected => "unprotected",
            Protection::Partial => "partial",
            Protection::Protected => "protected",
        }
    }

    /// Tone for chips.
    pub fn tone(self) -> Tone {
        match self {
            Protection::Unprotected => Tone::Alert,
            Protection::Partial => Tone::Warn,
            Protection::Protected => Tone::Ok,
        }
    }

    /// Accent colour.
    pub fn color(self) -> egui::Color32 {
        self.tone().color()
    }
}

/// A transient notification.
pub struct Toast {
    /// Message.
    pub text: String,
    /// Tone.
    pub tone: Tone,
    /// Expiry.
    pub until: Instant,
}

/// Background job messages.
pub enum Msg {
    /// Reachability result.
    Reach(probe::ReachResult),
    /// Leak scan result.
    Leak(Box<Result<aegis_core::LeakReport, String>>),
    /// System proxy apply/revert result.
    System(Result<String, String>),
}

/// The application.
pub struct AegisApp {
    /// Active screen.
    pub screen: Screen,
    /// Persisted settings.
    pub settings: Settings,
    /// Process start.
    pub started: Instant,
    /// Audit journal.
    pub audit: AuditStore,
    /// Data directory.
    pub data_dir: PathBuf,
    /// Latest leak report.
    pub report: Option<aegis_core::LeakReport>,
    /// Latest reachability result.
    pub reach: Option<probe::ReachResult>,
    /// Recent latency samples.
    pub latency: VecDeque<f32>,
    /// What is currently running.
    pub busy: Option<String>,
    /// Toast queue (newest last).
    pub toasts: Vec<Toast>,
    /// Runtime log lines (newest first).
    pub events: Vec<(String, String)>,
    /// Shell animations enabled.
    pub animated: bool,
    /// Command palette open.
    pub palette_open: bool,
    /// Palette query.
    pub palette_query: String,
    /// Palette selection index.
    pub palette_index: usize,
    /// Hold states.
    pub hold_engage: HoldState,
    /// Hold to apply the system proxy.
    pub hold_apply: HoldState,
    /// Hold to revert the system proxy.
    pub hold_revert: HoldState,
    /// Hold to grant network permission.
    pub hold_grant: HoldState,
    /// Hold to run the leak scan.
    pub hold_leak: HoldState,
    /// Editable proxy host (kept as text so partial input is allowed).
    pub edit_host: String,
    /// Editable proxy port.
    pub edit_port: String,
    /// Editable username.
    pub edit_user: String,
    /// Editable password.
    pub edit_pass: String,
    /// Whether a proxy is currently applied to the OS.
    pub system_proxy_applied: bool,
    /// Last measured clock drift in ms.
    pub clock_drift_ms: Option<f64>,
    sender: Sender<Msg>,
    receiver: Receiver<Msg>,
}

impl AegisApp {
    /// Build the app.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);
        let data_dir = default_data_dir();
        let _ = std::fs::create_dir_all(&data_dir);
        let settings = load_settings(&data_dir);
        let audit = AuditStore::open(data_dir.join("audit.jsonl")).unwrap_or_else(|_| {
            AuditStore::open(std::env::temp_dir().join("aegis-audit.jsonl")).expect("temp audit")
        });
        let (sender, receiver) = channel();
        let screen = match std::env::var("AEGIS_SCREEN").ok().as_deref() {
            Some("tunnel") => Screen::Tunnel,
            Some("identity") => Screen::Identity,
            Some("proof") => Screen::Proof,
            Some("audit") => Screen::Audit,
            Some("doors") => Screen::Doors,
            _ => Screen::Command,
        };

        let mut app = Self {
            screen,
            edit_host: settings.proxy.host.clone(),
            edit_port: settings.proxy.port.to_string(),
            edit_user: settings.proxy.username.clone().unwrap_or_default(),
            edit_pass: settings.proxy.password.clone().unwrap_or_default(),
            settings,
            started: Instant::now(),
            audit,
            data_dir,
            report: None,
            reach: None,
            latency: VecDeque::new(),
            busy: None,
            toasts: Vec::new(),
            events: Vec::new(),
            animated: true,
            palette_open: false,
            palette_query: String::new(),
            palette_index: 0,
            hold_engage: HoldState::default(),
            hold_apply: HoldState::default(),
            hold_revert: HoldState::default(),
            hold_grant: HoldState::default(),
            hold_leak: HoldState::default(),
            system_proxy_applied: false,
            clock_drift_ms: None,
            sender,
            receiver,
        };
        app.seed_audit();
        app.log("Aegis shell online — pure Rust, no web engine.");
        app
    }

    // ---------------------------------------------------------------- helpers

    /// Current protection state.
    pub fn protection(&self) -> Protection {
        if !self.settings.allow_network {
            return Protection::Unprotected;
        }
        match &self.report {
            Some(report) => match report.verdict {
                aegis_core::Verdict::Verified => Protection::Protected,
                aegis_core::Verdict::Attention => Protection::Unprotected,
                _ => Protection::Partial,
            },
            None => Protection::Partial,
        }
    }

    /// Target region profile.
    pub fn region(&self) -> RegionProfile {
        regions::find(&self.settings.target_region)
            .or_else(|| regions::find(regions::DEFAULT_REGION))
            .expect("default region exists")
    }

    /// Permission rows for the current consent.
    pub fn permissions(&self) -> Vec<PermissionState> {
        core_settings::permissions(self.settings.allow_network)
    }

    /// Feature cards.
    pub fn feature_cards(&self) -> Vec<features::FeatureCard> {
        features::registry()
    }

    /// Recent audit entries, newest first.
    pub fn audit_recent(&self, limit: usize) -> Vec<aegis_core::AuditEntry> {
        self.audit.recent(limit)
    }

    /// Push a runtime log line.
    pub fn log(&mut self, text: impl Into<String>) {
        self.events.insert(
            0,
            (
                chrono::Local::now().format("%H:%M:%S").to_string(),
                text.into(),
            ),
        );
        self.events.truncate(400);
    }

    /// Show a toast.
    pub fn toast(&mut self, text: impl Into<String>, tone: Tone) {
        self.toasts.push(Toast {
            text: text.into(),
            tone,
            until: Instant::now() + Duration::from_secs(7),
        });
    }

    /// Append an audit entry and mirror it to the log.
    pub fn audit_event(
        &mut self,
        kind: AuditKind,
        severity: AuditSeverity,
        actor: AuditActor,
        message: &str,
        detail: Option<String>,
        simulated: bool,
    ) {
        let event = NewAuditEvent {
            kind,
            severity,
            actor,
            message: message.to_owned(),
            detail,
            simulated,
        };
        match self.audit.append(event) {
            Ok(entry) => self.log(format!("[audit] {}", entry.message)),
            Err(error) => self.log(format!("[audit] write failed: {error}")),
        }
    }

    fn seed_audit(&mut self) {
        if self.audit.chain_valid() && self.audit.is_empty() {
            self.audit_event(
                AuditKind::SystemBoot,
                AuditSeverity::Info,
                AuditActor::System,
                "Aegis core started in local-only mode.",
                None,
                false,
            );
            self.audit_event(
                AuditKind::Diagnostics,
                AuditSeverity::Verified,
                AuditActor::System,
                "Audit journal sealed with a SHA-256 hash chain.",
                None,
                false,
            );
        }
    }

    /// Persist settings.
    pub fn save_settings(&mut self) {
        if let Ok(json) = serde_json::to_string_pretty(&self.settings) {
            let _ = std::fs::write(self.data_dir.join("settings.json"), json);
        }
    }

    // ------------------------------------------------------------------- jobs

    fn spawn<F>(&mut self, label: &str, job: F)
    where
        F: FnOnce() -> Msg + Send + 'static,
    {
        if self.busy.is_some() {
            self.toast("Another operation is already running.", Tone::Warn);
            return;
        }
        self.busy = Some(label.to_owned());
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let _ = sender.send(job());
        });
    }

    /// Test proxy reachability.
    pub fn start_reach(&mut self) {
        let profile = self.sync_proxy();
        if let Err(error) = profile.validated() {
            self.toast(error.to_string(), Tone::Alert);
            return;
        }
        if !self.settings.allow_network {
            self.toast("Grant network egress in Doors first.", Tone::Warn);
            return;
        }
        self.log(format!("Probing {} …", profile.uri()));
        self.spawn("reach", move || Msg::Reach(probe::reachability(&profile)));
    }

    /// Run the full leak scan.
    pub fn start_leak(&mut self) {
        if !self.settings.allow_network {
            self.toast("Grant network egress in Doors first.", Tone::Warn);
            return;
        }
        let settings = self.settings.clone();
        self.log("Running leak scan (direct + proxied)…");
        self.audit_event(
            AuditKind::VerificationRun,
            AuditSeverity::Notice,
            AuditActor::User,
            "Leak scan started.",
            Some(format!("proxy {}", settings.proxy.uri())),
            false,
        );
        self.spawn("leak", move || {
            Msg::Leak(Box::new(Ok(probe::leak_scan(&settings))))
        });
    }

    /// Apply the proxy to the OS.
    pub fn start_apply(&mut self) {
        let profile = self.sync_proxy();
        if let Err(error) = profile.validated() {
            self.toast(error.to_string(), Tone::Alert);
            return;
        }
        self.spawn("apply", move || {
            Msg::System(system::apply_system_proxy(&profile))
        });
    }

    /// Revert the OS proxy.
    pub fn start_revert(&mut self) {
        self.spawn("revert", move || Msg::System(system::revert_system_proxy()));
    }

    /// Copy the proxy fields into the settings profile.
    pub fn sync_proxy(&mut self) -> ProxyProfile {
        self.settings.proxy.host = self.edit_host.trim().to_owned();
        self.settings.proxy.port = self.edit_port.trim().parse().unwrap_or(0);
        self.settings.proxy.username = if self.edit_user.trim().is_empty() {
            None
        } else {
            Some(self.edit_user.trim().to_owned())
        };
        self.settings.proxy.password = if self.edit_pass.is_empty() {
            None
        } else {
            Some(self.edit_pass.clone())
        };
        self.settings.proxy.clone()
    }

    fn poll_jobs(&mut self, ctx: &egui::Context) {
        loop {
            match self.receiver.try_recv() {
                Ok(Msg::Reach(result)) => {
                    self.log(format!(
                        "Reachability: {} — {:.0} ms",
                        result.detail, result.latency_ms
                    ));
                    if result.ok {
                        self.latency.push_back(result.latency_ms);
                        while self.latency.len() > 60 {
                            self.latency.pop_front();
                        }
                        self.audit_event(
                            AuditKind::Diagnostics,
                            AuditSeverity::Verified,
                            AuditActor::System,
                            "Proxy reachability confirmed.",
                            Some(format!("{:.0} ms", result.latency_ms)),
                            false,
                        );
                        self.toast("Proxy is reachable.", Tone::Ok);
                    } else {
                        self.toast(format!("Proxy unreachable: {}", result.detail), Tone::Alert);
                    }
                    self.reach = Some(result);
                    self.busy = None;
                }
                Ok(Msg::Leak(result)) => {
                    match *result {
                        Ok(report) => {
                            let tone = match report.verdict {
                                aegis_core::Verdict::Verified => Tone::Ok,
                                aegis_core::Verdict::Attention => Tone::Alert,
                                _ => Tone::Warn,
                            };
                            self.log(format!("Leak scan complete — {:?}", report.verdict));
                            self.audit_event(
                                AuditKind::VerificationRun,
                                if tone == Tone::Ok {
                                    AuditSeverity::Verified
                                } else {
                                    AuditSeverity::Alert
                                },
                                AuditActor::System,
                                "Leak scan complete.",
                                Some(format!("{:?}", report.verdict)),
                                false,
                            );
                            self.toast(format!("Leak scan: {:?}", report.verdict), tone);
                            self.report = Some(report);
                        }
                        Err(error) => self.toast(format!("Leak scan failed: {error}"), Tone::Alert),
                    }
                    self.busy = None;
                }
                Ok(Msg::System(result)) => {
                    match result {
                        Ok(message) => {
                            self.log(message.clone());
                            self.toast(message, Tone::Ok);
                        }
                        Err(error) => self.toast(format!("Operation failed: {error}"), Tone::Alert),
                    }
                    self.busy = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            }
        }
        if self.busy.is_some() {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
    }

    // --------------------------------------------------------------- painting

    fn top_strip(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("strip")
            .exact_height(58.0)
            .frame(
                egui::Frame::none()
                    .fill(theme::glass(12))
                    .inner_margin(egui::Margin::symmetric(18.0, 0.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
                    paint::shield_glyph(ui.painter(), rect.center(), 26.0, theme::VIOLET);
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("NERDY PRINCE")
                            .font(theme::display(17.0))
                            .color(theme::TEXT),
                    );
                    ui.label(
                        egui::RichText::new("AEGIS")
                            .font(theme::font("mono_bold", 11.0))
                            .color(theme::MAGENTA),
                    );

                    ui.add_space(18.0);
                    let protection = self.protection();
                    widgets::chip(ui, protection.tone(), protection.label());
                    if self.settings.allow_network {
                        widgets::chip(ui, Tone::Warn, "egress open");
                    } else {
                        widgets::chip(ui, Tone::Ok, "local only");
                    }
                    widgets::chip(ui, Tone::Info, "no telemetry");

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let clock = chrono::Local::now().format("%H:%M:%S").to_string();
                        ui.label(
                            egui::RichText::new(clock)
                                .font(theme::mono(14.0))
                                .color(theme::TEXT),
                        );
                        ui.add_space(12.0);
                        widgets::chip(ui, Tone::Muted, &format!("{} MB", system::self_memory_mb()));
                        ui.add_space(8.0);
                        if ui.selectable_label(!self.animated, " FX ").clicked() {
                            self.animated = !self.animated;
                        }
                        ui.label(
                            egui::RichText::new("Ctrl K")
                                .font(theme::font("mono", 10.0))
                                .color(theme::text_faint()),
                        );
                    });
                });
            });
    }

    fn nav(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("nav")
            .exact_width(214.0)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(theme::glass(8))
                    .inner_margin(egui::Margin::symmetric(12.0, 14.0)),
            )
            .show(ctx, |ui| {
                theme::section_label(ui, "console");
                ui.add_space(6.0);
                for (screen, label, glyph) in Screen::ALL {
                    if widgets::nav_item(ui, label, glyph, self.screen == screen).clicked() {
                        self.screen = screen;
                    }
                    ui.add_space(3.0);
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    let chain = if self.audit.chain_valid() {
                        "chain intact"
                    } else {
                        "chain broken"
                    };
                    ui.label(
                        egui::RichText::new(format!("journal · {chain}"))
                            .font(theme::font("mono", 9.0))
                            .color(if self.audit.chain_valid() {
                                theme::CYAN
                            } else {
                                theme::RED
                            }),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("pure rust · no webview")
                            .font(theme::font("mono", 9.0))
                            .color(theme::text_faint()),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(format!("NPA · v{}", aegis_core::APP_VERSION))
                            .font(theme::font("mono", 9.0))
                            .color(theme::text_faint()),
                    );
                });
            });
    }

    fn log_panel(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("log")
            .exact_height(138.0)
            .frame(
                egui::Frame::none()
                    .fill(theme::glass(8))
                    .inner_margin(egui::Margin::symmetric(18.0, 8.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    theme::section_label(ui, "telegraph");
                    ui.label(
                        egui::RichText::new("● live")
                            .font(theme::font("mono", 10.0))
                            .color(theme::RED),
                    );
                    if let Some(busy) = &self.busy {
                        ui.label(
                            egui::RichText::new(format!("· {busy} running…"))
                                .font(theme::font("mono", 10.0))
                                .color(theme::VIOLET_HI),
                        );
                    }
                });
                ui.add_space(2.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (time, text) in &self.events {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(time)
                                        .font(theme::mono(11.0))
                                        .color(theme::text_faint()),
                                );
                                ui.label(
                                    egui::RichText::new(text)
                                        .font(theme::mono(11.5))
                                        .color(theme::text_dim()),
                                );
                            });
                        }
                    });
            });
    }

    fn toasts(&mut self, ctx: &egui::Context) {
        self.toasts.retain(|toast| toast.until > Instant::now());
        if self.toasts.is_empty() {
            return;
        }
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("toasts"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(screen.right() - 360.0, screen.bottom() - 320.0))
            .show(ctx, |ui| {
                for toast in self.toasts.iter().rev().take(4) {
                    widgets::card_frame().show(ui, |ui| {
                        ui.set_width(330.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("◆").color(toast.tone.color()));
                            ui.label(
                                egui::RichText::new(&toast.text)
                                    .font(theme::mono(11.5))
                                    .color(theme::TEXT),
                            );
                        });
                    });
                    ui.add_space(6.0);
                }
            });
        if self.animated {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }

    /// Render everything for one frame.
    pub fn ui(&mut self, ctx: &egui::Context) {
        self.poll_jobs(ctx);
        paint::background(ctx);
        self.top_strip(ctx);
        self.nav(ctx);
        self.log_panel(ctx);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(egui::Color32::TRANSPARENT)
                    .inner_margin(egui::Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.screen {
                        Screen::Command => crate::screens::command(self, ui),
                        Screen::Tunnel => crate::screens::tunnel(self, ui),
                        Screen::Identity => crate::screens::identity(self, ui),
                        Screen::Proof => crate::screens::proof(self, ui),
                        Screen::Audit => crate::screens::audit(self, ui),
                        Screen::Doors => crate::screens::doors(self, ui),
                    });
            });

        crate::screens::palette(self, ctx);
        crate::screens::handle_shortcuts(self, ctx);
        self.toasts(ctx);

        if self.animated {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }
}

impl eframe::App for AegisApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ui(ctx);
    }
}

// --------------------------------------------------------------------- helpers

fn default_data_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("nerdy-prince-aegis")
}

fn load_settings(dir: &PathBuf) -> Settings {
    std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<Settings>(&raw).ok())
        .map(|settings| settings.validated().unwrap_or_default())
        .unwrap_or_default()
}

/// Human clock info for the identity screen.
pub fn clock_alignment(region: &RegionProfile) -> clock::ClockAlignment {
    let local = chrono::Local::now().offset().local_minus_utc() / 60;
    clock::compute(local, &region.timezone, chrono::Utc::now()).unwrap_or(clock::ClockAlignment {
        local_offset_minutes: local,
        target_offset_minutes: 0,
        offset_delta_minutes: 0,
        aligned: false,
        drift_measured: false,
    })
}

/// Proxy kind list for selectors.
pub const PROXY_KINDS: [(ProxyKind, &str); 3] = [
    (ProxyKind::Socks5, "SOCKS5"),
    (ProxyKind::Http, "HTTP"),
    (ProxyKind::Https, "HTTPS"),
];

/// Draw a titled glass card and return its inner response.
pub fn card<R>(
    ui: &mut egui::Ui,
    title: &str,
    tone: Tone,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let mut result = None;
    widgets::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(title.to_uppercase())
                    .font(theme::font("mono_bold", 12.0))
                    .color(tone.color()),
            );
            let remaining = ui.available_width();
            if remaining > 0.0 {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(remaining, 1.0), egui::Sense::hover());
                ui.painter().line_segment(
                    [
                        egui::pos2(rect.left(), rect.center().y),
                        egui::pos2(rect.right(), rect.center().y),
                    ],
                    Stroke::new(1.0, theme::line()),
                );
            }
        });
        ui.add_space(8.0);
        result = Some(add(ui));
    });
    result.expect("card content ran")
}

/// A footer hint line.
pub fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(theme::font("mono", 10.0))
            .color(theme::text_faint()),
    );
}

/// Round rect helper for screens.
pub fn rr(radius: f32) -> Rounding {
    Rounding::same(radius)
}
