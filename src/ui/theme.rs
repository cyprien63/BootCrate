//! BootCrate design system tokens, typography and egui visuals.
//!
//! The palette and type scale come straight from the "BootCrate · Design
//! System" sheet: near-black fond, slate surfaces, rust accent, Inter for the
//! interface and JetBrains Mono for commands and logs.

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};
use std::sync::Arc;

// --- Palette ---------------------------------------------------------------
pub const BG: Color32 = Color32::from_rgb(0x0F, 0x11, 0x15);
pub const SURFACE: Color32 = Color32::from_rgb(0x16, 0x19, 0x20);
pub const CARD: Color32 = Color32::from_rgb(0x1D, 0x21, 0x2A);
pub const CARD_ALT: Color32 = Color32::from_rgb(0x1F, 0x23, 0x2D);
pub const BORDER: Color32 = Color32::from_rgb(0x25, 0x2A, 0x34);
pub const CONSOLE: Color32 = Color32::from_rgb(0x0A, 0x0C, 0x0F);
pub const ACCENT: Color32 = Color32::from_rgb(0xF7, 0x4C, 0x00);
pub const AMBER: Color32 = Color32::from_rgb(0xFF, 0x6B, 0x2B);
pub const CYAN: Color32 = Color32::from_rgb(0x38, 0xBD, 0xF8);
pub const GREEN: Color32 = Color32::from_rgb(0x22, 0xC5, 0x5E);
pub const ERROR: Color32 = Color32::from_rgb(0xF8, 0x71, 0x71);
pub const TEXT: Color32 = Color32::from_rgb(0xE6, 0xE8, 0xEC);
pub const MUTED: Color32 = Color32::from_rgb(0x9A, 0xA3, 0xB2);
pub const HOVER: Color32 = Color32::from_rgb(0x1F, 0x23, 0x2D);
pub const PROFILE_CARD: Color32 = Color32::from_rgb(0x12, 0x15, 0x1B);
pub const WHITE: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);

// Backwards-compatible aliases used across the code base.
pub const BLUE: Color32 = CYAN;
pub const RED: Color32 = ERROR;
pub const YELLOW: Color32 = AMBER;

// --- Radii / spacing -------------------------------------------------------
pub const RADIUS_CARD: u8 = 8;
pub const RADIUS_CONTROL: u8 = 6;
pub const RADIUS_BADGE: u8 = 4;

pub fn card_radius() -> CornerRadius {
    CornerRadius::same(RADIUS_CARD)
}

pub fn control_radius() -> CornerRadius {
    CornerRadius::same(RADIUS_CONTROL)
}

pub fn badge_radius() -> CornerRadius {
    CornerRadius::same(RADIUS_BADGE)
}

