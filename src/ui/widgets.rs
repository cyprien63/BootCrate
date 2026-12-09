//! Reusable widgets, vector icons and small layout helpers.
//!
//! Every icon is painted with `egui` shapes so the interface has the same
//! iconography on Windows and Linux without depending on an emoji font.

use crate::model::{Action, ActionRunState, ArtifactSource, WallpaperMode};
use crate::ui::theme;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect,
    Response, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};

// ---------------------------------------------------------------------------
// Icons
// ---------------------------------------------------------------------------

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Search,
    Plus,
    ChevronDown,
    ArrowUp,
    ArrowDown,
    Pencil,
    Close,
    Check,
    Circle,
    Folder,
    Archive,
    Package,
    Terminal,
    Cloud,
    Save,
    Warning,
    Lock,
    Refresh,
    Play,
    Trash,
    Copy,
    Download,
    Upload,
    Sync,
    Settings,
    Wallpaper,
    Palette,
    File,
    Export,
    Deploy,
    Sliders,
    Cpu,
    Link,
    Info,
    Menu,
    Dot,
    Monitor,
    Windows,
    Linux,
}

fn t(rect: Rect, fx: f32, fy: f32) -> Pos2 {
    Pos2::new(
        rect.left() + rect.width() * fx,
        rect.top() + rect.height() * fy,
    )
}

pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32, width: f32) {
    let stroke = Stroke::new(width, color);
    let thin = Stroke::new((width * 0.85).max(1.0), color);
    match icon {
        Icon::Search => {
            painter.circle_stroke(t(rect, 0.44, 0.44), rect.width() * 0.27, stroke);
            painter.line_segment([t(rect, 0.64, 0.64), t(rect, 0.86, 0.86)], stroke);
        }
        Icon::Plus => {
            painter.line_segment([t(rect, 0.5, 0.2), t(rect, 0.5, 0.8)], stroke);
            painter.line_segment([t(rect, 0.2, 0.5), t(rect, 0.8, 0.5)], stroke);
        }
        Icon::ChevronDown => {
            painter.line_segment([t(rect, 0.27, 0.4), t(rect, 0.5, 0.64)], stroke);
            painter.line_segment([t(rect, 0.5, 0.64), t(rect, 0.73, 0.4)], stroke);
        }
        Icon::ArrowUp => {
            painter.line_segment([t(rect, 0.5, 0.8), t(rect, 0.5, 0.2)], stroke);
            painter.line_segment([t(rect, 0.5, 0.2), t(rect, 0.30, 0.42)], stroke);
            painter.line_segment([t(rect, 0.5, 0.2), t(rect, 0.70, 0.42)], stroke);
        }
        Icon::ArrowDown => {
            painter.line_segment([t(rect, 0.5, 0.2), t(rect, 0.5, 0.8)], stroke);
            painter.line_segment([t(rect, 0.5, 0.8), t(rect, 0.30, 0.58)], stroke);
            painter.line_segment([t(rect, 0.5, 0.8), t(rect, 0.70, 0.58)], stroke);
        }
        Icon::Pencil => {
            painter.line_segment(
                [t(rect, 0.22, 0.78), t(rect, 0.70, 0.30)],
                Stroke::new(width * 1.3, color),
            );
            painter.line_segment([t(rect, 0.70, 0.30), t(rect, 0.82, 0.42)], stroke);
            painter.line_segment([t(rect, 0.22, 0.78), t(rect, 0.30, 0.62)], thin);
            painter.line_segment([t(rect, 0.18, 0.84), t(rect, 0.28, 0.80)], thin);
        }
        Icon::Close => {
            painter.line_segment([t(rect, 0.24, 0.24), t(rect, 0.76, 0.76)], stroke);
            painter.line_segment([t(rect, 0.76, 0.24), t(rect, 0.24, 0.76)], stroke);
        }
        Icon::Check => {
            painter.line_segment(
                [t(rect, 0.18, 0.52), t(rect, 0.42, 0.76)],
                Stroke::new(width * 1.2, color),
            );
            painter.line_segment(
                [t(rect, 0.42, 0.76), t(rect, 0.82, 0.26)],
                Stroke::new(width * 1.2, color),
            );
        }
        Icon::Circle => {
            painter.circle_stroke(rect.center(), rect.width() * 0.30, thin);
        }
        Icon::Dot => {
            painter.circle_filled(rect.center(), rect.width() * 0.22, color);
        }
        Icon::Folder => {
            let body = Rect::from_min_max(t(rect, 0.12, 0.30), t(rect, 0.88, 0.82));
            painter.rect_stroke(body, CornerRadius::same(2), thin, StrokeKind::Inside);
            painter.line_segment([t(rect, 0.12, 0.30), t(rect, 0.18, 0.18)], thin);
            painter.line_segment([t(rect, 0.18, 0.18), t(rect, 0.44, 0.18)], thin);
            painter.line_segment([t(rect, 0.44, 0.18), t(rect, 0.50, 0.30)], thin);
        }
        Icon::Archive => {
            painter.rect_stroke(
                Rect::from_min_max(t(rect, 0.16, 0.30), t(rect, 0.84, 0.84)),
                CornerRadius::same(2),
                thin,
                StrokeKind::Inside,
            );
            painter.line_segment([t(rect, 0.16, 0.42), t(rect, 0.84, 0.42)], thin);
            painter.line_segment([t(rect, 0.40, 0.55), t(rect, 0.60, 0.55)], stroke);
        }
        Icon::Package => {
            painter.line_segment([t(rect, 0.5, 0.14), t(rect, 0.84, 0.32)], thin);
            painter.line_segment([t(rect, 0.5, 0.14), t(rect, 0.16, 0.32)], thin);
            painter.line_segment([t(rect, 0.16, 0.32), t(rect, 0.16, 0.68)], thin);
            painter.line_segment([t(rect, 0.84, 0.32), t(rect, 0.84, 0.68)], thin);
            painter.line_segment([t(rect, 0.16, 0.68), t(rect, 0.5, 0.86)], thin);
            painter.line_segment([t(rect, 0.84, 0.68), t(rect, 0.5, 0.86)], thin);
            painter.line_segment([t(rect, 0.5, 0.5), t(rect, 0.5, 0.86)], thin);
            painter.line_segment([t(rect, 0.5, 0.5), t(rect, 0.84, 0.32)], thin);
        }
        Icon::Terminal => {
            let body = Rect::from_min_max(t(rect, 0.12, 0.20), t(rect, 0.88, 0.80));
            painter.rect_stroke(body, CornerRadius::same(2), thin, StrokeKind::Inside);
            painter.line_segment([t(rect, 0.26, 0.40), t(rect, 0.38, 0.50)], thin);
            painter.line_segment([t(rect, 0.38, 0.50), t(rect, 0.26, 0.60)], thin);
            painter.line_segment([t(rect, 0.48, 0.60), t(rect, 0.66, 0.60)], thin);
        }
        Icon::Cloud => {
            painter.circle_filled(t(rect, 0.36, 0.56), rect.width() * 0.18, color);
            painter.circle_filled(t(rect, 0.56, 0.48), rect.width() * 0.23, color);
            painter.circle_filled(t(rect, 0.70, 0.60), rect.width() * 0.15, color);
            painter.rect_filled(
                Rect::from_min_max(t(rect, 0.30, 0.55), t(rect, 0.74, 0.72)),
                CornerRadius::same(2),
                color,
            );
        }
        Icon::Save => {
            painter.rect_stroke(
                Rect::from_min_max(t(rect, 0.18, 0.16), t(rect, 0.82, 0.84)),
                CornerRadius::same(2),
                thin,
                StrokeKind::Inside,
            );
            painter.rect_filled(
                Rect::from_min_max(t(rect, 0.32, 0.16), t(rect, 0.68, 0.40)),
                CornerRadius::ZERO,
                color,
            );
            painter.rect_stroke(
                Rect::from_min_max(t(rect, 0.30, 0.56), t(rect, 0.70, 0.84)),
                CornerRadius::same(1),
                thin,
                StrokeKind::Inside,
            );
        }
        Icon::Warning => {
            painter.add(egui::Shape::convex_polygon(
                vec![t(rect, 0.5, 0.12), t(rect, 0.9, 0.84), t(rect, 0.1, 0.84)],
                Color32::TRANSPARENT,
                thin,
            ));
            painter.line_segment([t(rect, 0.5, 0.36), t(rect, 0.5, 0.60)], stroke);
            painter.circle_filled(t(rect, 0.5, 0.71), width * 0.35, color);
        }
        Icon::Lock => {
            painter.rect_filled(
                Rect::from_min_max(t(rect, 0.22, 0.46), t(rect, 0.78, 0.84)),
                CornerRadius::same(2),
                color,
            );
            painter.circle_stroke(t(rect, 0.5, 0.42), rect.width() * 0.18, thin);
        }
        Icon::Refresh => {
            painter.circle_stroke(t(rect, 0.5, 0.5), rect.width() * 0.30, thin);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    t(rect, 0.72, 0.20),
                    t(rect, 0.90, 0.34),
                    t(rect, 0.68, 0.42),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![t(rect, 0.32, 0.18), t(rect, 0.82, 0.5), t(rect, 0.32, 0.82)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Trash => {
            painter.line_segment([t(rect, 0.22, 0.30), t(rect, 0.78, 0.30)], stroke);
            painter.line_segment([t(rect, 0.40, 0.22), t(rect, 0.60, 0.22)], stroke);
            painter.rect_stroke(
                Rect::from_min_max(t(rect, 0.28, 0.30), t(rect, 0.72, 0.84)),
                CornerRadius::same(2),
                thin,
                StrokeKind::Inside,
            );
            painter.line_segment([t(rect, 0.44, 0.42), t(rect, 0.44, 0.72)], thin);
            painter.line_segment([t(rect, 0.56, 0.42), t(rect, 0.56, 0.72)], thin);
        }
        Icon::Copy => {
            painter.rect_stroke(
                Rect::from_min_max(t(rect, 0.16, 0.24), t(rect, 0.66, 0.76)),
                CornerRadius::same(2),
                thin,
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_min_max(t(rect, 0.34, 0.16), t(rect, 0.84, 0.64)),
                CornerRadius::same(2),
                thin,
                StrokeKind::Inside,
            );
        }
        Icon::Download => {
            painter.line_segment([t(rect, 0.5, 0.16), t(rect, 0.5, 0.66)], stroke);
            painter.line_segment([t(rect, 0.5, 0.66), t(rect, 0.30, 0.48)], stroke);
            painter.line_segment([t(rect, 0.5, 0.66), t(rect, 0.70, 0.48)], stroke);
            painter.line_segment([t(rect, 0.2, 0.82), t(rect, 0.8, 0.82)], stroke);
        }
        Icon::Upload => {
            painter.line_segment([t(rect, 0.5, 0.7), t(rect, 0.5, 0.2)], stroke);
            painter.line_segment([t(rect, 0.5, 0.2), t(rect, 0.30, 0.38)], stroke);
            painter.line_segment([t(rect, 0.5, 0.2), t(rect, 0.70, 0.38)], stroke);
            painter.line_segment([t(rect, 0.2, 0.82), t(rect, 0.8, 0.82)], stroke);
        }
        Icon::Sync => {
            painter.circle_stroke(t(rect, 0.5, 0.5), rect.width() * 0.30, thin);
            painter.line_segment([t(rect, 0.5, 0.18), t(rect, 0.5, 0.34)], thin);
            painter.line_segment([t(rect, 0.5, 0.66), t(rect, 0.5, 0.82)], thin);
            painter.line_segment([t(rect, 0.18, 0.5), t(rect, 0.34, 0.5)], thin);
            painter.line_segment([t(rect, 0.66, 0.5), t(rect, 0.82, 0.5)], thin);
        }
        Icon::Settings => {
            painter.circle_stroke(rect.center(), rect.width() * 0.18, thin);
            for i in 0..8 {
                let a = std::f32::consts::TAU * (i as f32) / 8.0;
                let inner = Pos2::new(
                    rect.center().x + a.cos() * rect.width() * 0.27,
                    rect.center().y + a.sin() * rect.width() * 0.27,
                );
                let outer = Pos2::new(
                    rect.center().x + a.cos() * rect.width() * 0.40,
                    rect.center().y + a.sin() * rect.width() * 0.40,
                );
                painter.line_segment([inner, outer], thin);
            }
        }
        Icon::Wallpaper => {
            painter.rect_stroke(
                Rect::from_min_max(t(rect, 0.12, 0.22), t(rect, 0.88, 0.78)),
                CornerRadius::same(2),
                thin,
                StrokeKind::Inside,
            );
            painter.circle_filled(t(rect, 0.32, 0.38), rect.width() * 0.06, color);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    t(rect, 0.18, 0.72),
                    t(rect, 0.44, 0.46),
                    t(rect, 0.66, 0.72),
                ],
                color,
                Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![
                    t(rect, 0.52, 0.72),
                    t(rect, 0.68, 0.56),
                    t(rect, 0.84, 0.72),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Palette => {
            painter.circle_stroke(rect.center(), rect.width() * 0.34, thin);
            painter.circle_filled(t(rect, 0.38, 0.42), rect.width() * 0.055, color);
            painter.circle_filled(t(rect, 0.60, 0.36), rect.width() * 0.055, color);
            painter.circle_filled(t(rect, 0.68, 0.58), rect.width() * 0.055, color);
            painter.circle_filled(t(rect, 0.42, 0.64), rect.width() * 0.055, color);
        }
        Icon::File => {
            painter.rect_stroke(
                Rect::from_min_max(t(rect, 0.24, 0.12), t(rect, 0.76, 0.88)),
                CornerRadius::same(2),
                thin,
                StrokeKind::Inside,
            );
            painter.line_segment([t(rect, 0.58, 0.12), t(rect, 0.76, 0.30)], thin);
            painter.line_segment([t(rect, 0.36, 0.48), t(rect, 0.64, 0.48)], thin);
            painter.line_segment([t(rect, 0.36, 0.62), t(rect, 0.64, 0.62)], thin);
        }
        Icon::Export => {
            painter.rect_stroke(
                Rect::from_min_max(t(rect, 0.14, 0.44), t(rect, 0.86, 0.86)),
                CornerRadius::same(2),
                thin,
                StrokeKind::Inside,
            );
            painter.line_segment([t(rect, 0.5, 0.64), t(rect, 0.5, 0.14)], stroke);
            painter.line_segment([t(rect, 0.5, 0.14), t(rect, 0.32, 0.32)], thin);
            painter.line_segment([t(rect, 0.5, 0.14), t(rect, 0.68, 0.32)], thin);
        }
        Icon::Deploy => {
            painter.circle_stroke(rect.center(), rect.width() * 0.34, thin);
            painter.line_segment([t(rect, 0.5, 0.66), t(rect, 0.5, 0.28)], stroke);
            painter.line_segment([t(rect, 0.5, 0.28), t(rect, 0.34, 0.44)], thin);
            painter.line_segment([t(rect, 0.5, 0.28), t(rect, 0.66, 0.44)], thin);
        }
        Icon::Sliders => {
            for (i, fy) in [0.28, 0.5, 0.72].iter().enumerate() {
                painter.line_segment([t(rect, 0.14, *fy), t(rect, 0.86, *fy)], thin);
                let fx = [0.36, 0.64, 0.44][i];
                painter.circle_filled(t(rect, fx, *fy), rect.width() * 0.065, color);
            }
        }
        Icon::Cpu => {
            painter.rect_stroke(
                Rect::from_min_max(t(rect, 0.26, 0.26), t(rect, 0.74, 0.74)),
                CornerRadius::same(2),
                thin,
                StrokeKind::Inside,
            );
            for fx in [0.38, 0.5, 0.62] {
                painter.line_segment([t(rect, fx, 0.16), t(rect, fx, 0.26)], thin);
                painter.line_segment([t(rect, fx, 0.74), t(rect, fx, 0.84)], thin);
                painter.line_segment([t(rect, 0.16, fx), t(rect, 0.26, fx)], thin);
                painter.line_segment([t(rect, 0.74, fx), t(rect, 0.84, fx)], thin);
            }
        }
        Icon::Link => {
            painter.circle_stroke(t(rect, 0.32, 0.50), rect.width() * 0.16, thin);
            painter.circle_stroke(t(rect, 0.68, 0.50), rect.width() * 0.16, thin);
            painter.line_segment([t(rect, 0.42, 0.50), t(rect, 0.58, 0.50)], thin);
        }
        Icon::Info => {
            painter.circle_stroke(rect.center(), rect.width() * 0.34, thin);
            painter.line_segment([t(rect, 0.5, 0.46), t(rect, 0.5, 0.68)], stroke);
            painter.circle_filled(t(rect, 0.5, 0.34), width * 0.4, color);
        }
        Icon::Menu => {
            for fy in [0.30, 0.5, 0.70] {
                painter.line_segment([t(rect, 0.18, fy), t(rect, 0.82, fy)], stroke);
            }
        }
        Icon::Monitor => {
            painter.rect_stroke(
                Rect::from_min_max(t(rect, 0.12, 0.20), t(rect, 0.88, 0.70)),
                CornerRadius::same(2),
                thin,
                StrokeKind::Inside,
            );
            painter.line_segment([t(rect, 0.5, 0.70), t(rect, 0.5, 0.84)], thin);
            painter.line_segment([t(rect, 0.32, 0.84), t(rect, 0.68, 0.84)], thin);
        }
        Icon::Windows => {
            let size = rect.width() * 0.30;
            for (fx, fy) in [(0.12, 0.14), (0.54, 0.14), (0.12, 0.54), (0.54, 0.54)] {
                let min = t(rect, fx, fy);
                painter.rect_filled(
                    Rect::from_min_size(min, Vec2::splat(size)),
                    CornerRadius::same(1),
                    color,
                );
            }
        }
        Icon::Linux => {
            let head = Rect::from_min_max(t(rect, 0.34, 0.08), t(rect, 0.66, 0.40));
            painter.circle_filled(head.center(), head.width() * 0.5, color);
            let body = Rect::from_min_max(t(rect, 0.24, 0.36), t(rect, 0.76, 0.90));
            painter.rect_filled(body, CornerRadius::same(4), color);
            painter.circle_filled(t(rect, 0.40, 0.22), rect.width() * 0.045, theme::BG);
            painter.circle_filled(t(rect, 0.60, 0.22), rect.width() * 0.045, theme::BG);
        }
    }
}

// ---------------------------------------------------------------------------
// Animated buttons
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonStyle {
    Accent,
    Secondary,
    Danger,
}

/// Hand-painted button with eased hover glow, colour transition and a short
/// press animation. It keeps the same `ui.add(...)` / `ui.add_enabled(...)`
/// API as the previous `egui::Button` helpers.
pub struct AppButton {
    text: String,
    subtitle: Option<String>,
    style: ButtonStyle,
    min_size: Option<Vec2>,
    selected: bool,
}

impl AppButton {
    pub fn accent(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            subtitle: None,
            style: ButtonStyle::Accent,
            min_size: None,
            selected: false,
        }
    }

    pub fn secondary(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            subtitle: None,
            style: ButtonStyle::Secondary,
            min_size: None,
            selected: false,
        }
    }

    pub fn danger(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            subtitle: None,
            style: ButtonStyle::Danger,
            min_size: None,
            selected: false,
        }
    }

    pub fn min_size(mut self, size: Vec2) -> Self {
        self.min_size = Some(size);
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

impl egui::Widget for AppButton {
    fn ui(self, ui: &mut Ui) -> Response {
        let (font, text_base) = match self.style {
            ButtonStyle::Accent if self.subtitle.is_some() => (theme::semibold(12.5), theme::BG),
            ButtonStyle::Accent => (theme::semibold(14.0), theme::BG),
            ButtonStyle::Secondary => (theme::body_font(), theme::TEXT),
            ButtonStyle::Danger => (theme::body_font(), theme::ERROR),
        };
        let galley =
            ui.fonts(|fonts| fonts.layout_no_wrap(self.text.clone(), font.clone(), text_base));
        let subtitle_galley = self.subtitle.as_ref().map(|subtitle| {
            ui.fonts(|fonts| fonts.layout_no_wrap(subtitle.clone(), theme::small_font(), text_base))
        });
        let padding = Vec2::new(14.0, 7.0);
        let mut size = galley.size() + padding * 2.0;
        if let Some(subtitle) = &subtitle_galley {
            size.x = size.x.max(subtitle.size().x + padding.x * 2.0);
            size.y = size.y.max(42.0);
        }
        if let Some(min) = self.min_size {
            size = size.max(min);
        }
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let enabled = ui.is_enabled();
        let hovered = enabled && response.hovered();
        let pressed = enabled && response.is_pointer_button_down_on();
        let hover = ease_out_cubic(ui.ctx().animate_bool_with_time(
            response.id.with("hover"),
            hovered,
            0.15,
        ));
        let press = ease_out_cubic(ui.ctx().animate_bool_with_time(
            response.id.with("press"),
            pressed,
            0.06,
        ));
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let (base_fill, hover_fill, press_fill, base_border, hover_border, text_color) =
            match self.style {
                ButtonStyle::Accent => (
                    theme::ACCENT,
                    theme::blend(theme::ACCENT, theme::WHITE, 0.13),
                    theme::blend(theme::ACCENT, theme::BG, 0.22),
                    Color32::TRANSPARENT,
                    Color32::TRANSPARENT,
                    theme::BG,
                ),
                ButtonStyle::Secondary => (
                    theme::CARD_ALT,
                    theme::blend(theme::CARD_ALT, theme::WHITE, 0.07),
                    theme::blend(theme::CARD_ALT, theme::BG, 0.35),
                    theme::BORDER,
                    theme::blend(theme::BORDER, theme::ACCENT, 0.6),
                    theme::TEXT,
                ),
                ButtonStyle::Danger => (
                    theme::tint(theme::ERROR, 22),
                    theme::tint(theme::ERROR, 46),
                    theme::tint(theme::ERROR, 68),
                    theme::tint(theme::ERROR, 90),
                    theme::tint(theme::ERROR, 160),
                    theme::ERROR,
                ),
            };

        let base_fill = if self.selected && self.style == ButtonStyle::Secondary {
            theme::blend(theme::CARD_ALT, theme::ACCENT, 0.18)
        } else {
            base_fill
        };
        let base_border = if self.selected && self.style == ButtonStyle::Secondary {
            theme::blend(theme::BORDER, theme::ACCENT, 0.7)
        } else {
            base_border
        };
        let (fill, border, mut text_color) = if enabled {
            (
                theme::blend(
                    theme::blend(base_fill, hover_fill, hover),
                    press_fill,
                    press,
                ),
                theme::blend(base_border, hover_border, hover.max(press)),
                theme::blend(text_color, theme::WHITE, hover * 0.15),
            )
        } else {
            (
                theme::blend(base_fill, theme::BG, 0.55),
                theme::blend(base_border, theme::BG, 0.4),
                theme::blend(text_color, theme::MUTED, 0.5),
            )
        };
        if self.style == ButtonStyle::Accent && enabled {
            text_color = theme::BG;
        }

        let grow = 0.6 * hover - 0.9 * press;
        let paint_rect = rect.expand(grow);
        if ui.is_rect_visible(paint_rect) {
            let painter = ui.painter();
            if self.style == ButtonStyle::Accent && enabled {
                let glow = paint_rect.expand(2.5 + 3.0 * hover);
                painter.rect_filled(
                    glow,
                    CornerRadius::same(theme::RADIUS_CONTROL + 2),
                    theme::tint(theme::ACCENT, (12.0 + 26.0 * hover) as u8),
                );
            }
            painter.rect_filled(paint_rect, theme::control_radius(), fill);
            if border != Color32::TRANSPARENT {
                painter.rect_stroke(
                    paint_rect,
                    theme::control_radius(),
                    Stroke::new(1.0_f32, border),
                    StrokeKind::Inside,
                );
            }
            if let Some(subtitle) = &self.subtitle {
                painter.text(
                    Pos2::new(paint_rect.center().x, paint_rect.center().y - 8.0),
                    Align2::CENTER_CENTER,
                    &self.text,
                    font.clone(),
                    text_color,
                );
                painter.text(
                    Pos2::new(paint_rect.center().x, paint_rect.center().y + 7.0),
                    Align2::CENTER_CENTER,
                    subtitle,
                    theme::small_font(),
                    theme::tint(text_color, 190),
                );
            } else {
                painter.text(
                    paint_rect.center(),
                    Align2::CENTER_CENTER,
                    &self.text,
                    font,
                    text_color,
                );
            }
        }
        response
    }
}

/// A square icon button with hover feedback.
pub fn icon_button(ui: &mut Ui, icon: Icon, tooltip: &str, enabled: bool) -> Response {
    let size = 30.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let active = ui.is_enabled();
    let can_hover = response.hovered() && enabled && active;
    let hover = ease_out_cubic(ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        can_hover,
        0.14,
    ));
    let press = ease_out_cubic(ui.ctx().animate_bool_with_time(
        response.id.with("press"),
        can_hover && response.is_pointer_button_down_on(),
        0.06,
    ));
    if can_hover {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if hover > 0.01 {
            painter.rect_filled(
                rect.expand(0.5 * hover - 0.8 * press),
                theme::control_radius(),
                theme::tint(theme::HOVER, (210.0 * hover) as u8),
            );
        }
        let color = if !enabled || !active {
            theme::blend(theme::MUTED, theme::BG, 0.45)
        } else {
            theme::blend(theme::MUTED, theme::ACCENT, hover)
        };
        paint_icon(painter, rect.shrink(8.0), icon, color, 1.6);
    }
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

/// A 28 px circular icon button used on editor rows.
pub fn row_icon_button(ui: &mut Ui, icon: Icon, tooltip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let hovered = response.hovered();
    let hover = ease_out_cubic(ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        hovered,
        0.13,
    ));
    let press = ease_out_cubic(ui.ctx().animate_bool_with_time(
        response.id.with("press"),
        hovered && response.is_pointer_button_down_on(),
        0.06,
    ));
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.circle(
            rect.center(),
            13.5 + 0.8 * hover - 1.0 * press,
            theme::blend(theme::CARD, theme::CARD_ALT, hover),
            Stroke::new(
                1.0_f32,
                theme::blend(
                    theme::BORDER,
                    theme::blend(theme::BORDER, theme::ACCENT, 0.6),
                    hover,
                ),
            ),
        );
        paint_icon(
            painter,
            rect.shrink(7.0),
            icon,
            theme::blend(theme::MUTED, theme::ACCENT, hover),
            1.5,
        );
    }
    response.on_hover_text(tooltip)
}

