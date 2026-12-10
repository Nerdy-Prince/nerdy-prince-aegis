//! Screens and overlays.
//!
//! The layout language is simple: a title, a plain-language lead, then calm cards. The
//! untouched-essentials live on **Home**; everything technical is one click away and marked
//! Advanced.

use eframe::egui::{self, Align, Layout, Rounding, Stroke};

use aegis_core::{BypassPolicy, CheckState};

use crate::{
    paint,
    state::{card, clock_alignment, hint, AegisApp, Protection, Screen, PROXY_KINDS},
    system, theme,
    widgets::{self, Tone},
};

/// Two side-by-side columns that stack into one when the window is narrow.
macro_rules! two_col {
    ($ui:ident, $left:block, $right:block) => {{
        if $ui.available_width() >= 1000.0 {
            $ui.columns(2, |cols| {
                {
                    let $ui = &mut cols[0];
                    $left
                }
                {
                    let $ui = &mut cols[1];
                    $right
                }
            });
        } else {
            $left
            $ui.add_space(12.0);
            $right
        }
    }};
}

/// Badge for a check state.
fn state_chip(ui: &mut egui::Ui, state: CheckState) {
    let tone = match state {
        CheckState::Verified => Tone::Ok,
        CheckState::Attention => Tone::Alert,
        CheckState::Unverified => Tone::Warn,
        CheckState::Unsupported => Tone::Muted,
        CheckState::Simulated => Tone::Info,
    };
    let label = match state {
        CheckState::Verified => "verified",
        CheckState::Attention => "attention",
        CheckState::Unverified => "unverified",
        CheckState::Unsupported => "n/a",
        CheckState::Simulated => "preview",
    };
    widgets::chip(ui, tone, label);
}

/// A plain page header: title + one-line lead.
fn header(ui: &mut egui::Ui, title: &str, lead: &str) {
    ui.label(
        egui::RichText::new(title)
            .font(theme::display(28.0))
            .color(theme::TEXT),
    );
    ui.label(
        egui::RichText::new(lead)
            .font(theme::mono(11.5))
            .color(theme::text_dim()),
    );
    ui.add_space(14.0);
}

/// A glass row wrapper.
fn row(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    widgets::row_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
}

/// A labelled text field.
fn field(ui: &mut egui::Ui, label: &str, value: &mut String, width: f32, password: bool) {
    ui.vertical(|ui| {
        theme::eyebrow(ui, label);
        let mut edit = egui::TextEdit::singleline(value)
            .font(theme::mono(13.0))
            .desired_width(width.min((ui.available_width() - 8.0).max(80.0)));
        if password {
            edit = edit.password(true);
        }
        ui.add(edit);
    });
}

// ---------------------------------------------------------------------- home

/// The single screen most people need: status, one button, and the essentials.
pub fn home(app: &mut AegisApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Aegis")
                .font(theme::display(30.0))
                .color(theme::TEXT),
        );
        ui.label(
            egui::RichText::new("· your private network check")
                .font(theme::mono(12.0))
                .color(theme::text_faint()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let uptime = app.started.elapsed().as_secs();
            ui.label(
                egui::RichText::new(format!(
                    "up {:02}:{:02}:{:02}",
                    uptime / 3600,
                    (uptime % 3600) / 60,
                    uptime % 60
                ))
                .font(theme::mono(11.0))
                .color(theme::text_faint()),
            );
        });
    });
    ui.add_space(14.0);

    if !app.settings.allow_network {
        widgets::banner(
            ui,
            Tone::Alert,
            "Nothing can leave this machine yet",
            "Aegis is in local-only mode: checks and proxying are off. When you are ready, open Settings and hold the button to allow network checks — nothing leaves until then.",
        );
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if widgets::action(ui, "open settings", true, true).clicked() {
                app.goto(Screen::Settings);
            }
            if widgets::action(ui, "check anyway", false, true).clicked() {
                app.start_leak();
            }
        });
        ui.add_space(14.0);
    }

    // ------------------------------------------------------------------ hero
    // The one thing a person opens this app to do: connect, and know whether it worked.
    card(ui, "Connection", link_tone(app.link), |ui| {
        let link = app.link;
        let (headline, sub) = match link {
            crate::state::Link::Off => (
                "Not connected".to_owned(),
                "Traffic follows your system default. Press connect to route it through Aegis."
                    .to_owned(),
            ),
            crate::state::Link::Connecting => (
                "Connecting…".to_owned(),
                "Applying the system proxy, then checking for leaks automatically.".to_owned(),
            ),
            crate::state::Link::Checking => (
                "Connected — checking…".to_owned(),
                "Running a real leak scan now. This settles in a few seconds.".to_owned(),
            ),
            crate::state::Link::Secure => (
                "Connected · secure".to_owned(),
                "You are tunnelled and the automatic leak check found nothing open.".to_owned(),
            ),
            crate::state::Link::Leaky => {
                let leaks = app
                    .report
                    .as_ref()
                    .and_then(|r| r.posture.as_ref())
                    .map(|p| p.leaks.join(", "))
                    .filter(|l| !l.is_empty())
                    .unwrap_or_else(|| "a channel is still open".to_owned());
                (
                    "Connected · still leaking".to_owned(),
                    format!("The check found: {leaks}. Fix the items below, then re-check."),
                )
            }
            crate::state::Link::Unverified => (
                "Connected · not verified".to_owned(),
                "The check could not complete, so Aegis will not call this secure. Run it again."
                    .to_owned(),
            ),
        };

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(headline)
                        .font(theme::display(26.0))
                        .color(link_tone(app.link).color()),
                );
                ui.label(
                    egui::RichText::new(sub)
                        .font(theme::mono(11.5))
                        .color(theme::text_dim()),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let connected = link != crate::state::Link::Off;
                let label = if connected { "disconnect" } else { "connect" };
                let enabled = app.settings.allow_network && link != crate::state::Link::Connecting;
                // A large, unmistakable primary action.
                let size = egui::vec2(210.0, 54.0);
                let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                let hover = ui
                    .ctx()
                    .animate_bool(response.id.with("h"), response.hovered() && enabled);
                let fill = if connected {
                    egui::Color32::from_rgba_unmultiplied(
                        0xff,
                        0x5c,
                        0x74,
                        (140.0 + 60.0 * hover) as u8,
                    )
                } else {
                    egui::Color32::from_rgba_unmultiplied(
                        0x37,
                        0xf0,
                        0xb0,
                        (150.0 + 70.0 * hover) as u8,
                    )
                };
                let painter = ui.painter();
                painter.rect_filled(
                    rect,
                    Rounding::same(14.0),
                    if enabled { fill } else { theme::surface(18) },
                );
                if enabled {
                    painter.rect_stroke(
                        rect,
                        Rounding::same(14.0),
                        Stroke::new(1.4_f32, theme::BRAND_HI),
                    );
                    theme::glow(painter, rect, Rounding::same(14.0), fill, 5);
                }
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    label.to_uppercase(),
                    theme::font("mono_bold", 17.0),
                    if enabled {
                        egui::Color32::from_rgb(4, 20, 15)
                    } else {
                        theme::text_faint()
                    },
                );
                if response.clicked() {
                    if enabled {
                        app.toggle_link();
                    } else if !app.settings.allow_network {
                        app.toast("Allow network checks in Settings first.", Tone::Warn);
                    }
                }
                if enabled {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(120));
                }
            });
        });

        // Progress / result strip.
        if app.busy.is_some() || link != crate::state::Link::Off {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if app.busy.is_some() {
                    widgets::spinner(ui, 16.0, theme::SAFE);
                }
                widgets::chip(
                    ui,
                    link_tone(app.link),
                    match link {
                        crate::state::Link::Off => "idle",
                        crate::state::Link::Connecting => "applying proxy",
                        crate::state::Link::Checking => "verifying",
                        crate::state::Link::Secure => "verified",
                        crate::state::Link::Leaky => "attention",
                        crate::state::Link::Unverified => "unverified",
                    },
                );
                ui.label(
                    egui::RichText::new(app.settings.proxy.uri())
                        .font(theme::mono(11.0))
                        .color(theme::text_dim()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::action(ui, "check again", false, app.settings.allow_network)
                        .clicked()
                    {
                        app.start_leak();
                    }
                });
            });
        }
        if !app.settings.allow_network {
            hint(
                ui,
                "Network checks are off — turn them on in Settings to connect and verify.",
            );
        }

        // When a real channel is still open, offer the closes Aegis can actually make.
        if link == crate::state::Link::Leaky {
            ui.add_space(10.0);
            let leaks = app
                .report
                .as_ref()
                .and_then(|r| r.posture.as_ref())
                .map(|p| p.leaks.clone())
                .unwrap_or_default();
            let mut did_something = false;
            ui.horizontal_wrapped(|ui| {
                if leaks.iter().any(|l| l == "timezone")
                    && widgets::action(ui, "align timezone", true, true).clicked()
                {
                    let offset = app.region().utc_offset_minutes;
                    match system::align_timezone(offset) {
                        Ok(msg) => {
                            app.toast(msg.clone(), Tone::Ok);
                            app.log(msg);
                        }
                        Err(err) => app.toast(err, Tone::Alert),
                    }
                    did_something = true;
                }
                if leaks.iter().any(|l| l == "IPv6")
                    && widgets::action(ui, "copy IPv6 fix", false, true).clicked()
                {
                    ui.ctx().copy_text(system::ipv6_disable_hint().to_owned());
                    app.toast("Command copied — it needs admin rights.", Tone::Info);
                }
                if widgets::action(ui, "re-check", false, true).clicked() {
                    app.start_leak();
                }
            });
            if leaks.iter().any(|l| l == "IPv6") {
                hint(
                    ui,
                    "IPv6 cannot be closed without admin rights; Aegis gives you the exact command instead of running it silently.",
                );
            }
            if did_something {
                // A fix changed the environment: re-measure so the verdict is honest.
                app.start_leak();
            }
        }
    });

    ui.add_space(12.0);
    // ------------------------------------------------------------------ mode
    two_col!(
        ui,
        {
            card(ui, "How Aegis connects", Tone::Info, |ui| {
                let modes = [
                    (crate::state::LinkMode::ProxyPort, "Proxy on a port"),
                    (crate::state::LinkMode::Complement, "Complement my VPN"),
                ];
                for (mode, label) in modes {
                    let selected = app.link_mode == mode;
                    if ui
                        .selectable_label(
                            selected,
                            egui::RichText::new(label).font(theme::mono(12.0)),
                        )
                        .clicked()
                    {
                        app.link_mode = mode;
                    }
                }
                ui.add_space(6.0);
                match app.link_mode {
                    crate::state::LinkMode::ProxyPort => hint(
                        ui,
                        "Route traffic through Aegis' proxy endpoint. One tunnel, fully yours.",
                    ),
                    crate::state::LinkMode::Complement => hint(
                        ui,
                        "Keep your existing VPN and only close the channels it leaves open. Aegis never fights it for the route.",
                    ),
                }
                ui.add_space(8.0);
                if widgets::action(ui, "open mode details", false, true).clicked() {
                    app.goto(Screen::Complement);
                }
            });
        },
        {
            card(ui, "Right now", Tone::Info, |ui| {
                let region = app.region();
                widgets::metric(
                    ui,
                    "exit region",
                    &format!("{} · {}", region.code.to_uppercase(), region.city),
                    theme::TEXT,
                );
                ui.add_space(8.0);
                widgets::metric(ui, "proxy", &app.settings.proxy.uri(), theme::VIOLET_HI);
                ui.add_space(8.0);
                let exit = app
                    .report
                    .as_ref()
                    .and_then(|report| report.checks.iter().find(|check| check.id == "egress"))
                    .map(|check| check.value.clone())
                    .unwrap_or_else(|| "—".to_owned());
                widgets::metric(ui, "seen exit ip", &exit, theme::SAFE);
                ui.add_space(10.0);
                let mut parts: Vec<String> = Vec::new();
                if app.settings.bypass.enabled {
                    parts.push(format!(
                        "split tunnel on ({})",
                        app.settings.bypass.summary()
                    ));
                }
                if app.settings.auto_guard {
                    parts.push(format!(
                        "auto-guard {}",
                        app.settings.guard_interval.label()
                    ));
                }
                if parts.is_empty() {
                    hint(ui, "Everything is tunnelled. Add bypass rules in Split tunnel if you need them.");
                } else {
                    for part in parts {
                        ui.label(
                            egui::RichText::new(format!("• {part}"))
                                .font(theme::mono(10.5))
                                .color(theme::text_faint()),
                        );
                    }
                }
            });
        }
    );

    ui.add_space(12.0);
    // Secondary: only shown once there is something to say. The big status ring is
    // redundant now that the Connection card carries the verdict, so it is folded in.
    if app.report.is_some() {
        deficit_cards(app, ui);
        ui.add_space(12.0);
    }
    smart_mode_card(app, ui);
}

