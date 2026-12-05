//! Screens and overlays.

use eframe::egui::{self, Align, Layout, Rounding, Stroke};

use aegis_core::CheckState;

use crate::{
    paint,
    state::{card, clock_alignment, hint, AegisApp, Protection, Screen, PROXY_KINDS},
    system, theme,
    widgets::{self, Tone},
};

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
        CheckState::Simulated => "sim",
    };
    widgets::chip(ui, tone, label);
}

// ------------------------------------------------------------------- command

/// Command center.
pub fn command(app: &mut AegisApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Command Center")
                .font(theme::display(30.0))
                .color(theme::TEXT),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let uptime = app.started.elapsed().as_secs();
            ui.label(
                egui::RichText::new(format!(
                    "session {:02}:{:02}:{:02}",
                    uptime / 3600,
                    (uptime % 3600) / 60,
                    uptime % 60
                ))
                .font(theme::mono(11.0))
                .color(theme::text_faint()),
            );
        });
    });
    ui.add_space(12.0);

    ui.columns(2, |cols| {
        // Left: protection dial
        let protection = app.protection();
        card(&mut cols[0], "protection", protection.tone(), |ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 230.0), egui::Sense::hover());
            let painter = ui.painter();
            let center = rect.center();
            let radius = 88.0;
            painter.circle_stroke(center, radius, Stroke::new(2.0, theme::line()));
            painter.circle_stroke(center, radius - 10.0, Stroke::new(1.0, theme::line()));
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
                Stroke::new(3.0, protection.color()),
            );
            paint::shield_glyph(painter, center, 84.0, theme::VIOLET);
            painter.text(center + egui::vec2(0.0, -14.0), egui::Align2::CENTER_CENTER, "", theme::display(22.0), theme::TEXT);
            painter.text(
                egui::pos2(center.x, center.y + 62.0),
                egui::Align2::CENTER_CENTER,
                protection.label().to_uppercase(),
                theme::font("mono_bold", 14.0),
                protection.color(),
            );

            ui.add_space(6.0);
            let meaning = match protection {
                Protection::Unprotected => "Network is closed, or a check found a leak. Nothing is assumed safe.",
                Protection::Partial => "Network is open but nothing is verified yet. Run a proof scan.",
                Protection::Protected => "The last verification run passed. Re-run it after any change.",
            };
            ui.label(egui::RichText::new(meaning).font(theme::mono(11.0)).color(theme::text_dim()));

            ui.add_space(10.0);
            if widgets::hold_to_confirm(ui, "hold to verify", "runs a leak scan", &mut app.hold_engage, 1.4, app.settings.allow_network, Tone::Info) {
                app.start_leak();
            }
            if !app.settings.allow_network {
                hint(ui, "Network permission is off — grant it in Doors.");
            }
        });

        // Right: integrity + session
        card(&mut cols[1], "integrity", Tone::Info, |ui| {
            match app.report.clone() {
                Some(report) => {
                    for check in &report.checks {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&check.label).font(theme::mono(11.5)).color(theme::text_dim()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                state_chip(ui, check.state);
                                ui.label(egui::RichText::new(&check.value).font(theme::mono(11.0)).color(theme::TEXT));
                            });
                        });
                        ui.add_space(2.0);
                    }
                    ui.add_space(6.0);
                    widgets::chip(ui, Tone::Muted, &format!("verdict {:?}", report.verdict));
                }
                None => {
                    ui.label(egui::RichText::new("No proof yet.").font(theme::display(20.0)).color(theme::TEXT));
                    ui.label(egui::RichText::new("The scope is dark until you run a scan. Nothing is claimed safe by default.").font(theme::mono(11.0)).color(theme::text_dim()));
                    ui.add_space(8.0);
                    if widgets::action(ui, "run leak scan", true, app.settings.allow_network).clicked() {
                        app.start_leak();
                    }
                }
            }
        });

        cols[0].add_space(12.0);
        cols[1].add_space(12.0);
        card(&mut cols[0], "exit route", Tone::Muted, |ui| {
            let region = app.region();
            widgets::metric(ui, "region", &format!("{} · {}", region.code.to_uppercase(), region.city), theme::TEXT);
            ui.add_space(6.0);
            widgets::metric(ui, "proxy", &app.settings.proxy.uri(), theme::VIOLET_HI);
            ui.add_space(6.0);
            let exit = app
                .report
                .as_ref()
                .and_then(|report| report.checks.iter().find(|check| check.id == "egress"))
                .map(|check| check.value.clone())
                .unwrap_or_else(|| "—".to_owned());
            widgets::metric(ui, "observed exit ip", &exit, theme::CYAN);
        });

        card(&mut cols[1], "modules · scaffolding", Tone::Muted, |ui| {
            for feature in app.feature_cards() {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&feature.index).font(theme::font("mono_bold", 12.0)).color(theme::VIOLET_HI));
                    ui.label(egui::RichText::new(&feature.title).font(theme::display(16.0)).color(theme::TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        widgets::chip(ui, Tone::Warn, "scaffolded");
                    });
                });
                ui.label(egui::RichText::new(&feature.summary).font(theme::mono(10.5)).color(theme::text_faint()));
                ui.add_space(4.0);
            }
        });
    });
}

