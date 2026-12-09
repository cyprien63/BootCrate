//! "Système & Apparence" view: wallpaper and theme/appearance settings.
//! Every control edits real profile actions so the result is exported and
//! replayed like the rest of the provisioning plan.

use crate::app::{App, Tab};
use crate::model::{Action, ActionKind, ArtifactSource, ThemeAction, WallpaperMode};
use crate::ui::theme;
use crate::ui::widgets;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Layout, Pos2, Rect, RichText, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};

const CARD_HEIGHT: f32 = 307.0;
/// Card content height: outer 307 − 2 px border − 2 × 16 px padding.
const CARD_INNER_HEIGHT: f32 = 273.0;
/// Section title row used by the two top cards.
const TITLE_ROW: f32 = 19.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum FitMode {
    Fill,
    Fit,
    Stretch,
    Center,
}

impl FitMode {
    fn from_str(value: &str) -> Self {
        match value {
            "fit" => FitMode::Fit,
            "stretch" => FitMode::Stretch,
            "center" => FitMode::Center,
            _ => FitMode::Fill,
        }
    }

    fn key(self) -> &'static str {
        match self {
            FitMode::Fill => "fill",
            FitMode::Fit => "fit",
            FitMode::Stretch => "stretch",
            FitMode::Center => "center",
        }
    }
}

enum HeaderAction {
    None,
    Edit(usize),
    Add,
}

pub fn show(app: &mut App, ui: &mut Ui) {
    widgets::page_header(
        ui,
        "Système & Apparence",
        "Appliqué après l'installation des paquets",
        |_ui| {},
    );

    let gutter = 17.0;
    let column = ((ui.available_width() - gutter) / 2.0).max(260.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.allocate_ui_with_layout(
            Vec2::new(column, CARD_HEIGHT),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(column);
                wallpaper_card(app, ui);
            },
        );
        ui.add_space(gutter);
        ui.allocate_ui_with_layout(
            Vec2::new(column, CARD_HEIGHT),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(column);
                theme_card(app, ui);
            },
        );
    });
}

fn find_action(profile: &crate::model::Profile, pred: impl Fn(&Action) -> bool) -> Option<usize> {
    profile.actions.iter().position(pred)
}

fn mark_dirty(app: &mut App) {
    app.store.profiles[app.selected].touch();
    app.dirty = true;
}

fn edit_in_editor(app: &mut App, index: usize) {
    app.editor.expanded = Some(index);
    app.tab = Tab::Editor;
}