/// Tone for the connection state.
fn link_tone(link: crate::state::Link) -> Tone {
    match link {
        crate::state::Link::Off => Tone::Muted,
        crate::state::Link::Connecting | crate::state::Link::Checking => Tone::Info,
        crate::state::Link::Secure => Tone::Ok,
        crate::state::Link::Leaky => Tone::Alert,
        crate::state::Link::Unverified => Tone::Warn,
    }
}

/// The recent-issues summary used by both Home and Verify.
fn deficit_cards(app: &mut AegisApp, ui: &mut egui::Ui) {
    two_col!(
        ui,
        {
            card(ui, "Latest check", Tone::Info, |ui| {
                match app.report.clone() {
                    Some(report) => {
                        let tone = match report.verdict {
                            aegis_core::Verdict::Verified => Tone::Ok,
                            aegis_core::Verdict::Attention => Tone::Alert,
                            _ => Tone::Warn,
                        };
                        ui.horizontal(|ui| {
                            widgets::chip(ui, tone, &format!("{:?}", report.verdict));
                            ui.label(
                                egui::RichText::new(report.generated_at[..19].to_owned())
                                    .font(theme::mono(10.0))
                                    .color(theme::text_faint()),
                            );
                        });
                        ui.add_space(8.0);
                        for check in report.checks.iter().take(5) {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(&check.label)
                                        .font(theme::mono(11.5))
                                        .color(theme::text_dim()),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    state_chip(ui, check.state);
                                    ui.label(
                                        egui::RichText::new(&check.value)
                                            .font(theme::mono(11.0))
                                            .color(theme::TEXT),
                                    );
                                });
                            });
                            ui.add_space(2.0);
                        }
                        ui.add_space(6.0);
                        if widgets::action(ui, "full report", false, true).clicked() {
                            app.goto(Screen::Verify);
                        }
                    }
                    None => {
                        ui.label(
                            egui::RichText::new("No check yet.")
                                .font(theme::display(18.0))
                                .color(theme::TEXT),
                        );
                        ui.label(
                        egui::RichText::new(
                            "Nothing is claimed safe until a real probe runs. Hold the button above to start.",
                        )
                        .font(theme::mono(11.0))
                        .color(theme::text_dim()),
                    );
                    }
                }
            });
        },
        {
            card(ui, "What Aegis watches", Tone::Muted, |ui| {
                for (title, body) in [
                    ("IP leaks", "Direct vs tunnelled address, and IPv6 escape."),
                    (
                        "DNS leaks",
                        "Whether your resolver is inside or outside the tunnel.",
                    ),
                    (
                        "Timezone",
                        "Whether your clock agrees with your exit region.",
                    ),
                    (
                        "Exit reputation",
                        "Whether your exit looks like a datacenter or VPN.",
                    ),
                    ("Your country", "Whether any probe still points back home."),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(title)
                                .font(theme::font("inter_sb", 12.5))
                                .color(theme::TEXT),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(body)
                                    .font(theme::mono(10.0))
                                    .color(theme::text_faint()),
                            );
                        });
                    });
                    ui.add_space(6.0);
                }
                widgets::chip(ui, Tone::Ok, "no telemetry, ever");
            });
        }
    );
}

// ----------------------------------------------------------------- connection

/// Proxy profile, reachability, and the OS proxy.
pub fn connection(app: &mut AegisApp, ui: &mut egui::Ui) {
    header(
        ui,
        "Connection",
        "Point Aegis at the proxy you already trust, then prove it actually holds.",
    );

    two_col!(
        ui,
        {
            card(ui, "Proxy", Tone::Info, |ui| {
                ui.horizontal(|ui| {
                    theme::eyebrow(ui, "protocol");
                    for (kind, label) in PROXY_KINDS {
                        ui.radio_value(&mut app.settings.proxy.kind, kind, label);
                    }
                });
                ui.add_space(8.0);
                field(ui, "host / ip", &mut app.edit_host, 240.0, false);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        theme::eyebrow(ui, "port");
                        ui.add(
                            egui::TextEdit::singleline(&mut app.edit_port)
                                .font(theme::mono(13.0))
                                .desired_width(90.0),
                        );
                    });
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        theme::eyebrow(ui, "username");
                        ui.add(
                            egui::TextEdit::singleline(&mut app.edit_user)
                                .font(theme::mono(13.0))
                                .desired_width(150.0),
                        );
                    });
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        theme::eyebrow(ui, "password");
                        ui.add(
                            egui::TextEdit::singleline(&mut app.edit_pass)
                                .font(theme::mono(13.0))
                                .password(true)
                                .desired_width(200.0),
                        );
                    });
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        theme::eyebrow(ui, "bypass lan");
                        widgets::switch(ui, &mut app.settings.proxy.bypass_local, true);
                    });
                });

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let _ = app.sync_proxy();
                    if widgets::action(ui, "test reachability", true, app.settings.allow_network)
                        .clicked()
                    {
                        app.start_reach();
                    }
                    if widgets::action(ui, "save", false, true).clicked() {
                        let _ = app.sync_proxy();
                        let _ = app.settings.clone().validated().map_err(|e| {
                            app.toast(e.to_string(), Tone::Alert);
                        });
                        app.save_settings();
                        app.log("Proxy profile saved.");
                        app.toast("Proxy profile saved.", Tone::Info);
                    }
                });
                hint(
                    ui,
                    "SOCKS5 or HTTP CONNECT. Credentials stay in this process; they are never written to the OS proxy.",
                );
            });
        },
        {
            card(ui, "Reachability", Tone::Info, |ui| {
                match &app.reach {
                    Some(result) => {
                        widgets::chip(
                            ui,
                            if result.ok { Tone::Ok } else { Tone::Alert },
                            if result.ok {
                                "reachable"
                            } else {
                                "unreachable"
                            },
                        );
                        ui.add_space(8.0);
                        widgets::metric(
                            ui,
                            "latency",
                            &format!("{:.0} ms", result.latency_ms),
                            theme::SAFE,
                        );
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(&result.detail)
                                .font(theme::mono(11.0))
                                .color(theme::text_dim()),
                        );
                    }
                    None => {
                        ui.label(
                            egui::RichText::new("Not tested.")
                                .font(theme::display(18.0))
                                .color(theme::TEXT),
                        );
                        hint(ui, "Run a reachability test to measure the real handshake.");
                    }
                }
                ui.add_space(10.0);
                let samples: Vec<f32> = app.latency.iter().cloned().collect();
                paint::sparkline(ui, &samples, theme::BRAND);
                hint(ui, "Round-trip history (SOCKS5 / CONNECT handshake).");
            });
        }
    );

    ui.add_space(12.0);
    two_col!(
        ui,
        {
            card(ui, "System proxy", Tone::Warn, |ui| {
                ui.horizontal(|ui| {
                    if app.system_proxy_applied {
                        widgets::chip(ui, Tone::Ok, "applied");
                    } else {
                        widgets::chip(ui, Tone::Muted, "not applied");
                    }
                });
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(system::platform_note())
                        .font(theme::mono(10.5))
                        .color(theme::text_dim()),
                );
                ui.add_space(10.0);
                if widgets::hold_to_confirm(
                    ui,
                    "hold to apply system proxy",
                    "writes OS network settings",
                    &mut app.hold_apply,
                    1.4,
                    true,
                    Tone::Warn,
                ) {
                    app.system_proxy_applied = true;
                    app.audit_event(
                        aegis_core::AuditKind::SettingsUpdated,
                        aegis_core::AuditSeverity::Notice,
                        aegis_core::AuditActor::User,
                        "System proxy applied.",
                        Some(app.settings.proxy.uri()),
                        false,
                    );
                    app.start_apply();
                }
                ui.add_space(6.0);
                if widgets::hold_to_confirm(
                    ui,
                    "hold to revert",
                    "restore your OS proxy",
                    &mut app.hold_revert,
                    1.2,
                    true,
                    Tone::Ok,
                ) {
                    app.system_proxy_applied = false;
                    app.audit_event(
                        aegis_core::AuditKind::SettingsUpdated,
                        aegis_core::AuditSeverity::Info,
                        aegis_core::AuditActor::User,
                        "System proxy reverted.",
                        None,
                        false,
                    );
                    app.start_revert();
                }
            });
        },
        {
            card(ui, "Kill switch", Tone::Alert, |ui| {
                widgets::chip(ui, Tone::Alert, "not enforced");
                ui.add_space(8.0);
                ui.label(egui::RichText::new("A fail-closed kill switch needs packet filtering with root:\n• Linux: nftables rule owned by a small helper\n• Windows: WFP filter\n• macOS: Network Extension").font(theme::mono(10.5)).color(theme::text_dim()));
                ui.add_space(6.0);
                hint(ui, "Until it exists, Aegis will never claim your traffic is contained. That honesty is the point.");
            });
        }
    );
}

