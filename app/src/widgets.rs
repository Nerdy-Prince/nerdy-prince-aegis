//! Reusable Aegis widgets: calm surfaces, clear hover/press, and honest states.
//!
//! The look is minimal — thin borders, soft fills, one accent. The *behaviour* is not
//! minimal: every control reports what it can do, switches animate, hold-to-confirm shows
//! real progress, and a locked control explains itself instead of silently doing nothing.

use eframe::egui::{self, Color32, Margin, Response, Rounding, Sense, Stroke, Ui};

use crate::theme;

/// Semantic tone for chips and buttons.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Confirmed safety (green).
    Ok,
    /// Warning (amber).
    Warn,
    /// Danger (red).
    Alert,
    /// Informational (brand indigo).
    Info,
    /// Neutral.
    Muted,
}

impl Tone {
    /// The accent colour for this tone.
    pub fn color(self) -> Color32 {
        match self {
            Tone::Ok => theme::SAFE,
            Tone::Warn => theme::WARN,
            Tone::Alert => theme::DANGER,
            Tone::Info => theme::BRAND_HI,
            Tone::Muted => theme::text_faint(),
        }
    }
}

/// A calm raised card.
pub fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0_f32, theme::line()))
        .rounding(Rounding::same(16.0))
        .inner_margin(Margin::same(20.0))
}

/// A denser surface for list rows.
pub fn row_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(theme::surface(22))
        .stroke(Stroke::new(1.0_f32, theme::line()))
        .rounding(Rounding::same(11.0))
        .inner_margin(Margin::symmetric(14.0, 11.0))
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        egui::lerp(a.r() as f32..=b.r() as f32, t) as u8,
        egui::lerp(a.g() as f32..=b.g() as f32, t) as u8,
        egui::lerp(a.b() as f32..=b.b() as f32, t) as u8,
        egui::lerp(a.a() as f32..=b.a() as f32, t) as u8,
    )
}

/// A small pill with a coloured dot. Warn/alert pills pulse very gently.
pub fn chip(ui: &mut Ui, tone: Tone, text: &str) -> Response {
    let font = theme::font("mono", 10.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_uppercase(), font, tone.color());
    let size = egui::vec2(galley.size().x + 30.0, 24.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let time = ui.input(|i| i.time);
    let pulse = ((time * 2.2).sin() as f32 * 0.5 + 0.5).clamp(0.0, 1.0);
    let alpha = match tone {
        Tone::Warn | Tone::Alert => 22.0 + 16.0 * pulse,
        _ => 22.0,
    };
    let painter = ui.painter();
    let rounding = Rounding::same(7.0);
    let color = tone.color();
    painter.rect_filled(
        rect,
        rounding,
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha as u8),
    );
    painter.rect_stroke(
        rect,
        rounding,
        Stroke::new(1.0_f32, color.linear_multiply(0.5)),
    );
    painter.circle_filled(egui::pos2(rect.left() + 12.0, rect.center().y), 2.6, color);
    painter.galley(
        egui::pos2(rect.left() + 21.0, rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    response
}

/// A compact label/value pair.
pub fn metric(ui: &mut Ui, label: &str, value: &str, accent: Color32) {
    ui.vertical(|ui| {
        ui.label(
            egui::RichText::new(label.to_uppercase())
                .font(theme::font("mono", 9.0))
                .color(theme::text_faint()),
        );
        ui.label(
            egui::RichText::new(value)
                .font(theme::mono(15.0))
                .color(accent),
        );
    });
}

/// A horizontal labelled row with a value on the right.
pub fn data_row(ui: &mut Ui, label: &str, value: &str, tone: Tone) {
    row_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(label)
                    .font(theme::mono(12.0))
                    .color(theme::text_dim()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(value)
                        .font(theme::mono(12.0))
                        .color(tone.color()),
                );
            });
        });
    });
}

