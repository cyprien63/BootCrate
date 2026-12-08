//! "Système & Apparence" view: wallpaper, theme, dotfiles and post-install
//! commands. Every control edits real profile actions so the result is exported
//! and replayed like the rest of the provisioning plan.

use crate::app::{App, Tab};
use crate::model::{
    Action, ActionKind, ArtifactSource, CommandAction, FileCopyAction, ThemeAction, WallpaperAction,
};
use crate::ui::theme;
use crate::ui::widgets::{self, Icon};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Layout, Margin, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, TextEdit, Ui, Vec2,
};

const CARD_HEIGHT: f32 = 307.0;
/// Card content height: outer 307 − 2 px border − 2 × 16 px padding.
const CARD_INNER_HEIGHT: f32 = 273.0;
/// Section title row used by the two top cards.
const TITLE_ROW: f32 = 19.0;
/// Bottom panel inner height: outer 365 − 2 px border − 2 × 16 px padding.
const PANEL_INNER_HEIGHT: f32 = 331.0;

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

    // The parent layout already inserts `item_spacing.y` after the card row.
    ui.add_space(8.5);
    bottom_panel(app, ui);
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
        ui.add_space(12.5);

        let Some(index) = index else {
            widgets::hint(
                ui,
                "Aucun fond d'écran configuré. Ajoutez une image pour l'appliquer à l'installation.",
            );
            return;
        };

        let path = match &app.store.profiles[app.selected].actions[index] {
            Action::Wallpaper(WallpaperAction { source, .. }) => {
                source.local_path().unwrap_or("").to_string()
            }
            _ => String::new(),
        };
        wallpaper_preview(ui, 148.5);

        ui.add_space(13.0);
        let mut fit_value = FitMode::Fill;
        {
            let action = &mut app.store.profiles[app.selected].actions[index];
            if let Action::Wallpaper(action) = action {
                if !matches!(action.source, ArtifactSource::Local { .. }) {
                    action.source = ArtifactSource::Local { path };
                }
                if let ArtifactSource::Local { path } = &mut action.source {
                    field_frame(ui, |ui| {
                        changed |= ui
                            .add_sized(
                                Vec2::new(ui.available_width(), 33.0),
                                TextEdit::singleline(path)
                                    .frame(false)
                                    .font(theme::mono(12.0))
                                    .vertical_align(Align::Center)
                                    .hint_text("~/images/wallpaper.png"),
                            )
                            .changed();
                    });
                }
                fit_value = FitMode::from_str(&action.fit);
            }
        }

        ui.add_space(13.0);
        let mut fit = fit_value;
        let fit_changed = widgets::segmented(
            ui,
            &mut fit,
            &[
                (FitMode::Fill, "Remplir"),
                (FitMode::Fit, "Ajuster"),
                (FitMode::Stretch, "Étirer"),
                (FitMode::Center, "Centrer"),
            ],
        );
        if fit_changed {
            if let Action::Wallpaper(action) = &mut app.store.profiles[app.selected].actions[index]
            {
                action.fit = fit.key().to_string();
            }
            changed = true;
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

fn field_frame<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(theme::BG)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::control_radius())
        .inner_margin(Margin::symmetric(10, 0))
        .show(ui, add)
        .inner
}

