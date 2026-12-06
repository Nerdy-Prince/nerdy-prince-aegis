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
