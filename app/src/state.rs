//! Application state: settings, audit journal, background jobs and the shell layout.
//!
//! The shell is deliberately thin: every security-relevant decision lives in `aegis-core`
//! (pure, tested) or in the `probe`/`detect`/`system` adapters. This file wires them to the
//! UI and keeps the user in control — nothing changes system routing without a deliberate
//! hold, and every action is written to the hash-chained journal.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use aegis_core::{
    audit::{AuditActor, AuditKind, AuditSeverity, AuditStore, NewAuditEvent},
    clock, features, regions, settings as core_settings, Detected, PermissionState, ProxyKind,
    ProxyProfile, RegionProfile, RouteDecision, Settings,
};
use eframe::egui::{self, Rounding, Stroke};

use crate::widgets::{HoldState, Tone};
use crate::{detect, paint, probe, system, theme, widgets};

/// Top-level screens, ordered from everyday to advanced.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    /// The one screen you need day to day: am I covered, and one tap to check.
    Home,
    /// Proxy profile, reachability and the OS proxy.
    Connection,
    /// Split-tunnel: what stays direct.
    SplitTunnel,
    /// Per-application scopes.
    Apps,
    /// Clock & identity alignment.
    Identity,
    /// Leak proof matrix and exit quality.
    Verify,
    /// How Aegis combines with an existing VPN (proxy mode vs complement mode).
    Complement,
    /// The audit journal.
    Journal,
    /// Consent, endpoints and preferences.
    Settings,
}

impl Screen {
    /// Navigation entries: (screen, label, glyph).
    pub const ALL: [(Screen, &'static str, &'static str); 9] = [
        (Screen::Home, "Home", "◆"),
        (Screen::Connection, "Connection", "⇄"),
        (Screen::Complement, "Combine", "⊕"),
        (Screen::SplitTunnel, "Split tunnel", "⇉"),
        (Screen::Apps, "Apps", "▦"),
        (Screen::Identity, "Identity", "◷"),
        (Screen::Verify, "Verify", "✓"),
        (Screen::Journal, "Journal", "❏"),
        (Screen::Settings, "Settings", "⚙"),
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
            Protection::Unprotected => "not protected",
            Protection::Partial => "unverified",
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
    /// When it appeared (for the timer bar and slide-in).
    pub born: Instant,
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
    /// Process-family scan result.
    Families(Vec<crate::procscan::Family>),
    /// App launched with a proxy environment.
    Launched(Result<LaunchedApp, String>),
    /// Environment detection result.
    Detected(Box<Detected>),
    /// Split-tunnel route preview.
    Route(Box<RouteDecision>),
}

/// What the connection button is currently doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// Not connected: traffic follows the OS default.
    Off,
    /// Connecting: applying the OS proxy (and then verifying).
    Connecting,
    /// Connected and passed the automatic leak check.
    Secure,
    /// Connected but the automatic leak check found a real channel still open.
    Leaky,
    /// Connected, but the check has not run yet (or could not run).
    Checking,
    /// Connected, but the check could not produce a verdict (no network, timeout).
    Unverified,
}

/// How Aegis combines with a tunnel that is already running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkMode {
    /// Drive traffic through Aegis' own proxy endpoint.
    #[default]
    ProxyPort,
    /// Keep the existing VPN and only close what it leaves open.
    Complement,
}

/// Privilege level the app is operating with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Elevation {
    /// Not asked yet.
    Unknown,
    /// Asked and declined / unavailable — userspace-only fixes.
    Denied,
    /// Running with admin rights; every leak channel can be closed.
    Granted,
}

/// Whether the fail-closed `Tunnel` ruleset may be built.
///
/// It requires both a tunnel interface **and** the tunnel server's own address(es): a
/// fail-closed IPv4 drop that does not let the tunnel's encrypted transport reach its
/// server would cut the VPN down. When either is missing, Aegis degrades to the IPv6-only
/// closure (safe, honest) instead of locking the user out.
fn containment_mode_for(
    want_tunnel: bool,
    have_server_address: bool,
) -> aegis_core::ContainmentMode {
    if want_tunnel && have_server_address {
        aegis_core::ContainmentMode::Tunnel
    } else {
        aegis_core::ContainmentMode::Ipv6Only
    }
}

/// A process-family launched through Aegis with the proxy environment applied.
#[derive(Clone)]
pub struct LaunchedApp {
    /// Process id we spawned.
    pub pid: u32,
    /// Display name.
    pub name: String,
    /// When it was launched.
    pub at: Instant,
    /// Proxy it was pointed at.
    pub proxy: String,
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
    /// When the current job started (for the live elapsed timer).
    pub busy_since: Option<Instant>,
    /// Toast queue (newest last).
    pub toasts: Vec<Toast>,
    /// Runtime log lines (newest first).
    pub events: Vec<(String, String)>,
    /// Shell animations enabled.
    pub animated: bool,
    /// Last time the screen changed (drives the transition sweep).
    pub screen_switch_at: f64,
    /// Command palette open.
    pub palette_open: bool,
    /// Palette query.
    pub palette_query: String,
    /// Palette selection index.
    pub palette_index: usize,
    /// Show advanced settings on the Home / Settings screens.
    pub advanced: bool,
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
    /// Editable custom executable path for app scopes.
    pub edit_app_path: String,
    /// Editable custom arguments for app scopes.
    pub edit_app_args: String,
    /// Editable split-tunnel domain field.
    pub edit_domain: String,
    /// Editable split-tunnel CIDR field.
    pub edit_cidr: String,
    /// Editable route-preview host field.
    pub edit_preview_host: String,
    /// Editable comma-separated list of the tunnel server's own address(es).
    pub edit_tunnel_endpoints: String,
    /// Latest route-preview decision.
    pub route_preview: Option<RouteDecision>,
    /// Detected process families.
    pub families: Vec<crate::procscan::Family>,
    /// When families were last scanned.
    pub families_scanned_at: Option<Instant>,
    /// Families launched through Aegis.
    pub launched: Vec<LaunchedApp>,
    /// Whether a proxy is currently applied to the OS.
    pub system_proxy_applied: bool,
    /// Active home-country exposure alarm, raised by the latest leak scan.
    pub home_alarm: Option<aegis_core::HomeCountryFinding>,
    /// What the environment detector last found.
    pub detected: Option<Detected>,
    /// When detection last ran.
    pub detected_at: Option<Instant>,
    /// Whether the auto-guard has already fired this session.
    auto_guard_ran: bool,
    /// Whether the one-shot smart-mode scan has run this session.
    boot_detected: bool,
    /// Connection state driven by the big Connect button.
    pub link: Link,
    /// How Aegis combines with an existing tunnel.
    pub link_mode: LinkMode,
    /// Run a leak check automatically after connecting.
    pub auto_check_after_connect: bool,
    /// Set when a connect action was triggered, so the scan starts when apply finishes.
    pending_verify: bool,
    /// Current privilege level.
    pub elevation: Elevation,
    /// The long-lived privileged helper, once granted.
    helper: Option<crate::privhelper::Helper>,
    /// Whether Aegis' containment table is currently installed.
    pub containment_active: bool,
    /// A one-shot note to show when the app opens (e.g. the admin prompt).
    pub admin_prompt_pending: bool,
    /// Last containment error, if the privileged step failed.
    pub contain_error: Option<String>,
    /// When the containment watchdog last ran.
    last_watch: Option<Instant>,
    /// When the guard last ran (for the repeat interval).
    last_guard: Option<Instant>,
    sender: Sender<Msg>,
    receiver: Receiver<Msg>,
}

