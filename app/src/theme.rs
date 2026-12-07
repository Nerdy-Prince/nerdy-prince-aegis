//! Visual system for the Aegis shell — calm, minimal, and quiet.
//!
//! The redesign deliberately drops the old neon cyberpunk glass. A security tool should
//! feel steady, not loud: a deep slate background, one restrained indigo brand accent, and
//! a strict colour language where **green means a real probe passed**, amber means "look at
//! this", and red means "something is exposed". Nothing decorative competes with the signal.
//!
//! Everything is drawn with egui shapes — no web engine, no blur passes — so the shell
//! stays as light as it always was.

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Rounding, Stroke, TextStyle,
};

// --------------------------------------------------------------------- palette

/// App background (deepest slate).
pub const BG0: Color32 = Color32::from_rgb(0x0a, 0x0b, 0x0f);
/// Panel background.
pub const BG1: Color32 = Color32::from_rgb(0x10, 0x12, 0x18);
/// Raised surface for cards.
pub const SURFACE: Color32 = Color32::from_rgb(0x16, 0x19, 0x21);
/// Raised surface, one step lighter.
pub const SURFACE2: Color32 = Color32::from_rgb(0x1c, 0x20, 0x2b);
/// Brand indigo — used sparingly for identity and primary actions.
pub const BRAND: Color32 = Color32::from_rgb(0x73, 0x7b, 0xf6);
/// Brighter brand for text on dark.
pub const BRAND_HI: Color32 = Color32::from_rgb(0x9a, 0xa1, 0xff);
/// Confirmed safety only.
pub const SAFE: Color32 = Color32::from_rgb(0x34, 0xd3, 0x99);
/// Warning.
pub const WARN: Color32 = Color32::from_rgb(0xf5, 0xa5, 0x24);
/// Danger.
pub const DANGER: Color32 = Color32::from_rgb(0xf2, 0x55, 0x5a);
/// Primary text.
pub const TEXT: Color32 = Color32::from_rgb(0xe7, 0xe9, 0xee);

// ------------------------------------------------------------------- aliases
/// Bright identity accent.
pub const VIOLET_HI: Color32 = BRAND_HI;

/// Dimmed text.
pub fn text_dim() -> Color32 {
    Color32::from_rgb(0xa6, 0xac, 0xba)
}
/// Faint text / labels.
pub fn text_faint() -> Color32 {
    Color32::from_rgb(0x6e, 0x74, 0x84)
}
/// Hairline border.
pub fn line() -> Color32 {
    Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 18)
}
/// Stronger border.
pub fn line_strong() -> Color32 {
    Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 40)
}
/// A translucent surface overlay.
pub fn surface(alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(0x1c, 0x20, 0x2b, alpha)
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

/// Install fonts and the calm slate style on a context.
pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        (
            "inter",
            FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.ttf")),
        ),
        (
            "inter_m",
            FontData::from_static(include_bytes!("../assets/fonts/Inter-Medium.ttf")),
        ),
        (
            "inter_sb",
            FontData::from_static(include_bytes!("../assets/fonts/Inter-SemiBold.ttf")),
        ),
        (
            "inter_b",
            FontData::from_static(include_bytes!("../assets/fonts/Inter-Bold.ttf")),
        ),
    ] {
        fonts.font_data.insert(name.into(), bytes);
    }
    fonts.font_data.insert(
        "space".into(),
        FontData::from_static(include_bytes!("../assets/fonts/SpaceMono-Regular.ttf")),
    );
    fonts.font_data.insert(
        "space_b".into(),
        FontData::from_static(include_bytes!("../assets/fonts/SpaceMono-Bold.ttf")),
    );

    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "inter_sb".into());
    proportional.insert(1, "inter_m".into());
    proportional.insert(2, "inter".into());

    let monospace = fonts.families.entry(FontFamily::Monospace).or_default();
    monospace.insert(0, "space".into());
    monospace.insert(1, "space_b".into());

    fonts.families.insert(
        FontFamily::Name("display".into()),
        vec!["inter_b".into(), "inter_sb".into()],
    );
    fonts.families.insert(
        FontFamily::Name("inter_sb".into()),
        vec!["inter_sb".into(), "inter_m".into()],
    );
    fonts.families.insert(
        FontFamily::Name("inter_m".into()),
        vec!["inter_m".into(), "inter".into()],
    );
    fonts
        .families
        .insert(FontFamily::Name("inter".into()), vec!["inter".into()]);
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
    v.faint_bg_color = surface(12);
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = BRAND_HI;
    v.selection.bg_fill = surface(90);
    v.selection.stroke = Stroke::new(1.0_f32, BRAND_HI);
    v.window_stroke = Stroke::new(1.0_f32, line());
    v.window_rounding = Rounding::same(14.0);
    v.window_shadow = egui::epaint::Shadow::NONE;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = surface(10);
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, line());
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, text_dim());
    w.noninteractive.rounding = Rounding::same(10.0);

    w.inactive.bg_fill = surface(16);
    w.inactive.weak_bg_fill = surface(10);
    w.inactive.bg_stroke = Stroke::new(1.0_f32, line());
    w.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.inactive.rounding = Rounding::same(10.0);

    w.hovered.bg_fill = surface(30);
    w.hovered.weak_bg_fill = surface(22);
    w.hovered.bg_stroke = Stroke::new(1.0_f32, line_strong());
    w.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.hovered.rounding = Rounding::same(10.0);

    w.active.bg_fill = surface(48);
    w.active.weak_bg_fill = surface(40);
    w.active.bg_stroke = Stroke::new(1.0_f32, BRAND_HI);
    w.active.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.active.rounding = Rounding::same(10.0);

    w.open.bg_fill = surface(18);
    w.open.bg_stroke = Stroke::new(1.0_f32, line());
    w.open.rounding = Rounding::same(10.0);

    style.spacing.item_spacing = egui::vec2(9.0, 9.0);
    style.spacing.button_padding = egui::vec2(13.0, 7.0);
    style.spacing.scroll.bar_width = 8.0;

    ctx.set_style(style);
}

// ------------------------------------------------------------------ primitives

/// A soft halo of expanding outlined rings fading out — used sparingly.
pub fn glow(
    painter: &egui::Painter,
    rect: egui::Rect,
    rounding: Rounding,
    color: Color32,
    rings: usize,
) {
    for index in 1..=rings {
        let grow = index as f32 * 1.6;
        let alpha = ((color.a() as f32) * 0.08 / index as f32).round() as u8;
        let tint = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha.max(5));
        painter.rect_stroke(rect.expand(grow), rounding, Stroke::new(1.0_f32, tint));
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

/// Draw a thin, quiet section label such as `Proxy`.
pub fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .font(font("mono", 10.0))
            .color(text_faint()),
    );
}

/// A small uppercase eyebrow label above a value or field.
pub fn eyebrow(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .font(font("mono", 9.5))
            .color(text_faint()),
    );
}
