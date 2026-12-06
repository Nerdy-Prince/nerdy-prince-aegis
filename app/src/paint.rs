//! Custom painting: background, glyphs, and small charts.

use eframe::egui::{self, Color32, Pos2, Rounding, Stroke};

use crate::theme;

/// Paint the app background (gradient, glows, grid) on the background layer.
pub fn background(ctx: &egui::Context) {
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    painter.add(theme::vertical_gradient(rect, theme::BG1, theme::BG0));

    radial_glow(
        &painter,
        egui::pos2(
            rect.left() + rect.width() * 0.16,
            rect.top() + rect.height() * 0.04,
        ),
        rect.width() * 0.55,
        theme::VIOLET,
        26,
    );
    radial_glow(
        &painter,
        egui::pos2(
            rect.left() + rect.width() * 0.98,
            rect.top() + rect.height() * 1.02,
        ),
        rect.width() * 0.55,
        theme::MAGENTA,
        14,
    );

    let stroke = Stroke::new(
        1.0_f32,
        Color32::from_rgba_unmultiplied(0xa9, 0x70, 0xff, 9),
    );
    let step = 62.0_f32;
    let mut x = rect.left();
    while x < rect.right() {
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            stroke,
        );
        x += step;
    }
    let mut y = rect.top();
    while y < rect.bottom() {
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            stroke,
        );
        y += step;
    }
}

/// A smooth radial glow drawn as a triangle fan (GPU-interpolated, no banding).
fn radial_glow(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32, alpha: u8) {
    let segments = 72_usize;
    let inner = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
    let outer = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 0);
    let mut mesh = egui::epaint::Mesh::default();
    mesh.colored_vertex(center, inner);
    for index in 0..=segments {
        let angle = index as f32 / segments as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(
            egui::pos2(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            ),
            outer,
        );
    }
    for index in 1..=segments {
        mesh.add_triangle(0, index as u32, (index + 1) as u32);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Draw the Aegis shield glyph (hexagon + inner chevron).
pub fn shield_glyph(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let r = size / 2.0;
    let mut points = Vec::with_capacity(6);
    for i in 0..6 {
        let angle = std::f32::consts::PI / 6.0 + i as f32 * std::f32::consts::PI / 3.0;
        points.push(egui::pos2(
            center.x + r * angle.cos(),
            center.y + r * angle.sin(),
        ));
    }
    for i in 0..6 {
        painter.line_segment(
            [points[i], points[(i + 1) % 6]],
            Stroke::new(1.4_f32, color),
        );
    }
    let inner = r * 0.62;
    painter.line_segment(
        [
            egui::pos2(center.x - inner * 0.7, center.y + inner * 0.35),
            egui::pos2(center.x, center.y - inner * 0.8),
        ],
        Stroke::new(1.7_f32, theme::VIOLET_HI),
    );
    painter.line_segment(
        [
            egui::pos2(center.x, center.y - inner * 0.8),
            egui::pos2(center.x + inner * 0.7, center.y + inner * 0.35),
        ],
        Stroke::new(1.7_f32, theme::VIOLET_HI),
    );
    painter.line_segment(
        [
            egui::pos2(center.x - inner * 0.45, center.y + inner * 0.12),
            egui::pos2(center.x + inner * 0.45, center.y + inner * 0.12),
        ],
        Stroke::new(1.7_f32, theme::VIOLET_HI),
    );
    painter.circle_filled(
        egui::pos2(center.x, center.y - inner * 1.05),
        2.2,
        theme::CYAN,
    );
}

/// A rounded progress ring drawn from `start` to `start + sweep` (radians).
pub fn arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    start: f32,
    sweep: f32,
    stroke: Stroke,
) {
    let segments = ((sweep.abs() / std::f32::consts::TAU) * 96.0).max(2.0) as usize;
    let mut previous = None;
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let angle = start + sweep * t;
        let point = egui::pos2(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        );
        if let Some(prev) = previous {
            painter.line_segment([prev, point], stroke);
        }
        previous = Some(point);
    }
}