/// Fixed-height card header. The title itself opens the action in the editor;
/// the ghost "+ label" control appears only when the profile has no action yet.
fn card_header(ui: &mut Ui, title: &str, index: Option<usize>, add_label: &str) -> HeaderAction {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, TITLE_ROW), Sense::hover());
    let mut action = HeaderAction::None;

    if ui.is_rect_visible(rect) {
        ui.painter().text(
            Pos2::new(rect.left(), rect.center().y),
            Align2::LEFT_CENTER,
            title,
            theme::card_title_font(),
            theme::TEXT,
        );
    }

    if let Some(index) = index {
        let response = ui.interact(rect, ui.id().with(("card-title", title)), Sense::click());
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if response.clicked() {
            action = HeaderAction::Edit(index);
        }
        response.on_hover_text("Ouvrir dans l'éditeur");
    } else {
        let button = Rect::from_min_size(
            Pos2::new(rect.right() - 88.0, rect.top()),
            Vec2::new(88.0, TITLE_ROW),
        );
        let response = ui.interact(button, ui.id().with(("card-add", title)), Sense::click());
        if ui.is_rect_visible(button) {
            ui.painter().text(
                Pos2::new(button.right(), button.center().y),
                Align2::RIGHT_CENTER,
                format!("+  {add_label}"),
                theme::small_font(),
                if response.hovered() {
                    theme::ACCENT
                } else {
                    theme::MUTED
                },
            );
        }
        if response.clicked() {
            action = HeaderAction::Add;
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    action
}

// ---------------------------------------------------------------------------
// Wallpaper
// ---------------------------------------------------------------------------

fn wallpaper_card(app: &mut App, ui: &mut Ui) {
    let index = find_action(app.current_profile(), |a| matches!(a, Action::Wallpaper(_)));
    let mut header = HeaderAction::None;
    let mut changed = false;

    widgets::card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.set_min_height(CARD_INNER_HEIGHT);
        header = card_header(ui, "Fond d'écran", index, "Ajouter");
        ui.add_space(10.0);

        let Some(index) = index else {
            widgets::hint(
                ui,
                "Aucun fond d'écran configuré. Ajoutez une image, une couleur ou un dégradé.",
            );
            return;
        };

        let (mode, color, start, end, angle) =
            if let Action::Wallpaper(action) = &app.store.profiles[app.selected].actions[index] {
                (
                    action.mode,
                    action.color.clone(),
                    action.gradient_start.clone(),
                    action.gradient_end.clone(),
                    action.gradient_angle,
                )
            } else {
                (
                    WallpaperMode::Image,
                    crate::model::default_wallpaper_color(),
                    crate::model::default_wallpaper_color(),
                    crate::model::default_wallpaper_gradient_end(),
                    crate::model::default_wallpaper_angle(),
                )
            };
        wallpaper_preview(ui, 94.0, mode, &color, &start, &end, angle);

        ui.add_space(9.0);
        let action = match &mut app.store.profiles[app.selected].actions[index] {
            Action::Wallpaper(action) => action,
            _ => return,
        };
        let previous_mode = action.mode;
        changed |= widgets::wallpaper_mode_selector(ui, &mut action.mode);
        if action.mode != previous_mode
            && action.mode == WallpaperMode::Image
            && matches!(action.source, ArtifactSource::None)
        {
            action.source = ArtifactSource::Local {
                path: String::new(),
            };
        }
        ui.add_space(8.0);

        match action.mode {
            WallpaperMode::Image => {
                if !matches!(action.source, ArtifactSource::Local { .. }) {
                    widgets::hint(
                        ui,
                        &format!("Source actuelle : {}", action.source.describe()),
                    );
                }
                changed |= widgets::image_picker(ui, &mut action.source);
                ui.add_space(8.0);
                let mut fit = FitMode::from_str(&action.fit);
                if widgets::segmented(
                    ui,
                    &mut fit,
                    &[
                        (FitMode::Fill, "Remplir"),
                        (FitMode::Fit, "Ajuster"),
                        (FitMode::Stretch, "Étirer"),
                        (FitMode::Center, "Centrer"),
                    ],
                ) {
                    action.fit = fit.key().to_string();
                    changed = true;
                }
            }
            WallpaperMode::Solid => {
                changed |= widgets::color_field(ui, "Couleur", &mut action.color);
                widgets::hint(
                    ui,
                    "Une image 1920 × 1080 est générée localement lors de l'installation.",
                );
            }
            WallpaperMode::Gradient => {
                changed |= widgets::color_field(ui, "Début", &mut action.gradient_start);
                changed |= widgets::color_field(ui, "Fin", &mut action.gradient_end);
                ui.add_space(4.0);
                changed |= ui
                    .add(
                        egui::Slider::new(&mut action.gradient_angle, 0.0..=360.0)
                            .suffix("°")
                            .text("Angle"),
                    )
                    .changed();
                widgets::hint(
                    ui,
                    "Le dégradé est rendu localement, aucun fichier à emporter.",
                );
            }
        }
    });

    match header {
        HeaderAction::Edit(index) => edit_in_editor(app, index),
        HeaderAction::Add => {
            app.store.profiles[app.selected]
                .actions
                .push(Action::default_for(ActionKind::Wallpaper));
            mark_dirty(app);
        }
        HeaderAction::None => {}
    }
    if changed {
        mark_dirty(app);
    }
}

fn wallpaper_preview(
    ui: &mut Ui,
    height: f32,
    mode: WallpaperMode,
    color: &str,
    start: &str,
    end: &str,
    angle: f32,
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter();
    painter.rect_filled(rect, theme::card_radius(), theme::CONSOLE);
    let inner = rect.shrink(1.0);
    let radius = theme::RADIUS_CARD as f32;

    if mode == WallpaperMode::Solid {
        let fill = crate::core::util::parse_hex_color(color)
            .map(|[r, g, b]| Color32::from_rgb(r, g, b))
            .unwrap_or(theme::SURFACE);
        painter.rect_filled(inner, radius, fill);
        painter.rect_stroke(
            rect,
            theme::card_radius(),
            Stroke::new(1.0_f32, theme::BORDER),
            StrokeKind::Inside,
        );
        return;
    }

    let (start, end) = if mode == WallpaperMode::Gradient {
        let parse = |hex: &str, fallback: Color32| {
            crate::core::util::parse_hex_color(hex)
                .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                .unwrap_or(fallback)
        };
        (parse(start, theme::SURFACE), parse(end, theme::ACCENT))
    } else {
        (
            Color32::from_rgb(0x1B, 0x23, 0x2F),
            Color32::from_rgb(0x39, 0x1A, 0x0C),
        )
    };

    let (dx, dy) = if mode == WallpaperMode::Gradient {
        let radians = angle.to_radians();
        (radians.cos(), radians.sin())
    } else {
        (0.765, 0.26)
    };
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for v in [0.0_f32, 1.0] {
        for u in [0.0_f32, 1.0] {
            let projection = u * dx + v * dy;
            min = min.min(projection);
            max = max.max(projection);
        }
    }
    let span = (max - min).max(f32::EPSILON);

    let cols = 64;
    let rows = 48;
    for row in 0..rows {
        let y0 = inner.top() + inner.height() * row as f32 / rows as f32;
        let y1 = inner.top() + inner.height() * (row + 1) as f32 / rows as f32;
        let cy = (y0 + y1) * 0.5;
        let inset = corner_inset(cy, inner, radius);
        let left = inner.left() + inset;
        let right = inner.right() - inset;
        for col in 0..cols {
            let x0 = left + (right - left) * col as f32 / cols as f32;
            let x1 = left + (right - left) * (col + 1) as f32 / cols as f32;
            let tx = (((x0 + x1) * 0.5) - inner.left()) / inner.width();
            let ty = (cy - inner.top()) / inner.height();
            let t = if mode == WallpaperMode::Gradient {
                ((tx * dx + ty * dy) - min) / span
            } else {
                (tx * 0.765 + ty * 0.26 - 0.045).clamp(0.0, 1.0)
            };
            let color = if mode == WallpaperMode::Gradient {
                theme::blend(start, end, t)
            } else if t < 0.5 {
                theme::blend(start, Color32::from_rgb(0x0F, 0x11, 0x15), t * 2.0)
            } else {
                theme::blend(Color32::from_rgb(0x0F, 0x11, 0x15), end, (t - 0.5) * 2.0)
            };
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1)),
                CornerRadius::ZERO,
                color,
            );
        }
    }
    painter.rect_stroke(
        rect,
        theme::card_radius(),
        Stroke::new(1.0_f32, theme::BORDER),
        StrokeKind::Inside,
    );
}