/// A custom switch with an animated knob and hover feedback.
pub fn switch(ui: &mut Ui, on: &mut bool, enabled: bool) -> bool {
    let desired = egui::vec2(46.0, 26.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(desired, sense);
    let mut toggled = false;
    if enabled && response.clicked() {
        *on = !*on;
        toggled = true;
    }
    let t = ui.ctx().animate_bool(response.id, *on);
    let hover = ui
        .ctx()
        .animate_bool(response.id.with("h"), enabled && response.hovered());

    let painter = ui.painter();
    let rounding = Rounding::same(13.0);
    let off_track = theme::surface((26.0 + 14.0 * hover) as u8);
    let on_track = theme::SAFE.gamma_multiply(0.85);
    let track = lerp_color(
        off_track,
        Color32::from_rgba_unmultiplied(on_track.r(), on_track.g(), on_track.b(), 90),
        t,
    );
    let border = lerp_color(theme::line_strong(), theme::SAFE, t);
    painter.rect_filled(rect, rounding, track);
    painter.rect_stroke(rect, rounding, Stroke::new(1.0_f32, border));
    let knob_x = egui::lerp((rect.left() + 13.0)..=(rect.right() - 13.0), t);
    painter.circle_filled(
        egui::pos2(knob_x, rect.center().y),
        9.0,
        lerp_color(theme::text_faint(), theme::SAFE, t),
    );
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    toggled
}

/// Progress/state for a hold-to-confirm control.
#[derive(Default)]
pub struct HoldState {
    /// 0.0–1.0 fill.
    pub progress: f32,
    /// Time until which the "keep holding" hint is shown.
    pub hint_until: f64,
}

/// A deliberate hold-to-confirm button with a ring, a fill bar and a live percentage.
#[allow(clippy::too_many_arguments)]
pub fn hold_to_confirm(
    ui: &mut Ui,
    label: &str,
    sub: &str,
    state: &mut HoldState,
    hold_secs: f32,
    enabled: bool,
    tone: Tone,
) -> bool {
    let width = ui.available_width().min(460.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 64.0), Sense::click_and_drag());
    if enabled {
        response
            .clone()
            .on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    let time = ui.input(|i| i.time);
    let dt = ui.input(|i| i.stable_dt).min(0.05);
    let held = enabled
        && (response.is_pointer_button_down_on()
            || (response.has_focus() && ui.input(|i| i.key_down(egui::Key::Space))));

    if held {
        state.progress = (state.progress + dt / hold_secs.max(0.2)).min(1.0);
    } else {
        if state.progress > 0.05 {
            state.hint_until = time + 1.6;
        }
        state.progress = (state.progress - dt * 4.0).max(0.0);
    }

    let mut completed = false;
    if state.progress >= 1.0 {
        state.progress = 0.0;
        completed = true;
    }

    let hover = ui
        .ctx()
        .animate_bool(response.id.with("h"), enabled && response.hovered());
    let rounding = Rounding::same(13.0);
    let painter = ui.painter();

    let base = if !enabled {
        theme::surface(10)
    } else if held {
        Color32::from_rgba_unmultiplied(tone.color().r(), tone.color().g(), tone.color().b(), 34)
    } else {
        theme::surface((22.0 + 10.0 * hover) as u8)
    };
    painter.rect_filled(rect, rounding, base);

    if state.progress > 0.0 {
        let fill = egui::Rect::from_min_size(
            rect.min,
            egui::vec2(rect.width() * state.progress, rect.height()),
        );
        painter.rect_filled(
            fill,
            rounding,
            Color32::from_rgba_unmultiplied(
                tone.color().r(),
                tone.color().g(),
                tone.color().b(),
                60,
            ),
        );
    }
    if enabled && (response.hovered() || held) {
        theme::glow(painter, rect, rounding, tone.color(), 5);
    }
    let border = if held {
        tone.color()
    } else {
        lerp_color(theme::line_strong(), tone.color(), hover)
    };
    painter.rect_stroke(rect, rounding, Stroke::new(1.3_f32, border));

    // progress ring
    let center = egui::pos2(rect.left() + 32.0, rect.center().y);
    painter.circle_stroke(center, 14.0, Stroke::new(2.0_f32, theme::line_strong()));
    if state.progress > 0.0 {
        crate::paint::arc(
            painter,
            center,
            14.0,
            -std::f32::consts::FRAC_PI_2,
            state.progress * std::f32::consts::TAU,
            Stroke::new(2.4_f32, tone.color()),
        );
        painter.circle_filled(center, 4.5, tone.color());
    } else {
        painter.circle_filled(
            center,
            4.5,
            if enabled {
                theme::line_strong()
            } else {
                theme::line()
            },
        );
    }

    let hinting = time < state.hint_until;
    let (title, sub_color) = if held {
        (
            format!(
                "{} · {:>3}%",
                label.to_uppercase(),
                (state.progress * 100.0) as i32
            ),
            tone.color(),
        )
    } else if hinting {
        (format!("{label} — KEEP HOLDING"), theme::WARN)
    } else {
        (label.to_uppercase(), tone.color().linear_multiply(0.95))
    };
    painter.text(
        egui::pos2(center.x + 28.0, rect.center().y - 8.0),
        egui::Align2::LEFT_CENTER,
        title,
        theme::font("mono_bold", 12.5),
        if enabled {
            theme::TEXT
        } else {
            theme::text_faint()
        },
    );
    painter.text(
        egui::pos2(center.x + 28.0, rect.center().y + 10.0),
        egui::Align2::LEFT_CENTER,
        sub,
        theme::font("mono", 9.5),
        sub_color,
    );

    if response.has_focus() {
        painter.rect_stroke(
            rect.expand(2.0),
            Rounding::same(15.0),
            Stroke::new(1.0_f32, theme::BRAND_HI),
        );
    }
    if held || hinting || hover > 0.01 {
        ui.ctx().request_repaint();
    }
    completed
}

/// A primary/secondary action button with hover and press feedback.
///
/// A *locked* (`enabled == false`) button is still clickable: the click is reported so the
/// caller can explain **why** the action is gated instead of silently doing nothing.
pub fn action(ui: &mut Ui, text: &str, primary: bool, enabled: bool) -> Response {
    let font = theme::font("inter_sb", 12.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, theme::TEXT);
    let size = egui::vec2(galley.size().x + 34.0, 36.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.clone().on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::NotAllowed
    });
    let pressed = response.is_pointer_button_down_on();
    let hover = ui
        .ctx()
        .animate_bool(response.id.with("h"), response.hovered());

    if !enabled && response.clicked() {
        let now = ui.input(|i| i.time);
        ui.ctx()
            .data_mut(|d| d.insert_temp(response.id.with("shake"), now));
    }
    let shake_at = ui
        .ctx()
        .data_mut(|d| d.get_temp::<f64>(response.id.with("shake")))
        .unwrap_or(f64::NEG_INFINITY);
    let now = ui.input(|i| i.time);
    let shake_t = ((now - shake_at) / 0.4).clamp(0.0, 1.0);
    let shake = if shake_t < 1.0 && !enabled {
        ((now * 60.0).sin() as f32) * (1.0 - shake_t as f32) * 3.0
    } else {
        0.0
    };
    if shake != 0.0 {
        ui.ctx().request_repaint();
    }

    let rounding = Rounding::same(10.0);
    let painter = ui.painter();
    let (fill, border) = if !enabled {
        (
            theme::surface((10.0 + 10.0 * hover) as u8),
            lerp_color(theme::line(), theme::WARN, hover * 0.5),
        )
    } else if primary {
        (
            Color32::from_rgba_unmultiplied(0x73, 0x7b, 0xf6, (150.0 + 70.0 * hover) as u8),
            theme::BRAND_HI,
        )
    } else {
        (
            theme::surface((26.0 + 16.0 * hover) as u8),
            lerp_color(theme::line(), theme::line_strong(), hover),
        )
    };
    let offset = if pressed && enabled { 1.0 } else { 0.0 };
    let draw_rect = rect.translate(egui::vec2(shake, offset));
    painter.rect_filled(draw_rect, rounding, fill);
    if (response.hovered() || pressed) && primary && enabled {
        theme::glow(painter, draw_rect, rounding, theme::BRAND, 4);
    }
    painter.rect_stroke(
        draw_rect,
        rounding,
        Stroke::new(if pressed { 1.5 } else { 1.0_f32 }, border),
    );

    let text_color = if !enabled {
        theme::text_faint()
    } else if pressed {
        theme::BRAND_HI
    } else {
        theme::TEXT
    };
    if !enabled {
        // A small padlock so a locked control is obviously locked.
        let (bx, by) = (draw_rect.left() + 12.0, draw_rect.center().y - 3.0);
        painter.rect_filled(
            egui::Rect::from_min_size(egui::pos2(bx, by + 3.0), egui::vec2(7.0, 6.0)),
            Rounding::same(1.0),
            theme::WARN,
        );
        crate::paint::arc(
            painter,
            egui::pos2(bx + 3.5, by + 3.5),
            2.6,
            std::f32::consts::PI,
            std::f32::consts::PI,
            Stroke::new(1.2_f32, theme::WARN),
        );
    }
    painter.galley(
        egui::pos2(
            draw_rect.center().x - galley.size().x / 2.0 + if enabled { 0.0 } else { 5.0 },
            draw_rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        text_color,
    );
    if hover > 0.01 || pressed {
        ui.ctx().request_repaint();
    }
    response
}

/// A row of mutually exclusive text buttons (a compact tab / segmented control).
///
/// Returns the newly selected index when the user clicks a different one.
pub fn segmented(ui: &mut Ui, labels: &[&str], selected: usize) -> Option<usize> {
    let mut chosen = None;
    ui.horizontal(|ui| {
        for (index, label) in labels.iter().enumerate() {
            let active = index == selected;
            let font = theme::font("inter_m", 12.0);
            let galley = ui
                .painter()
                .layout_no_wrap((*label).to_owned(), font, theme::TEXT);
            let size = egui::vec2(galley.size().x + 26.0, 30.0);
            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
            response
                .clone()
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let hover = ui
                .ctx()
                .animate_bool(response.id.with("h"), response.hovered());
            let sel = ui.ctx().animate_bool(response.id.with("s"), active);
            let painter = ui.painter();
            let rounding = Rounding::same(9.0);
            let fill = lerp_color(
                theme::surface((if active { 46.0 } else { 12.0 + 10.0 * hover }) as u8),
                theme::surface(70),
                sel,
            );
            painter.rect_filled(rect, rounding, fill);
            painter.rect_stroke(
                rect,
                rounding,
                Stroke::new(
                    1.0_f32,
                    lerp_color(theme::line(), theme::line_strong(), sel.max(hover * 0.6)),
                ),
            );
            let color = lerp_color(theme::text_dim(), theme::TEXT, sel.max(hover * 0.5));
            painter.galley(
                egui::pos2(
                    rect.center().x - galley.size().x / 2.0,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                color,
            );
            if response.clicked() && !active {
                chosen = Some(index);
            }
            ui.add_space(2.0);
        }
    });
    chosen
}

/// An indeterminate/rotating spinner. Always requests a repaint while visible.
pub fn spinner(ui: &mut Ui, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    let time = ui.input(|i| i.time) as f32;
    let painter = ui.painter();
    painter.circle_stroke(
        rect.center(),
        size * 0.38,
        Stroke::new(1.4_f32, theme::line_strong()),
    );
    crate::paint::arc(
        painter,
        rect.center(),
        size * 0.38,
        time * 3.4,
        2.2,
        Stroke::new(2.0_f32, color),
    );
    ui.ctx().request_repaint();
}

/// A progress bar. Pass a value < 0.0 for an indeterminate sweeping bar.
pub fn progress_bar(ui: &mut Ui, fraction: f32, color: Color32, height: f32) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::hover());
    let painter = ui.painter();
    let rounding = Rounding::same(height / 2.0);
    painter.rect_filled(rect, rounding, theme::surface(26));
    let time = ui.input(|i| i.time) as f32;
    let (start, span) = if fraction < 0.0 {
        let phase = (time * 0.6).fract();
        (phase * 1.6 - 0.3, 0.34)
    } else {
        (0.0, fraction.clamp(0.0, 1.0))
    };
    let min_x = rect.left() + rect.width() * start.clamp(0.0, 1.0);
    let max_x = (rect.left() + rect.width() * (start + span).clamp(0.0, 1.0)).max(min_x + 6.0);
    let bar = egui::Rect::from_min_max(
        egui::pos2(min_x.min(rect.right()), rect.top() + 1.0),
        egui::pos2(max_x.min(rect.right()), rect.bottom() - 1.0),
    );
    painter.rect_filled(bar, rounding, color);
    if fraction < 0.0 || fraction < 1.0 {
        ui.ctx().request_repaint();
    }
}