// -------------------------------------------------------------- split tunnel

/// Split-tunnel policy: decide what stays direct.
pub fn split_tunnel(app: &mut AegisApp, ui: &mut egui::Ui) {
    header(
        ui,
        "Split tunnel",
        "Keep your own country — or any site — off the tunnel. Everything else stays tunnelled.",
    );

    card(ui, "Bypass policy", Tone::Info, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("Keep selected countries direct")
                        .font(theme::font("inter_sb", 14.0))
                        .color(theme::TEXT),
                );
                hint(
                    ui,
                    "When on, sites in the chosen countries are reached without the tunnel.",
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut enabled = app.settings.bypass.enabled;
                if widgets::switch(ui, &mut enabled, true) {
                    app.settings.bypass.enabled = enabled;
                    app.save_settings();
                    app.toast(
                        if enabled {
                            "Split tunnel on."
                        } else {
                            "Split tunnel off — everything tunnelled."
                        },
                        Tone::Info,
                    );
                }
            });
        });
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(format!("Now: {}", app.settings.bypass.summary()))
                .font(theme::mono(11.0))
                .color(theme::VIOLET_HI),
        );
    });

    ui.add_space(12.0);
    two_col!(
        ui,
        {
            card(ui, "Countries", Tone::Info, |ui| {
                hint(
                    ui,
                    "Pick countries whose sites should stay direct. Two-letter codes.",
                );
                ui.add_space(8.0);
                let countries: Vec<String> = aegis_core::countries::all()
                    .into_iter()
                    .map(|c| c.code)
                    .collect();
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut codes = app.settings.bypass.countries.clone();
                        let mut changed = false;
                        for code in countries {
                            let mut on = codes.iter().any(|c| c.eq_ignore_ascii_case(&code));
                            ui.horizontal(|ui| {
                                if widgets::switch(ui, &mut on, true) {
                                    changed = true;
                                    if on {
                                        codes.push(code.clone());
                                    } else {
                                        codes.retain(|c| !c.eq_ignore_ascii_case(&code));
                                    }
                                }
                                ui.label(
                                    egui::RichText::new(code)
                                        .font(theme::mono(12.0))
                                        .color(theme::TEXT),
                                );
                            });
                            ui.add_space(4.0);
                        }
                        if changed {
                            codes.sort();
                            codes.dedup();
                            app.settings.bypass.countries = codes;
                            app.save_settings();
                            app.log("Split-tunnel country list updated.");
                        }
                    });
            });
        },
        {
            card(ui, "Domains & ranges", Tone::Info, |ui| {
                hint(
                    ui,
                    "Add a domain suffix (example.ir) or a private CIDR (203.0.113.0/24).",
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut app.edit_domain)
                            .hint_text("example.ir")
                            .font(theme::mono(12.0))
                            .desired_width(180.0),
                    );
                    if widgets::action(ui, "add domain", false, true).clicked() {
                        let raw = app.edit_domain.trim().to_owned();
                        if raw.is_empty() {
                            app.toast("Type a domain first.", Tone::Warn);
                        } else {
                            let mut policy = app.settings.bypass.clone();
                            policy.domains.push(raw);
                            match policy.validated() {
                                Ok(policy) => {
                                    app.settings.bypass = policy;
                                    app.save_settings();
                                    app.edit_domain.clear();
                                    app.toast("Domain added.", Tone::Ok);
                                }
                                Err(error) => app.toast(error.to_string(), Tone::Alert),
                            }
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut app.edit_cidr)
                            .hint_text("203.0.113.0/24")
                            .font(theme::mono(12.0))
                            .desired_width(180.0),
                    );
                    if widgets::action(ui, "add range", false, true).clicked() {
                        let raw = app.edit_cidr.trim().to_owned();
                        if raw.is_empty() {
                            app.toast("Type a CIDR range first.", Tone::Warn);
                        } else {
                            let mut policy = app.settings.bypass.clone();
                            policy.cidrs.push(raw);
                            match policy.validated() {
                                Ok(policy) => {
                                    app.settings.bypass = policy;
                                    app.save_settings();
                                    app.edit_cidr.clear();
                                    app.toast("Range added.", Tone::Ok);
                                }
                                Err(error) => app.toast(error.to_string(), Tone::Alert),
                            }
                        }
                    }
                });

                ui.add_space(10.0);
                let mut removals: Vec<(bool, String)> = Vec::new();
                let bypass = app.settings.bypass.clone();
                for domain in &bypass.domains {
                    row(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(domain)
                                    .font(theme::mono(12.0))
                                    .color(theme::TEXT),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if widgets::action(ui, "remove", false, true).clicked() {
                                    removals.push((false, domain.clone()));
                                }
                            });
                        });
                    });
                    ui.add_space(4.0);
                }
                for cidr in &bypass.cidrs {
                    row(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(cidr)
                                    .font(theme::mono(12.0))
                                    .color(theme::TEXT),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if widgets::action(ui, "remove", false, true).clicked() {
                                    removals.push((true, cidr.clone()));
                                }
                            });
                        });
                    });
                    ui.add_space(4.0);
                }
                if !removals.is_empty() {
                    for (is_cidr, rule) in removals {
                        if is_cidr {
                            app.settings.bypass.cidrs.retain(|c| c != &rule);
                        } else {
                            app.settings.bypass.domains.retain(|c| c != &rule);
                        }
                    }
                    app.save_settings();
                }
                if bypass.domains.is_empty() && bypass.cidrs.is_empty() {
                    hint(ui, "No domains or ranges yet.");
                }
            });
        }
    );

    ui.add_space(12.0);
    card(ui, "Test the policy", Tone::Muted, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.edit_preview_host)
                    .hint_text("a host to test, e.g. digikala.ir")
                    .font(theme::mono(12.0))
                    .desired_width(280.0),
            );
            if widgets::action(ui, "check route", true, true).clicked() {
                app.start_route_preview();
            }
        });
        ui.add_space(8.0);
        match &app.route_preview {
            Some(decision) => {
                let tone = match decision.route {
                    aegis_core::Route::Tunnel => Tone::Ok,
                    aegis_core::Route::Direct => Tone::Warn,
                };
                ui.horizontal(|ui| {
                    widgets::chip(ui, tone, decision.route.label());
                    ui.label(
                        egui::RichText::new(match decision.reason.as_str() {
                            "country_tld" => "matched a bypassed country",
                            "bypass_domain" => "matched a bypassed domain",
                            "bypass_cidr" => "matched a bypassed range",
                            "allow_rule" => "forced onto the tunnel",
                            "private" => "private / local address — always direct",
                            _ => "default rule",
                        })
                        .font(theme::mono(11.0))
                        .color(theme::text_dim()),
                    );
                });
            }
            None => hint(ui, "Type a host and check where it would go."),
        }
    });
}

// ---------------------------------------------------------------------- apps