/// Horizontal inset of a rounded rectangle at the given y.
fn corner_inset(y: f32, rect: Rect, radius: f32) -> f32 {
    let dist = (y - rect.top()).min(rect.bottom() - y).clamp(0.0, radius);
    if dist >= radius {
        0.0
    } else {
        let dy = radius - dist;
        radius - (radius * radius - dy * dy).max(0.0).sqrt()
    }
}

// ---------------------------------------------------------------------------
// Theme & settings
// ---------------------------------------------------------------------------

fn theme_card(app: &mut App, ui: &mut Ui) {
    let index = find_action(app.current_profile(), |a| matches!(a, Action::Theme(_)));
    let (mut dark, mut show_extensions, mut show_hidden, mut auto_hide, mut developer) =
        if let Some(index) = index {
            if let Action::Theme(theme) = &app.store.profiles[app.selected].actions[index] {
                (
                    theme.dark_mode.unwrap_or(true),
                    theme.show_extensions,
                    theme.show_hidden,
                    theme.auto_hide_taskbar,
                    theme.developer_mode,
                )
            } else {
                (true, true, false, false, false)
            }
        } else {
            (true, true, false, false, false)
        };

    let mut header = HeaderAction::None;
    let mut changed = false;

    widgets::card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.set_min_height(CARD_INNER_HEIGHT);
        header = card_header(ui, "Thème & Paramètres", index, "Ajouter");
        ui.add_space(14.5);

        changed |= widgets::segmented(ui, &mut dark, &[(true, "Sombre"), (false, "Clair")]);

        ui.add_space(14.0);
        changed |= toggle_row(
            ui,
            "Afficher les extensions de fichiers",
            &mut show_extensions,
        );
        ui.add_space(15.0);
        changed |= toggle_row(ui, "Afficher les fichiers cachés", &mut show_hidden);
        ui.add_space(15.0);
        changed |= toggle_row(
            ui,
            "Barre des tâches masquée automatiquement",
            &mut auto_hide,
        );
        ui.add_space(15.0);
        changed |= toggle_row(ui, "Activer le mode développeur", &mut developer);
    });

    match header {
        HeaderAction::Edit(index) => edit_in_editor(app, index),
        HeaderAction::Add => {
            app.store.profiles[app.selected]
                .actions
                .push(Action::default_for(ActionKind::Theme));
            mark_dirty(app);
        }
        HeaderAction::None => {}
    }

    if changed {
        let index = match find_action(app.current_profile(), |a| matches!(a, Action::Theme(_))) {
            Some(index) => index,
            None => {
                app.store.profiles[app.selected]
                    .actions
                    .push(Action::Theme(ThemeAction {
                        options: Default::default(),
                        name: "Apparence".into(),
                        gtk_theme: String::new(),
                        icon_theme: String::new(),
                        cursor_theme: String::new(),
                        dark_mode: Some(dark),
                        show_extensions,
                        show_hidden,
                        auto_hide_taskbar: auto_hide,
                        developer_mode: developer,
                    }));
                app.store.profiles[app.selected].actions.len() - 1
            }
        };
        if let Action::Theme(theme) = &mut app.store.profiles[app.selected].actions[index] {
            theme.dark_mode = Some(dark);
            theme.show_extensions = show_extensions;
            theme.show_hidden = show_hidden;
            theme.auto_hide_taskbar = auto_hide;
            theme.developer_mode = developer;
        }
        mark_dirty(app);
    }
}

fn toggle_row(ui: &mut Ui, label: &str, value: &mut bool) -> bool {
    let width = ui.available_width();
    let mut changed = false;
    ui.allocate_ui_with_layout(
        Vec2::new(width, TITLE_ROW),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(
                RichText::new(label)
                    .font(theme::body_font())
                    .color(theme::TEXT),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                changed = widgets::toggle(ui, value).changed();
            });
        },
    );
    changed
}