fn wallpaper_preview(ui: &mut Ui, height: f32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter();
    painter.rect_filled(rect, theme::card_radius(), theme::CONSOLE);
    let inner = rect.shrink(1.0);
    let radius = theme::RADIUS_CARD as f32;
    let blue = Color32::from_rgb(0x1B, 0x23, 0x2F);
    let dark = Color32::from_rgb(0x0F, 0x11, 0x15);
    let orange = Color32::from_rgb(0x39, 0x1A, 0x0C);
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
            let t = (tx * 0.765 + ty * 0.26 - 0.045).clamp(0.0, 1.0);
            let color = if t < 0.5 {
                theme::blend(blue, dark, t * 2.0)
            } else {
                theme::blend(dark, orange, (t - 0.5) * 2.0)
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

// ---------------------------------------------------------------------------
// Bottom panel: dotfiles + commands
// ---------------------------------------------------------------------------

fn bottom_panel(app: &mut App, ui: &mut Ui) {
    egui::Frame::new()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::card_radius())
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_min_height(PANEL_INNER_HEIGHT);
            ui.spacing_mut().item_spacing.y = 0.0;
            let gutter = 15.5;
            let left_width = ((ui.available_width() - gutter) * 0.4364).max(260.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.allocate_ui_with_layout(
                    Vec2::new(left_width, PANEL_INNER_HEIGHT),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(left_width);
                        ui.set_min_height(PANEL_INNER_HEIGHT);
                        dotfiles_section(app, ui);
                    },
                );
                ui.add_space(gutter);
                let right = ui.available_width();
                ui.allocate_ui_with_layout(
                    Vec2::new(right, PANEL_INNER_HEIGHT),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(right);
                        ui.set_min_height(PANEL_INNER_HEIGHT);
                        commands_section(app, ui);
                    },
                );
            });
        });
}

// ---------------------------------------------------------------------------
// Dotfiles
// ---------------------------------------------------------------------------

fn dotfiles_section(app: &mut App, ui: &mut Ui) {
    let mut add = false;
    let width = ui.available_width();
    let (head, _) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover());
    if ui.is_rect_visible(head) {
        ui.painter().text(
            Pos2::new(head.left(), head.top() + 13.5),
            Align2::LEFT_CENTER,
            "Dotfiles à copier",
            theme::card_title_font(),
            theme::TEXT,
        );
    }
    {
        let cx = head.right() - 42.0;
        let button = Rect::from_min_max(
            Pos2::new(cx - 32.0, head.top()),
            Pos2::new(cx + 32.0, head.top() + 34.0),
        );
        let response = ui.interact(button, ui.id().with("add-dotfile"), Sense::click());
        let color = if response.hovered() {
            theme::ACCENT
        } else {
            theme::MUTED
        };
        if ui.is_rect_visible(button) {
            let painter = ui.painter();
            widgets::paint_icon(
                painter,
                Rect::from_center_size(Pos2::new(cx, head.top() + 10.5), Vec2::splat(12.0)),
                Icon::Plus,
                color,
                1.5,
            );
            painter.text(
                Pos2::new(cx, head.top() + 27.0),
                Align2::CENTER_CENTER,
                "Fichier",
                theme::small_font(),
                color,
            );
        }
        if response.clicked() {
            add = true;
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    let indices: Vec<usize> = app.store.profiles[app.selected]
        .actions
        .iter()
        .enumerate()
        .filter_map(|(index, action)| matches!(action, Action::FileCopy(_)).then_some(index))
        .collect();

    let mut changed = false;
    let mut remove = None;

    egui::ScrollArea::vertical()
        .id_salt("system_dotfiles_scroll")
        .min_scrolled_height(280.0)
        .max_height(295.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if indices.is_empty() {
                widgets::hint(
                    ui,
                    "Aucun dotfile. Ajoutez un fichier à copier sur la machine cible.",
                );
                return;
            }
            for index in indices {
                let path = {
                    let action = &app.store.profiles[app.selected].actions[index];
                    if let Action::FileCopy(FileCopyAction { source, .. }) = action {
                        source.local_path().unwrap_or("").to_string()
                    } else {
                        continue;
                    }
                };
                let mut new_path = path.clone();
                let exists = !new_path.trim().is_empty()
                    && crate::core::util::expand_home(&new_path).exists();

                let frame = egui::Frame::new()
                    .fill(theme::BG)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER))
                    .corner_radius(theme::control_radius())
                    .inner_margin(Margin {
                        left: 14,
                        right: 20,
                        top: 7,
                        bottom: 7,
                    })
                    .show(ui, |ui| {
                        let width = ui.available_width();
                        ui.allocate_ui_with_layout(
                            Vec2::new(width, TITLE_ROW),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.set_width(width);
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.spacing_mut().item_spacing.y = 0.0;
                                let text_width = (ui.available_width() - 42.0).max(60.0);
                                ui.add_sized(
                                    Vec2::new(text_width, TITLE_ROW),
                                    TextEdit::singleline(&mut new_path)
                                        .frame(false)
                                        .font(theme::mono(12.0))
                                        .margin(Margin::ZERO)
                                        .text_color(theme::TEXT)
                                        .hint_text("~/.gitconfig"),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    widgets::ready_badge(ui, exists);
                                });
                            },
                        );
                    });

                let line = frame.response.rect;
                let close_rect = Rect::from_min_size(
                    Pos2::new(line.right() - 16.0, line.center().y - 7.0),
                    Vec2::splat(14.0),
                );
                let close = ui.interact(
                    close_rect,
                    ui.id().with(("file-del", index)),
                    Sense::click(),
                );
                if close.hovered() {
                    let painter = ui.painter();
                    let mark = close_rect.shrink(3.0);
                    painter.line_segment(
                        [mark.left_top(), mark.right_bottom()],
                        Stroke::new(1.4_f32, theme::ERROR),
                    );
                    painter.line_segment(
                        [mark.right_top(), mark.left_bottom()],
                        Stroke::new(1.4_f32, theme::ERROR),
                    );
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if close.clicked() {
                    remove = Some(index);
                }

                if new_path != path {
                    if let Action::FileCopy(action) =
                        &mut app.store.profiles[app.selected].actions[index]
                    {
                        action.source = if new_path.trim().is_empty() {
                            ArtifactSource::None
                        } else {
                            ArtifactSource::Local { path: new_path }
                        };
                    }
                    changed = true;
                }

                ui.add_space(9.0);
            }
        });

    if changed {
        mark_dirty(app);
    }
    if let Some(index) = remove {
        app.store.profiles[app.selected].actions.remove(index);
        mark_dirty(app);
    }
    if add {
        app.store.profiles[app.selected]
            .actions
            .push(Action::default_for(ActionKind::FileCopy));
        mark_dirty(app);
    }
}