/// A 34 px rounded monogram (row avatar).
pub fn monogram(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, theme::control_radius(), theme::CARD_ALT);
        painter.rect_stroke(
            rect,
            theme::control_radius(),
            Stroke::new(1.0_f32, theme::BORDER),
            StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            theme::mono(12.0),
            color,
        );
    }
    response
}

/// Small filled status dot.
pub fn dot(ui: &mut Ui, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().circle_filled(rect.center(), 3.5, color);
    }
    response
}

// ---------------------------------------------------------------------------
// Cards & structure
// ---------------------------------------------------------------------------

pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.5;
            ui.label(
                RichText::new(title)
                    .font(theme::title_font())
                    .color(theme::TEXT),
            );
            if !subtitle.is_empty() {
                ui.add_space(1.5);
                ui.label(
                    RichText::new(subtitle)
                        .font(theme::subtitle_font())
                        .color(theme::MUTED),
                );
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
    ui.add_space(10.5);
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::card_radius())
        .inner_margin(Margin::same(16))
        .show(ui, add)
        .inner
}

pub fn section_title(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(theme::card_title_font())
            .color(theme::TEXT),
    );
}

pub fn hint(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(theme::small_font())
            .color(theme::MUTED),
    );
}

pub fn overline(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text.to_uppercase())
            .font(theme::label_font())
            .color(theme::MUTED)
            .extra_letter_spacing(1.4),
    );
}