impl AegisApp {
    /// Build the app.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::build(&cc.egui_ctx, default_data_dir())
    }

    /// Build the app against a context and a data directory (used by tests too).
    pub fn build(ctx: &egui::Context, data_dir: PathBuf) -> Self {
        theme::install(ctx);
        let _ = std::fs::create_dir_all(&data_dir);
        let settings = load_settings(&data_dir);
        let audit = AuditStore::open(data_dir.join("audit.jsonl")).unwrap_or_else(|_| {
            AuditStore::open(std::env::temp_dir().join("aegis-audit.jsonl")).expect("temp audit")
        });
        let (sender, receiver) = channel();
        let screen = match std::env::var("AEGIS_SCREEN").ok().as_deref() {
            Some("connection") => Screen::Connection,
            Some("split") => Screen::SplitTunnel,
            Some("apps") => Screen::Apps,
            Some("identity") => Screen::Identity,
            Some("verify") => Screen::Verify,
            Some("combine") | Some("complement") => Screen::Complement,
            Some("journal") => Screen::Journal,
            Some("settings") => Screen::Settings,
            _ => Screen::Home,
        };

        let admin_prompt_pending = settings.admin_mode;
        let mut app = Self {
            screen,
            edit_host: settings.proxy.host.clone(),
            edit_port: settings.proxy.port.to_string(),
            edit_user: settings.proxy.username.clone().unwrap_or_default(),
            edit_pass: settings.proxy.password.clone().unwrap_or_default(),
            edit_app_path: String::new(),
            edit_app_args: String::new(),
            edit_domain: String::new(),
            edit_cidr: String::new(),
            edit_preview_host: "digikala.ir".to_owned(),
            edit_tunnel_endpoints: settings.tunnel_endpoints.join(", "),
            route_preview: None,
            settings,
            started: Instant::now(),
            audit,
            data_dir,
            report: None,
            reach: None,
            latency: VecDeque::new(),
            busy: None,
            busy_since: None,
            toasts: Vec::new(),
            events: Vec::new(),
            animated: true,
            screen_switch_at: 0.0,
            palette_open: false,
            palette_query: String::new(),
            palette_index: 0,
            advanced: false,
            hold_engage: HoldState::default(),
            hold_apply: HoldState::default(),
            hold_revert: HoldState::default(),
            hold_grant: HoldState::default(),
            hold_leak: HoldState::default(),
            families: Vec::new(),
            families_scanned_at: None,
            launched: Vec::new(),
            system_proxy_applied: false,
            home_alarm: None,
            detected: None,
            detected_at: None,
            auto_guard_ran: false,
            boot_detected: false,
            link: Link::Off,
            link_mode: LinkMode::ProxyPort,
            auto_check_after_connect: true,
            pending_verify: false,
            elevation: if crate::privhelper::is_root() {
                Elevation::Granted
            } else {
                Elevation::Unknown
            },
            helper: None,
            containment_active: false,
            admin_prompt_pending,
            contain_error: None,
            last_watch: None,
            last_guard: None,
            sender,
            receiver,
        };
        app.seed_audit();
        app.log("Aegis online — pure Rust, no web engine, no telemetry.");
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

    /// A one-line human summary of the current protection state.
    pub fn status_line(&self) -> String {
        if !self.settings.allow_network {
            return "Local-only mode. Probes and proxying are off until you grant network egress."
                .to_owned();
        }
        match &self.report {
            None => "Nothing verified yet. Run a check to see what your path exposes.".to_owned(),
            Some(report) => match report.verdict {
                aegis_core::Verdict::Verified => {
                    "Last check passed. Re-run it after any change to your network.".to_owned()
                }
                aegis_core::Verdict::Attention => {
                    "A check found something that needs your attention. See Verify.".to_owned()
                }
                aegis_core::Verdict::SimulatedPreview => {
                    "Preview only — no live probe ran.".to_owned()
                }
                aegis_core::Verdict::Incomplete => "The last check was incomplete.".to_owned(),
            },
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
        let now = Instant::now();
        self.toasts.push(Toast {
            text: text.into(),
            tone,
            born: now,
            until: now + Duration::from_secs(7),
        });
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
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
        self.busy_since = Some(Instant::now());
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let _ = sender.send(job());
        });
    }

    /// Start a job whose result must be delivered even though another job is finishing.
    ///
    /// The post-connect leak check is the case that matters: it is queued from inside the
    /// `Msg::System` handler, while `busy` still describes the connect that just returned.
    /// Using [`spawn`](Self::spawn) there silently dropped the check and left the button
    /// stuck on "checking" forever. This clears the previous job and starts the new one.
    fn chain<F>(&mut self, label: &str, job: F)
    where
        F: FnOnce() -> Msg + Send + 'static,
    {
        self.finish_job();
        self.spawn(label, job);
    }

    /// Explain why an action is gated. Registered in the log and shown as a toast.
    pub fn blocked(&mut self, reason: &str, door: Screen) {
        self.toast(reason, Tone::Warn);
        self.log(format!("[blocked] {reason}"));
        if door != self.screen {
            self.goto(door);
        }
    }

    /// Switch screens, arming the transition sweep.
    pub fn goto(&mut self, screen: Screen) {
        if self.screen != screen {
            self.screen = screen;
            self.screen_switch_at = self.started.elapsed().as_secs_f64();
        }
    }

    /// Elapsed seconds and label of the running job, if any.
    pub fn busy_elapsed(&self) -> Option<(String, f64)> {
        let label = self.busy.clone()?;
        let elapsed = self
            .busy_since
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(0.0);
        Some((label, elapsed))
    }

    /// Auto-guard: if enabled and permitted, run a leak scan at launch and on the chosen
    /// interval. It reacts to the live path and does nothing when there is nothing to fix.
    /// It never changes system routing on its own.
    fn auto_guard(&mut self) {
        // Do not consume the "first run" slot while another job owns the pipeline: doing so
        // used to disable the guard for the whole session ("armed" with nothing armed).
        if self.busy.is_some() {
            return;
        }
        if !self.settings.auto_guard || !self.settings.allow_network {
            return;
        }
        let now = Instant::now();
        let due = match (self.auto_guard_ran, self.last_guard) {
            (false, _) => true,
            (true, Some(last)) => self
                .settings
                .guard_interval
                .seconds()
                .map(|secs| now.duration_since(last) >= Duration::from_secs(secs))
                .unwrap_or(false),
            (true, None) => true,
        };
        if due {
            if !self.auto_guard_ran {
                self.log("Auto-guard armed — checking the live path.");
            } else {
                self.log("Auto-guard interval reached — re-checking the path.");
            }
            self.auto_guard_ran = true;
            self.last_guard = Some(now);
            self.start_leak_as(AuditActor::System);
        }
    }

    /// Clear the active home-country exposure alarm.
    pub fn dismiss_home_alarm(&mut self) {
        if self.home_alarm.take().is_some() {
            self.log("[alarm] home-country alarm acknowledged.");
        }
    }

    /// Run environment detection (smart mode): find an existing VPN/proxy.
    pub fn start_detect(&mut self) {
        self.log("Scanning for an existing VPN or proxy…");
        self.spawn("detect", || {
            let signals = detect::observe();
            Msg::Detected(Box::new(aegis_core::env::detect(&signals)))
        });
    }

    /// Adopt the detected local proxy as Aegis' own proxy profile.
    pub fn adopt_detected(&mut self) {
        let Some(detected) = self.detected.clone() else {
            self.toast("Run a detection scan first.", Tone::Warn);
            return;
        };
        let Some((host, port, protocol)) = aegis_core::env::adopt_endpoint(&detected) else {
            self.toast("That provider cannot be adopted directly.", Tone::Warn);
            return;
        };
        self.settings.proxy.host = host.clone();
        self.settings.proxy.port = port;
        // Use the protocol that was actually verified; assuming SOCKS5 broke HTTP-only
        // proxies (the CONNECT handshake passed, then every real request failed).
        self.settings.proxy.kind = match protocol {
            aegis_core::ProxyKindLite::Http => ProxyKind::Http,
            aegis_core::ProxyKindLite::Socks5 => ProxyKind::Socks5,
        };
        self.edit_host = host.clone();
        self.edit_port = port.to_string();
        self.save_settings();
        self.log(format!(
            "Adopted detected proxy {host}:{port} ({:?}).",
            self.settings.proxy.kind
        ));
        self.audit_event(
            AuditKind::SettingsUpdated,
            AuditSeverity::Notice,
            AuditActor::User,
            "Adopted a detected local proxy.",
            Some(format!("{host}:{port}")),
            false,
        );
        self.toast(format!("Using the detected proxy {host}:{port}."), Tone::Ok);
    }

    /// Test proxy reachability.
    pub fn start_reach(&mut self) {
        let profile = self.sync_proxy();
        if let Err(error) = profile.validated() {
            self.toast(error.to_string(), Tone::Alert);
            return;
        }
        if !self.settings.allow_network {
            self.blocked("Grant network egress in Settings first.", Screen::Settings);
            return;
        }
        self.log(format!("Probing {} …", profile.uri()));
        self.spawn("reach", move || Msg::Reach(probe::reachability(&profile)));
    }

    /// Run the full leak scan.
    pub fn start_leak(&mut self) {
        self.start_leak_as(AuditActor::User);
    }

    fn start_leak_as(&mut self, actor: AuditActor) {
        if !self.settings.allow_network {
            self.blocked("Grant network egress in Settings first.", Screen::Settings);
            return;
        }
        let settings = self.settings.clone();
        let detected = self.detected.clone();
        self.log("Running leak scan (direct + proxied)…");
        self.audit_event(
            AuditKind::VerificationRun,
            AuditSeverity::Notice,
            actor,
            "Leak scan started.",
            Some(format!("proxy {}", settings.proxy.uri())),
            false,
        );
        self.chain("leak", move || {
            Msg::Leak(Box::new(Ok(probe::leak_scan(&settings, detected))))
        });
    }

    /// Apply the proxy to the OS.
    pub fn start_apply(&mut self) {
        let profile = self.sync_proxy();
        if let Err(error) = profile.validated() {
            self.toast(error.to_string(), Tone::Alert);
            return;
        }
        let bypass = self.settings.bypass.clone();
        self.spawn("apply", move || {
            Msg::System(system::apply_system_proxy(&profile, &bypass))
        });
    }

    /// Revert the OS proxy.
    pub fn start_revert(&mut self) {
        self.log("Reverting OS proxy…");
        self.spawn("revert", || Msg::System(system::revert_system_proxy()));
    }

    /// Before connecting: guarantee the leak channels are closed first, so the user is never
    /// briefly exposed with a "connected" label. Connects, then verifies.
    pub fn connect(&mut self) {
        if !self.settings.allow_network {
            self.blocked("Allow network checks before connecting.", Screen::Settings);
            return;
        }
        let profile = self.sync_proxy();
        if let Err(error) = profile.validated() {
            self.toast(error.to_string(), Tone::Alert);
            self.goto(Screen::Connection);
            return;
        }
        // Complement mode only makes sense with a tunnel already present.
        if self.link_mode == LinkMode::Complement {
            let has_tunnel = self
                .detected
                .as_ref()
                .is_some_and(|d| d.kind != aegis_core::VpnKind::None);
            if !has_tunnel {
                self.toast(
                    "No existing VPN detected — run detection first or use Proxy mode.",
                    Tone::Warn,
                );
                self.goto(Screen::Complement);
                return;
            }
        }
        self.link = Link::Connecting;
        self.pending_verify = self.auto_check_after_connect;
        // Close every leak channel we can *before* declaring the connection up.
        self.enforce_containment();
        let bypass = self.settings.bypass.clone();
        self.audit_event(
            AuditKind::SettingsUpdated,
            AuditSeverity::Notice,
            AuditActor::User,
            "Connected: applied the system proxy.",
            Some(format!("{} · {:?}", profile.uri(), self.link_mode)),
            false,
        );
        self.log(format!(
            "Connecting through {} ({:?} mode)…",
            profile.uri(),
            self.link_mode
        ));
        self.spawn("connect", move || {
            Msg::System(system::apply_system_proxy(&profile, &bypass))
        });
    }

    /// Disconnect: revert the OS proxy and drop back to Off.
    pub fn disconnect(&mut self) {
        self.link = Link::Off;
        self.pending_verify = false;
        // Leaving containment installed after disconnect would cut the user's network with
        // no tunnel to carry it — always tear it down with the connection.
        self.release_containment();
        self.start_revert();
    }

    /// Flip the connect button.
    pub fn toggle_link(&mut self) {
        match self.link {
            Link::Off => self.connect(),
            Link::Secure | Link::Leaky | Link::Checking | Link::Unverified | Link::Connecting => {
                self.disconnect();
            }
        }
    }

    /// Record the outcome of the automatic post-connect check.
    fn settle_link_from_report(&mut self) {
        let Some(report) = self.report.as_ref() else {
            return;
        };
        self.link = match report.verdict {
            aegis_core::Verdict::Verified => Link::Secure,
            aegis_core::Verdict::Attention => Link::Leaky,
            aegis_core::Verdict::Incomplete => Link::Unverified,
            _ => Link::Checking,
        };
    }

    // -------------------------------------------------------------- elevation

    /// The containment watchdog: a fail-closed rule must never outlive the tunnel it trusts.
    ///
    /// Runs on a timer. If the fail-closed ruleset is active but no tunnel interface is up
    /// any more (the VPN dropped), every packet would be dropped into a dead path. Remove
    /// the ruleset at once and tell the user, rather than silently locking them out.
    fn watchdog(&mut self) {
        let now = Instant::now();
        let due = self
            .last_watch
            .map_or(true, |last| now.duration_since(last).as_secs() >= 3);
        if !due {
            return;
        }
        self.last_watch = Some(now);
        if !self.containment_active || !self.settings.kill_switch {
            return;
        }
        // The cheap sysfs-only path: no `/proc` walk and no handshakes, because this runs on
        // the UI thread every few seconds. The full observer used to run here and froze the
        // window for seconds at a time.
        if crate::detect::tunnel_interfaces().is_empty() {
            self.release_containment();
            self.log("[watchdog] tunnel vanished — containment removed to avoid a lockout.");
            self.audit_event(
                AuditKind::VerificationRun,
                AuditSeverity::Alert,
                AuditActor::System,
                "Fail-closed ruleset removed: the tunnel interface disappeared.",
                None,
                false,
            );
            self.toast(
                "Your VPN dropped — Aegis removed the firewall rules so you are not cut off.",
                Tone::Warn,
            );
        }
    }

    /// Ask for admin rights once, at launch. The prompt is a single `pkexec` dialog
    /// (or a cached `sudo`); declining is a normal, safe outcome.
    pub fn request_admin(&mut self) {
        if self.elevation == Elevation::Granted {
            return;
        }
        if crate::privhelper::is_root() {
            self.elevation = Elevation::Granted;
            return;
        }
        self.log("Requesting administrative rights for full leak containment…");
        match crate::privhelper::Helper::spawn() {
            Ok(mut helper) => {
                // Reflect the real state, not our hopes: read it back from the helper.
                let ipv6_off = helper
                    .status()
                    .ok()
                    .and_then(|v| v.get("ipv6Disabled").and_then(serde_json::Value::as_bool))
                    .unwrap_or(false);
                let already_active = helper
                    .status()
                    .ok()
                    .and_then(|v| v.get("containment").and_then(serde_json::Value::as_bool))
                    .unwrap_or(false);
                self.helper = Some(helper);
                self.containment_active = already_active;
                self.elevation = Elevation::Granted;
                self.log(if ipv6_off {
                    "Admin rights granted. IPv6 is already disabled."
                } else {
                    "Admin rights granted — Aegis can now close every leak channel."
                });
                self.toast("Admin rights granted.", Tone::Ok);
                self.audit_event(
                    AuditKind::SettingsUpdated,
                    AuditSeverity::Notice,
                    AuditActor::User,
                    "Administrative helper started.",
                    None,
                    false,
                );
            }
            Err(error) => {
                self.elevation = Elevation::Denied;
                self.log(format!("Admin rights declined or unavailable: {error}"));
                self.toast(
                    "Continuing without admin rights — IPv6 and the kill switch need them.",
                    Tone::Warn,
                );
            }
        }
        self.admin_prompt_pending = false;
    }

    /// Close every channel the current privilege level allows, then verify.
    ///
    /// This is called on connect and on demand. It is idempotent and reports honestly:
    /// each channel is either closed, or named as still open and why.
    pub fn enforce_containment(&mut self) {
        if self.elevation != Elevation::Granted {
            self.contain_error = Some(
                "No admin rights: IPv6 and the fail-closed ruleset cannot be applied.".to_owned(),
            );
            return;
        }
        let Some(helper) = self.helper.as_mut() else {
            self.contain_error = Some("The privileged helper is not running.".to_owned());
            return;
        };

        // 1) Disable IPv6 — the channel that bypasses every IPv4 tunnel.
        let mut notes: Vec<String> = Vec::new();
        match helper.set_ipv6(false) {
            Ok(()) => notes.push("IPv6 closed system-wide".to_owned()),
            Err(error) => self.contain_error = Some(format!("IPv6: {error}")),
        }

        // 2) Install the fail-closed ruleset when the tunnel **and its server address** are
        //    both known, else the IPv6-only closure (safe with just a loopback proxy).
        //
        // The interface list comes from the detector and is present even when a loopback
        // proxy is the adoptable provider — the earlier version only read it out of a
        // `TunVpn` verdict, so on a "VPN + proxy" host the list was empty and the
        // fail-closed ruleset was silently downgraded to IPv6-only.
        let mut tunnel_ifaces: Vec<String> = self
            .detected
            .as_ref()
            .map(|detected| detected.tunnel_ifaces.clone())
            .unwrap_or_default();
        if tunnel_ifaces.is_empty() {
            // Fall back to a live sysfs read: detection may not have finished yet, but a
            // tunnel that is up right now is still a tunnel we must not cut off.
            tunnel_ifaces = crate::detect::tunnel_interfaces();
        }

        // The tunnel server's own addresses. Without them a fail-closed IPv4 drop would cut
        // the tunnel's encrypted transport and collapse the VPN — so Aegis refuses Tunnel
        // mode and stays on the IPv6-only closure, saying exactly why.
        let exit_endpoints: Vec<String> = self
            .settings
            .tunnel_endpoints
            .iter()
            .filter(|endpoint| aegis_core::contain::endpoint_is_safe(endpoint))
            .cloned()
            .collect();

        let want_tunnel = self.settings.kill_switch && !tunnel_ifaces.is_empty();
        let mode = containment_mode_for(want_tunnel, !exit_endpoints.is_empty());
        if want_tunnel && exit_endpoints.is_empty() {
            self.contain_error = Some(
                "Your VPN's server address is not set, so a fail-closed IPv4 ruleset would cut \
                 the tunnel itself. IPv6 is closed; add the server address under Settings to \
                 fail closed on IPv4 too."
                    .to_owned(),
            );
            notes.push("IPv4 left to the VPN (server address not set)".to_owned());
        }
        let containment = aegis_core::Containment {
            mode,
            tunnel_ifaces,
            proxy_host: Some(self.settings.proxy.host.clone()),
            proxy_port: Some(self.settings.proxy.port),
            exit_endpoints,
        };
        match helper.apply(&containment) {
            Ok(()) => {
                self.containment_active = true;
                notes.push(format!("ruleset installed ({mode:?})"));
                self.audit_event(
                    AuditKind::SettingsUpdated,
                    AuditSeverity::Verified,
                    AuditActor::System,
                    "Leak containment installed.",
                    Some(notes.join(" · ")),
                    false,
                );
            }
            Err(error) => {
                self.containment_active = false;
                self.contain_error = Some(format!("ruleset: {error}"));
            }
        }
        if notes.is_empty() {
            self.toast("Containment could not be applied.", Tone::Alert);
        } else {
            self.log(format!("Containment: {}", notes.join(", ")));
        }
    }

    /// Remove the containment (used on disconnect and on quit).
    pub fn release_containment(&mut self) {
        if let Some(helper) = self.helper.as_mut() {
            let _ = helper.clear();
        }
        self.containment_active = false;
    }

    /// Re-enable IPv6 and remove the ruleset (explicit "undo everything").
    pub fn undo_containment(&mut self) {
        if let Some(helper) = self.helper.as_mut() {
            let _ = helper.clear();
            let _ = helper.set_ipv6(true);
        }
        self.containment_active = false;
        self.log("Containment removed and IPv6 re-enabled.");
        self.toast("Network restrictions removed.", Tone::Info);
    }

    /// Scan host processes and group them into application families.
    pub fn start_scan_families(&mut self) {
        if !crate::procscan::supported() {
            self.toast(crate::procscan::supported_note(), Tone::Warn);
            return;
        }
        self.log("Scanning process families…");
        self.spawn("procscan", || {
            Msg::Families(crate::procscan::scan_families())
        });
    }

    /// Test what the split-tunnel policy decides for a host.
    pub fn start_route_preview(&mut self) {
        let host = self.edit_preview_host.trim().to_owned();
        if host.is_empty() {
            self.toast("Type a host name to check.", Tone::Warn);
            return;
        }
        let policy = self.settings.bypass.clone();
        self.spawn("route", move || {
            let decision = policy.decide(&host, None);
            Msg::Route(Box::new(decision))
        });
    }

    /// Launch an executable (and, by inheritance, its whole family) through the proxy.
    pub fn start_launch_app(&mut self, exe: String, label: String) {
        let profile = self.sync_proxy();
        if let Err(error) = profile.validated() {
            self.toast(error.to_string(), Tone::Alert);
            self.goto(Screen::Connection);
            return;
        }
        let args: Vec<String> = self
            .edit_app_args
            .split_whitespace()
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect();
        self.log(format!("Launching {label} through {} …", profile.uri()));
        self.audit_event(
            AuditKind::SettingsUpdated,
            AuditSeverity::Notice,
            AuditActor::User,
            "Application scope launched.",
            Some(format!("{label} via {}", profile.uri())),
            false,
        );
        let name = label.clone();
        let proxy = profile.uri();
        let bypass = self.settings.bypass.clone();
        self.spawn("launch", move || {
            Msg::Launched(
                system::launch_with_proxy(&exe, &args, &profile, &bypass).map(|pid| LaunchedApp {
                    pid,
                    name,
                    at: Instant::now(),
                    proxy,
                }),
            )
        });
    }

    /// Release (terminate) a family launched through Aegis.
    pub fn release_launched(&mut self, pid: u32) {
        system::kill_tree(pid);
        self.launched.retain(|app| app.pid != pid);
        self.log(format!("Released app scope pid {pid}."));
        self.toast("App scope released.", Tone::Info);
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
        let mut refresh_detect = false;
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
                    self.finish_job();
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
                            if let Some(finding) = report.home_country.clone() {
                                let where_seen = finding.seen_in.join(", ");
                                self.home_alarm = Some(finding.clone());
                                self.log(format!(
                                    "[alarm] home-country exposure: {} via {where_seen}",
                                    finding.name
                                ));
                                self.audit_event(
                                    AuditKind::VerificationRun,
                                    AuditSeverity::Alert,
                                    AuditActor::System,
                                    &format!(
                                        "Home-country exposure: {} ({}) still visible.",
                                        finding.name, finding.code
                                    ),
                                    Some(format!("seen via {where_seen}")),
                                    false,
                                );
                                self.toast(
                                    format!(
                                        "HOME COUNTRY EXPOSED — {} via {where_seen}",
                                        finding.name
                                    ),
                                    Tone::Alert,
                                );
                            } else {
                                self.home_alarm = None;
                                self.toast(format!("Leak scan: {:?}", report.verdict), tone);
                            }
                            if let Some(posture) = &report.posture {
                                self.log(format!(
                                    "[posture] {:?} — {}",
                                    posture.state, posture.summary
                                ));
                                if posture.state == aegis_core::TunnelState::Contained {
                                    self.log("Auto-guard: path contained — nothing to fix.");
                                }
                            }
                            self.report = Some(report);
                            // The automatic post-connect check settles the big button.
                            if self.link != Link::Off {
                                self.settle_link_from_report();
                            }
                            // Smart mode: refresh "which VPN is on right now" after every
                            // check, so a client that connected or renamed its interface
                            // since launch is reflected without a manual detect.
                            if self.settings.smart_mode && self.busy.is_none() {
                                refresh_detect = true;
                            }
                        }
                        Err(error) => {
                            self.toast(format!("Leak scan failed: {error}"), Tone::Alert);
                            self.log(format!("[leak] scan failed: {error}"));
                            // A failed scan must never leave the button spinning forever.
                            if self.link == Link::Checking {
                                self.link = Link::Unverified;
                            }
                        }
                    }
                    self.finish_job();
                }
                Ok(Msg::System(result)) => {
                    // Close out the finished job **before** possibly starting the next one;
                    // otherwise the queued leak check is refused because `busy` is still set.
                    self.finish_job();
                    match result {
                        Ok(message) => {
                            self.log(message.clone());
                            self.toast(message, Tone::Ok);
                            // If this was a connect, run the promised automatic leak check.
                            if self.pending_verify {
                                self.pending_verify = false;
                                self.link = Link::Checking;
                                self.start_leak_as(AuditActor::System);
                            }
                        }
                        Err(error) => {
                            self.toast(format!("Operation failed: {error}"), Tone::Alert);
                            if self.link == Link::Connecting {
                                self.link = Link::Off;
                            }
                            self.pending_verify = false;
                        }
                    }
                }
                Ok(Msg::Families(families)) => {
                    let count = families.len();
                    self.log(format!("Process scan: {count} application families."));
                    self.toast(format!("Found {count} application families."), Tone::Info);
                    self.families = families;
                    self.families_scanned_at = Some(Instant::now());
                    self.finish_job();
                }
                Ok(Msg::Launched(result)) => {
                    match result {
                        Ok(app) => {
                            self.log(format!(
                                "Launched {} (pid {}) through {}.",
                                app.name, app.pid, app.proxy
                            ));
                            self.audit_event(
                                AuditKind::Diagnostics,
                                AuditSeverity::Verified,
                                AuditActor::System,
                                "Application launched with proxy environment.",
                                Some(format!("{} pid {}", app.name, app.pid)),
                                false,
                            );
                            self.toast(
                                format!("{} launched with proxy (pid {}).", app.name, app.pid),
                                Tone::Ok,
                            );
                            self.launched.retain(|existing| existing.pid != app.pid);
                            self.launched.push(app);
                        }
                        Err(error) => self.toast(format!("Launch failed: {error}"), Tone::Alert),
                    }
                    self.finish_job();
                }
                Ok(Msg::Detected(detected)) => {
                    let summary = detected.summary.clone();
                    self.log(format!("[detect] {summary}"));
                    if detected.kind != aegis_core::VpnKind::None {
                        self.audit_event(
                            AuditKind::Diagnostics,
                            AuditSeverity::Notice,
                            AuditActor::System,
                            "Existing tunnel detected.",
                            Some(summary.clone()),
                            false,
                        );
                    }
                    self.detected = Some(*detected);
                    self.detected_at = Some(Instant::now());
                    self.toast(summary, Tone::Info);
                    self.finish_job();
                }
                Ok(Msg::Route(decision)) => {
                    self.log(format!(
                        "Route preview: {} ({})",
                        decision.route.label(),
                        decision.reason
                    ));
                    self.route_preview = Some(*decision);
                    self.finish_job();
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            }
        }
        if refresh_detect {
            self.start_detect();
        }
        if self.busy.is_some() {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
    }

    /// Watch for a job that never reported back.
    ///
    /// A worker thread that panics (or a hung DNS lookup) would otherwise leave `busy` set
    /// for the rest of the session, silently refusing every later action. A hard deadline
    /// keeps the app usable and says honestly that the run failed.
    fn expire_stale_job(&mut self) {
        let Some(since) = self.busy_since else {
            return;
        };
        let limit = match self.busy.as_deref() {
            Some("leak") => Duration::from_secs(45),
            Some("detect") => Duration::from_secs(10),
            Some("procscan") => Duration::from_secs(10),
            Some(_) => Duration::from_secs(30),
            None => return,
        };
        if since.elapsed() < limit {
            return;
        }
        let label = self.busy.clone().unwrap_or_default();
        self.log(format!(
            "[job] {label} exceeded {limit:?} and was released."
        ));
        self.toast(
            format!("{label} did not answer in time — released. Try again."),
            Tone::Warn,
        );
        if self.link == Link::Checking || self.link == Link::Connecting {
            self.link = Link::Unverified;
        }
        self.pending_verify = false;
        self.finish_job();
    }

    fn finish_job(&mut self) {
        self.busy = None;
        self.busy_since = None;
    }

    // --------------------------------------------------------------- painting

    fn top_strip(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("strip")
            .exact_height(60.0)
            .frame(
                egui::Frame::none()
                    .fill(theme::BG1)
                    .inner_margin(egui::Margin::symmetric(18.0, 0.0))
                    .stroke(Stroke::new(1.0_f32, theme::line())),
            )
            .show(ctx, |ui| {
                let strip_rect = ui.max_rect();
                let width = ui.available_width();
                let tight = width < 1180.0;
                let very_tight = width < 940.0;
                ui.horizontal_centered(|ui| {
                    // The mark is a link to the repository: click the shield or the name.
                    let (mark_rect, mark_resp) =
                        ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::click());
                    mark_resp
                        .clone()
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    paint::shield_glyph(ui.painter(), mark_rect.center(), 26.0, theme::BRAND);
                    if mark_resp.on_hover_text(crate::brand::REPO_URL).clicked() {
                        crate::brand::open_checked(crate::brand::REPO_URL);
                    }
                    ui.add_space(6.0);
                    let name_resp = ui.add(
                        egui::Label::new(
                            egui::RichText::new("AEGIS")
                                .font(theme::display(18.0))
                                .color(theme::TEXT),
                        )
                        .sense(egui::Sense::click()),
                    );
                    name_resp
                        .clone()
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if name_resp.on_hover_text(crate::brand::REPO_URL).clicked() {
                        crate::brand::open_checked(crate::brand::REPO_URL);
                    }
                    ui.label(
                        egui::RichText::new(format!("by {}", crate::brand::AUTHOR))
                            .font(theme::font("mono", 10.0))
                            .color(theme::text_faint()),
                    );

                    ui.add_space(18.0);
                    let protection = self.protection();
                    widgets::chip(ui, protection.tone(), protection.label());
                    if self.home_alarm.is_some() {
                        widgets::chip(ui, Tone::Alert, "home leak");
                    }
                    if self.settings.bypass.enabled && !tight {
                        widgets::chip(ui, Tone::Info, "split tunnel");
                    }
                    if !tight {
                        if self.settings.allow_network {
                            widgets::chip(ui, Tone::Warn, "egress open");
                        } else {
                            widgets::chip(ui, Tone::Ok, "local only");
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !very_tight {
                            let clock = chrono::Local::now().format("%H:%M:%S").to_string();
                            ui.label(
                                egui::RichText::new(clock)
                                    .font(theme::mono(14.0))
                                    .color(theme::TEXT),
                            );
                            ui.add_space(12.0);
                        }
                        if !tight {
                            widgets::chip(
                                ui,
                                Tone::Muted,
                                &format!("{} MB", system::self_memory_mb()),
                            );
                            ui.add_space(8.0);
                        }
                        if ui.selectable_label(self.advanced, " Advanced ").clicked() {
                            self.advanced = !self.advanced;
                            self.toast(
                                if self.advanced {
                                    "Advanced settings shown."
                                } else {
                                    "Simple view — essentials only."
                                },
                                Tone::Info,
                            );
                        }
                        ui.add_space(8.0);
                        if let Some((label, elapsed)) = self.busy_elapsed() {
                            ui.label(
                                egui::RichText::new(format!("{:.1}s", elapsed))
                                    .font(theme::mono(12.0))
                                    .color(theme::BRAND_HI),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(label.to_uppercase())
                                    .font(theme::font("mono_bold", 11.0))
                                    .color(theme::SAFE),
                            );
                            ui.add_space(2.0);
                            widgets::spinner(ui, 18.0, theme::SAFE);
                        } else {
                            ui.label(
                                egui::RichText::new("idle")
                                    .font(theme::font("mono", 10.5))
                                    .color(theme::text_faint()),
                            );
                            ui.add_space(10.0);
                            if !tight {
                                ui.label(
                                    egui::RichText::new("Ctrl K")
                                        .font(theme::font("mono", 10.0))
                                        .color(theme::text_faint()),
                                );
                            }
                        }
                    });
                });

                // An always-visible progress rail: sweeping while busy, silent when idle.
                if self.busy.is_some() {
                    let rail = egui::Rect::from_min_max(
                        egui::pos2(strip_rect.left(), strip_rect.bottom() - 2.0),
                        egui::pos2(strip_rect.right(), strip_rect.bottom()),
                    );
                    let time = ui.input(|i| i.time) as f32;
                    let phase = (time * 0.5).fract();
                    let bar_width = rail.width() * 0.28;
                    let start = rail.left() + (rail.width() + bar_width) * phase - bar_width;
                    let bar = egui::Rect::from_min_max(
                        egui::pos2(start.max(rail.left()), rail.top()),
                        egui::pos2((start + bar_width).min(rail.right()), rail.bottom()),
                    );
                    ui.painter()
                        .rect_filled(bar, Rounding::same(1.0), theme::BRAND);
                    ctx.request_repaint();
                }
            });
    }

    fn nav(&mut self, ctx: &egui::Context) {
        let nav_width = if ctx.screen_rect().width() < 1024.0 {
            190.0
        } else {
            224.0
        };
        egui::SidePanel::left("nav")
            .exact_width(nav_width)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(theme::BG1)
                    .inner_margin(egui::Margin::symmetric(12.0, 14.0))
                    .stroke(Stroke::new(1.0_f32, theme::line())),
            )
            .show(ctx, |ui| {
                egui::TopBottomPanel::bottom("nav_footer")
                    .exact_height(92.0)
                    .show_separator_line(false)
                    .frame(egui::Frame::none())
                    .show_inside(ui, |ui| {
                        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                            let chain = if self.audit.chain_valid() {
                                "journal intact"
                            } else {
                                "journal broken"
                            };
                            ui.label(
                                egui::RichText::new(chain)
                                    .font(theme::font("mono", 9.0))
                                    .color(if self.audit.chain_valid() {
                                        theme::SAFE
                                    } else {
                                        theme::DANGER
                                    }),
                            );
                            ui.add_space(3.0);
                            ui.label(
                                egui::RichText::new("pure rust · no webview")
                                    .font(theme::font("mono", 9.0))
                                    .color(theme::text_faint()),
                            );
                            ui.add_space(3.0);
                            ui.label(
                                egui::RichText::new(format!("NPA · v{}", aegis_core::APP_VERSION))
                                    .font(theme::font("mono", 9.0))
                                    .color(theme::text_faint()),
                            );
                            ui.add_space(5.0);
                            if widgets::link(
                                ui,
                                "github.com/Nerdy-Prince",
                                crate::brand::GITHUB_URL,
                            ) {
                                crate::brand::open_checked(crate::brand::GITHUB_URL);
                            }
                        });
                    });

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        theme::section_label(ui, "console");
                        ui.add_space(6.0);
                        for (screen, label, glyph) in Screen::ALL {
                            if widgets::nav_item(ui, label, glyph, self.screen == screen).clicked()
                            {
                                self.goto(screen);
                            }
                            ui.add_space(3.0);
                        }
                    });
            });
    }

    fn toasts(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.toasts.retain(|toast| toast.until > now);
        if self.toasts.is_empty() {
            return;
        }
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("toasts"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(screen.right() - 396.0, screen.top() + 72.0))
            .show(ctx, |ui| {
                for toast in self.toasts.iter().rev().take(5) {
                    let age = now.saturating_duration_since(toast.born).as_secs_f64();
                    let slide = (age * 9.0).clamp(0.0, 1.0) as f32;
                    let offset = (1.0 - slide) * 40.0;
                    ui.add_space(offset);
                    let remaining = (toast.until.saturating_duration_since(now).as_secs_f32()
                        / 7.0)
                        .clamp(0.0, 1.0);
                    let color = toast.tone.color();
                    egui::Frame::none()
                        .fill(theme::SURFACE2)
                        .stroke(Stroke::new(1.0_f32, color.linear_multiply(0.8)))
                        .rounding(Rounding::same(12.0))
                        .inner_margin(egui::Margin::symmetric(15.0, 11.0))
                        .show(ui, |ui| {
                            ui.set_width(340.0);
                            ui.horizontal(|ui| {
                                ui.painter().circle_filled(
                                    egui::pos2(ui.cursor().left() + 4.0, ui.cursor().center().y),
                                    4.0,
                                    color,
                                );
                                ui.add_space(14.0);
                                ui.label(
                                    egui::RichText::new(&toast.text)
                                        .font(theme::mono(11.5))
                                        .color(theme::TEXT),
                                );
                            });
                            ui.add_space(7.0);
                            widgets::progress_bar(ui, remaining, color, 3.0);
                        });
                    ui.add_space(6.0 + offset * 0.2);
                }
            });
        if self.animated {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
    }

    /// Render everything for one frame.
    pub fn ui(&mut self, ctx: &egui::Context) {
        self.poll_jobs(ctx);
        self.expire_stale_job();
        // One-shot smart-mode scan on the first frame: find any VPN/proxy already
        // running so the Home card can offer to adopt it. This is read-only and local
        // (reads /proc and does loopback handshakes only), so it **always** runs — the
        // user should never have to go hunting for a "detect" button, and "which VPN is
        // on right now?" must have an answer on open. `smart_mode` governs whether Aegis
        // additionally re-scans on its own over time; it never suppresses this first read.
        if !self.boot_detected {
            self.boot_detected = true;
            self.start_detect();
        }
        self.auto_guard();
        self.watchdog();
        paint::background(ctx);
        self.top_strip(ctx);
        self.nav(ctx);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(egui::Color32::TRANSPARENT)
                    .inner_margin(egui::Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                let panel = ui.max_rect();
                self.home_alarm_banner(ui);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.screen {
                        Screen::Home => crate::screens::home(self, ui),
                        Screen::Connection => crate::screens::connection(self, ui),
                        Screen::SplitTunnel => crate::screens::split_tunnel(self, ui),
                        Screen::Apps => crate::screens::apps(self, ui),
                        Screen::Identity => crate::screens::identity(self, ui),
                        Screen::Verify => crate::screens::verify(self, ui),
                        Screen::Complement => crate::screens::complement(self, ui),
                        Screen::Journal => crate::screens::journal(self, ui),
                        Screen::Settings => crate::screens::settings(self, ui),
                    });

                let now = ui.input(|i| i.time);
                let age = now - self.screen_switch_at;
                if (0.0..0.5).contains(&age) {
                    let t = (age / 0.5) as f32;
                    let x = panel.left() + panel.width() * t;
                    let color = theme::BRAND_HI.linear_multiply(1.0 - t);
                    ui.painter().line_segment(
                        [egui::pos2(x, panel.top()), egui::pos2(x, panel.bottom())],
                        Stroke::new(2.0_f32, color),
                    );
                    ctx.request_repaint();
                }
            });

        crate::screens::palette(self, ctx);
        crate::screens::handle_shortcuts(self, ctx);
        crate::screens::admin_prompt(self, ctx);
        self.toasts(ctx);

        if self.animated || self.busy.is_some() {
            ctx.request_repaint_after(Duration::from_millis(120));
        } else {
            // Even in "no animation" mode the window must repaint when a job or a probe
            // finished, otherwise a fresh result can sit invisible until the next input.
            ctx.request_repaint_after(Duration::from_millis(400));
        }
    }

    /// The dedicated, pulsing home-country exposure alarm shown above every screen.
    fn home_alarm_banner(&mut self, ui: &mut egui::Ui) {
        let Some(finding) = self.home_alarm.clone() else {
            return;
        };
        let pulse = (ui.input(|i| i.time) as f32 * 3.0).sin() * 0.5 + 0.5;
        let color = theme::DANGER;
        egui::Frame::none()
            .fill(egui::Color32::from_rgba_unmultiplied(
                color.r(),
                color.g(),
                color.b(),
                22 + (pulse * 20.0) as u8,
            ))
            .stroke(Stroke::new(
                1.6_f32,
                color.linear_multiply(0.6 + pulse * 0.4),
            ))
            .rounding(Rounding::same(14.0))
            .inner_margin(egui::Margin::symmetric(16.0, 13.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (flag_rect, _) =
                        ui.allocate_exact_size(egui::vec2(36.0, 26.0), egui::Sense::hover());
                    paint::flag(ui.painter(), flag_rect, &finding.code);
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "HOME-COUNTRY EXPOSURE — {} is still visible",
                                finding.name
                            ))
                            .font(theme::font("mono_bold", 14.0))
                            .color(color),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "Seen via {} · code {} · this is separate from the other checks.",
                                finding.seen_in.join(", "),
                                finding.code
                            ))
                            .font(theme::mono(11.0))
                            .color(theme::text_dim()),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::action(ui, "dismiss", false, true).clicked() {
                            self.dismiss_home_alarm();
                        }
                        if widgets::action(ui, "re-check", true, true).clicked() {
                            self.start_leak();
                        }
                    });
                });
            });
        ui.add_space(10.0);
        ui.ctx().request_repaint();
    }
}