/// Per-application scopes: launch an app so its whole process family is tunnelled.
pub fn apps(app: &mut AegisApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Application Scopes")
                .font(theme::display(28.0))
                .color(theme::TEXT),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::action(ui, "scan processes", false, crate::procscan::supported()).clicked()
            {
                app.start_scan_families();
            }
        });
    });
    ui.label(
        egui::RichText::new(
            "Tunnel one app and everything it spawns — renderers, helpers, crash handlers — as a family.",
        )
        .font(theme::mono(11.5))
        .color(theme::text_dim()),
    );
    ui.add_space(12.0);

    if !app.settings.allow_network {
        widgets::banner(
            ui,
            Tone::Warn,
            "Network checks are off",
            "Launching an app through your proxy needs network egress permission. Nothing else on this screen can run until you grant it.",
        );
        ui.add_space(6.0);
        if widgets::action(ui, "open settings to grant", true, true).clicked() {
            app.goto(Screen::Settings);
        }
        ui.add_space(12.0);
    }

    two_col!(
        ui,
        {
            card(ui, "Launch through proxy", Tone::Info, |ui| {
                theme::eyebrow(ui, "give an app its own path");
                ui.add_space(6.0);
                field(ui, "executable path", &mut app.edit_app_path, 360.0, false);
                ui.add_space(6.0);
                field(
                    ui,
                    "arguments (optional)",
                    &mut app.edit_app_args,
                    360.0,
                    false,
                );
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(format!(
                        "Started with ALL_PROXY={} and NO_PROXY for the LAN and your split-tunnel rules.",
                        app.settings.proxy.uri()
                    ))
                    .font(theme::mono(10.0))
                    .color(theme::text_faint()),
                );
                ui.add_space(10.0);
                if widgets::action(ui, "launch with proxy", true, true).clicked() {
                    let exe = app.edit_app_path.trim().to_owned();
                    if exe.is_empty() {
                        app.toast(
                            "Enter an absolute executable path, or pick a detected family.",
                            Tone::Warn,
                        );
                    } else {
                        let label = std::path::Path::new(&exe)
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| exe.clone());
                        app.start_launch_app(exe, label);
                    }
                }
                ui.add_space(6.0);
                hint(ui, "Children inherit the environment, so the whole family follows the proxy. Apps that ignore it need packet-level scoping — a documented roadmap item.");
            });
        },
        {
            card(ui, "Active scopes", Tone::Ok, |ui| {
                if app.launched.is_empty() {
                    ui.label(
                        egui::RichText::new("Nothing launched yet.")
                            .font(theme::display(18.0))
                            .color(theme::TEXT),
                    );
                    hint(ui, "Launch an app here to route it and its whole family.");
                } else {
                    let mut release: Option<u32> = None;
                    for launched in &app.launched {
                        let elapsed = launched.at.elapsed().as_secs();
                        row(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(&launched.name)
                                            .font(theme::display(16.0))
                                            .color(theme::TEXT),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "pid {} · {} · {}s",
                                            launched.pid, launched.proxy, elapsed
                                        ))
                                        .font(theme::mono(10.0))
                                        .color(theme::text_faint()),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if widgets::action(ui, "release", false, true).clicked() {
                                        release = Some(launched.pid);
                                    }
                                    widgets::chip(ui, Tone::Ok, "tunnelled");
                                });
                            });
                        });
                        ui.add_space(6.0);
                    }
                    if let Some(pid) = release {
                        app.release_launched(pid);
                    }
                    hint(ui, "Release stops the process tree Aegis started.");
                }
            });
        }
    );

    ui.add_space(12.0);
    card(ui, "Detected process families", Tone::Muted, |ui| {
        ui.horizontal(|ui| {
            if widgets::action(ui, "rescan", false, crate::procscan::supported()).clicked() {
                app.start_scan_families();
            }
            if let Some(at) = app.families_scanned_at {
                ui.label(
                    egui::RichText::new(format!(
                        "{} families · scanned {}s ago",
                        app.families.len(),
                        at.elapsed().as_secs()
                    ))
                    .font(theme::mono(10.0))
                    .color(theme::text_faint()),
                );
            }
        });
        ui.add_space(6.0);
        if !crate::procscan::supported() {
            hint(ui, crate::procscan::supported_note());
            return;
        }
        if app.families.is_empty() {
            hint(
                ui,
                "Nothing scanned yet — press RESCAN to detect installed apps.",
            );
            return;
        }
        let mut launch: Option<(String, String)> = None;
        for family in &app.families {
            row(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(&family.name)
                                .font(theme::display(16.0))
                                .color(theme::TEXT),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "{} processes · {} MB · {}",
                                family.count(),
                                family.total_mb(),
                                family.launch_exe.as_deref().unwrap_or("no path")
                            ))
                            .font(theme::mono(10.0))
                            .color(theme::text_faint()),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let can_launch = family.launch_exe.is_some();
                        if widgets::action(ui, "launch", false, can_launch).clicked() {
                            if let Some(exe) = &family.launch_exe {
                                launch = Some((exe.clone(), family.name.clone()));
                            }
                        }
                        widgets::chip(ui, Tone::Muted, &format!("{} procs", family.count()));
                    });
                });
            });
            ui.add_space(6.0);
        }
        if let Some((exe, label)) = launch {
            app.start_launch_app(exe, label);
        }
    });
}

// ------------------------------------------------------------------ identity

/// Clock & identity alignment.
pub fn identity(app: &mut AegisApp, ui: &mut egui::Ui) {
    header(
        ui,
        "Clock & Identity",
        "Timezones and clock skew are fingerprints. Make them agree with your exit.",
    );

    two_col!(
        ui,
        {
            card(ui, "Alignment", Tone::Info, |ui| {
                let region = app.region();
                let alignment = clock_alignment(&region);
                ui.horizontal(|ui| {
                    theme::eyebrow(ui, "exit region");
                    egui::ComboBox::from_id_salt("region")
                        .selected_text(format!(
                            "{} · {}",
                            app.settings.target_region.to_uppercase(),
                            region.city
                        ))
                        .show_ui(ui, |ui| {
                            for candidate in aegis_core::regions::all() {
                                ui.selectable_value(
                                    &mut app.settings.target_region,
                                    candidate.code.clone(),
                                    format!(
                                        "{} · {} · {}",
                                        candidate.code.to_uppercase(),
                                        candidate.city,
                                        candidate.timezone
                                    ),
                                );
                            }
                        });
                });
                ui.add_space(8.0);
                widgets::metric(
                    ui,
                    "system utc offset",
                    &format!("{} min", alignment.local_offset_minutes),
                    theme::TEXT,
                );
                ui.add_space(6.0);
                widgets::metric(
                    ui,
                    "target utc offset",
                    &format!("{} min", alignment.target_offset_minutes),
                    theme::VIOLET_HI,
                );
                ui.add_space(6.0);
                widgets::metric(
                    ui,
                    "delta",
                    &format!("{} min", alignment.offset_delta_minutes),
                    if alignment.aligned {
                        theme::SAFE
                    } else {
                        theme::WARN
                    },
                );
                ui.add_space(8.0);
                if alignment.aligned {
                    widgets::chip(ui, Tone::Ok, "aligned");
                } else {
                    widgets::chip(ui, Tone::Warn, "mismatch");
                }
                ui.add_space(8.0);
                if widgets::action(ui, "save", false, true).clicked() {
                    app.save_settings();
                    app.toast("Region saved.", Tone::Info);
                }
            });
        },
        {
            card(ui, "Apply on Linux", Tone::Muted, |ui| {
                ui.label(egui::RichText::new("Changing the system clock/timezone needs privilege, so Aegis shows you the exact command instead of silently escalating:").font(theme::mono(10.5)).color(theme::text_dim()));
                ui.add_space(8.0);
                let cmd = format!("sudo timedatectl set-timezone {}", app.region().timezone);
                ui.label(
                    egui::RichText::new(cmd)
                        .font(theme::mono(12.0))
                        .color(theme::SAFE),
                );
                ui.add_space(8.0);
                hint(
                    ui,
                    "Clock drift is measured precisely (SNTP) on the Verify screen.",
                );
                ui.add_space(10.0);
                widgets::data_row(
                    ui,
                    "clock drift",
                    &match app
                        .report
                        .as_ref()
                        .and_then(|r| r.checks.iter().find(|c| c.id == "clock"))
                    {
                        Some(c) => c.value.clone(),
                        None => "run a check".to_owned(),
                    },
                    Tone::Info,
                );
            });
        }
    );
}

// -------------------------------------------------------------------- verify

/// The plain-language "detected VPN / proxy" panel with a one-tap adopt.
///
/// Shown on Home and Verify so the action is never buried in Settings.
fn smart_mode_card(app: &mut AegisApp, ui: &mut egui::Ui) {
    card(ui, "Existing VPN or proxy", Tone::Info, |ui| {
        match app.detected.clone() {
            Some(detected) => {
                let tone = match detected.mode {
                    aegis_core::EnvironmentMode::Direct => Tone::Muted,
                    aegis_core::EnvironmentMode::Ambiguous => Tone::Warn,
                    _ => Tone::Ok,
                };
                // Say plainly which world we are in: "no VPN", "VPN active", "VPN + proxy".
                ui.horizontal(|ui| {
                    widgets::chip(ui, tone, detected.mode.label());
                    widgets::chip(ui, Tone::Info, detected.kind.label());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::action(ui, "detect again", false, true).clicked() {
                            app.start_detect();
                        }
                    });
                });
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(&detected.summary)
                        .font(theme::mono(11.5))
                        .color(theme::TEXT),
                );
                // Every provider found, not just the winner: this is what answers
                // "which VPN is on right now?".
                if !detected.providers.is_empty() {
                    ui.add_space(8.0);
                    theme::eyebrow(ui, "found on this machine");
                    for provider in detected.providers.iter().take(6) {
                        ui.horizontal(|ui| {
                            widgets::chip(
                                ui,
                                match provider.kind {
                                    aegis_core::VpnKind::TunVpn => Tone::Ok,
                                    aegis_core::VpnKind::LocalProxy => Tone::Info,
                                    aegis_core::VpnKind::VpnApp => Tone::Warn,
                                    _ => Tone::Muted,
                                },
                                provider.kind.label(),
                            );
                            ui.label(
                                egui::RichText::new(&provider.name)
                                    .font(theme::mono(11.5))
                                    .color(theme::TEXT),
                            );
                        });
                        ui.label(
                            egui::RichText::new(&provider.evidence)
                                .font(theme::mono(10.0))
                                .color(theme::text_faint()),
                        );
                    }
                }
                for gap in detected.gaps.iter().take(3) {
                    ui.label(
                        egui::RichText::new(format!("• {gap}"))
                            .font(theme::mono(10.5))
                            .color(theme::text_faint()),
                    );
                }
                if detected.can_adopt {
                    ui.add_space(10.0);
                    if widgets::action(ui, "use this as my proxy", true, true).clicked() {
                        app.adopt_detected();
                    }
                    hint(
                        ui,
                        "Aegis verifies the exit and closes the leaks a loopback proxy leaves open; it never changes system routing by itself.",
                    );
                } else if detected.kind == aegis_core::VpnKind::LocalProxy {
                    hint(
                        ui,
                        "Set the proxy endpoint on the Connection screen to adopt it.",
                    );
                    ui.add_space(6.0);
                    if widgets::action(ui, "open connection", false, true).clicked() {
                        app.goto(Screen::Connection);
                    }
                }
            }
            None => {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Not scanned yet")
                            .font(theme::display(16.0))
                            .color(theme::TEXT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::action(ui, "look for a VPN or proxy", true, true).clicked() {
                            app.start_detect();
                        }
                    });
                });
                hint(
                    ui,
                    "If a VPN or proxy is already running on this machine, Aegis finds it and explains what it still exposes.",
                );
            }
        }
    });
}

/// The launch-time admin prompt: state the deal up front, then get out of the way.
pub fn admin_prompt(app: &mut AegisApp, ctx: &egui::Context) {
    if !app.admin_prompt_pending {
        return;
    }
    let mut open = true;
    egui::Window::new("Administrator rights")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.label(
                egui::RichText::new("To close every leak channel, Aegis needs admin rights.")
                    .font(theme::display(17.0))
                    .color(theme::TEXT),
            );
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("With admin rights it will:")
                    .font(theme::mono(11.5))
                    .color(theme::text_dim()),
            );
            for line in [
                "• Disable the IPv6 path that bypasses your tunnel.",
                "• Install a reversible fail-closed firewall ruleset while connected.",
                "• Align the system clock offset with your exit region.",
            ] {
                ui.label(
                    egui::RichText::new(line)
                        .font(theme::mono(11.0))
                        .color(theme::TEXT),
                );
            }
            ui.add_space(8.0);
            hint(
                ui,
                "Asked once, now. The password prompt comes from your desktop, never from Aegis. Everything is undone on disconnect or quit, and you can turn this off in Settings.",
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if widgets::action(ui, "grant admin rights", true, true).clicked() {
                    app.request_admin();
                    app.admin_prompt_pending = false;
                }
                if widgets::action(ui, "continue without", false, true).clicked() {
                    app.elevation = crate::state::Elevation::Denied;
                    app.admin_prompt_pending = false;
                    app.toast(
                        "Continuing without admin rights — IPv6 stays open.",
                        Tone::Warn,
                    );
                }
                if widgets::action(ui, "stop asking", false, true).clicked() {
                    app.settings.admin_mode = false;
                    app.save_settings();
                    app.admin_prompt_pending = false;
                    app.elevation = crate::state::Elevation::Denied;
                }
            });
        });
    if !open {
        app.admin_prompt_pending = false;
    }
}