// ---------------------------------------------------------------------------
// Badges
// ---------------------------------------------------------------------------

pub fn badge(ui: &mut Ui, text: &str, color: Color32) {
    badge_bg(ui, text, color, theme::tint(color, 30));
}

pub fn badge_bg(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    let width = text_width(ui, text, 11.0) + 14.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 21.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, theme::badge_radius(), bg);
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            theme::semibold(11.0),
            fg,
        );
    }
}

/// A badge with a fixed 17 px height, matching the design system pills.
pub fn badge_compact(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    let width = text_width(ui, text, 11.0) + 14.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 17.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, theme::badge_radius(), bg);
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            theme::semibold(11.0),
            fg,
        );
    }
}

pub fn type_badge(ui: &mut Ui, label: &str) -> Response {
    let (fg, bg) = type_colors(label);
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(text_width(ui, label, 11.0) + 16.0, 21.0),
        Sense::hover(),
    );
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, theme::badge_radius(), bg);
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            theme::semibold(11.0),
            fg,
        );
    }
    response
}

pub fn type_colors(label: &str) -> (Color32, Color32) {
    match label {
        "winget" => (theme::AMBER, Color32::from_rgb(0x42, 0x20, 0x12)),
        "apt" => (theme::CYAN, Color32::from_rgb(0x0E, 0x22, 0x30)),
        "npm" => (theme::CYAN, Color32::from_rgb(0x0E, 0x22, 0x30)),
        "URL" | "url" => (theme::CYAN, Color32::from_rgb(0x0E, 0x22, 0x30)),
        "script" | "Script" => (theme::MUTED, theme::CARD_ALT),
        "appimage" | ".AppImage" => (theme::GREEN, theme::tint(theme::GREEN, 28)),
        ".deb" => (theme::AMBER, theme::tint(theme::AMBER, 28)),
        _ => (theme::MUTED, theme::CARD_ALT),
    }
}