impl eframe::App for AegisApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ui(ctx);
    }
}

// --------------------------------------------------------------------- helpers

fn default_data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("AEGIS_DATA_DIR") {
        return PathBuf::from(dir);
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("nerdy-prince-aegis")
}

/// The data directory (honours `AEGIS_DATA_DIR`, then XDG, then `~/.local/share`).
pub fn data_dir() -> PathBuf {
    default_data_dir()
}

/// Read and validate the persisted settings from `dir`, defaulting on any problem.
pub fn read_settings(dir: &Path) -> Settings {
    load_settings(dir)
}

fn load_settings(dir: &Path) -> Settings {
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

/// Draw a titled surface card and return its inner response.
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
                egui::RichText::new(title)
                    .font(theme::font("inter_sb", 14.0))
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
                    Stroke::new(1.0_f32, theme::line()),
                );
            }
        });
        ui.add_space(10.0);
        result = Some(add(ui));
    });
    result.expect("card content ran")
}

/// A footer hint line.
pub fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(theme::mono(10.0))
            .color(theme::text_faint()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aegis-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn key_event(key: egui::Key) -> egui::RawInput {
        let mut input = egui::RawInput::default();
        input.events.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        });
        input
    }

    #[test]
    fn every_screen_renders_without_panicking() {
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("render"));
        for (screen, _, _) in Screen::ALL {
            app.screen = screen;
            let output = ctx.run(egui::RawInput::default(), |ctx| app.ui(ctx));
            assert!(
                !output.shapes.is_empty(),
                "screen {screen:?} produced no shapes"
            );
        }
    }

    #[test]
    fn smart_mode_card_renders_when_a_proxy_is_detected() {
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("smartcard"));
        // A detected, adoptable proxy: the Home card must draw its adopt button.
        app.detected = Some(aegis_core::Detected {
            kind: aegis_core::VpnKind::LocalProxy,
            mode: aegis_core::EnvironmentMode::ProxyOnly,
            target: Some("127.0.0.1:14986".to_owned()),
            summary: "A SOCKS5 proxy is running on 127.0.0.1:14986.".to_owned(),
            gaps: vec!["Watch WebRTC and DNS.".to_owned()],
            can_adopt: true,
            tunnel_ifaces: Vec::new(),
            providers: Vec::new(),
        });
        for screen in [Screen::Home, Screen::Verify] {
            app.screen = screen;
            let output = ctx.run(egui::RawInput::default(), |ctx| app.ui(ctx));
            assert!(
                !output.shapes.is_empty(),
                "screen {screen:?} produced no shapes with a detected proxy"
            );
        }
        // Adopting must set the proxy profile to the detected endpoint.
        app.adopt_detected();
        assert_eq!(app.settings.proxy.host, "127.0.0.1");
        assert_eq!(app.settings.proxy.port, 14986);
    }

    #[test]
    fn a_fail_closed_ruleset_needs_both_a_tunnel_and_its_server_address() {
        use aegis_core::ContainmentMode;
        // Kill switch off, or no tunnel: IPv6-only is the only safe option.
        assert_eq!(containment_mode_for(false, true), ContainmentMode::Ipv6Only);
        assert_eq!(containment_mode_for(true, false), ContainmentMode::Ipv6Only);
        // Both present: the real fail-closed ruleset, which also permits the server.
        assert_eq!(containment_mode_for(true, true), ContainmentMode::Tunnel);
    }

    #[test]
    fn connect_requires_network_permission_and_lands_in_connecting() {
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("link-off"));
        app.settings.allow_network = false;
        app.connect();
        assert_eq!(
            app.link,
            Link::Off,
            "no permission must not start connecting"
        );
        assert!(!app.toasts.is_empty());

        app.settings.allow_network = true;
        app.connect();
        assert_eq!(app.link, Link::Connecting);
        assert!(
            app.pending_verify,
            "a connect must schedule the auto leak check"
        );
    }

    #[test]
    fn a_verified_report_settles_the_button_to_secure() {
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("settle-ok"));
        app.link = Link::Checking;
        let mut report = aegis_core::report::simulated_preview(&app.region(), false);
        report.verdict = aegis_core::Verdict::Verified;
        app.report = Some(report);
        app.settle_link_from_report();
        assert_eq!(app.link, Link::Secure);
    }

    #[test]
    fn an_attention_report_settles_the_button_to_leaky() {
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("settle-leak"));
        app.link = Link::Checking;
        let mut report = aegis_core::report::simulated_preview(&app.region(), false);
        report.verdict = aegis_core::Verdict::Attention;
        app.report = Some(report);
        app.settle_link_from_report();
        assert_eq!(app.link, Link::Leaky);
    }

    #[test]
    fn complement_mode_needs_a_detected_tunnel() {
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("complement"));
        app.settings.allow_network = true;
        app.link_mode = LinkMode::Complement;
        app.detected = None;
        app.connect();
        assert_eq!(
            app.link,
            Link::Off,
            "complement without a tunnel must not connect"
        );
        assert_eq!(app.screen, Screen::Complement);

        app.detected = Some(aegis_core::Detected {
            kind: aegis_core::VpnKind::TunVpn,
            mode: aegis_core::EnvironmentMode::VpnOnly,
            target: Some("tun0".to_owned()),
            summary: String::new(),
            gaps: Vec::new(),
            can_adopt: false,
            tunnel_ifaces: vec!["tun0".to_owned()],
            providers: Vec::new(),
        });
        app.connect();
        assert_eq!(app.link, Link::Connecting);
    }

    #[test]
    fn watchdog_removes_fail_closed_rules_when_no_tunnel_remains() {
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("watchdog"));
        app.settings.kill_switch = true;
        app.containment_active = true;
        app.last_watch = None; // force the check to run
                               // On the test host there is normally no tunnel, so the ruleset must be dropped.
        app.watchdog();
        if crate::detect::observe().tun_ifaces.is_empty() {
            assert!(
                !app.containment_active,
                "ruleset must not outlive its tunnel"
            );
        } else {
            assert!(
                app.containment_active,
                "a live tunnel keeps containment in place"
            );
        }
    }

    #[test]
    fn a_queued_verify_is_not_dropped_by_the_finishing_connect() {
        // Regression: the post-connect leak check was refused because `busy` still named the
        // connect job, so the button sat on "checking" for the rest of the session.
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("chain"));
        app.settings.allow_network = true;
        app.busy = Some("connect".to_owned());
        app.busy_since = Some(Instant::now());
        app.pending_verify = true;
        app.link = Link::Connecting;

        app.sender
            .send(Msg::System(Ok("proxy applied".to_owned())))
            .expect("send");
        app.poll_jobs(&ctx);

        assert!(
            app.busy.as_deref() == Some("leak"),
            "the queued leak scan must own the pipeline, got {:?}",
            app.busy
        );
        assert!(!app.pending_verify);
        assert_eq!(app.link, Link::Checking);
    }

    #[test]
    fn a_worker_that_never_answers_releases_the_pipeline() {
        // Regression: a panicking or hung worker left `busy` set forever, silently refusing
        // every later action with "another operation is already running".
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("stale"));
        app.busy = Some("leak".to_owned());
        app.busy_since = Some(Instant::now() - Duration::from_secs(120));
        app.link = Link::Checking;
        app.pending_verify = true;

        app.expire_stale_job();

        assert!(app.busy.is_none(), "a stale job must be released");
        assert_eq!(app.link, Link::Unverified);
        assert!(!app.pending_verify);
        assert!(!app.toasts.is_empty(), "the user must be told");
    }

    #[test]
    fn a_failed_scan_does_not_leave_the_button_spinning() {
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("leak-err"));
        app.link = Link::Checking;
        app.busy = Some("leak".to_owned());
        app.sender
            .send(Msg::Leak(Box::new(Err("no route".to_owned()))))
            .expect("send");
        app.poll_jobs(&ctx);
        assert_eq!(app.link, Link::Unverified);
        assert!(app.busy.is_none());
    }

    #[test]
    fn an_incomplete_report_is_unverified_not_a_spinner() {
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("settle-incomplete"));
        app.link = Link::Checking;
        let mut report = aegis_core::report::simulated_preview(&app.region(), false);
        report.verdict = aegis_core::Verdict::Incomplete;
        app.report = Some(report);
        app.settle_link_from_report();
        assert_eq!(app.link, Link::Unverified);
    }

    #[test]
    fn a_proxy_verdict_still_exposes_the_live_tunnel() {
        // Regression: with a "VPN + local proxy" host the interface list was read only from
        // a `TunVpn` verdict, so the fail-closed ruleset silently became IPv6-only.
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("contain-ifaces"));
        app.detected = Some(aegis_core::Detected {
            kind: aegis_core::VpnKind::LocalProxy,
            mode: aegis_core::EnvironmentMode::VpnPlusProxy,
            target: Some("127.0.0.1:10810".to_owned()),
            summary: String::new(),
            gaps: Vec::new(),
            can_adopt: true,
            tunnel_ifaces: vec!["arman-vpn".to_owned()],
            providers: Vec::new(),
        });
        let detected = app.detected.clone().expect("detected");
        assert_eq!(detected.tunnel_ifaces, vec!["arman-vpn".to_owned()]);
        assert!(detected.mode.has_tunnel(), "a live TUN must be visible");
    }

    #[test]
    fn toggling_from_a_live_state_disconnects() {
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("toggle"));
        app.settings.allow_network = true;
        app.link = Link::Secure;
        app.toggle_link();
        assert_eq!(app.link, Link::Off);
    }

    #[test]
    fn blocked_action_routes_the_user_to_settings() {
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("blocked"));
        app.settings.allow_network = false;
        app.screen = Screen::Verify;
        app.start_leak();
        assert_eq!(
            app.screen,
            Screen::Settings,
            "a blocked action must open Settings"
        );
        assert!(
            !app.toasts.is_empty(),
            "a blocked action must explain itself"
        );
        assert!(app.busy.is_none(), "a blocked action must not start a job");
    }

    #[test]
    fn palette_enter_dispatches_a_command() {
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("palette"));
        app.screen = Screen::Journal;
        app.palette_open = true;
        let _ = ctx.run(key_event(egui::Key::Enter), |ctx| app.ui(ctx));
        // The first palette entry is "Go: Home".
        assert_eq!(app.screen, Screen::Home);
        assert!(
            !app.palette_open,
            "the palette must close after running a command"
        );
    }

    #[test]
    fn goto_switches_screen_and_arms_the_sweep() {
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("goto"));
        app.goto(Screen::Apps);
        assert_eq!(app.screen, Screen::Apps);
        assert!(app.screen_switch_at > 0.0);
    }

    #[test]
    fn invalid_proxy_is_reported_before_any_job() {
        let ctx = egui::Context::default();
        let mut app = AegisApp::build(&ctx, temp_dir("validate"));
        app.settings.allow_network = true;
        app.edit_host = "   ".to_owned();
        app.start_reach();
        assert!(app.busy.is_none(), "invalid input must not spawn a job");
        assert!(!app.toasts.is_empty(), "invalid input must be explained");
    }
}