/// A full-width alert banner with a title and body.
pub fn banner(ui: &mut Ui, tone: Tone, title: &str, body: &str) {
    let color = tone.color();
    egui::Frame::none()
        .fill(Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            18,
        ))
        .stroke(Stroke::new(1.0_f32, color.linear_multiply(0.6)))
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::symmetric(16.0, 13.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.painter().circle_filled(
                        egui::pos2(ui.cursor().left() + 5.0, ui.cursor().center().y),
                        4.0,
                        color,
                    );
                    ui.add_space(14.0);
                    ui.label(
                        egui::RichText::new(title.to_uppercase())
                            .font(theme::font("mono_bold", 12.5))
                            .color(color),
                    );
                });
                if !body.is_empty() {
                    ui.add_space(3.0);
                    ui.label(
                        egui::RichText::new(body)
                            .font(theme::mono(11.0))
                            .color(theme::text_dim()),
                    );
                }
            });
        });
}

/// A quiet, clickable link label. Returns `true` when clicked.
///
/// Only `http(s)` targets are honoured by the caller; call [`crate::brand::open`].
pub fn link(ui: &mut Ui, text: &str, url: &str) -> bool {
    let font = theme::font("mono", 11.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, theme::TEXT);
    let size = galley.size();
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response
        .clone()
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let hover = ui
        .ctx()
        .animate_bool(response.id.with("h"), response.hovered());
    let painter = ui.painter();
    let color = lerp_color(theme::BRAND_HI, theme::TEXT, hover);
    painter.galley(rect.min, galley, color);
    let underline = egui::Rect::from_min_max(
        egui::pos2(rect.left(), rect.bottom() - 1.0),
        egui::pos2(rect.right(), rect.bottom()),
    );
    painter.rect_filled(
        underline,
        Rounding::same(0.5_f32),
        color.linear_multiply(0.5 + hover * 0.5),
    );
    if hover > 0.01 {
        ui.ctx().request_repaint();
    }
    response.on_hover_text(url).clicked()
}