pub fn state_chip(ui: &mut Ui, state: ActionRunState) {
    let (color, text) = match state {
        ActionRunState::Pending => (theme::MUTED, "en attente"),
        ActionRunState::Running => {
            let phase = (ui.input(|input| input.time) as f32 * 3.0).sin() * 0.5 + 0.5;
            (
                theme::blend(theme::CYAN, theme::WHITE, phase * 0.35),
                "en cours…",
            )
        }
        ActionRunState::Ok => (theme::GREEN, "terminé"),
        ActionRunState::Failed => (theme::ERROR, "échec"),
        ActionRunState::Skipped => (theme::AMBER, "ignoré"),
    };
    badge(ui, text, color);
}

pub fn ready_badge(ui: &mut Ui, ready: bool) {
    if ready {
        badge_bg(ui, "prêt", theme::GREEN, theme::tint(theme::GREEN, 34));
    } else {
        badge_bg(ui, "manquant", theme::MUTED, theme::CARD_ALT);
    }
}

fn text_width(ui: &Ui, text: &str, size: f32) -> f32 {
    ui.fonts(|fonts| {
        fonts
            .layout_no_wrap(text.to_string(), theme::semibold(size), theme::TEXT)
            .size()
            .x
    })
}

// ---------------------------------------------------------------------------
// Inputs
// ---------------------------------------------------------------------------

pub fn search_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let frame = Frame::new()
        .fill(theme::BG)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::control_radius())
        .inner_margin(Margin::symmetric(12, 0));
    let mut response = None;
    frame.show(ui, |ui| {
        ui.allocate_ui_with_layout(
            Vec2::new((width - 26.0).max(60.0), 34.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                response = Some(
                    ui.add(
                        TextEdit::singleline(text)
                            .frame(false)
                            .margin(Margin::ZERO)
                            .hint_text(RichText::new(hint).color(theme::MUTED))
                            .desired_width(f32::INFINITY),
                    ),
                );
                if !text.is_empty() {
                    let (rect, hit) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::click());
                    if hit.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if ui.is_rect_visible(rect) {
                        paint_icon(ui.painter(), rect, Icon::Close, theme::MUTED, 1.4);
                    }
                    if hit.clicked() {
                        text.clear();
                    }
                }
            },
        );
    });
    response.unwrap_or_else(|| ui.allocate_response(Vec2::ZERO, Sense::hover()))
}

/// Rounded filter pill with an eased hover/selection transition.
pub fn filter_chip(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let galley = ui
        .fonts(|fonts| fonts.layout_no_wrap(label.to_string(), theme::small_font(), theme::MUTED));
    let size = Vec2::new(galley.size().x + 24.0, 30.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let hover = ease_out_cubic(ui.ctx().animate_bool_with_time(
        response.id.with("chip_hover"),
        response.hovered(),
        0.13,
    ));
    let active = ease_out_cubic(ui.ctx().animate_bool_with_time(
        response.id.with("chip_selected"),
        selected,
        0.18,
    ));
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = theme::blend(
            theme::blend(
                theme::BG,
                theme::blend(theme::BG, theme::ACCENT, 0.05),
                hover,
            ),
            theme::blend(theme::BG, theme::ACCENT, 0.12),
            active,
        );
        painter.rect_filled(rect, CornerRadius::same(15), fill);
        painter.rect_stroke(
            rect,
            CornerRadius::same(15),
            Stroke::new(
                1.0_f32,
                theme::blend(
                    theme::blend(
                        theme::BORDER,
                        theme::blend(theme::BORDER, theme::ACCENT, 0.45),
                        hover,
                    ),
                    theme::ACCENT,
                    active,
                ),
            ),
            StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            theme::small_font(),
            theme::blend(
                theme::blend(theme::MUTED, theme::WHITE, hover * 0.25),
                theme::blend(theme::ACCENT, theme::WHITE, 0.35),
                active,
            ),
        );
    }
    response
}

