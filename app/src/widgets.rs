//! Reusable Aegis widgets, custom-painted for a consistent glass/neon look.

use eframe::egui::{self, Color32, Margin, Response, Rounding, Sense, Stroke, Ui};

use crate::theme;

/// Semantic tone for chips and badges.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Confirmed safety (cyan).
    Ok,
    /// Warning (amber).
    Warn,
    /// Danger (red).
    Alert,
    /// Informational (violet).
    Info,
    /// Neutral.
    Muted,
}

impl Tone {
    /// The accent colour for this tone.
    pub fn color(self) -> Color32 {
        match self {
            Tone::Ok => theme::CYAN,
            Tone::Warn => theme::AMBER,
            Tone::Alert => theme::RED,
            Tone::Info => theme::VIOLET_HI,
            Tone::Muted => theme::text_faint(),
        }
    }

    /// A translucent background for this tone.
    pub fn fill(self) -> Color32 {
        let color = self.color();
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26)
    }
}

/// A glass card frame.
pub fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(theme::glass(14))
        .stroke(Stroke::new(1.0, theme::line()))
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::same(16.0))
}

/// A denser glass frame for list rows.
pub fn row_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(theme::glass(9))
        .stroke(Stroke::new(1.0, theme::line()))
        .rounding(Rounding::same(9.0))
        .inner_margin(Margin::symmetric(12.0, 9.0))
}

/// A small status chip with a coloured dot.
pub fn chip(ui: &mut Ui, tone: Tone, text: &str) -> Response {
    let font = theme::font("mono", 10.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_uppercase(), font, tone.color());
    let size = egui::vec2(galley.size().x + 30.0, 22.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    let rounding = Rounding::same(6.0);
    painter.rect_filled(rect, rounding, tone.fill());
    painter.rect_stroke(
        rect,
        rounding,
        Stroke::new(1.0, tone.color().linear_multiply(0.6)),
    );
    painter.circle_filled(
        egui::pos2(rect.left() + 12.0, rect.center().y),
        2.6,
        tone.color(),
    );
    painter.galley(
        egui::pos2(rect.left() + 21.0, rect.center().y - galley.size().y / 2.0),
        galley,
        tone.color(),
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

/// A custom switch. Returns true when toggled this frame.
pub fn switch(ui: &mut Ui, on: &mut bool, enabled: bool) -> bool {
    let desired = egui::vec2(46.0, 24.0);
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
    let painter = ui.painter();
    let rounding = Rounding::same(12.0);
    let (track, border, knob) = if *on {
        (
            Color32::from_rgba_unmultiplied(0x2a, 0xe8, 0xff, 46),
            theme::CYAN,
            theme::CYAN,
        )
    } else {
        (theme::glass(18), theme::line(), theme::text_faint())
    };
    painter.rect_filled(rect, rounding, track);
    painter.rect_stroke(rect, rounding, Stroke::new(1.0, border));
    let knob_x = if *on {
        rect.right() - 13.0
    } else {
        rect.left() + 13.0
    };
    painter.circle_filled(egui::pos2(knob_x, rect.center().y), 8.0, knob);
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
}

/// A deliberate hold-to-confirm button. Returns true on completion.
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
    let width = ui.available_width().min(420.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 60.0), Sense::click_and_drag());
    let dt = ui.input(|i| i.stable_dt).min(0.05);
    let held = enabled
        && (response.is_pointer_button_down_on()
            || (response.has_focus() && ui.input(|i| i.key_down(egui::Key::Space))));

    if held {
        state.progress = (state.progress + dt / hold_secs.max(0.2)).min(1.0);
    } else {
        state.progress = (state.progress - dt * 4.0).max(0.0);
    }

    let mut completed = false;
    if state.progress >= 1.0 {
        state.progress = 0.0;
        completed = true;
    }

    let rounding = Rounding::same(11.0);
    let painter = ui.painter();
    let base = if enabled {
        theme::glass(16)
    } else {
        theme::glass(8)
    };
    painter.rect_filled(rect, rounding, base);

    if state.progress > 0.0 {
        let fill = egui::Rect::from_min_size(
            rect.min,
            egui::vec2(rect.width() * state.progress, rect.height()),
        );
        painter.rect_filled(fill, rounding, tone.fill().linear_multiply(2.0));
    }
    if enabled && response.hovered() {
        theme::glow(painter, rect, rounding, tone.color(), 6);
    }
    let stroke = if held {
        tone.color()
    } else {
        theme::line_strong()
    };
    painter.rect_stroke(rect, rounding, Stroke::new(1.4, stroke));

    // ring glyph
    let cx = rect.left() + 30.0;
    painter.circle_stroke(
        egui::pos2(cx, rect.center().y),
        13.0,
        Stroke::new(2.0, theme::line_strong()),
    );
    if state.progress > 0.0 {
        painter.circle_filled(egui::pos2(cx, rect.center().y), 5.5, tone.color());
    }

    painter.text(
        egui::pos2(cx + 26.0, rect.center().y - 8.0),
        egui::Align2::LEFT_CENTER,
        label.to_uppercase(),
        theme::font("mono_bold", 12.5),
        if enabled {
            theme::TEXT
        } else {
            theme::text_faint()
        },
    );
    painter.text(
        egui::pos2(cx + 26.0, rect.center().y + 9.0),
        egui::Align2::LEFT_CENTER,
        if held { "HOLD…" } else { sub },
        theme::font("mono", 9.5),
        tone.color().linear_multiply(0.9),
    );

    if enabled {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.ctx().request_repaint();
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect.expand(2.0),
            Rounding::same(13.0),
            Stroke::new(1.0, theme::CYAN),
        );
    }
    completed
}