// -------------------------------------------------------------------- tunnel

/// Tunnel / proxy configuration.
pub fn tunnel(app: &mut AegisApp, ui: &mut egui::Ui) {
    ui.label(
        egui::RichText::new("Tunnel")
            .font(theme::display(30.0))
            .color(theme::TEXT),
    );
    ui.label(
        egui::RichText::new("Point Aegis at the proxy you already trust, then prove it holds.")
            .font(theme::mono(11.5))
            .color(theme::text_dim()),
    );
    ui.add_space(12.0);

    ui.columns(2, |cols| {
        card(&mut cols[0], "proxy profile", Tone::Info, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("PROTOCOL").font(theme::font("mono", 10.0)).color(theme::text_faint()));
                for (kind, label) in PROXY_KINDS {
                    ui.radio_value(&mut app.settings.proxy.kind, kind, label);
                }
            });
            ui.add_space(6.0);

            field(ui, "HOST / IP", &mut app.edit_host, 240.0, false);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("PORT").font(theme::font("mono", 10.0)).color(theme::text_faint()));
                    ui.add(egui::TextEdit::singleline(&mut app.edit_port).font(theme::mono(13.0)).desired_width(90.0));
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("USERNAME").font(theme::font("mono", 10.0)).color(theme::text_faint()));
                    ui.add(egui::TextEdit::singleline(&mut app.edit_user).font(theme::mono(13.0)).desired_width(150.0));
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("PASSWORD").font(theme::font("mono", 10.0)).color(theme::text_faint()));
                    ui.add(egui::TextEdit::singleline(&mut app.edit_pass).font(theme::mono(13.0)).password(true).desired_width(200.0));
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("BYPASS LAN").font(theme::font("mono", 10.0)).color(theme::text_faint()));
                    widgets::switch(ui, &mut app.settings.proxy.bypass_local, true);
                });
            });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let _ = app.sync_proxy();
                if widgets::action(ui, "test reachability", true, app.settings.allow_network).clicked() {
                    app.start_reach();
                }
                if widgets::action(ui, "save profile", false, true).clicked() {
                    let _ = app.sync_proxy();
                    app.save_settings();
                    app.log("Proxy profile saved.");
                    app.toast("Proxy profile saved.", Tone::Info);
                }
            });
            hint(ui, "SOCKS5 or HTTP CONNECT. Credentials stay in this process; they are not written to the OS proxy.");
        });

        card(&mut cols[1], "reachability", Tone::Info, |ui| {
            match &app.reach {
                Some(result) => {
                    widgets::chip(ui, if result.ok { Tone::Ok } else { Tone::Alert }, if result.ok { "reachable" } else { "unreachable" });
                    ui.add_space(8.0);
                    widgets::metric(ui, "latency", &format!("{:.0} ms", result.latency_ms), theme::CYAN);
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(&result.detail).font(theme::mono(11.0)).color(theme::text_dim()));
                }
                None => {
                    ui.label(egui::RichText::new("Not tested.").font(theme::display(18.0)).color(theme::TEXT));
                    hint(ui, "Run a reachability test to measure the real handshake.");
                }
            }
            ui.add_space(10.0);
            let samples: Vec<f32> = app.latency.iter().cloned().collect();
            paint::sparkline(ui, &samples, theme::VIOLET);
            hint(ui, "Round-trip history (SOCKS5/CONNECT handshake).");
        });

        cols[0].add_space(12.0);
        cols[1].add_space(12.0);
        card(&mut cols[0], "system proxy", Tone::Warn, |ui| {
            ui.horizontal(|ui| {
                if app.system_proxy_applied {
                    widgets::chip(ui, Tone::Ok, "applied");
                } else {
                    widgets::chip(ui, Tone::Muted, "not applied");
                }
            });
            ui.add_space(8.0);
            ui.label(egui::RichText::new(system::platform_note()).font(theme::mono(10.5)).color(theme::text_dim()));
            ui.add_space(10.0);
            if widgets::hold_to_confirm(ui, "hold to apply system proxy", "writes OS network settings", &mut app.hold_apply, 1.4, true, Tone::Warn) {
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
            if widgets::hold_to_confirm(ui, "hold to revert", "restore your OS proxy", &mut app.hold_revert, 1.2, true, Tone::Ok) {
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

        card(&mut cols[1], "kill switch", Tone::Alert, |ui| {
            widgets::chip(ui, Tone::Alert, "not enforced");
            ui.add_space(8.0);
            ui.label(egui::RichText::new("A fail-closed kill switch needs packet filtering with root:\n• Linux: nftables rule owned by a small helper\n• Windows: WFP filter\n• macOS: Network Extension").font(theme::mono(10.5)).color(theme::text_dim()));
            ui.add_space(6.0);
            hint(ui, "Until it exists, Aegis will never claim your traffic is contained. That honesty is the point.");
        });
    });
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String, width: f32, password: bool) {
    ui.vertical(|ui| {
        ui.label(
            egui::RichText::new(label)
                .font(theme::font("mono", 10.0))
                .color(theme::text_faint()),
        );
        let mut edit = egui::TextEdit::singleline(value)
            .font(theme::mono(13.0))
            .desired_width(width);
        if password {
            edit = edit.password(true);
        }
        ui.add(edit);
    });
}

// ------------------------------------------------------------------ identity

/// Clock & identity alignment.
pub fn identity(app: &mut AegisApp, ui: &mut egui::Ui) {
    ui.label(
        egui::RichText::new("Clock & Identity")
            .font(theme::display(30.0))
            .color(theme::TEXT),
    );
    ui.label(
        egui::RichText::new(
            "Timezones and clock skew are fingerprints. Make them agree with your exit.",
        )
        .font(theme::mono(11.5))
        .color(theme::text_dim()),
    );
    ui.add_space(12.0);

    ui.columns(2, |cols| {
        card(&mut cols[0], "alignment", Tone::Info, |ui| {
            let region = app.region();
            let alignment = clock_alignment(&region);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("EXIT REGION").font(theme::font("mono", 10.0)).color(theme::text_faint()));
                egui::ComboBox::from_id_salt("region")
                    .selected_text(format!("{} · {}", app.settings.target_region.to_uppercase(), region.city))
                    .show_ui(ui, |ui| {
                        for candidate in aegis_core::regions::all() {
                            ui.selectable_value(
                                &mut app.settings.target_region,
                                candidate.code.clone(),
                                format!("{} · {} · {}", candidate.code.to_uppercase(), candidate.city, candidate.timezone),
                            );
                        }
                    });
            });
            ui.add_space(8.0);
            widgets::metric(ui, "system utc offset", &format!("{} min", alignment.local_offset_minutes), theme::TEXT);
            ui.add_space(6.0);
            widgets::metric(ui, "target utc offset", &format!("{} min", alignment.target_offset_minutes), theme::VIOLET_HI);
            ui.add_space(6.0);
            widgets::metric(ui, "delta", &format!("{} min", alignment.offset_delta_minutes), if alignment.aligned { theme::CYAN } else { theme::AMBER });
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

        card(&mut cols[1], "apply on linux", Tone::Muted, |ui| {
            ui.label(egui::RichText::new("Changing the system clock/timezone needs privilege, so Aegis shows you the exact command instead of silently escalating:").font(theme::mono(10.5)).color(theme::text_dim()));
            ui.add_space(8.0);
            let cmd = format!("sudo timedatectl set-timezone {}", app.region().timezone);
            ui.label(egui::RichText::new(cmd).font(theme::mono(12.0)).color(theme::CYAN));
            ui.add_space(8.0);
            hint(ui, "Clock drift is measured precisely (SNTP) in the Proof screen.");
            ui.add_space(10.0);
            widgets::data_row(ui, "clock drift", &match app.report.as_ref().and_then(|r| r.checks.iter().find(|c| c.id == "clock")) { Some(c) => c.value.clone(), None => "run proof".to_owned() }, Tone::Info);
        });
    });
}