/// Custom segmented control with a sliding active pill. Returns `true` when the
/// selection changed.
pub fn segmented<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let mut changed = false;
    Frame::new()
        .fill(theme::BG)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::control_radius())
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            // Fixed 26 px row: `ui.horizontal` would inflate it to interact_size.y.
            let row_width = ui.available_width();
            ui.allocate_ui_with_layout(
                Vec2::new(row_width, 26.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let count = options.len().max(1) as f32;
                    let width = ((ui.available_width() - 2.0 * (count - 1.0)) / count).max(24.0);
                    let mut rects = Vec::with_capacity(options.len());
                    let mut responses = Vec::with_capacity(options.len());
                    for _ in options {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::click());
                        rects.push(rect);
                        responses.push(response);
                    }
                    let active_index = options
                        .iter()
                        .position(|(option, _)| *option == *value)
                        .unwrap_or(0) as f32;
                    let anim = ui.ctx().animate_value_with_time(
                        responses
                            .first()
                            .map(|response| response.id.with("segmented_pill"))
                            .unwrap_or_else(|| ui.id().with("segmented_pill")),
                        active_index,
                        0.18,
                    );
                    if let (Some(first), Some(last)) = (rects.first(), rects.last()) {
                        let step = width + 2.0;
                        let pill = Rect::from_min_size(
                            Pos2::new(first.left() + anim * step, first.top()),
                            Vec2::new(last.right() - first.left(), first.height()),
                        );
                        // The last rect spans the pill width; clamp to a single slot.
                        let pill = Rect::from_min_size(pill.min, Vec2::new(width, first.height()));
                        if ui.is_rect_visible(pill) {
                            ui.painter()
                                .rect_filled(pill, theme::badge_radius(), theme::BORDER);
                        }
                    }
                    for (index, ((option, label), response)) in
                        options.iter().zip(responses.iter()).enumerate()
                    {
                        let distance = (anim - index as f32).abs().min(1.0);
                        let active_t = 1.0 - distance;
                        let rect = rects[index];
                        if ui.is_rect_visible(rect) {
                            let painter = ui.painter();
                            let hover = ui.ctx().animate_bool_with_time(
                                response.id.with("hover"),
                                response.hovered(),
                                0.12,
                            );
                            if active_t < 0.99 {
                                let fill = theme::tint(
                                    theme::HOVER,
                                    (200.0 * hover * (1.0 - active_t)) as u8,
                                );
                                painter.rect_filled(rect, theme::badge_radius(), fill);
                            }
                            painter.text(
                                rect.center(),
                                Align2::CENTER_CENTER,
                                *label,
                                theme::body_font(),
                                theme::blend(theme::MUTED, theme::WHITE, active_t.max(hover * 0.5)),
                            );
                        }
                        if response.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if response.clicked() && *value != *option {
                            *value = *option;
                            changed = true;
                        }
                    }
                },
            );
        });
    changed
}

/// Custom toggle switch (track 33x19, knob 12), as on the design sheet.
pub fn toggle(ui: &mut Ui, value: &mut bool) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(33.0, 19.0), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let t = ease_out_cubic(ui.ctx().animate_bool_with_time(
            response.id.with("toggle"),
            *value,
            0.18,
        ));
        let hover = ease_out_cubic(ui.ctx().animate_bool_with_time(
            response.id.with("hover"),
            response.hovered(),
            0.12,
        ));
        let painter = ui.painter();
        let track = theme::blend(
            theme::blend(Color32::from_rgb(0x3A, 0x41, 0x50), theme::ACCENT, t),
            theme::WHITE,
            hover * 0.06,
        );
        painter.rect_filled(rect, CornerRadius::same(9), track);
        let cx = rect.left() + 9.5 + (rect.width() - 19.0) * t;
        painter.circle_filled(
            Pos2::new(cx, rect.center().y),
            6.0 + 0.4 * hover,
            theme::WHITE,
        );
    }
    response
}

/// Custom accent checkbox. Returns `true` when the value changed.
pub fn checkbox(ui: &mut Ui, value: &mut bool, label: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let (rect, mut response) = ui.allocate_exact_size(Vec2::splat(19.0), Sense::click());
        if response.clicked() {
            *value = !*value;
            response.mark_changed();
            changed = true;
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if ui.is_rect_visible(rect) {
            let t = ease_out_cubic(ui.ctx().animate_bool_with_time(
                response.id.with("check"),
                *value,
                0.16,
            ));
            let hover = ui.ctx().animate_bool_with_time(
                response.id.with("hover"),
                response.hovered(),
                0.12,
            );
            let painter = ui.painter();
            let fill = theme::blend(
                theme::blend(theme::CONSOLE, theme::ACCENT, t),
                theme::ACCENT,
                hover * 0.18,
            );
            painter.rect_filled(rect, theme::badge_radius(), fill);
            painter.rect_stroke(
                rect,
                theme::badge_radius(),
                Stroke::new(
                    1.0_f32,
                    theme::blend(theme::BORDER, theme::ACCENT, t.max(hover * 0.5)),
                ),
                StrokeKind::Inside,
            );
            if t > 0.02 {
                paint_icon(
                    painter,
                    rect.shrink(4.0),
                    Icon::Check,
                    theme::tint(theme::WHITE, (255.0 * t) as u8),
                    1.8,
                );
            }
        }
        let label_response = ui.add(
            egui::Label::new(
                RichText::new(label)
                    .font(theme::body_font())
                    .color(theme::TEXT),
            )
            .sense(Sense::click()),
        );
        if label_response.clicked() {
            *value = !*value;
            changed = true;
        }
    });
    changed
}