/// A primary/secondary action button.
pub fn action(ui: &mut Ui, text: &str, primary: bool, enabled: bool) -> Response {
    let font = theme::font("mono_bold", 12.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_uppercase(), font, theme::TEXT);
    let size = egui::vec2(galley.size().x + 30.0, 34.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let rounding = Rounding::same(8.0);
    let painter = ui.painter();
    let (fill, border) = if !enabled {
        (theme::glass(8), theme::line())
    } else if primary {
        (
            Color32::from_rgba_unmultiplied(0xa9, 0x70, 0xff, 60),
            theme::VIOLET_HI,
        )
    } else {
        (theme::glass(14), theme::line())
    };
    let fill = if enabled && response.hovered() {
        fill.linear_multiply(1.5)
    } else {
        fill
    };
    painter.rect_filled(rect, rounding, fill);
    if enabled && response.hovered() && primary {
        theme::glow(painter, rect, rounding, theme::VIOLET, 5);
    }
    painter.rect_stroke(rect, rounding, Stroke::new(1.0, border));
    let color = if enabled {
        theme::TEXT
    } else {
        theme::text_faint()
    };
    painter.galley(
        egui::pos2(
            rect.center().x - galley.size().x / 2.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        color,
    );
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// A left-aligned navigation entry.
pub fn nav_item(ui: &mut Ui, label: &str, glyph: &str, active: bool) -> Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 44.0), Sense::click());
    let rounding = Rounding::same(9.0);
    let painter = ui.painter();

    if active {
        painter.rect_filled(rect, rounding, theme::glass(22));
        theme::glow(painter, rect.shrink(1.0), rounding, theme::VIOLET, 5);
        painter.rect_stroke(rect, rounding, Stroke::new(1.0, theme::line_strong()));
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())),
            Rounding::same(2.0),
            theme::VIOLET,
        );
    } else if response.hovered() {
        painter.rect_filled(rect, rounding, theme::glass(16));
    }

    let accent = if active {
        theme::VIOLET_HI
    } else {
        theme::text_dim()
    };
    painter.text(
        egui::pos2(rect.left() + 16.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        glyph,
        theme::font("mono_bold", 14.0),
        accent,
    );
    painter.text(
        egui::pos2(rect.left() + 42.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label.to_uppercase(),
        theme::font("mono", 11.5),
        if active {
            theme::TEXT
        } else {
            theme::text_dim()
        },
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}