// --------------------------------------------------------------------- proof

/// Leak proof matrix.
pub fn proof(app: &mut AegisApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Proof")
                .font(theme::display(30.0))
                .color(theme::TEXT),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::action(ui, "copy report", false, app.report.is_some()).clicked() {
                if let Some(report) = &app.report {
                    if let Ok(json) = serde_json::to_string_pretty(report) {
                        ui.ctx().copy_text(json);
                        app.toast("Report copied to clipboard.", Tone::Ok);
                    }
                }
            }
        });
    });
    ui.label(
        egui::RichText::new(
            "Real probes: direct vs proxied IP, IPv6 escape, DNS resolver, SNTP drift.",
        )
        .font(theme::mono(11.5))
        .color(theme::text_dim()),
    );
    ui.add_space(12.0);

    card(ui, "verification", Tone::Info, |ui| {
        if widgets::hold_to_confirm(
            ui,
            "hold to run leak scan",
            "opens real connections",
            &mut app.hold_leak,
            1.4,
            app.settings.allow_network,
            Tone::Info,
        ) {
            app.start_leak();
        }
        if !app.settings.allow_network {
            hint(ui, "Grant network egress in Doors to run probes.");
        }
    });

    ui.add_space(12.0);
    card(ui, "proof matrix", Tone::Info, |ui| {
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
                    egui::Frame::none()
                        .fill(theme::glass(8))
                        .stroke(Stroke::new(1.0, theme::line()))
                        .rounding(Rounding::same(9.0))
                        .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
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

// --------------------------------------------------------------------- audit

/// Audit journal.
pub fn audit(app: &mut AegisApp, ui: &mut egui::Ui) {
    ui.label(
        egui::RichText::new("Audit Journal")
            .font(theme::display(30.0))
            .color(theme::TEXT),
    );
    ui.label(
        egui::RichText::new("Append-only, SHA-256 hash-chained. Nothing is hidden.")
            .font(theme::mono(11.5))
            .color(theme::text_dim()),
    );
    ui.add_space(12.0);

    card(ui, "chain", Tone::Info, |ui| {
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
    card(ui, "entries", Tone::Info, |ui| {
        for entry in app.audit_recent(200) {
            let color = match entry.severity {
                aegis_core::AuditSeverity::Verified => theme::CYAN,
                aegis_core::AuditSeverity::Alert => theme::RED,
                aegis_core::AuditSeverity::Notice => theme::AMBER,
                aegis_core::AuditSeverity::Info => theme::text_dim(),
            };
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(&entry.at[11..19])
                        .font(theme::mono(11.0))
                        .color(theme::text_faint()),
                );
                ui.label(egui::RichText::new("◆").color(color));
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

// --------------------------------------------------------------------- doors

/// Consent & settings.
pub fn doors(app: &mut AegisApp, ui: &mut egui::Ui) {
    ui.label(
        egui::RichText::new("Doors")
            .font(theme::display(30.0))
            .color(theme::TEXT),
    );
    ui.label(
        egui::RichText::new("Every permission, explicitly. Nothing opens without your hold.")
            .font(theme::mono(11.5))
            .color(theme::text_dim()),
    );
    ui.add_space(12.0);

    ui.columns(2, |cols| {
        card(&mut cols[0], "consent envelope", Tone::Warn, |ui| {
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
                    "hold to grant network egress",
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
                    app.toast("Network egress granted.", Tone::Warn);
                }
            }
        });

        card(&mut cols[1], "probe endpoints", Tone::Muted, |ui| {
            endpoint(ui, "IP ECHO", &mut app.settings.ip_echo_url);
            endpoint(ui, "IPV6 ECHO", &mut app.settings.ipv6_echo_url);
            endpoint(ui, "DNS ECHO", &mut app.settings.dns_echo_url);
            endpoint(ui, "NTP SERVER", &mut app.settings.ntp_server);
            ui.add_space(6.0);
            if widgets::action(ui, "save endpoints", false, true).clicked() {
                app.save_settings();
                app.toast("Endpoints saved.", Tone::Info);
            }
        });

        cols[0].add_space(12.0);
        cols[1].add_space(12.0);
        card(&mut cols[0], "display", Tone::Muted, |ui| {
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

        card(&mut cols[1], "process", Tone::Muted, |ui| {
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
    });

    ui.add_space(12.0);
    card(ui, "about", Tone::Info, |ui| {
        ui.label(
            egui::RichText::new("Nerdy Prince Aegis")
                .font(theme::display(22.0))
                .color(theme::TEXT),
        );
        ui.label(egui::RichText::new("A local-first command center for network identity, time and app scopes. Pure-Rust shell — no web engine, no telemetry, no remote code.").font(theme::mono(11.0)).color(theme::text_dim()));
        ui.add_space(6.0);
        hint(ui, "github.com/Nerdy-Prince · x.com/Nerdy_Prince1");
    });
}

fn endpoint(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(label)
                .font(theme::font("mono", 10.0))
                .color(theme::text_faint())
                .size(10.0),
        );
        ui.add(
            egui::TextEdit::singleline(value)
                .font(theme::mono(11.5))
                .desired_width(ui.available_width().min(360.0)),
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
    Grant,
    Revoke,
}

/// Command palette overlay.
pub fn palette(app: &mut AegisApp, ctx: &egui::Context) {
    if !app.palette_open {
        return;
    }
    let actions: Vec<(String, Act)> = vec![
        ("Go: Command Center".into(), Act::Go(Screen::Command)),
        ("Go: Tunnel".into(), Act::Go(Screen::Tunnel)),
        ("Go: Identity".into(), Act::Go(Screen::Identity)),
        ("Go: Proof".into(), Act::Go(Screen::Proof)),
        ("Go: Audit".into(), Act::Go(Screen::Audit)),
        ("Go: Doors".into(), Act::Go(Screen::Doors)),
        ("Run leak scan".into(), Act::Leak),
        ("Test proxy reachability".into(), Act::Reach),
        ("Apply system proxy".into(), Act::Apply),
        ("Revert system proxy".into(), Act::Revert),
        ("Toggle background animation".into(), Act::ToggleAnim),
        ("Grant network egress".into(), Act::Grant),
        ("Revoke network egress".into(), Act::Revoke),
    ];
    let query = app.palette_query.to_lowercase();
    let filtered: Vec<&(String, Act)> = actions
        .iter()
        .filter(|(label, _)| query.is_empty() || label.to_lowercase().contains(&query))
        .collect();

    let screen = ctx.screen_rect();
    let mut close = false;
    let mut run: Option<usize> = None;

    egui::Area::new(egui::Id::new("palette"))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::pos2(screen.center().x - 320.0, screen.top() + 96.0))
        .show(ctx, |ui| {
            widgets::card_frame().show(ui, |ui| {
                ui.set_width(640.0);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut app.palette_query)
                        .hint_text("Type a command — tunnel, proof, grant, audit…")
                        .font(theme::mono(14.0))
                        .desired_width(600.0),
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
                Act::Go(screen) => app.screen = *screen,
                Act::Leak => app.start_leak(),
                Act::Reach => app.start_reach(),
                Act::Apply => app.start_apply(),
                Act::Revert => app.start_revert(),
                Act::ToggleAnim => app.animated = !app.animated,
                Act::Grant => {
                    app.settings.allow_network = true;
                    app.save_settings();
                    app.toast("Network egress granted.", Tone::Warn);
                }
                Act::Revoke => {
                    app.settings.allow_network = false;
                    app.save_settings();
                    app.toast("Network egress revoked.", Tone::Info);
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
    let _ = Protection::Partial;
}