/// A soft background tint of `color`, suitable for badges.
pub fn tint(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Blend `a` towards `b` by `t` (0..=1).
pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

// --- Typography ------------------------------------------------------------

fn family_semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

fn family_bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// 20 px / 600 — page title.
pub fn title_font() -> FontId {
    FontId::new(20.0, family_semibold())
}

/// 14 px / 600 — card and section title.
pub fn card_title_font() -> FontId {
    FontId::new(14.0, family_semibold())
}

/// 14 px Inter — body.
pub fn body_font() -> FontId {
    FontId::new(14.0, FontFamily::Proportional)
}

/// 12.5 px — page subtitles.
pub fn subtitle_font() -> FontId {
    FontId::new(13.0, FontFamily::Proportional)
}

/// 12 px — secondary text.
pub fn small_font() -> FontId {
    FontId::new(12.0, FontFamily::Proportional)
}

/// 11 px mono, caps — overline / label.
pub fn label_font() -> FontId {
    FontId::new(11.0, family_bold())
}

/// JetBrains Mono 12 px — commands.
pub fn mono_font() -> FontId {
    FontId::new(12.0, FontFamily::Monospace)
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, family_semibold())
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, family_bold())
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    macro_rules! add_font {
        ($name:literal, $path:literal) => {
            fonts.font_data.insert(
                $name.to_owned(),
                Arc::new(FontData::from_static(include_bytes!($path))),
            );
        };
    }

    add_font!("inter", "../../assets/fonts/Inter-Regular.ttf");
    add_font!("inter-medium", "../../assets/fonts/Inter-Medium.ttf");
    add_font!("inter-semibold", "../../assets/fonts/Inter-SemiBold.ttf");
    add_font!("inter-bold", "../../assets/fonts/Inter-Bold.ttf");
    add_font!("jbmono", "../../assets/fonts/JetBrainsMono-Regular.ttf");
    add_font!(
        "jbmono-medium",
        "../../assets/fonts/JetBrainsMono-Medium.ttf"
    );
    add_font!("jbmono-bold", "../../assets/fonts/JetBrainsMono-Bold.ttf");

    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "inter".to_owned());
    proportional.insert(1, "inter-medium".to_owned());

    let monospace = fonts.families.entry(FontFamily::Monospace).or_default();
    monospace.insert(0, "jbmono".to_owned());
    monospace.insert(1, "jbmono-medium".to_owned());

    fonts.families.insert(
        family_semibold(),
        vec!["inter-semibold".to_owned(), "inter".to_owned()],
    );
    fonts.families.insert(
        family_bold(),
        vec![
            "inter-bold".to_owned(),
            "inter-semibold".to_owned(),
            "inter".to_owned(),
        ],
    );
    fonts.families.insert(
        FontFamily::Name("mono-bold".into()),
        vec!["jbmono-bold".to_owned(), "jbmono".to_owned()],
    );

    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.faint_bg_color = CARD;
    visuals.extreme_bg_color = CONSOLE;
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = Stroke::new(1.0_f32, WHITE);
    visuals.hyperlink_color = CYAN;
    visuals.warn_fg_color = AMBER;
    visuals.error_fg_color = ERROR;
    visuals.override_text_color = Some(TEXT);
    visuals.window_corner_radius = CornerRadius::same(RADIUS_CARD);
    visuals.menu_corner_radius = CornerRadius::same(RADIUS_CARD);

    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.widgets.noninteractive.weak_bg_fill = SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.noninteractive.fg_stroke.color = TEXT;
    visuals.widgets.noninteractive.corner_radius = control_radius();

    visuals.widgets.inactive.bg_fill = CARD_ALT;
    visuals.widgets.inactive.weak_bg_fill = CARD_ALT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.inactive.fg_stroke.color = TEXT;
    visuals.widgets.inactive.corner_radius = control_radius();

    visuals.widgets.hovered.bg_fill = HOVER;
    visuals.widgets.hovered.weak_bg_fill = HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, blend(BORDER, ACCENT, 0.45));
    visuals.widgets.hovered.fg_stroke.color = WHITE;
    visuals.widgets.hovered.corner_radius = control_radius();

    visuals.widgets.active.bg_fill = Color32::from_rgb(0x2A, 0x30, 0x3B);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(0x2A, 0x30, 0x3B);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.fg_stroke.color = WHITE;
    visuals.widgets.active.corner_radius = control_radius();

    visuals.widgets.open.bg_fill = HOVER;
    visuals.widgets.open.weak_bg_fill = HOVER;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.open.fg_stroke.color = WHITE;
    visuals.widgets.open.corner_radius = control_radius();

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.interact_size.y = 30.0;
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.slider_width = 220.0;
    style.spacing.menu_margin = egui::Margin::same(6);
    style.animation_time = 0.12;
    style.text_styles.insert(TextStyle::Heading, title_font());
    style.text_styles.insert(TextStyle::Body, body_font());
    style.text_styles.insert(TextStyle::Monospace, mono_font());
    style.text_styles.insert(TextStyle::Button, body_font());
    style.text_styles.insert(TextStyle::Small, small_font());
    ctx.set_style(style);
}

pub fn accent_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(
        egui::RichText::new(text.into())
            .font(semibold(14.0))
            .color(BG),
    )
    .fill(ACCENT)
    .stroke(Stroke::NONE)
    .corner_radius(control_radius())
}

pub fn secondary_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(
        egui::RichText::new(text.into())
            .font(body_font())
            .color(TEXT),
    )
    .fill(CARD_ALT)
    .stroke(Stroke::new(1.0_f32, BORDER))
    .corner_radius(control_radius())
}

pub fn danger_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(
        egui::RichText::new(text.into())
            .font(body_font())
            .color(ERROR),
    )
    .fill(tint(ERROR, 22))
    .stroke(Stroke::new(1.0_f32, tint(ERROR, 90)))
    .corner_radius(control_radius())
}