/// The classic status dial + verification action, kept on Verify (secondary surface).
fn posture_panel(app: &mut AegisApp, ui: &mut egui::Ui) {
    let protection = app.protection();
    card(ui, "Status", protection.tone(), |ui| {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), 190.0),
            egui::Sense::hover(),
        );
        let painter = ui.painter();
        let center = rect.center();
        let radius = 76.0;
        painter.circle_stroke(center, radius, Stroke::new(2.0_f32, theme::line()));
        let fraction = match protection {
            Protection::Unprotected => 0.16,
            Protection::Partial => 0.55,
            Protection::Protected => 1.0,
        };
        paint::arc(
            painter,
            center,
            radius,
            -std::f32::consts::FRAC_PI_2,
            fraction * std::f32::consts::TAU,
            Stroke::new(4.0_f32, protection.color()),
        );
        paint::shield_glyph(painter, center, 66.0, theme::BRAND);
        if app.busy.is_some() {
            let time = ui.input(|i| i.time) as f32;
            paint::arc(
                painter,
                center,
                radius + 7.0,
                time * 2.6,
                1.5,
                Stroke::new(2.4_f32, theme::SAFE),
            );
            ui.ctx().request_repaint();
        }
        painter.text(
            egui::pos2(center.x, center.y + 52.0),
            egui::Align2::CENTER_CENTER,
            protection.label().to_uppercase(),
            theme::font("mono_bold", 13.0),
            protection.color(),
        );
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(app.status_line())
                .font(theme::mono(11.0))
                .color(theme::text_dim()),
        );
        ui.add_space(10.0);
        if widgets::hold_to_confirm(
            ui,
            "hold to check",
            "runs a real leak scan",
            &mut app.hold_engage,
            1.2,
            app.settings.allow_network,
            Tone::Info,
        ) {
            app.start_leak();
        }
        if !app.settings.allow_network {
            hint(ui, "Network checks are off — turn them on in Settings.");
        }
    });
}

/// Combine with an existing VPN: keep what it covers, close only what it leaves open.
pub fn complement(app: &mut AegisApp, ui: &mut egui::Ui) {
    header(
        ui,
        "Combine with your VPN",
        "Aegis does not fight a tunnel you already trust — it fills its gaps and leaves the rest alone.",
    );

    two_col!(
        ui,
        {
            card(ui, "Mode", Tone::Info, |ui| {
                let modes = [
                    (
                        crate::state::LinkMode::ProxyPort,
                        "Proxy on a port",
                        "Aegis drives traffic through its own proxy endpoint. Use this when you have no VPN, or want Aegis to own the route.",
                    ),
                    (
                        crate::state::LinkMode::Complement,
                        "Complement active VPN",
                        "Keep your VPN. Aegis only closes the channels it leaves open (IPv6, DNS, timezone) and never changes its routing.",
                    ),
                ];
                for (mode, title, desc) in modes {
                    let selected = app.link_mode == mode;
                    let resp = ui.add(egui::SelectableLabel::new(
                        selected,
                        egui::RichText::new(title).font(theme::display(16.0)),
                    ));
                    if resp.clicked() {
                        app.link_mode = mode;
                        app.toast(
                            if mode == crate::state::LinkMode::Complement {
                                "Complement mode — your VPN stays in charge."
                            } else {
                                "Proxy mode — Aegis owns the route."
                            },
                            Tone::Info,
                        );
                    }
                    ui.label(
                        egui::RichText::new(desc)
                            .font(theme::mono(10.5))
                            .color(theme::text_faint()),
                    );
                    ui.add_space(8.0);
                }
            });
        },
        {
            card(ui, "What your VPN covers", Tone::Info, |ui| {
                match app.detected.clone() {
                    Some(detected) => {
                        widgets::chip(
                            ui,
                            if detected.kind == aegis_core::VpnKind::None {
                                Tone::Muted
                            } else {
                                Tone::Ok
                            },
                            detected.kind.label(),
                        );
                        if let Some(target) = &detected.target {
                            ui.label(
                                egui::RichText::new(target)
                                    .font(theme::mono(11.0))
                                    .color(theme::text_dim()),
                            );
                        }
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(&detected.summary)
                                .font(theme::mono(11.0))
                                .color(theme::TEXT),
                        );
                        ui.add_space(6.0);
                        theme::eyebrow(ui, "gaps Aegis will close");
                        for gap in &detected.gaps {
                            ui.label(
                                egui::RichText::new(format!("• {gap}"))
                                    .font(theme::mono(10.5))
                                    .color(theme::text_dim()),
                            );
                        }
                        ui.add_space(8.0);
                        if widgets::action(ui, "re-detect", false, true).clicked() {
                            app.start_detect();
                        }
                    }
                    None => {
                        hint(ui, "No detection has run yet.");
                        ui.add_space(6.0);
                        if widgets::action(ui, "detect my VPN", true, true).clicked() {
                            app.start_detect();
                        }
                    }
                }
            });
        }
    );

    ui.add_space(12.0);

    // What actually leaks right now — measured, not guessed.
    card(ui, "Channels still open", Tone::Warn, |ui| {
        match app.report.as_ref().and_then(|r| r.posture.as_ref()) {
            Some(posture) => {
                if posture.leaks.is_empty() {
                    widgets::chip(ui, Tone::Ok, "nothing measured leaking");
                    ui.add_space(6.0);
                    hint(ui, "Every channel Aegis can measure is closed.");
                } else {
                    for leak in &posture.leaks {
                        ui.horizontal(|ui| {
                            widgets::chip(ui, Tone::Alert, leak);
                            ui.label(
                                egui::RichText::new(match leak.as_str() {
                                    "IPv6" => {
                                        "IPv6 reaches the internet directly, outside the tunnel."
                                    }
                                    "DNS" => {
                                        "The DNS resolver is the same with and without the tunnel."
                                    }
                                    _ => "This channel still exposes your real path.",
                                })
                                .font(theme::mono(10.5))
                                .color(theme::text_faint()),
                            );
                        });
                    }
                    ui.add_space(8.0);
                    hint(
                    ui,
                    "Run the check again after you close one — Aegis re-measures and re-settles the verdict.",
                );
                }
                // Identity fingerprints: exposed without leaking any packet. Shown
                // separately so a working tunnel is never called "leaking" over them, but
                // the user still knows they are visible and can close each one.
                if !posture.identity.is_empty() {
                    ui.add_space(10.0);
                    theme::eyebrow(ui, "identity fingerprints (no traffic leaks)");
                    for item in &posture.identity {
                        ui.horizontal(|ui| {
                            widgets::chip(ui, Tone::Warn, item);
                            ui.label(
                                egui::RichText::new(match item.as_str() {
                                    "timezone" => {
                                        "Your clock's UTC offset still reads as your real location."
                                    }
                                    "locale" => "Your system language still reads as your locale.",
                                    _ => "This still identifies where you are, without leaking traffic.",
                                })
                                .font(theme::mono(10.5))
                                .color(theme::text_faint()),
                            );
                        });
                    }
                    if posture.identity.iter().any(|i| i == "timezone") {
                        ui.add_space(6.0);
                        if widgets::action(ui, "align clock to exit", true, true).clicked() {
                            let offset = app.region().utc_offset_minutes;
                            match system::align_timezone(offset) {
                                Ok(msg) => {
                                    app.toast(msg.clone(), Tone::Ok);
                                    app.log(msg);
                                }
                                Err(err) => app.toast(err, Tone::Alert),
                            }
                        }
                    }
                }
                ui.add_space(8.0);
                if widgets::action(ui, "run a check", false, app.settings.allow_network).clicked() {
                    app.start_leak();
                }
            }
            None => {
                hint(
                    ui,
                    "No check yet — connect or run a check to measure the channels.",
                );
                ui.add_space(6.0);
                if widgets::action(ui, "run a check", true, app.settings.allow_network).clicked() {
                    app.start_leak();
                }
            }
        }
    });

    ui.add_space(12.0);

    card(ui, "Apply", Tone::Info, |ui| {
        ui.horizontal(|ui| {
            if widgets::action(ui, "connect in this mode", true, app.settings.allow_network)
                .clicked()
            {
                app.connect();
            }
            ui.label(
                egui::RichText::new(format!("current: {}", app.settings.proxy.uri()))
                    .font(theme::mono(11.0))
                    .color(theme::text_dim()),
            );
        });
        hint(
            ui,
            "Aegis never changes your VPN's routing. In complement mode it only closes the gaps listed above.",
        );
    });
}