// ---------------------------------------------------------------------------
// Post-install commands
// ---------------------------------------------------------------------------

fn commands_section(app: &mut App, ui: &mut Ui) {
    let mut add = false;
    let width = ui.available_width();
    let (head, _) = ui.allocate_exact_size(Vec2::new(width, TITLE_ROW), Sense::hover());
    if ui.is_rect_visible(head) {
        ui.painter().text(
            Pos2::new(head.left(), head.center().y),
            Align2::LEFT_CENTER,
            "Commandes post-install",
            theme::card_title_font(),
            theme::TEXT,
        );
    }
    {
        let button = Rect::from_min_max(
            Pos2::new(head.right() - 96.0, head.top()),
            head.right_bottom(),
        );
        let response = ui.interact(button, ui.id().with("add-command"), Sense::click());
        if ui.is_rect_visible(button) {
            ui.painter().text(
                Pos2::new(button.right(), button.center().y),
                Align2::RIGHT_CENTER,
                "+  Commande",
                theme::small_font(),
                if response.hovered() {
                    theme::ACCENT
                } else {
                    theme::MUTED
                },
            );
        }
        if response.clicked() {
            add = true;
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    ui.add_space(8.5);

    let indices: Vec<usize> = app.store.profiles[app.selected]
        .actions
        .iter()
        .enumerate()
        .filter_map(|(index, action)| {
            matches!(action, Action::Command(_) | Action::Script(_)).then_some(index)
        })
        .collect();

    let mut remove = None;
    let mut edit = None;

    egui::Frame::new()
        .fill(theme::CONSOLE)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::card_radius())
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_min_height(278.0);
            egui::ScrollArea::vertical()
                .id_salt("system_commands_scroll")
                .min_scrolled_height(260.0)
                .max_height(278.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if indices.is_empty() {
                        ui.label(
                            RichText::new("# aucune commande post-install")
                                .font(theme::mono(11.0))
                                .color(theme::MUTED),
                        );
                    }
                    for (line, index) in indices.iter().enumerate() {
                        let action = &app.store.profiles[app.selected].actions[*index];
                        let (row_edit, row_remove) = command_row(ui, action, line + 1, *index);
                        if row_edit {
                            edit = Some(*index);
                        }
                        if row_remove {
                            remove = Some(*index);
                        }
                    }
                });
        });

    if add {
        app.store.profiles[app.selected]
            .actions
            .push(Action::default_for(ActionKind::Command));
        mark_dirty(app);
    }
    if let Some(index) = remove {
        app.store.profiles[app.selected].actions.remove(index);
        mark_dirty(app);
    }
    if let Some(index) = edit {
        edit_in_editor(app, index);
    }
}