/// A simple sparkline for latency samples.
pub fn sparkline(ui: &mut egui::Ui, samples: &[f32], color: Color32) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(6.0), theme::glass(8));
    if samples.len() < 2 {
        return;
    }
    let max = samples.iter().cloned().fold(1.0_f32, f32::max);
    let step = rect.width() / (samples.len() - 1) as f32;
    let mut previous = None;
    for (i, sample) in samples.iter().enumerate() {
        let x = rect.left() + i as f32 * step;
        let y = rect.bottom() - 4.0 - (sample / max) * (rect.height() - 8.0);
        let point = egui::pos2(x, y);
        if let Some(prev) = previous {
            painter.line_segment([prev, point], Stroke::new(1.6_f32, color));
        }
        previous = Some(point);
    }
}

/// Paint a small country flag inside `rect`, or a code badge when no simple flag is known.
///
/// egui cannot rasterise colour emoji, so the real flags are drawn from a compact table of
/// horizontal/vertical band flags; everything else degrades to a clean two-letter badge.
pub fn flag(painter: &egui::Painter, rect: egui::Rect, code: &str) {
    let rounding = Rounding::same(2.5);
    if let Some((vertical, colors)) = band_flag(code) {
        let count = colors.len() as f32;
        for (index, color) in colors.iter().enumerate() {
            let band = if vertical {
                let width = rect.width() / count;
                egui::Rect::from_min_size(
                    egui::pos2(rect.left() + width * index as f32, rect.top()),
                    egui::vec2(width + 0.5, rect.height()),
                )
            } else {
                let height = rect.height() / count;
                egui::Rect::from_min_size(
                    egui::pos2(rect.left(), rect.top() + height * index as f32),
                    egui::vec2(rect.width(), height + 0.5),
                )
            };
            painter.rect_filled(band, rounding, *color);
        }
    } else {
        painter.rect_filled(rect, rounding, theme::glass(34));
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            code.to_ascii_uppercase(),
            theme::font("mono_bold", (rect.height() * 0.5).max(9.0)),
            theme::TEXT,
        );
    }
    painter.rect_stroke(rect, rounding, Stroke::new(1.0_f32, theme::line()));
}

/// Band definitions for common flags: `(vertical, bands top→bottom or left→right)`.
fn band_flag(code: &str) -> Option<(bool, &'static [Color32])> {
    const GREEN: Color32 = Color32::from_rgb(0x23, 0x9f, 0x40);
    const WHITE: Color32 = Color32::from_rgb(0xf4, 0xf4, 0xf4);
    const RED: Color32 = Color32::from_rgb(0xda, 0x00, 0x00);
    const BLUE: Color32 = Color32::from_rgb(0x00, 0x39, 0xa6);
    const BLACK: Color32 = Color32::from_rgb(0x1a, 0x1a, 0x1a);
    const GOLD: Color32 = Color32::from_rgb(0xff, 0xce, 0x00);
    const ORANGE: Color32 = Color32::from_rgb(0xff, 0x88, 0x3e);
    const YELLOW: Color32 = Color32::from_rgb(0xfd, 0xda, 0x24);
    const FRANCE_BLUE: Color32 = Color32::from_rgb(0x00, 0x55, 0xa4);

    match code.to_ascii_uppercase().as_str() {
        // Horizontal tricolours.
        "IR" => Some((false, &[GREEN, WHITE, RED])),
        "RU" => Some((false, &[WHITE, BLUE, RED])),
        "DE" => Some((false, &[BLACK, RED, GOLD])),
        "NL" => Some((false, &[RED, WHITE, BLUE])),
        "AT" => Some((false, &[RED, WHITE, RED])),
        "EG" | "SY" | "YE" | "IQ" | "SD" => Some((false, &[RED, WHITE, BLACK])),
        "VE" => Some((false, &[YELLOW, BLUE, RED])),
        // Vertical tricolours.
        "FR" => Some((true, &[FRANCE_BLUE, WHITE, RED])),
        "IT" => Some((true, &[GREEN, WHITE, RED])),
        "IE" => Some((true, &[GREEN, WHITE, ORANGE])),
        "BE" => Some((true, &[BLACK, YELLOW, RED])),
        _ => None,
    }
}