pub fn progress_bar(ui: &mut Ui, fraction: f32, height: f32) {
    let target = fraction.clamp(0.0, 1.0);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let fraction = ui
        .ctx()
        .animate_value_with_time(response.id.with("progress"), target, 0.28)
        .clamp(0.0, 1.0);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            CornerRadius::same((height / 2.0) as u8),
            theme::BORDER,
        );
        if fraction > 0.0 {
            let mut filled = rect;
            filled.set_width((rect.width() * fraction).max(height));
            painter.rect_filled(
                filled,
                CornerRadius::same((height / 2.0) as u8),
                theme::ACCENT,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Action helpers shared by the editor, system and install views
// ---------------------------------------------------------------------------

pub fn offline_ready(action: &Action) -> bool {
    if !action.options().enabled {
        return false;
    }
    match action.source() {
        None => true,
        Some(ArtifactSource::None) => true,
        Some(ArtifactSource::Url { .. }) => false,
        Some(ArtifactSource::Github { .. }) => false,
        Some(ArtifactSource::Bundled { path }) => !path.trim().is_empty(),
        Some(ArtifactSource::Local { path }) => {
            !path.trim().is_empty() && crate::core::util::expand_home(path).exists()
        }
    }
}

pub fn action_command(action: &Action) -> String {
    use crate::model::Action;
    match action {
        Action::Winget(a) => {
            let mut cmd = format!("winget install {}", a.package);
            if !a.extra_args.is_empty() {
                cmd.push(' ');
                cmd.push_str(&a.extra_args.join(" "));
            }
            cmd
        }
        Action::Apt(a) => {
            let mut cmd = format!("apt-get install -y {}", a.packages.join(" "));
            if !a.extra_args.is_empty() {
                cmd.push(' ');
                cmd.push_str(&a.extra_args.join(" "));
            }
            cmd
        }
        Action::Npm(a) => format!(
            "npm install {} {}",
            if a.global { "-g" } else { "" },
            a.packages.join(" ")
        )
        .replace("  ", " "),
        Action::Script(a) => {
            if !a.inline.trim().is_empty() {
                a.inline.lines().next().unwrap_or("").trim().to_string()
            } else {
                a.source.describe()
            }
        }
        Action::Installer(a) => a.source.describe(),
        Action::AppImage(a) => a.source.describe(),
        Action::FileCopy(a) => {
            if a.source.is_none() {
                format!("cp ? {}", a.destination)
            } else {
                format!("cp {} {}", a.source.describe(), a.destination)
            }
        }
        Action::Wallpaper(a) => format!("wallpaper {}", a.source.describe()),
        Action::Theme(a) => format!(
            "theme {}{}",
            a.name,
            match a.dark_mode {
                Some(true) => " · sombre",
                Some(false) => " · clair",
                None => "",
            }
        ),
        Action::Command(a) => {
            if a.args.is_empty() {
                a.program.clone()
            } else {
                format!("{} {}", a.program, a.args.join(" "))
            }
        }
    }
}

/// Turn a package identifier such as `Microsoft.VisualStudioCode` into a
/// readable label (`Visual Studio Code`). Well-known identifiers are spelled
/// out exactly like the design mockups.
pub fn pretty_package(id: &str) -> String {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let known = match trimmed.to_ascii_lowercase().as_str() {
        "microsoft.visualstudiocode" | "microsoft.vscode" => Some("Visual Studio Code"),
        "microsoft.visualstudio.2022.community" => Some("Visual Studio 2022"),
        "git.git" => Some("Git"),
        "openjs.nodejs.lts" => Some("Node.js LTS"),
        "openjs.nodejs" => Some("Node.js"),
        "docker.dockerdesktop" => Some("Docker Desktop"),
        "discord.discord" => Some("Discord"),
        "microsoft.powershell" => Some("PowerShell"),
        "microsoft.windowsterminal" => Some("Windows Terminal"),
        "google.chrome" => Some("Google Chrome"),
        "mozilla.firefox" => Some("Mozilla Firefox"),
        "valve.steam" => Some("Steam"),
        "spotify.spotify" => Some("Spotify"),
        "rustlang.rustup" => Some("Rustup"),
        _ => None,
    };
    if let Some(name) = known {
        return name.to_string();
    }

    // Generic fallback: keep the product segment and split CamelCase words.
    let mut segments: Vec<&str> = trimmed.split('.').filter(|s| !s.is_empty()).collect();
    let mut product = segments.pop().unwrap_or(trimmed);
    if product.chars().count() <= 3 {
        if let Some(previous) = segments.pop() {
            product = previous;
        }
    }
    let mut out = String::with_capacity(product.len() + 4);
    let mut previous_lower = false;
    for c in product.chars() {
        if c == '-' || c == '_' {
            out.push(' ');
            previous_lower = false;
            continue;
        }
        if c.is_uppercase() && previous_lower {
            out.push(' ');
        }
        out.push(c);
        previous_lower = c.is_lowercase() || c.is_numeric();
    }
    out.trim().to_string()
}

/// Two-letter monogram derived from a friendly display name: initials for
/// multi-word names (`Visual Studio Code` → `VS`), first two letters otherwise.
pub fn monogram_from_name(name: &str) -> String {
    let words: Vec<&str> = name
        .split_whitespace()
        .filter(|word| word.chars().any(|c| c.is_alphanumeric()))
        .collect();
    let letters: String = if words.len() >= 2 {
        words
            .iter()
            .filter_map(|word| word.chars().find(|c| c.is_alphanumeric()))
            .take(2)
            .collect()
    } else if let Some(word) = words.first() {
        let clean: String = word
            .chars()
            .filter(|c| c.is_alphanumeric())
            .take(2)
            .collect();
        clean
    } else {
        String::new()
    };
    let mut chars = letters.chars();
    match (chars.next(), chars.next()) {
        (Some(a), Some(b)) => format!("{}{}", a.to_uppercase(), b.to_lowercase()),
        (Some(a), None) => a.to_uppercase().to_string(),
        _ => "??".into(),
    }
}

pub fn action_monogram(action: &Action, name: &str) -> String {
    use crate::model::Action;
    match action {
        Action::Script(_) | Action::Command(_) => ">_".into(),
        Action::FileCopy(_) => "Df".into(),
        Action::Wallpaper(_) => "Wp".into(),
        Action::Theme(_) => "Th".into(),
        Action::AppImage(_) => "Ai".into(),
        _ => monogram_from_name(name),
    }
}

pub fn monogram_color(action: &Action) -> Color32 {
    use crate::model::Action;
    match action {
        Action::Winget(_) => theme::blend(theme::AMBER, theme::WHITE, 0.25),
        Action::Apt(_) | Action::Npm(_) => theme::CYAN,
        Action::Script(_) | Action::Command(_) => theme::GREEN,
        Action::Installer(_) | Action::AppImage(_) => theme::CYAN,
        Action::FileCopy(_) => theme::MUTED,
        Action::Wallpaper(_) => theme::AMBER,
        Action::Theme(_) => theme::CYAN,
    }
}

pub fn action_filter_label(action: &Action) -> &'static str {
    use crate::model::Action;
    match action {
        Action::Winget(_) => "winget",
        Action::Apt(_) => "apt",
        Action::Npm(_) => "npm",
        Action::Script(_) => "Script",
        Action::Installer(a) => match a.format {
            crate::model::InstallerFormat::Deb => ".deb",
            _ => "URL",
        },
        Action::AppImage(_) => ".AppImage",
        Action::FileCopy(_) => "Fichier",
        Action::Wallpaper(_) => "Wallpaper",
        Action::Theme(_) => "Thème",
        Action::Command(_) => "Script",
    }
}

// ---------------------------------------------------------------------------
// Misc helpers
// ---------------------------------------------------------------------------

pub fn truncate(input: &str, max: usize) -> String {
    if input.chars().count() <= max {
        return input.to_string();
    }
    let mut out: String = input.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

pub fn edit_string_list(
    ui: &mut Ui,
    id: &str,
    label: &str,
    items: &mut Vec<String>,
    hint_text: &str,
    rows: usize,
) {
    ui.push_id(id, |ui| {
        ui.label(
            RichText::new(label)
                .font(theme::small_font())
                .color(theme::MUTED),
        );
        let mut text = items.join("\n");
        let response = ui.add(
            TextEdit::multiline(&mut text)
                .desired_rows(rows)
                .desired_width(f32::INFINITY)
                .hint_text(hint_text)
                .code_editor(),
        );
        if response.changed() {
            *items = text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_string)
                .collect();
        }
    });
}

/// Open the native file picker and return the chosen path.
///
/// `extensions` is used to filter the dialog (`.exe`, `.msi`, `.deb`, …).
pub fn pick_file(extensions: &[&str]) -> Option<String> {
    let mut dialog = rfd::FileDialog::new();
    if !extensions.is_empty() {
        let filters: Vec<&str> = extensions.to_vec();
        dialog = dialog.add_filter(format!("Fichiers .{}", extensions.join(" / .")), &filters);
    }
    dialog
        .pick_file()
        .map(|path| path.to_string_lossy().to_string())
}

/// Segmented control for the wallpaper mode (image / solid colour / gradient).
pub fn wallpaper_mode_selector(ui: &mut Ui, mode: &mut WallpaperMode) -> bool {
    let options = WallpaperMode::ALL.map(|mode| (mode, mode.label()));
    segmented(ui, mode, &options)
}

/// Colour swatch button (`#RRGGBB`) followed by the current value.
pub fn color_field(ui: &mut Ui, label: &str, hex: &mut String) -> bool {
    let mut rgb = crate::core::util::parse_hex_color(hex).unwrap_or([0x1B, 0x23, 0x2F]);
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .font(theme::small_font())
                .color(theme::MUTED),
        );
        if ui.color_edit_button_srgb(&mut rgb).changed() {
            *hex = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
            changed = true;
        }
        ui.label(
            RichText::new(hex.to_uppercase())
                .font(theme::mono(11.0))
                .color(theme::TEXT),
        );
    });
    changed
}