/// Leak proof matrix, exit quality and the detected-tunnel panel.
pub fn verify(app: &mut AegisApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Verify")
                .font(theme::display(28.0))
                .color(theme::TEXT),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::action(ui, "copy report", false, app.report.is_some()).clicked() {
                match &app.report {
                    Some(report) => {
                        if let Ok(json) = serde_json::to_string_pretty(report) {
                            ui.ctx().copy_text(json);
                            app.toast("Report copied to clipboard.", Tone::Ok);
                        }
                    }
                    None => app.toast("Run a check first — there is no report yet.", Tone::Warn),
                }
            }
            if app.busy.is_some() {
                widgets::spinner(ui, 18.0, theme::SAFE);
                ui.label(
                    egui::RichText::new("scanning…")
                        .font(theme::mono(11.0))
                        .color(theme::SAFE),
                );
            }
        });
    });
    ui.label(
        egui::RichText::new(
            "Real probes: direct vs proxied IP, IPv6 escape, DNS resolver, SNTP drift, and exit reputation.",
        )
        .font(theme::mono(11.5))
        .color(theme::text_dim()),
    );
    ui.add_space(12.0);

    card(ui, "Home country", Tone::Alert, |ui| {
        ui.horizontal(|ui| {
            theme::eyebrow(ui, "where you physically are");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let current = app.settings.home_country.clone();
                let selected = current.as_deref().and_then(aegis_core::countries::find);
                let selected_text = selected
                    .as_ref()
                    .map(|country| format!("{} ({})", country.name, country.code))
                    .unwrap_or_else(|| "not set".to_owned());
                egui::ComboBox::from_id_salt("home_country")
                    .selected_text(selected_text)
                    .width(240.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(current.is_none(), "None — alarm disarmed")
                            .clicked()
                        {
                            app.settings.home_country = None;
                            app.home_alarm = None;
                            app.save_settings();
                            app.toast("Home-country alarm disarmed.", Tone::Info);
                        }
                        for country in aegis_core::countries::all() {
                            let chosen = current
                                .as_deref()
                                .is_some_and(|code| code.eq_ignore_ascii_case(&country.code));
                            if ui
                                .selectable_label(
                                    chosen,
                                    format!("{} ({})", country.name, country.code),
                                )
                                .clicked()
                            {
                                app.settings.home_country = Some(country.code.clone());
                                app.save_settings();
                                app.toast(
                                    format!(
                                        "Home country set to {}. Re-check to arm the alarm.",
                                        country.name
                                    ),
                                    Tone::Warn,
                                );
                            }
                        }
                    });
                let (flag_rect, _) =
                    ui.allocate_exact_size(egui::vec2(26.0, 18.0), egui::Sense::hover());
                let code = selected.as_ref().map(|c| c.code.as_str()).unwrap_or("--");
                paint::flag(ui.painter(), flag_rect, code);
            });
        });
        ui.add_space(6.0);
        hint(ui, "Any probe that still points back at this country raises its own red alarm on every screen — separate from the ordinary checks.");
    });

    ui.add_space(12.0);

    smart_mode_card(app, ui);

    ui.add_space(12.0);
    posture_panel(app, ui);

    ui.add_space(12.0);

    // Exit-node quality panel.
    card(ui, "Exit-node quality", Tone::Info, |ui| {
        match app.report.as_ref().and_then(|r| r.exit_quality.clone()) {
            Some(quality) => {
                let tone = if quality.score >= 55 {
                    Tone::Ok
                } else {
                    Tone::Warn
                };
                ui.horizontal(|ui| {
                    widgets::chip(ui, tone, quality.kind.label());
                    widgets::metric(
                        ui,
                        "trust score",
                        &format!("{}/100", quality.score),
                        tone.color(),
                    );
                    if quality.registry_mismatch {
                        widgets::chip(ui, Tone::Warn, "registry mismatch");
                    }
                });
                ui.add_space(6.0);
                for note in &quality.notes {
                    ui.label(
                        egui::RichText::new(format!("• {note}"))
                            .font(theme::mono(10.5))
                            .color(theme::text_faint()),
                    );
                }
            }
            None => {
                ui.label(
                    egui::RichText::new("No exit measured yet.")
                        .font(theme::display(18.0))
                        .color(theme::TEXT),
                );
                hint(
                    ui,
                    "Run a check to classify the exit your traffic actually uses.",
                );
            }
        }
    });

    ui.add_space(12.0);
    card(ui, "Path posture · auto-guard", Tone::Info, |ui| {
        ui.horizontal(|ui| {
            theme::eyebrow(ui, "auto-guard");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut on = app.settings.auto_guard;
                if widgets::switch(ui, &mut on, true) {
                    app.settings.auto_guard = on;
                    app.save_settings();
                    app.toast(
                        if on {
                            "Auto-guard on — Aegis checks the path automatically."
                        } else {
                            "Auto-guard off."
                        },
                        Tone::Info,
                    );
                }
            });
        });
        if app.settings.auto_guard {
            ui.horizontal(|ui| {
                theme::eyebrow(ui, "repeat");
                let labels = ["5 min", "15 min", "hour", "at launch"];
                let current = match app.settings.guard_interval {
                    aegis_core::settings::GuardInterval::FiveMinutes => 0,
                    aegis_core::settings::GuardInterval::FifteenMinutes => 1,
                    aegis_core::settings::GuardInterval::Hourly => 2,
                    aegis_core::settings::GuardInterval::Launch => 3,
                };
                if let Some(choice) = widgets::segmented(ui, &labels, current) {
                    app.settings.guard_interval = match choice {
                        0 => aegis_core::settings::GuardInterval::FiveMinutes,
                        1 => aegis_core::settings::GuardInterval::FifteenMinutes,
                        2 => aegis_core::settings::GuardInterval::Hourly,
                        _ => aegis_core::settings::GuardInterval::Launch,
                    };
                    app.save_settings();
                }
            });
        }
        hint(ui, "When on, Aegis scans on the selected schedule, reacts to the live path, and does nothing if there is nothing to fix. It never changes system routing by itself.");
        ui.add_space(8.0);
        match app
            .report
            .as_ref()
            .and_then(|report| report.posture.as_ref())
        {
            Some(posture) => {
                let tone = match posture.state {
                    aegis_core::TunnelState::Contained => Tone::Ok,
                    aegis_core::TunnelState::Partial | aegis_core::TunnelState::Leaking => {
                        Tone::Alert
                    }
                    aegis_core::TunnelState::Direct => Tone::Warn,
                    aegis_core::TunnelState::Unknown => Tone::Muted,
                };
                ui.horizontal(|ui| {
                    widgets::chip(ui, tone, &format!("{:?}", posture.state).to_lowercase());
                    if let (Some(direct), Some(exit)) = (&posture.direct_ip, &posture.exit_ip) {
                        ui.label(
                            egui::RichText::new(format!("direct {direct} → exit {exit}"))
                                .font(theme::mono(10.0))
                                .color(theme::text_faint()),
                        );
                    }
                });
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(&posture.summary)
                        .font(theme::mono(11.0))
                        .color(theme::text_dim()),
                );
                for action in &posture.actions {
                    ui.label(
                        egui::RichText::new(format!("• {} — {}", action.title, action.detail))
                            .font(theme::mono(10.0))
                            .color(theme::text_faint()),
                    );
                }
            }
            None => hint(ui, "Run a check to classify the path."),
        }
    });

    ui.add_space(12.0);
    card(ui, "Verification", Tone::Info, |ui| {
        if app.busy.is_some() {
            let label = app.busy.clone().unwrap_or_default();
            let elapsed = app
                .busy_since
                .map(|t| t.elapsed().as_secs_f32())
                .unwrap_or(0.0);
            ui.horizontal(|ui| {
                widgets::spinner(ui, 20.0, theme::SAFE);
                ui.label(
                    egui::RichText::new(format!("{label} running — {elapsed:.1}s"))
                        .font(theme::mono(12.0))
                        .color(theme::SAFE),
                );
            });
            ui.add_space(8.0);
            widgets::progress_bar(ui, -1.0, theme::SAFE, 6.0);
        } else if widgets::hold_to_confirm(
            ui,
            "hold to run a check",
            "opens real connections",
            &mut app.hold_leak,
            1.4,
            app.settings.allow_network,
            Tone::Info,
        ) {
            app.start_leak();
        }
        if !app.settings.allow_network {
            ui.add_space(8.0);
            widgets::banner(
                ui,
                Tone::Warn,
                "Network checks are off",
                "Probes need network permission. Open Settings, hold to grant, then come back here.",
            );
            ui.add_space(6.0);
            if widgets::action(ui, "open settings", true, true).clicked() {
                app.goto(Screen::Settings);
            }
        }
    });

    ui.add_space(12.0);
    card(ui, "Proof matrix", Tone::Info, |ui| {
        match app.report.clone() {
            Some(report) => {
                let tone = match report.verdict {
                    aegis_core::Verdict::Verified => Tone::Ok,
                    aegis_core::Verdict::Attention => Tone::Alert,
                    _ => Tone::Warn,
                };
                ui.horizontal(|ui| {
                    widgets::chip(ui, tone, &format!("{:?}", report.verdict));
                    ui.label(
                        egui::RichText::new(format!("generated {}", report.generated_at))
                            .font(theme::mono(10.0))
                            .color(theme::text_faint()),
                    );
                });
                ui.add_space(8.0);
                for check in &report.checks {
                    row(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(&check.label)
                                    .font(theme::display(16.0))
                                    .color(theme::TEXT),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                state_chip(ui, check.state);
                                ui.label(
                                    egui::RichText::new(&check.value)
                                        .font(theme::mono(12.0))
                                        .color(theme::VIOLET_HI),
                                );
                            });
                        });
                        ui.label(
                            egui::RichText::new(&check.detail)
                                .font(theme::mono(10.0))
                                .color(theme::text_faint()),
                        );
                    });
                    ui.add_space(6.0);
                }
            }
            None => {
                ui.label(
                    egui::RichText::new("Nothing verified yet.")
                        .font(theme::display(18.0))
                        .color(theme::TEXT),
                );
                hint(ui, "A green check appears only after a real probe runs.");
            }
        }
    });
}

// ------------------------------------------------------------------- journal

/// Audit journal.
pub fn journal(app: &mut AegisApp, ui: &mut egui::Ui) {
    header(
        ui,
        "Journal",
        "Append-only, SHA-256 hash-chained. Nothing is hidden, and edits are detectable.",
    );

    card(ui, "Chain", Tone::Info, |ui| {
        let summary = app.audit.summary();
        ui.horizontal(|ui| {
            widgets::chip(
                ui,
                if summary.chain_valid {
                    Tone::Ok
                } else {
                    Tone::Alert
                },
                if summary.chain_valid {
                    "chain intact"
                } else {
                    "chain broken"
                },
            );
            ui.label(
                egui::RichText::new(format!("{} entries", summary.count))
                    .font(theme::mono(11.0))
                    .color(theme::text_dim()),
            );
        });
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(format!("head {}", summary.head))
                .font(theme::mono(10.5))
                .color(theme::text_faint()),
        );
    });

    ui.add_space(12.0);
    card(ui, "Entries", Tone::Info, |ui| {
        for entry in app.audit_recent(200) {
            let color = match entry.severity {
                aegis_core::AuditSeverity::Verified => theme::SAFE,
                aegis_core::AuditSeverity::Alert => theme::DANGER,
                aegis_core::AuditSeverity::Notice => theme::WARN,
                aegis_core::AuditSeverity::Info => theme::text_dim(),
            };
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(&entry.at[11..19])
                        .font(theme::mono(11.0))
                        .color(theme::text_faint()),
                );
                ui.label(egui::RichText::new("•").color(color));
                ui.label(
                    egui::RichText::new(&entry.message)
                        .font(theme::mono(11.5))
                        .color(theme::text_dim()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("#{}", &entry.hash[..10]))
                            .font(theme::mono(9.5))
                            .color(theme::text_faint()),
                    );
                });
            });
        }
        if app.audit.is_empty() {
            hint(ui, "No entries yet.");
        }
    });
}