/// A left-aligned navigation entry with animated hover/active states.
pub fn nav_item(ui: &mut Ui, label: &str, glyph: &str, active: bool) -> Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 42.0), Sense::click());
    response
        .clone()
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let hover = ui
        .ctx()
        .animate_bool(response.id.with("h"), response.hovered());
    let sel = ui.ctx().animate_bool(response.id.with("s"), active);
    let rounding = Rounding::same(10.0);
    let painter = ui.painter();

    let fill_alpha = (12.0 + 12.0 * hover).max(40.0 * sel);
    if fill_alpha > 0.5 {
        painter.rect_filled(rect, rounding, theme::surface(fill_alpha as u8));
    }
    if sel > 0.01 {
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())),
            Rounding::same(2.0),
            theme::BRAND,
        );
    }
    painter.rect_stroke(
        rect,
        rounding,
        Stroke::new(
            1.0_f32,
            lerp_color(theme::line(), theme::line_strong(), sel.max(hover * 0.6)),
        ),
    );

    let accent = lerp_color(theme::text_dim(), theme::BRAND_HI, sel);
    painter.text(
        egui::pos2(rect.left() + 16.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        glyph,
        theme::font("mono_bold", 13.0),
        accent,
    );
    painter.text(
        egui::pos2(rect.left() + 42.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        theme::font("inter_m", 13.0),
        lerp_color(theme::text_dim(), theme::TEXT, sel),
    );
    if hover > 0.01 {
        ui.ctx().request_repaint();
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{CentralPanel, Event, PointerButton, RawInput, Rect, Vec2};

    fn press(pos: egui::Pos2, pressed: bool, time: f64) -> RawInput {
        RawInput {
            time: Some(time),
            events: vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn action_button_click_is_detected() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut rect = Rect::NOTHING;
        let _ = ctx.run(RawInput::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                rect = action(ui, "go", true, true).rect;
            });
        });
        let mut clicked = false;
        let _ = ctx.run(press(rect.center(), true, 0.0), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                let _ = action(ui, "go", true, true);
            });
        });
        let _ = ctx.run(press(rect.center(), false, 0.1), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                if action(ui, "go", true, true).clicked() {
                    clicked = true;
                }
            });
        });
        assert!(clicked, "action() click was not detected");
    }

    #[test]
    fn switch_click_toggles() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut rect = Rect::NOTHING;
        let mut on = false;
        let _ = ctx.run(RawInput::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                rect = Rect::from_min_size(ui.next_widget_position(), Vec2::new(46.0, 26.0));
                let _ = switch(ui, &mut on, true);
            });
        });
        let _ = ctx.run(press(rect.center(), true, 0.0), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                let _ = switch(ui, &mut on, true);
            });
        });
        let _ = ctx.run(press(rect.center(), false, 0.1), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                let _ = switch(ui, &mut on, true);
            });
        });
        assert!(on, "switch() click did not toggle");
    }

    #[test]
    fn hold_completes_while_pressed() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut state = HoldState::default();
        let mut rect = Rect::NOTHING;
        let _ = ctx.run(RawInput::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                let width = ui.available_width().min(460.0);
                rect = Rect::from_min_size(ui.next_widget_position(), Vec2::new(width, 64.0));
                let _ = hold_to_confirm(ui, "hold", "sub", &mut state, 1.0, true, Tone::Info);
            });
        });
        let _ = ctx.run(press(rect.center(), true, 0.0), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                let _ = hold_to_confirm(ui, "hold", "sub", &mut state, 1.0, true, Tone::Info);
            });
        });
        let mut completed = false;
        for step in 1..=90 {
            let input = RawInput {
                time: Some(step as f64 * 0.02),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    if hold_to_confirm(ui, "hold", "sub", &mut state, 1.0, true, Tone::Info) {
                        completed = true;
                    }
                });
            });
            if completed {
                break;
            }
        }
        assert!(completed, "hold_to_confirm() never completed while held");
    }

    #[test]
    fn segmented_reports_a_new_selection() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut second_rect = Rect::NOTHING;
        let _ = ctx.run(RawInput::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                let start = ui.next_widget_position();
                let _ = segmented(ui, &["one", "two"], 0);
                second_rect =
                    Rect::from_min_size(start + Vec2::new(80.0, 2.0), Vec2::new(40.0, 26.0));
            });
        });
        let mut chosen = None;
        let _ = ctx.run(press(second_rect.center(), true, 0.0), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                let _ = segmented(ui, &["one", "two"], 0);
            });
        });
        let _ = ctx.run(press(second_rect.center(), false, 0.1), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                chosen = segmented(ui, &["one", "two"], 0);
            });
        });
        assert_eq!(chosen, Some(1), "segmented() did not report a new index");
    }
}