/// Import button for a local wallpaper image. Selecting the file opens the
/// native file explorer (same behaviour as the installer import button).
pub fn image_picker(ui: &mut Ui, source: &mut ArtifactSource) -> bool {
    const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp"];
    let path = source.local_path().unwrap_or("").to_string();
    let has_file = !path.trim().is_empty();
    let name = std::path::Path::new(&path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let label = if has_file {
            format!("Changer d'image…  ({name})")
        } else {
            "Choisir une image…".to_string()
        };
        if ui
            .add(theme::secondary_button(label).min_size(Vec2::new(200.0, 30.0)))
            .clicked()
        {
            if let Some(file) = pick_file(IMAGE_EXTENSIONS) {
                *source = ArtifactSource::Local { path: file };
                changed = true;
            }
        }
        if has_file && ui.small_button("Effacer").clicked() {
            *source = ArtifactSource::Local {
                path: String::new(),
            };
            changed = true;
        }
    });
    if has_file {
        hint(ui, &path);
    }
    changed
}

/// Source picker shared by every action that carries an `ArtifactSource`.
///
/// `extensions` drives the automatic GitHub-release asset selection: for an
/// installer they are the format extensions (`.exe`, `.msi`, …), for an
/// AppImage it is `appimage`, and an empty list means "first asset".
pub fn source_editor(
    ui: &mut Ui,
    id: &str,
    source: &mut ArtifactSource,
    allow_none: bool,
    extensions: &[&str],
) {
    ui.push_id(id, |ui| {
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Kind {
            None,
            Url,
            Local,
            Github,
            Bundled,
        }
        let current = match source {
            ArtifactSource::None => Kind::None,
            ArtifactSource::Url { .. } => Kind::Url,
            ArtifactSource::Local { .. } => Kind::Local,
            ArtifactSource::Github { .. } => Kind::Github,
            ArtifactSource::Bundled { .. } => Kind::Bundled,
        };
        let mut kind = current;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(
                RichText::new("Source")
                    .font(theme::small_font())
                    .color(theme::MUTED),
            );
            let mut source_button = |ui: &mut Ui, value: Kind, label: &str, tip: &str| {
                let response = ui.add(
                    theme::secondary_button(label)
                        .selected(kind == value)
                        .min_size(Vec2::new(0.0, 26.0)),
                );
                if response.clicked() {
                    kind = value;
                }
                response.on_hover_text(tip);
            };
            if allow_none {
                source_button(
                    ui,
                    Kind::None,
                    "Aucune",
                    "Contenu écrit directement dans le profil",
                );
            }
            source_button(
                ui,
                Kind::Local,
                "Fichier importé",
                "Ouvre l'explorateur de fichiers",
            );
            source_button(ui, Kind::Url, "URL", "Coller un lien de téléchargement");
            source_button(
                ui,
                Kind::Github,
                "GitHub",
                "Dernière release d'un dépôt GitHub",
            );
        });
        if kind != current {
            *source = match kind {
                Kind::None => ArtifactSource::None,
                Kind::Url => ArtifactSource::Url {
                    url: source.url().unwrap_or("").to_string(),
                },
                Kind::Local => ArtifactSource::Local {
                    path: source.local_path().unwrap_or("").to_string(),
                },
                Kind::Github => {
                    let (repo, asset) = source.github().unwrap_or(("", ""));
                    ArtifactSource::Github {
                        repo: repo.to_string(),
                        asset: asset.to_string(),
                    }
                }
                Kind::Bundled => ArtifactSource::Bundled {
                    path: source.bundled_path().unwrap_or("").to_string(),
                },
            };
            // Choosing "local file" opens the file explorer right away.
            if kind == Kind::Local {
                if let ArtifactSource::Local { path } = source {
                    if path.trim().is_empty() {
                        if let Some(file) = pick_file(extensions) {
                            *path = file;
                        }
                    }
                }
            }
        }
        match source {
            ArtifactSource::None => {}
            ArtifactSource::Url { url } => {
                ui.add(
                    TextEdit::singleline(url)
                        .desired_width(f32::INFINITY)
                        .hint_text("https://exemple.com/installateur.exe"),
                );
                hint(
                    ui,
                    "En mode autonome, ce fichier sera téléchargé et inclus dans l'archive.",
                );
            }
            ArtifactSource::Local { path } => {
                let has_file = !path.trim().is_empty();
                let name = std::path::Path::new(path)
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default();
                let label = if has_file {
                    format!("Changer de fichier…  ({name})")
                } else {
                    "Choisir un fichier…".to_string()
                };
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new(label).min_size(Vec2::new(240.0, 30.0)))
                        .clicked()
                    {
                        if let Some(file) = pick_file(extensions) {
                            *path = file;
                        }
                    }
                    if has_file && ui.small_button("Effacer").clicked() {
                        path.clear();
                    }
                });
                if has_file {
                    hint(ui, path);
                }
                hint(
                    ui,
                    "Clique sur le bouton pour choisir le fichier sur ton disque.",
                );
            }
            ArtifactSource::Github { repo, asset: _ } => {
                ui.add(
                    TextEdit::singleline(repo)
                        .desired_width(f32::INFINITY)
                        .hint_text("https://github.com/owner/repo"),
                );
                let suffix = if extensions.is_empty() {
                    "le premier asset de la release".to_string()
                } else {
                    format!("le dernier asset .{}", extensions.join(" / ."))
                };
                hint(
                    ui,
                    "Colle le lien du dépôt (ou du fichier) GitHub : BootCrate \
                     télécharge automatiquement le dernier asset publié.",
                );
                hint(ui, &format!("Sélection automatique = {suffix}."));
                hint(
                    ui,
                    "La release est résolue au moment de l'installation ou de \
                     l'export hors ligne.",
                );
            }
            ArtifactSource::Bundled { path } => {
                ui.add(
                    TextEdit::singleline(path)
                        .desired_width(f32::INFINITY)
                        .hint_text("packages/mon-installateur.exe"),
                );
                hint(
                    ui,
                    "Chemin relatif à la racine de l'archive (généralement rempli automatiquement).",
                );
            }
        }
    });
}

// Keep the `FontId` import meaningful for downstream helpers.
#[allow(dead_code)]
fn _font(_: FontId) {}