// ------------------------------------------------------------------ settings

/// Consent, smart mode, endpoints and preferences.
pub fn settings(app: &mut AegisApp, ui: &mut egui::Ui) {
    header(
        ui,
        "Settings",
        "Every permission, explicitly. Nothing opens without your hold.",
    );

    two_col!(
        ui,
        {
            card(ui, "Consent", Tone::Warn, |ui| {
                for permission in app.permissions() {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new(&permission.label)
                                    .font(theme::display(16.0))
                                    .color(theme::TEXT),
                            );
                            ui.label(
                                egui::RichText::new(&permission.description)
                                    .font(theme::mono(10.0))
                                    .color(theme::text_faint()),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if permission.id == "egress" {
                                if app.settings.allow_network {
                                    let mut on = true;
                                    if widgets::switch(ui, &mut on, true) {
                                        app.settings.allow_network = false;
                                        app.save_settings();
                                        app.audit_event(
                                            aegis_core::AuditKind::SettingsUpdated,
                                            aegis_core::AuditSeverity::Info,
                                            aegis_core::AuditActor::User,
                                            "Network egress revoked.",
                                            None,
                                            false,
                                        );
                                        app.toast("Network egress revoked.", Tone::Info);
                                    }
                                } else {
                                    widgets::chip(ui, Tone::Alert, "closed");
                                }
                            } else {
                                widgets::chip(
                                    ui,
                                    if permission.enabled {
                                        Tone::Ok
                                    } else {
                                        Tone::Muted
                                    },
                                    if permission.enabled { "on" } else { "locked" },
                                );
                            }
                        });
                    });
                    ui.add_space(8.0);
                }
                if !app.settings.allow_network {
                    ui.add_space(4.0);
                    if widgets::hold_to_confirm(
                        ui,
                        "hold to allow network checks",
                        "enables real probes",
                        &mut app.hold_grant,
                        1.4,
                        true,
                        Tone::Alert,
                    ) {
                        app.settings.allow_network = true;
                        app.save_settings();
                        app.audit_event(
                            aegis_core::AuditKind::SettingsUpdated,
                            aegis_core::AuditSeverity::Alert,
                            aegis_core::AuditActor::User,
                            "Network egress granted.",
                            None,
                            false,
                        );
                        app.toast("Network checks allowed.", Tone::Warn);
                    }
                }
            });
        },
        {
            card(ui, "Smart mode", Tone::Info, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("Detect an existing VPN or proxy")
                                .font(theme::font("inter_sb", 14.0))
                                .color(theme::TEXT),
                        );
                        hint(
                            ui,
                            "Aegis watches for a tunnel already on this machine and explains its gaps.",
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut on = app.settings.smart_mode;
                        if widgets::switch(ui, &mut on, true) {
                            app.settings.smart_mode = on;
                            app.save_settings();
                            if on {
                                app.start_detect();
                            }
                        }
                    });
                });
                ui.add_space(8.0);
                if widgets::action(ui, "detect now", false, true).clicked() {
                    app.start_detect();
                }
                ui.add_space(8.0);
                match &app.detected {
                    Some(detected) => {
                        let tone = match detected.kind {
                            aegis_core::VpnKind::None => Tone::Muted,
                            _ => Tone::Info,
                        };
                        ui.horizontal(|ui| {
                            widgets::chip(ui, tone, detected.kind.label());
                            if let Some(target) = &detected.target {
                                ui.label(
                                    egui::RichText::new(target)
                                        .font(theme::mono(11.0))
                                        .color(theme::text_dim()),
                                );
                            }
                        });
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(&detected.summary)
                                .font(theme::mono(11.0))
                                .color(theme::text_dim()),
                        );
                        for gap in &detected.gaps {
                            ui.label(
                                egui::RichText::new(format!("• {gap}"))
                                    .font(theme::mono(10.0))
                                    .color(theme::text_faint()),
                            );
                        }
                        if detected.can_adopt {
                            ui.add_space(8.0);
                            if widgets::action(ui, "adopt as my proxy", true, true).clicked() {
                                app.adopt_detected();
                            }
                        }
                    }
                    None => hint(ui, "No detection run yet."),
                }
            });
        }
    );

    ui.add_space(12.0);
    card(ui, "Leak containment", containment_tone(app), |ui| {
        ui.horizontal(|ui| {
            widgets::chip(
                ui,
                containment_tone(app),
                match app.elevation {
                    crate::state::Elevation::Granted => "admin",
                    crate::state::Elevation::Denied => "no admin",
                    crate::state::Elevation::Unknown => "not asked",
                },
            );
            widgets::chip(
                ui,
                if app.containment_active {
                    Tone::Ok
                } else {
                    Tone::Muted
                },
                if app.containment_active {
                    "ruleset active"
                } else {
                    "no ruleset"
                },
            );
            if crate::privhelper::ipv6_disabled() {
                widgets::chip(ui, Tone::Ok, "IPv6 closed");
            } else {
                widgets::chip(ui, Tone::Alert, "IPv6 open");
            }
        });
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(match app.elevation {
                crate::state::Elevation::Granted => {
                    "Aegis can close every channel it knows about: IPv6, the clock offset, and a fail-closed ruleset while connected."
                }
                crate::state::Elevation::Denied => {
                    "Without admin rights only userspace fixes apply. IPv6 and the fail-closed ruleset stay open."
                }
                crate::state::Elevation::Unknown => "Admin rights have not been requested yet.",
            })
            .font(theme::mono(11.0))
            .color(theme::text_dim()),
        );
        if let Some(error) = &app.contain_error {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(error)
                    .font(theme::mono(10.5))
                    .color(theme::DANGER),
            );
        }
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            if app.elevation != crate::state::Elevation::Granted
                && widgets::action(ui, "grant admin rights", true, true).clicked()
            {
                app.request_admin();
            }
            if app.elevation == crate::state::Elevation::Granted
                && widgets::action(ui, "close all leaks now", true, true).clicked()
            {
                app.enforce_containment();
            }
            if app.containment_active
                && widgets::action(ui, "undo everything", false, true).clicked()
            {
                app.undo_containment();
            }
        });
        ui.add_space(6.0);
        switch_row(
            ui,
            "Fail-closed ruleset while connected",
            "Drop every packet that is not on your tunnel interface (needs admin).",
            app.settings.kill_switch,
            |on| {
                app.settings.kill_switch = on;
                app.save_settings();
                if on && app.elevation == crate::state::Elevation::Granted {
                    app.enforce_containment();
                }
            },
        );
        switch_row(
            ui,
            "Ask for admin rights at launch",
            "One prompt when the app opens, so every channel can be closed from the start.",
            app.settings.admin_mode,
            |on| {
                app.settings.admin_mode = on;
                app.save_settings();
            },
        );
        // The fail-closed ruleset must let the tunnel's own encrypted transport reach its
        // server. Without the server address Aegis refuses the fail-closed IPv4 mode (a
        // drop there would cut the tunnel down) and closes IPv6 only.
        ui.add_space(8.0);
        theme::eyebrow(ui, "your VPN's server address(es)");
        let mut endpoints = app.edit_tunnel_endpoints.clone();
        ui.add(
            egui::TextEdit::singleline(&mut endpoints)
                .font(theme::mono(12.0))
                .hint_text("203.0.113.9/32, 2001:db8::1/128")
                .desired_width((ui.available_width() - 8.0).max(120.0)),
        );
        if endpoints != app.edit_tunnel_endpoints {
            app.edit_tunnel_endpoints = endpoints.clone();
            app.settings.tunnel_endpoints = endpoints
                .split(',')
                .map(str::trim)
                .filter(|part| aegis_core::contain::endpoint_is_safe(part))
                .map(str::to_owned)
                .collect();
            app.save_settings();
        }
        hint(
            ui,
            "Comma-separated. Needed for the fail-closed IPv4 ruleset to keep your VPN's own \
             transport alive. Leave empty and Aegis closes IPv6 only, rather than risk cutting \
             the tunnel.",
        );
    });

    ui.add_space(12.0);
    two_col!(
        ui,
        {
            card(ui, "Display", Tone::Muted, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Background animation")
                            .font(theme::mono(12.0))
                            .color(theme::text_dim()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        widgets::switch(ui, &mut app.animated, true);
                    });
                });
                hint(
                    ui,
                    "Turning animation off drops CPU to near idle — good on battery.",
                );
            });
        },
        {
            card(ui, "Process", Tone::Muted, |ui| {
                widgets::data_row(
                    ui,
                    "aegis memory",
                    &format!("{} MB", system::self_memory_mb()),
                    Tone::Ok,
                );
                widgets::data_row(
                    ui,
                    "system memory",
                    &format!("{} MB", system::total_memory_mb()),
                    Tone::Info,
                );
                widgets::data_row(
                    ui,
                    "cpu cores",
                    &system::cpu_cores().to_string(),
                    Tone::Info,
                );
                widgets::data_row(
                    ui,
                    "platform",
                    &format!("{} / {}", std::env::consts::OS, std::env::consts::ARCH),
                    Tone::Info,
                );
            });
        }
    );

    if app.advanced {
        ui.add_space(12.0);
        card(ui, "Modules", Tone::Muted, |ui| {
            for feature in app.feature_cards() {
                let (tone, label) = match feature.state {
                    aegis_core::FeatureState::Ready => (Tone::Ok, "ready"),
                    aegis_core::FeatureState::Preview => (Tone::Ok, "preview"),
                    aegis_core::FeatureState::Unavailable => (Tone::Muted, "unavailable"),
                    aegis_core::FeatureState::Scaffolded => (Tone::Muted, "planned"),
                };
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&feature.index)
                            .font(theme::font("mono_bold", 12.0))
                            .color(theme::VIOLET_HI),
                    );
                    ui.label(
                        egui::RichText::new(&feature.title)
                            .font(theme::display(15.0))
                            .color(theme::TEXT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        widgets::chip(ui, tone, label);
                    });
                });
                ui.label(
                    egui::RichText::new(&feature.summary)
                        .font(theme::mono(10.5))
                        .color(theme::text_faint()),
                );
                ui.add_space(6.0);
            }
        });
        ui.add_space(12.0);
        card(ui, "Probe endpoints", Tone::Muted, |ui| {
            hint(
                ui,
                "Only http(s) endpoints are accepted. Change these if a default is blocked in your region.",
            );
            ui.add_space(6.0);
            endpoint(ui, "IP ECHO", &mut app.settings.ip_echo_url);
            endpoint(ui, "IPV6 ECHO", &mut app.settings.ipv6_echo_url);
            endpoint(ui, "DNS ECHO", &mut app.settings.dns_echo_url);
            endpoint(ui, "GEO ECHO", &mut app.settings.geo_echo_url);
            endpoint(ui, "REPUTATION ECHO", &mut app.settings.reputation_echo_url);
            endpoint(ui, "RDAP ECHO", &mut app.settings.rdap_echo_url);
            endpoint(ui, "NTP SERVER", &mut app.settings.ntp_server);
            ui.add_space(6.0);
            if widgets::action(ui, "save endpoints", false, true).clicked() {
                match app.settings.clone().validated() {
                    Ok(_) => {
                        app.save_settings();
                        app.toast("Endpoints saved.", Tone::Info);
                    }
                    Err(error) => app.toast(error.to_string(), Tone::Alert),
                }
            }
        });
    } else {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Advanced settings are hidden.")
                    .font(theme::mono(11.0))
                    .color(theme::text_faint()),
            );
            if widgets::action(ui, "show advanced", false, true).clicked() {
                app.advanced = true;
            }
        });
    }

    ui.add_space(12.0);
    card(ui, "About", Tone::Info, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("NERDY PRINCE")
                    .font(theme::display(24.0))
                    .color(theme::TEXT),
            );
            ui.label(
                egui::RichText::new("AEGIS")
                    .font(theme::display(24.0))
                    .color(theme::VIOLET_HI),
            );
        });
        ui.label(egui::RichText::new("By Nerdy Prince — a local-first command center for network identity, time and app scopes. Pure-Rust shell: no web engine, no telemetry, no remote code.").font(theme::mono(11.0)).color(theme::text_dim()));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("crafted by Nerdy Prince ·")
                    .font(theme::mono(11.0))
                    .color(theme::text_faint()),
            );
            if widgets::link(ui, "GitHub", crate::brand::GITHUB_URL) {
                crate::brand::open_checked(crate::brand::GITHUB_URL);
            }
            ui.label(
                egui::RichText::new("·")
                    .font(theme::mono(11.0))
                    .color(theme::text_faint()),
            );
            if widgets::link(ui, crate::brand::X_HANDLE, crate::brand::X_URL) {
                crate::brand::open_checked(crate::brand::X_URL);
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("repository:")
                    .font(theme::mono(11.0))
                    .color(theme::text_faint()),
            );
            if widgets::link(ui, crate::brand::REPO_LABEL, crate::brand::REPO_URL) {
                crate::brand::open_checked(crate::brand::REPO_URL);
            }
        });
    });
}

