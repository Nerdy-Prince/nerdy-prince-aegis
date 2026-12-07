//! Custom painting: background, the Aegis mark, and small charts.
//!
//! The background is intentionally almost invisible: a single soft vertical wash plus a
//! whisper of a dot grid. The calmness itself is the design — the eye should land on the
//! status, never on the wallpaper.

use eframe::egui::{self, Color32, Pos2, Rounding, Stroke};

use crate::theme;

/// Paint the app background on the background layer.
pub fn background(ctx: &egui::Context) {
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());

    // One gentle vertical wash, darkest at the bottom.
    painter.add(theme::vertical_gradient(
        rect,
        Color32::from_rgb(0x0d, 0x0f, 0x15),
        theme::BG0,
    ));

    // A very faint blue glow behind the top-left, where the mark sits.
    radial_glow(
        &painter,
        egui::pos2(
            rect.left() + rect.width() * 0.12,
            rect.top() + rect.height() * 0.02,
        ),
        rect.width() * 0.5,
        theme::BRAND,
        12,
    );

    // A whisper of a dot grid to give the surface structure without noise.
    let dot = Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 8);
    let step = 34.0_f32;
    let mut y = rect.top();
    while y < rect.bottom() {
        let mut x = rect.left();
        while x < rect.right() {
            painter.circle_filled(egui::pos2(x, y), 1.0, dot);
            x += step;
        }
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

/// Draw the Aegis mark: a rounded shield outline with a soft check inside.
///
/// This replaces the old hexagon glyph with something that reads at a glance as "a shield
/// that is holding" and stays legible at 16 px.
pub fn shield_glyph(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let r = size / 2.0;
    // Shield silhouette: a rounded top and a tapered bottom, built from line segments so it
    // scales cleanly at any size.
    let top = center.y - r * 0.92;
    let shoulder = center.y - r * 0.42;
    let point = center.y + r * 0.95;
    let left = center.x - r * 0.72;
    let right = center.x + r * 0.72;

    let stroke = Stroke::new((size * 0.10).clamp(1.2, 2.4), color);
    let outline = [
        egui::pos2(center.x, top),
        egui::pos2(right, shoulder),
        egui::pos2(right * 0.96 + center.x * 0.04, center.y + r * 0.28),
        egui::pos2(center.x, point),
        egui::pos2(left * 0.96 + center.x * 0.04, center.y + r * 0.28),
        egui::pos2(left, shoulder),
    ];
    for index in 0..outline.len() {
        painter.line_segment(
            [outline[index], outline[(index + 1) % outline.len()]],
            stroke,
        );
    }

    // A soft check mark inside.
    let check = Stroke::new((size * 0.11).clamp(1.4, 2.8), theme::SAFE);
    painter.line_segment(
        [
            egui::pos2(center.x - r * 0.30, center.y + r * 0.02),
            egui::pos2(center.x - r * 0.04, center.y + r * 0.28),
        ],
        check,
    );
    painter.line_segment(
        [
            egui::pos2(center.x - r * 0.04, center.y + r * 0.28),
            egui::pos2(center.x + r * 0.36, center.y - r * 0.26),
        ],
        check,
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
    painter.rect_filled(rect, Rounding::same(8.0), theme::surface(20));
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

/// Paint a small country flag inside `rect`, or a clean code badge when no simple flag is
/// known. egui cannot rasterise colour emoji, so flags are drawn from a compact band table.
pub fn flag(painter: &egui::Painter, rect: egui::Rect, code: &str) {
    let rounding = Rounding::same(3.0);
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
        painter.rect_filled(rect, rounding, theme::surface(60));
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
    const WHITE: Color32 = Color32::from_rgb(0xf4, 0xf4, 0xf4);
    const RED: Color32 = Color32::from_rgb(0xda, 0x00, 0x00);
    const GREEN: Color32 = Color32::from_rgb(0x23, 0x9f, 0x40);
    const BLUE: Color32 = Color32::from_rgb(0x00, 0x39, 0xa6);
    const BLACK: Color32 = Color32::from_rgb(0x1a, 0x1a, 0x1a);
    const GOLD: Color32 = Color32::from_rgb(0xff, 0xce, 0x00);
    const ORANGE: Color32 = Color32::from_rgb(0xff, 0x88, 0x3e);
    const YELLOW: Color32 = Color32::from_rgb(0xfd, 0xda, 0x24);
    const FRANCE_BLUE: Color32 = Color32::from_rgb(0x00, 0x55, 0xa4);

    match code.to_ascii_uppercase().as_str() {
        "IR" => Some((false, &[GREEN, WHITE, RED])),
        "RU" => Some((false, &[WHITE, BLUE, RED])),
        "DE" => Some((false, &[BLACK, RED, GOLD])),
        "NL" => Some((false, &[RED, WHITE, BLUE])),
        "AT" => Some((false, &[RED, WHITE, RED])),
        "EG" | "SY" | "YE" | "IQ" | "SD" => Some((false, &[RED, WHITE, BLACK])),
        "VE" => Some((false, &[YELLOW, BLUE, RED])),
        "FR" => Some((true, &[FRANCE_BLUE, WHITE, RED])),
        "IT" => Some((true, &[GREEN, WHITE, RED])),
        "IE" => Some((true, &[GREEN, WHITE, ORANGE])),
        "BE" => Some((true, &[BLACK, YELLOW, RED])),
        _ => None,
    }
}
