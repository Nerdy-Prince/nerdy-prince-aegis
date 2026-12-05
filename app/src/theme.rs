//! Visual system for the Aegis shell.
//!
//! Purple cyberpunk glass: deep violet voids, neon violet/magenta identity, cyan reserved
//! for *confirmed* safety, amber for warnings, red for danger. Everything is drawn with
//! egui shapes so it stays lightweight — no web engine, no blur passes.

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Rounding, Stroke, TextStyle,
};

// --------------------------------------------------------------------- palette

/// App background (deepest).
pub const BG0: Color32 = Color32::from_rgb(0x05, 0x03, 0x0b);
/// Panel background.
pub const BG1: Color32 = Color32::from_rgb(0x0b, 0x06, 0x18);
/// Raised surface.
pub const BG2: Color32 = Color32::from_rgb(0x13, 0x0a, 0x26);
/// Identity colour (neon violet).
pub const VIOLET: Color32 = Color32::from_rgb(0xa9, 0x70, 0xff);
/// Bright violet for headings/links.
pub const VIOLET_HI: Color32 = Color32::from_rgb(0xcb, 0xa4, 0xff);
/// Secondary identity (magenta).
pub const MAGENTA: Color32 = Color32::from_rgb(0xff, 0x4f, 0xd8);
/// Confirmed safety only.
pub const CYAN: Color32 = Color32::from_rgb(0x2a, 0xe8, 0xff);
/// Warning.
pub const AMBER: Color32 = Color32::from_rgb(0xff, 0xb3, 0x4a);
/// Danger.
pub const RED: Color32 = Color32::from_rgb(0xff, 0x45, 0x6e);
/// Primary text.
pub const TEXT: Color32 = Color32::from_rgb(0xec, 0xe8, 0xff);

/// Dimmed text.
pub fn text_dim() -> Color32 {
    Color32::from_rgba_unmultiplied(0xec, 0xe8, 0xff, 150)
}
/// Faint text / labels.
pub fn text_faint() -> Color32 {
    Color32::from_rgba_unmultiplied(0xec, 0xe8, 0xff, 105)
}
/// Hairline border.
pub fn line() -> Color32 {
    Color32::from_rgba_unmultiplied(0xb0, 0x90, 0xff, 38)
}
/// Stronger border.
pub fn line_strong() -> Color32 {
    Color32::from_rgba_unmultiplied(0xb0, 0x90, 0xff, 96)
}
/// Glass fill over the void.
pub fn glass(alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(0x9a, 0x76, 0xff, alpha)
}

/// Font id for a named family.
pub fn font(family: &str, size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(family.into()))
}

/// Display (heading) font id.
pub fn display(size: f32) -> FontId {
    font("display", size)
}

/// Monospace font id.
pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

// ------------------------------------------------------------------------ setup

/// Install fonts and the purple "glass" style on a context.
pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "rajdhani".into(),
        FontData::from_static(include_bytes!("../assets/fonts/Rajdhani-Regular.ttf")),
    );
    fonts.font_data.insert(
        "rajdhani_sb".into(),
        FontData::from_static(include_bytes!("../assets/fonts/Rajdhani-SemiBold.ttf")),
    );
    fonts.font_data.insert(
        "rajdhani_b".into(),
        FontData::from_static(include_bytes!("../assets/fonts/Rajdhani-Bold.ttf")),
    );
    fonts.font_data.insert(
        "space".into(),
        FontData::from_static(include_bytes!("../assets/fonts/SpaceMono-Regular.ttf")),
    );
    fonts.font_data.insert(
        "space_b".into(),
        FontData::from_static(include_bytes!("../assets/fonts/SpaceMono-Bold.ttf")),
    );

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "rajdhani_sb".into());
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(1, "rajdhani".into());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "space".into());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(1, "space_b".into());
    fonts.families.insert(
        FontFamily::Name("display".into()),
        vec!["rajdhani_b".into(), "rajdhani_sb".into()],
    );
    fonts.families.insert(
        FontFamily::Name("mono".into()),
        vec!["space".into(), "space_b".into()],
    );
    fonts.families.insert(
        FontFamily::Name("mono_bold".into()),
        vec!["space_b".into(), "space".into()],
    );
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();

    use TextStyle as T;
    style.text_styles.insert(T::Small, font("mono", 11.0));
    style
        .text_styles
        .insert(T::Body, FontId::new(14.0, FontFamily::Proportional));
    style.text_styles.insert(T::Monospace, font("mono", 12.5));
    style
        .text_styles
        .insert(T::Button, FontId::new(13.5, FontFamily::Proportional));
    style.text_styles.insert(T::Heading, display(24.0));

    let v = &mut style.visuals;
    v.dark_mode = true;
    v.panel_fill = BG0;
    v.window_fill = BG1;
    v.extreme_bg_color = BG0;
    v.faint_bg_color = glass(10);
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = VIOLET_HI;
    v.selection.bg_fill = glass(70);
    v.selection.stroke = Stroke::new(1.0, VIOLET_HI);
    v.window_stroke = Stroke::new(1.0, line());
    v.window_rounding = Rounding::same(12.0);
    v.window_shadow = egui::epaint::Shadow::NONE;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = glass(12);
    w.noninteractive.bg_stroke = Stroke::new(1.0, line());
    w.noninteractive.fg_stroke = Stroke::new(1.0, text_dim());
    w.noninteractive.rounding = Rounding::same(10.0);

    w.inactive.bg_fill = glass(16);
    w.inactive.weak_bg_fill = glass(10);
    w.inactive.bg_stroke = Stroke::new(1.0, line());
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    w.inactive.rounding = Rounding::same(10.0);

    w.hovered.bg_fill = glass(34);
    w.hovered.weak_bg_fill = glass(26);
    w.hovered.bg_stroke = Stroke::new(1.0, line_strong());
    w.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    w.hovered.rounding = Rounding::same(10.0);

    w.active.bg_fill = glass(58);
    w.active.weak_bg_fill = glass(46);
    w.active.bg_stroke = Stroke::new(1.0, VIOLET_HI);
    w.active.fg_stroke = Stroke::new(1.0, TEXT);
    w.active.rounding = Rounding::same(10.0);

    w.open.bg_fill = glass(18);
    w.open.bg_stroke = Stroke::new(1.0, line());
    w.open.rounding = Rounding::same(10.0);

    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 8.0);
    style.spacing.scroll.bar_width = 8.0;

    ctx.set_style(style);
}

// ------------------------------------------------------------------ primitives

/// A soft neon halo: expanding outlined rings fading out.
pub fn glow(
    painter: &egui::Painter,
    rect: egui::Rect,
    rounding: Rounding,
    color: Color32,
    rings: usize,
) {
    for index in 1..=rings {
        let grow = index as f32 * 1.7;
        let alpha = ((color.a() as f32) * 0.10 / index as f32).round() as u8;
        let tint = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha.max(6));
        painter.rect_stroke(rect.expand(grow), rounding, Stroke::new(1.0, tint));
    }
}

/// A vertical two-stop gradient as a mesh (top → bottom).
pub fn vertical_gradient(rect: egui::Rect, top: Color32, bottom: Color32) -> egui::Shape {
    let mut mesh = egui::epaint::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    egui::Shape::mesh(mesh)
}

/// Draw a thin section label like `// SECTION`.
pub fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(format!("// {}", text.to_uppercase()))
            .font(font("mono", 10.0))
            .color(text_faint()),
    );
}