fn endpoint(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(label)
                .font(theme::font("mono", 10.0))
                .color(theme::text_faint()),
        );
        ui.add(
            egui::TextEdit::singleline(value)
                .font(theme::mono(11.5))
                .desired_width(ui.available_width().min(420.0)),
        );
    });
}

// ------------------------------------------------------------------- palette

enum Act {
    Go(Screen),
    Leak,
    Reach,
    Apply,
    Revert,
    ToggleAnim,
    ToggleAdvanced,
    Grant,
    Revoke,
    ScanApps,
    Detect,
    AdoptDetected,
}

/// Command palette overlay.
pub fn palette(app: &mut AegisApp, ctx: &egui::Context) {
    if !app.palette_open {
        return;
    }
    let actions: Vec<(String, Act)> = vec![
        ("Go: Home".into(), Act::Go(Screen::Home)),
        ("Go: Connection".into(), Act::Go(Screen::Connection)),
        ("Go: Split tunnel".into(), Act::Go(Screen::SplitTunnel)),
        ("Go: Applications".into(), Act::Go(Screen::Apps)),
        ("Go: Identity".into(), Act::Go(Screen::Identity)),
        ("Go: Verify".into(), Act::Go(Screen::Verify)),
        ("Go: Journal".into(), Act::Go(Screen::Journal)),
        ("Go: Settings".into(), Act::Go(Screen::Settings)),
        ("Run a leak scan".into(), Act::Leak),
        ("Test proxy reachability".into(), Act::Reach),
        ("Detect an existing VPN / proxy".into(), Act::Detect),
        ("Adopt the detected proxy".into(), Act::AdoptDetected),
        ("Apply system proxy".into(), Act::Apply),
        ("Revert system proxy".into(), Act::Revert),
        ("Scan application families".into(), Act::ScanApps),
        ("Toggle background animation".into(), Act::ToggleAnim),
        ("Toggle advanced settings".into(), Act::ToggleAdvanced),
        ("Allow network checks".into(), Act::Grant),
        ("Revoke network checks".into(), Act::Revoke),
    ];
    let query = app.palette_query.to_lowercase();
    let filtered: Vec<&(String, Act)> = actions
        .iter()
        .filter(|(label, _)| query.is_empty() || label.to_lowercase().contains(&query))
        .collect();

    let screen = ctx.screen_rect();
    let mut close = false;
    let mut run: Option<usize> = None;
    let pal_w = (screen.width() - 48.0).clamp(320.0, 640.0);

    egui::Area::new(egui::Id::new("palette"))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::pos2(
            screen.center().x - pal_w / 2.0,
            screen.top() + 96.0,
        ))
        .show(ctx, |ui| {
            widgets::card_frame().show(ui, |ui| {
                ui.set_width(pal_w);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut app.palette_query)
                        .hint_text("Type a command — tunnel, verify, grant, detect…")
                        .font(theme::mono(14.0))
                        .desired_width(pal_w - 40.0),
                );
                response.request_focus();
                ui.add_space(8.0);
                for (index, (label, _)) in filtered.iter().enumerate() {
                    let selected = index == app.palette_index;
                    let color = if selected {
                        theme::VIOLET_HI
                    } else {
                        theme::text_dim()
                    };
                    let text = egui::RichText::new(label.as_str())
                        .font(theme::mono(12.5))
                        .color(color);
                    if ui.selectable_label(selected, text).clicked() {
                        run = Some(index);
                    }
                }
                if filtered.is_empty() {
                    hint(ui, "No matching command.");
                }
            });
        });

    let keys = ctx.input(|i| {
        (
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
        )
    });
    if keys.0 {
        app.palette_index = (app.palette_index + 1) % filtered.len().max(1);
    }
    if keys.1 {
        app.palette_index = app.palette_index.saturating_sub(1);
    }
    if keys.2 && !filtered.is_empty() {
        run = Some(app.palette_index.min(filtered.len() - 1));
    }
    if keys.3 {
        close = true;
    }

    if let Some(index) = run {
        if let Some((_, action)) = filtered.get(index) {
            match action {
                Act::Go(screen) => app.goto(*screen),
                Act::Leak => app.start_leak(),
                Act::Reach => app.start_reach(),
                Act::Detect => app.start_detect(),
                Act::AdoptDetected => app.adopt_detected(),
                Act::Apply => app.start_apply(),
                Act::Revert => app.start_revert(),
                Act::ScanApps => {
                    app.goto(Screen::Apps);
                    app.start_scan_families();
                }
                Act::ToggleAnim => app.animated = !app.animated,
                Act::ToggleAdvanced => app.advanced = !app.advanced,
                Act::Grant => {
                    app.settings.allow_network = true;
                    app.save_settings();
                    app.audit_event(
                        aegis_core::AuditKind::SettingsUpdated,
                        aegis_core::AuditSeverity::Alert,
                        aegis_core::AuditActor::User,
                        "Network egress granted.",
                        None,
                        false,
                    );
                    app.toast("Network checks allowed.", Tone::Warn);
                }
                Act::Revoke => {
                    app.settings.allow_network = false;
                    app.save_settings();
                    app.audit_event(
                        aegis_core::AuditKind::SettingsUpdated,
                        aegis_core::AuditSeverity::Info,
                        aegis_core::AuditActor::User,
                        "Network egress revoked.",
                        None,
                        false,
                    );
                    app.toast("Network checks revoked.", Tone::Info);
                }
            }
        }
        close = true;
    }
    if close {
        app.palette_open = false;
        app.palette_query.clear();
        app.palette_index = 0;
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(60));
}

/// Global keyboard shortcuts.
pub fn handle_shortcuts(app: &mut AegisApp, ctx: &egui::Context) {
    let toggle =
        ctx.input(|i| (i.modifiers.ctrl || i.modifiers.mac_cmd) && i.key_pressed(egui::Key::K));
    if toggle {
        app.palette_open = !app.palette_open;
        app.palette_query.clear();
        app.palette_index = 0;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.palette_open = false;
    }
    let _ = BypassPolicy::default();
}

fn containment_tone(app: &AegisApp) -> Tone {
    match app.elevation {
        crate::state::Elevation::Granted if app.containment_active => Tone::Ok,
        crate::state::Elevation::Granted => Tone::Warn,
        crate::state::Elevation::Denied => Tone::Alert,
        crate::state::Elevation::Unknown => Tone::Muted,
    }
}

/// A settings row with a label, a plain-language description and a toggle.
fn switch_row(
    ui: &mut egui::Ui,
    title: &str,
    description: &str,
    value: bool,
    mut on_change: impl FnMut(bool),
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .font(theme::mono(12.0))
                    .color(theme::TEXT),
            );
            ui.label(
                egui::RichText::new(description)
                    .font(theme::mono(10.5))
                    .color(theme::text_faint()),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut on = value;
            if widgets::switch(ui, &mut on, true) {
                on_change(on);
            }
        });
    });
    ui.add_space(6.0);
}