fn command_row(ui: &mut Ui, action: &Action, number: usize, index: usize) -> (bool, bool) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::click());
    let close_rect = Rect::from_min_size(
        Pos2::new(rect.right() - 14.0, rect.center().y - 7.0),
        Vec2::splat(14.0),
    );
    let close = ui.interact(close_rect, ui.id().with(("cmd-del", index)), Sense::click());

    let mut edit = false;
    let mut remove = false;

    if ui.is_rect_visible(rect) {
        let (program, rest) = split_command(action);
        let index_font = theme::mono(10.5);
        let font = theme::mono(11.5);
        let index_color = Color32::from_rgb(0x5A, 0x62, 0x70);
        let index_text = format!("{number}");
        let index_width = ui.fonts(|fonts| {
            fonts
                .layout_no_wrap(index_text.clone(), index_font.clone(), index_color)
                .size()
                .x
        });
        let program_width = ui.fonts(|fonts| {
            fonts
                .layout_no_wrap(program.clone(), font.clone(), theme::CYAN)
                .size()
                .x
        });
        let painter = ui.painter();
        painter.text(
            Pos2::new(rect.left(), rect.center().y),
            Align2::LEFT_CENTER,
            &index_text,
            index_font,
            index_color,
        );
        let program_x = rect.left() + index_width + 6.0;
        painter.text(
            Pos2::new(program_x, rect.center().y),
            Align2::LEFT_CENTER,
            &program,
            font.clone(),
            theme::CYAN,
        );
        if !rest.is_empty() {
            painter.text(
                Pos2::new(program_x + program_width + 5.0, rect.center().y),
                Align2::LEFT_CENTER,
                &rest,
                font,
                theme::TEXT,
            );
        }
        if close.hovered() {
            let mark = close_rect.shrink(3.0);
            painter.line_segment(
                [mark.left_top(), mark.right_bottom()],
                Stroke::new(1.4_f32, theme::ERROR),
            );
            painter.line_segment(
                [mark.right_top(), mark.left_bottom()],
                Stroke::new(1.4_f32, theme::ERROR),
            );
        }
    }

    if close.clicked() {
        remove = true;
    } else if response.clicked() && !close.contains_pointer() {
        edit = true;
    }
    if response.hovered() || close.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    (edit, remove)
}

fn split_command(action: &Action) -> (String, String) {
    match action {
        Action::Command(CommandAction { program, args, .. }) => (program.clone(), args.join(" ")),
        Action::Script(script) => {
            let line = script
                .inline
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .trim()
                .to_string();
            if line.is_empty() {
                (script.source.describe(), String::new())
            } else {
                let mut parts = line.splitn(2, char::is_whitespace);
                let program = parts.next().unwrap_or("").to_string();
                let rest = parts.next().unwrap_or("").to_string();
                (program, rest)
            }
        }
        _ => (widgets::action_command(action), String::new()),
    }
}
