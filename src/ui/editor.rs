//! "Éditeur de Config" view.
//!
//! A single scrollable plan of actions with a search field, type filters and
//! inline editors. The underlying `Profile`/`Action` model is unchanged so the
//! export and deployment views keep working exactly as before.

use crate::app::{default_export_name, ActionFilter, App};
use crate::model::{
    Action, ActionKind, AppImageAction, AptAction, CommandAction, FileCopyAction, InstallerAction,
    InstallerFormat, NpmAction, OsTarget, ScriptAction, Shell, ThemeAction, WallpaperAction,
    WallpaperMode, WingetAction,
};
use crate::ui::widgets::Icon;
use crate::ui::{theme, widgets};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, RichText, Sense, Stroke,
    StrokeKind, TextEdit, Ui, Vec2,
};

const FIELD_WIDTH: f32 = 440.0;

#[derive(Clone, Copy)]
enum RowOp {
    Up,
    Down,
    Duplicate,
}

pub fn show(app: &mut App, ui: &mut Ui) {
    if let Some(index) = app.editor.expanded {
        if index >= app.current_profile().actions.len() {
            app.editor.expanded = None;
        }
    }
    let (profile_name, total, ready) = {
        let profile = app.current_profile();
        let plan: Vec<&Action> = profile
            .actions
            .iter()
            .filter(|action| ActionFilter::All.matches(action))
            .collect();
        (
            profile.name.clone(),
            plan.len(),
            plan.iter()
                .filter(|action| action.options().enabled && widgets::offline_ready(action))
                .count(),
        )
    };
    let element = if total > 1 { "éléments" } else { "élément" };
    let ready_word = if ready > 1 { "prêts" } else { "prêt" };
    let subtitle =
        format!("{profile_name} · {total} {element} · {ready} {ready_word} pour le hors ligne");
    widgets::page_header(ui, "Éditeur de Config", &subtitle, |ui| {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(162.0, 36.0), Sense::click());
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let fill = if response.hovered() {
                theme::blend(theme::ACCENT, theme::WHITE, 0.08)
            } else {
                theme::ACCENT
            };
            painter.rect_filled(rect, theme::control_radius(), fill);
            let center = rect.center();
            painter.text(
                egui::pos2(center.x, center.y - 7.0),
                Align2::CENTER_CENTER,
                "+  Ajouter un",
                theme::semibold(12.5),
                theme::BG,
            );
            painter.text(
                egui::pos2(center.x, center.y + 7.0),
                Align2::CENTER_CENTER,
                "élément",
                theme::semibold(12.5),
                theme::BG,
            );
        }
        if response.clicked() {
            app.editor.add_open = true;
        }
    });

    // The mockup places the toolbar 2 px tighter under the page header.
    ui.add_space(-2.0);
    toolbar(app, ui);
    ui.add_space(8.0);
    actions_list(app, ui);
    ui.add_space(18.0);
    profile_card(app, ui);

    add_modal(app, ui.ctx());
}

// ---------------------------------------------------------------------------
// Toolbar: search + filter pills
// ---------------------------------------------------------------------------

fn toolbar(app: &mut App, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        widgets::search_field(ui, &mut app.editor.search, "Rechercher un paquet…", 260.0);
        ui.add_space(4.0);
        filter_pills(ui, &mut app.editor.filter);
    });
}

fn filter_pills(ui: &mut Ui, current: &mut ActionFilter) {
    ui.spacing_mut().item_spacing.x = 6.0;
    ui.spacing_mut().button_padding = Vec2::new(12.0, 4.0);
    for filter in ActionFilter::ALL {
        let selected = *current == filter;
        let text = RichText::new(filter.label())
            .font(theme::small_font())
            .color(if selected {
                theme::blend(theme::ACCENT, theme::WHITE, 0.35)
            } else {
                theme::MUTED
            });
        let button = egui::Button::new(text)
            .fill(if selected {
                theme::blend(theme::BG, theme::ACCENT, 0.12)
            } else {
                theme::BG
            })
            .stroke(Stroke::new(
                1.0_f32,
                if selected {
                    theme::ACCENT
                } else {
                    theme::BORDER
                },
            ))
            .corner_radius(CornerRadius::same(15))
            .min_size(Vec2::new(0.0, 30.0));
        if ui.add(button).clicked() {
            *current = filter;
        }
    }
}

// ---------------------------------------------------------------------------
// Action list
// ---------------------------------------------------------------------------

fn actions_list(app: &mut App, ui: &mut Ui) {
    let selected = app.selected;
    let filter = app.editor.filter;
    let search = app.editor.search.trim().to_lowercase();
    let expanded = app.editor.expanded;

    let indices: Vec<usize> = {
        let profile = &app.store.profiles[selected];
        profile
            .actions
            .iter()
            .enumerate()
            .filter(|(_, action)| {
                filter.matches(action) && (search.is_empty() || matches_search(action, &search))
            })
            .map(|(index, _)| index)
            .collect()
    };

    let mut next_expanded = expanded;
    let mut changed = false;
    let mut remove: Option<usize> = None;
    let mut toggle: Option<usize> = None;
    let mut ops: Vec<(usize, RowOp)> = Vec::new();
    let mut add_kind: Option<ActionKind> = None;

    if indices.is_empty() {
        let empty = app.store.profiles[selected]
            .actions
            .iter()
            .all(|action| !ActionFilter::All.matches(action));
        widgets::card(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(22.0);
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                widgets::paint_icon(ui.painter(), rect, Icon::Package, theme::MUTED, 1.4);
                ui.add_space(6.0);
                ui.label(
                    RichText::new(if empty {
                        "Aucun élément dans ce profil"
                    } else {
                        "Aucun élément ne correspond à ce filtre"
                    })
                    .font(theme::semibold(15.0))
                    .color(theme::TEXT),
                );
                ui.label(
                    RichText::new(if empty {
                        "Ajoutez un paquet winget/apt/npm, un installateur, un script ou une ressource."
                    } else {
                        "Essayez un autre filtre ou videz la recherche."
                    })
                    .font(theme::small_font())
                    .color(theme::MUTED),
                );
                ui.add_space(10.0);
                if empty {
                    if ui.add(theme::accent_button("+  Ajouter un élément")).clicked() {
                        add_kind = Some(app.editor.new_kind);
                    }
                } else if ui.add(theme::secondary_button("Réinitialiser les filtres")).clicked() {
                    app.editor.search.clear();
                    app.editor.filter = ActionFilter::All;
                }
                ui.add_space(22.0);
            });
        });
    } else {
        {
            let profile = &mut app.store.profiles[selected];
            let total = profile.actions.len();
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for index in indices {
                    let before = profile.actions[index].clone();
                    let is_expanded = expanded == Some(index);
                    {
                        let action = &mut profile.actions[index];
                        action_row(
                            ui,
                            index,
                            action,
                            is_expanded,
                            &mut next_expanded,
                            &mut remove,
                            &mut toggle,
                            &mut ops,
                            total,
                        );
                    }
                    if profile.actions[index] != before {
                        changed = true;
                    }
                }
            });
        }

        if let Some(index) = toggle {
            next_expanded = if expanded == Some(index) {
                None
            } else {
                Some(index)
            };
        }
        if let Some(index) = remove {
            let profile = &mut app.store.profiles[selected];
            if index < profile.actions.len() {
                profile.actions.remove(index);
                changed = true;
            }
            next_expanded = None;
        }
        if !ops.is_empty() {
            ops.sort_by_key(|(index, _)| std::cmp::Reverse(*index));
            let profile = &mut app.store.profiles[selected];
            for (index, op) in ops {
                match op {
                    RowOp::Up if index > 0 => {
                        profile.actions.swap(index, index - 1);
                    }
                    RowOp::Down if index + 1 < profile.actions.len() => {
                        profile.actions.swap(index, index + 1);
                    }
                    RowOp::Duplicate if index < profile.actions.len() => {
                        let copy = profile.actions[index].clone();
                        profile.actions.insert(index + 1, copy);
                    }
                    _ => {}
                }
            }
            changed = true;
            next_expanded = None;
        }
    }

    if let Some(kind) = add_kind {
        let profile = &mut app.store.profiles[selected];
        profile.actions.push(Action::default_for(kind));
        changed = true;
        next_expanded = Some(profile.actions.len() - 1);
    }

    if changed {
        app.store.profiles[selected].touch();
        app.dirty = true;
    }
    app.editor.expanded = next_expanded;
}

#[allow(clippy::too_many_arguments)]
fn action_row(
    ui: &mut Ui,
    index: usize,
    action: &mut Action,
    is_expanded: bool,
    next_expanded: &mut Option<usize>,
    remove: &mut Option<usize>,
    toggle: &mut Option<usize>,
    ops: &mut Vec<(usize, RowOp)>,
    total: usize,
) {
    let enabled = action.options().enabled;
    Frame::new()
        .fill(if is_expanded {
            theme::CARD
        } else {
            theme::SURFACE
        })
        .stroke(Stroke::new(
            1.0_f32,
            if is_expanded {
                theme::blend(theme::BORDER, theme::ACCENT, 0.4)
            } else {
                theme::BORDER
            },
        ))
        .corner_radius(theme::card_radius())
        .inner_margin(Margin {
            left: 16,
            right: 13,
            top: 8,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 11.0;
                ui.set_height(34.0);

                let (kind_rect, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                widgets::paint_icon(
                    ui.painter(),
                    kind_rect,
                    action_icon(action),
                    theme::blend(theme::MUTED, theme::BG, 0.15),
                    1.3,
                );
                ui.add_space(5.0);

                let name = display_name(action);
                let monogram = widgets::action_monogram(action, &name);
                let color = widgets::monogram_color(action);
                widgets::monogram(ui, &monogram, color);
                ui.add_space(5.0);

                let name_response = ui
                    .allocate_ui_with_layout(
                        Vec2::new(163.0, 34.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.set_min_width(163.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(widgets::truncate(&name, 26))
                                        .font(theme::semibold(13.5))
                                        .color(if enabled { theme::TEXT } else { theme::MUTED }),
                                )
                                .truncate()
                                .sense(Sense::click()),
                            )
                        },
                    )
                    .inner;
                if name_response.clicked() {
                    *toggle = Some(index);
                }

                ui.allocate_ui_with_layout(
                    Vec2::new(56.0, 34.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_min_width(56.0);
                        widgets::type_badge(ui, widgets::action_filter_label(action));
                    },
                );

                let command = widgets::action_command(action);
                let command_width = (ui.available_width() - 250.0).max(90.0);
                let cmd_response = ui
                    .allocate_ui_with_layout(
                        Vec2::new(command_width, 34.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            if !command.trim().is_empty() {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(widgets::truncate(&command, 90))
                                            .font(theme::mono(11.5))
                                            .color(theme::MUTED),
                                    )
                                    .truncate()
                                    .sense(Sense::click()),
                                )
                            } else {
                                ui.allocate_response(Vec2::new(command_width, 34.0), Sense::click())
                            }
                        },
                    )
                    .inner;
                if cmd_response.clicked() {
                    *next_expanded = if is_expanded { None } else { Some(index) };
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.5;
                    if widgets::row_icon_button(ui, Icon::Close, "Retirer").clicked() {
                        *remove = Some(index);
                    }
                    if widgets::row_icon_button(ui, Icon::Pencil, "Modifier cet élément").clicked()
                    {
                        *next_expanded = if is_expanded { None } else { Some(index) };
                    }
                    if widgets::row_icon_button(ui, Icon::ArrowDown, "Descendre").clicked()
                        && index + 1 < total
                    {
                        ops.push((index, RowOp::Down));
                    }
                    if widgets::row_icon_button(ui, Icon::ArrowUp, "Monter").clicked() && index > 0
                    {
                        ops.push((index, RowOp::Up));
                    }
                    ui.add_space(32.0);
                    status_chip(ui, action);
                });
            });

            if is_expanded {
                ui.add_space(8.0);
                let (line, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter()
                    .rect_filled(line, CornerRadius::ZERO, theme::BORDER);
                ui.add_space(10.0);

                common_options(ui, action);
                ui.add_space(8.0);
                action_fields(ui, index, action);
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ui
                        .add_enabled(index > 0, theme::secondary_button("↑  Monter"))
                        .clicked()
                    {
                        ops.push((index, RowOp::Up));
                    }
                    if ui
                        .add_enabled(index + 1 < total, theme::secondary_button("↓  Descendre"))
                        .clicked()
                    {
                        ops.push((index, RowOp::Down));
                    }
                    if ui.add(theme::secondary_button("Dupliquer")).clicked() {
                        ops.push((index, RowOp::Duplicate));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(theme::danger_button("Retirer l'élément")).clicked() {
                            *remove = Some(index);
                        }
                    });
                });
            }
        });
}

fn action_icon(action: &Action) -> Icon {
    match action {
        Action::Winget(_) | Action::Apt(_) | Action::Npm(_) => Icon::Package,
        Action::Script(_) | Action::Command(_) => Icon::Terminal,
        Action::Installer(_) | Action::AppImage(_) => Icon::Download,
        Action::FileCopy(_) => Icon::File,
        Action::Wallpaper(_) => Icon::Wallpaper,
        Action::Theme(_) => Icon::Palette,
    }
}

fn status_chip(ui: &mut Ui, action: &Action) {
    if !action.options().enabled {
        widgets::badge_bg(ui, "désactivé", theme::AMBER, theme::tint(theme::AMBER, 30));
        return;
    }
    let ready = widgets::offline_ready(action);
    let color = if ready { theme::GREEN } else { theme::MUTED };
    let text = if ready {
        "Hors ligne prêt"
    } else {
        "En attente"
    };
    Frame::new()
        .inner_margin(Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                widgets::dot(ui, color);
                ui.label(RichText::new(text).font(theme::small_font()).color(color));
            });
        });
}

fn matches_search(action: &Action, needle: &str) -> bool {
    display_name(action).to_lowercase().contains(needle)
        || action.title().to_lowercase().contains(needle)
        || widgets::action_command(action)
            .to_lowercase()
            .contains(needle)
}

pub fn display_name(action: &Action) -> String {
    let raw = match action {
        Action::Winget(a) => {
            let pretty = widgets::pretty_package(&a.package);
            fallback(&pretty, "Paquet winget")
        }
        Action::Apt(a) => {
            if a.packages.is_empty() {
                "Paquets apt".to_string()
            } else {
                a.packages.join(", ")
            }
        }
        Action::Npm(a) => {
            if a.packages.is_empty() {
                "Paquets npm".to_string()
            } else {
                a.packages.join(", ")
            }
        }
        Action::Script(a) => {
            let first = a
                .inline
                .lines()
                .find(|line| !line.trim().is_empty())
                .unwrap_or("")
                .trim();
            if first.is_empty() {
                fallback(&a.source.describe(), "Script")
            } else {
                first.to_string()
            }
        }
        Action::Installer(a) => source_label(&a.source, "Installateur"),
        Action::AppImage(a) => source_label(&a.source, "AppImage"),
        Action::FileCopy(a) => {
            if a.destination.trim().is_empty() {
                fallback(&a.source.describe(), "Dotfile")
            } else {
                a.destination.clone()
            }
        }
        Action::Wallpaper(a) => source_label(&a.source, "Fond d'écran"),
        Action::Theme(a) => fallback(&a.name, "Thème & apparence"),
        Action::Command(a) => {
            if a.program.trim().is_empty() {
                "Commande".to_string()
            } else if a.args.is_empty() {
                a.program.clone()
            } else {
                format!("{} {}", a.program, a.args.join(" "))
            }
        }
    };
    widgets::truncate(&raw, 64)
}

fn source_label(source: &crate::model::ArtifactSource, empty: &str) -> String {
    match source {
        crate::model::ArtifactSource::Github { repo, asset } => {
            if !asset.trim().is_empty() {
                asset.trim().to_string()
            } else if !repo.trim().is_empty() {
                format!("GitHub · {}", repo.trim())
            } else {
                empty.to_string()
            }
        }
        _ => fallback(&basename(&source.describe()), empty),
    }
}

fn fallback(value: &str, fallback: &str) -> String {
    if value.trim().is_empty() {
        fallback.to_string()
    } else {
        value.trim().to_string()
    }
}

fn basename(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let cleaned = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
    cleaned
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(cleaned)
        .to_string()
}

// ---------------------------------------------------------------------------
// Add element modal
// ---------------------------------------------------------------------------

fn add_modal(app: &mut App, ctx: &egui::Context) {
    if !app.editor.add_open {
        return;
    }
    let mut open = app.editor.add_open;
    let mut chosen = None;
    egui::Window::new("Ajouter un élément")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_min_width(360.0);
            ui.label(
                RichText::new("Choisissez le type d'élément à ajouter au profil.")
                    .font(theme::small_font())
                    .color(theme::MUTED),
            );
            ui.add_space(8.0);
            egui::Grid::new("add_kind_grid")
                .num_columns(2)
                .spacing([6.0, 6.0])
                .show(ui, |ui| {
                    for (position, kind) in ActionKind::PLAN.iter().enumerate() {
                        let label = RichText::new(kind.label())
                            .font(theme::small_font())
                            .color(theme::TEXT);
                        if ui
                            .add(
                                egui::Button::new(label)
                                    .fill(theme::CARD_ALT)
                                    .stroke(Stroke::new(1.0_f32, theme::BORDER))
                                    .corner_radius(theme::control_radius())
                                    .min_size(Vec2::new(172.0, 30.0)),
                            )
                            .clicked()
                        {
                            chosen = Some(*kind);
                        }
                        if position % 2 == 1 {
                            ui.end_row();
                        }
                    }
                });
        });

    if let Some(kind) = chosen {
        app.editor.new_kind = kind;
        app.store.profiles[app.selected]
            .actions
            .push(Action::default_for(kind));
        app.store.profiles[app.selected].touch();
        app.dirty = true;
        app.editor.expanded = Some(app.store.profiles[app.selected].actions.len() - 1);
        open = false;
    }
    app.editor.add_open = open;
}

// ---------------------------------------------------------------------------
// Profile metadata (kept accessible below the plan)
// ---------------------------------------------------------------------------

fn profile_card(app: &mut App, ui: &mut Ui) {
    widgets::card(ui, |ui| {
        egui::CollapsingHeader::new(
            RichText::new("Paramètres du profil")
                .font(theme::card_title_font())
                .color(theme::TEXT),
        )
        .id_salt("profile_metadata")
        .default_open(false)
        .show(ui, |ui| {
            ui.add_space(6.0);
            let mut changed = false;
            {
                let profile = &mut app.store.profiles[app.selected];
                egui::Grid::new("profile_meta_grid")
                    .num_columns(2)
                    .spacing([16.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(field_label("Nom"));
                        changed |= ui
                            .add(
                                TextEdit::singleline(&mut profile.name)
                                    .desired_width(FIELD_WIDTH)
                                    .hint_text("Mon setup dev"),
                            )
                            .changed();
                        ui.end_row();

                        ui.label(field_label("Description"));
                        changed |= ui
                            .add(
                                TextEdit::multiline(&mut profile.description)
                                    .desired_width(FIELD_WIDTH)
                                    .desired_rows(2)
                                    .hint_text("À quoi sert ce profil ?"),
                            )
                            .changed();
                        ui.end_row();

                        ui.label(field_label("Cible"));
                        ui.horizontal(|ui| {
                            for target in OsTarget::ALL {
                                changed |= ui
                                    .selectable_value(&mut profile.os, target, target.label())
                                    .changed();
                            }
                        });
                        ui.end_row();

                        ui.label(field_label("Identifiant"));
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&profile.id)
                                    .font(theme::mono(10.5))
                                    .color(theme::MUTED),
                            );
                            widgets::badge(
                                ui,
                                &format!("{} action(s)", profile.actions.len()),
                                theme::CYAN,
                            );
                            widgets::badge(
                                ui,
                                &format!("{} URL(s)", profile.remote_sources()),
                                theme::ACCENT,
                            );
                        });
                        ui.end_row();

                        ui.label(field_label("Fichier local"));
                        ui.horizontal(|ui| {
                            let file_path = crate::store::profile_file_path(profile);
                            ui.label(
                                RichText::new(file_path.to_string_lossy().as_ref())
                                    .font(theme::mono(10.5))
                                    .color(theme::MUTED),
                            );
                            if ui
                                .add(theme::secondary_button("Ouvrir le dossier"))
                                .clicked()
                            {
                                let _ = crate::core::util::open_in_file_manager(&file_path, true);
                            }
                        });
                        ui.end_row();
                    });
            }
            if changed {
                app.store.profiles[app.selected].touch();
                app.dirty = true;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add(theme::secondary_button("Synchroniser le nom d'export"))
                    .clicked()
                {
                    app.export.file_name = default_export_name(app.current_profile());
                }
                widgets::hint(
                    ui,
                    "Les profils sont enregistrés dans ~/.config/BootCrate/profiles.json",
                );
            });
        });
    });
}

fn field_label(text: &str) -> RichText {
    RichText::new(text)
        .font(theme::small_font())
        .color(theme::MUTED)
}

// ---------------------------------------------------------------------------
// Shared action option editors
// ---------------------------------------------------------------------------

fn common_options(ui: &mut Ui, action: &mut Action) {
    let options = action.options_mut();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        widgets::checkbox(ui, &mut options.enabled, "Activée");
        widgets::checkbox(ui, &mut options.elevated, "Élévation (UAC / pkexec)");
        ui.label(field_label("Note"));
        ui.add(
            TextEdit::singleline(&mut options.note)
                .desired_width(240.0)
                .hint_text("optionnel, visible dans le titre"),
        );
    });
}

fn action_fields(ui: &mut Ui, index: usize, action: &mut Action) {
    match action {
        Action::Winget(a) => winget_fields(ui, index, a),
        Action::Apt(a) => apt_fields(ui, index, a),
        Action::Npm(a) => npm_fields(ui, index, a),
        Action::Script(a) => script_fields(ui, index, a),
        Action::Installer(a) => installer_fields(ui, index, a),
        Action::AppImage(a) => appimage_fields(ui, index, a),
        Action::FileCopy(a) => filecopy_fields(ui, index, a),
        Action::Wallpaper(a) => wallpaper_fields(ui, index, a),
        Action::Theme(a) => theme_fields(ui, a),
        Action::Command(a) => command_fields(ui, index, a),
    }
}

fn grid(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing([16.0, 7.0])
        .show(ui, add);
}

fn label(ui: &mut Ui, text: &str) {
    ui.label(field_label(text));
}

fn winget_fields(ui: &mut Ui, index: usize, a: &mut WingetAction) {
    grid(ui, &format!("winget_{index}"), |ui| {
        label(ui, "Identifiant winget");
        ui.add(
            TextEdit::singleline(&mut a.package)
                .desired_width(FIELD_WIDTH)
                .hint_text("Git.Git, Microsoft.VisualStudioCode…"),
        );
        ui.end_row();
        label(ui, "Source");
        ui.add(
            TextEdit::singleline(&mut a.source)
                .desired_width(FIELD_WIDTH)
                .hint_text("winget"),
        );
        ui.end_row();
    });
    widgets::edit_string_list(
        ui,
        &format!("winget_extra_{index}"),
        "Arguments supplémentaires (un par ligne)",
        &mut a.extra_args,
        "--scope machine",
        2,
    );
}

fn apt_fields(ui: &mut Ui, index: usize, a: &mut AptAction) {
    widgets::edit_string_list(
        ui,
        &format!("apt_pkgs_{index}"),
        "Paquets apt (un par ligne)",
        &mut a.packages,
        "git\ncurl\nbuild-essential",
        4,
    );
    ui.checkbox(&mut a.update_index, "Lancer `apt-get update` d'abord");
    widgets::edit_string_list(
        ui,
        &format!("apt_extra_{index}"),
        "Arguments supplémentaires (un par ligne)",
        &mut a.extra_args,
        "--no-install-recommends",
        2,
    );
}

fn npm_fields(ui: &mut Ui, index: usize, a: &mut NpmAction) {
    widgets::edit_string_list(
        ui,
        &format!("npm_pkgs_{index}"),
        "Paquets npm (un par ligne)",
        &mut a.packages,
        "pnpm\ntypescript\n@angular/cli",
        4,
    );
    ui.checkbox(&mut a.global, "Installation globale (-g)");
    widgets::edit_string_list(
        ui,
        &format!("npm_extra_{index}"),
        "Arguments supplémentaires (un par ligne)",
        &mut a.extra_args,
        "--registry https://…",
        2,
    );
}

fn script_fields(ui: &mut Ui, index: usize, a: &mut ScriptAction) {
    ui.horizontal(|ui| {
        label(ui, "Interpréteur");
        egui::ComboBox::from_id_salt(("script_shell", index))
            .selected_text(a.shell.label())
            .width(170.0)
            .show_ui(ui, |ui| {
                for shell in Shell::ALL {
                    ui.selectable_value(&mut a.shell, shell, shell.label());
                }
            });
    });
    ui.push_id(("script_inline", index), |ui| {
        label(ui, "Contenu inline (ou source ci-dessous)");
        ui.add(
            TextEdit::multiline(&mut a.inline)
                .code_editor()
                .desired_rows(5)
                .desired_width(f32::INFINITY),
        );
    });
    widgets::source_editor(
        ui,
        &format!("script_src_{index}"),
        &mut a.source,
        true,
        &[a.shell.extension()],
    );
    widgets::edit_string_list(
        ui,
        &format!("script_args_{index}"),
        "Arguments passés au script (un par ligne)",
        &mut a.args,
        "--flag",
        2,
    );
}

fn installer_fields(ui: &mut Ui, index: usize, a: &mut InstallerAction) {
    ui.horizontal(|ui| {
        label(ui, "Format");
        egui::ComboBox::from_id_salt(("installer_fmt", index))
            .selected_text(a.format.label())
            .width(180.0)
            .show_ui(ui, |ui| {
                for format in InstallerFormat::ALL {
                    ui.selectable_value(&mut a.format, format, format.label());
                }
            });
    });
    widgets::source_editor(
        ui,
        &format!("installer_src_{index}"),
        &mut a.source,
        false,
        a.format.extensions(),
    );
    widgets::edit_string_list(
        ui,
        &format!("installer_args_{index}"),
        "Arguments silencieux (un par ligne)",
        &mut a.silent_args,
        "/S\n/qn /norestart",
        2,
    );
}

fn appimage_fields(ui: &mut Ui, index: usize, a: &mut AppImageAction) {
    widgets::source_editor(
        ui,
        &format!("appimage_src_{index}"),
        &mut a.source,
        false,
        &["appimage"],
    );
    grid(ui, &format!("appimage_{index}"), |ui| {
        label(ui, "Dossier d'installation");
        ui.add(
            TextEdit::singleline(&mut a.install_dir)
                .desired_width(FIELD_WIDTH)
                .hint_text("~/.local/bin"),
        );
        ui.end_row();
        label(ui, "Nom du raccourci");
        ui.add(
            TextEdit::singleline(&mut a.desktop_name)
                .desired_width(FIELD_WIDTH)
                .hint_text("laisser vide = nom du fichier"),
        );
        ui.end_row();
        label(ui, "Icône (chemin)");
        ui.add(
            TextEdit::singleline(&mut a.icon_path)
                .desired_width(FIELD_WIDTH)
                .hint_text("~/.local/share/icons/mon-app.png"),
        );
        ui.end_row();
    });
    ui.checkbox(&mut a.create_desktop_entry, "Créer l'entrée .desktop");
}

fn filecopy_fields(ui: &mut Ui, index: usize, a: &mut FileCopyAction) {
    widgets::source_editor(ui, &format!("copy_src_{index}"), &mut a.source, false, &[]);
    ui.horizontal(|ui| {
        label(ui, "Destination");
        ui.add(
            TextEdit::singleline(&mut a.destination)
                .desired_width(FIELD_WIDTH)
                .hint_text("~/.config/nvim/init.lua"),
        );
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut a.overwrite, "Écraser si le fichier existe");
        ui.checkbox(&mut a.make_executable, "Rendre exécutable (chmod +x)");
    });
}

fn wallpaper_fields(ui: &mut Ui, index: usize, a: &mut WallpaperAction) {
    ui.horizontal_wrapped(|ui| {
        label(ui, "Type de fond");
        let previous = a.mode;
        widgets::wallpaper_mode_selector(ui, &mut a.mode);
        if a.mode != previous && a.mode == WallpaperMode::Image && a.source.is_none() {
            a.source = crate::model::ArtifactSource::Local {
                path: String::new(),
            };
        }
    });

    match a.mode {
        WallpaperMode::Image => {
            widgets::source_editor(
                ui,
                &format!("wall_src_{index}"),
                &mut a.source,
                false,
                &["png", "jpg", "jpeg", "webp"],
            );
            ui.horizontal(|ui| {
                label(ui, "Mise à l'échelle");
                egui::ComboBox::from_id_salt(("wall_fit", index))
                    .selected_text(match a.fit.as_str() {
                        "fit" => "Ajuster",
                        "stretch" => "Étirer",
                        "center" => "Centrer",
                        _ => "Remplir",
                    })
                    .width(170.0)
                    .show_ui(ui, |ui| {
                        for (key, text) in [
                            ("fill", "Remplir"),
                            ("fit", "Ajuster"),
                            ("stretch", "Étirer"),
                            ("center", "Centrer"),
                        ] {
                            ui.selectable_value(&mut a.fit, key.to_string(), text);
                        }
                    });
            });
        }
        WallpaperMode::Solid => {
            widgets::color_field(ui, "Couleur", &mut a.color);
        }
        WallpaperMode::Gradient => {
            widgets::color_field(ui, "Couleur de début", &mut a.gradient_start);
            widgets::color_field(ui, "Couleur de fin", &mut a.gradient_end);
            ui.horizontal(|ui| {
                label(ui, "Angle");
                ui.add(
                    egui::Slider::new(&mut a.gradient_angle, 0.0..=360.0)
                        .suffix("°")
                        .show_value(true),
                );
            });
        }
    }
    widgets::hint(
        ui,
        "Image : appliquée via gsettings (GNOME/Cinnamon), plasma-apply-wallpaperimage (KDE), \
         xfconf-query (XFCE), swaymsg, feh ou SystemParametersInfo sous Windows. \
         Couleur et dégradé : une image 1920 × 1080 est générée localement.",
    );
}

fn theme_fields(ui: &mut Ui, a: &mut ThemeAction) {
    grid(ui, "theme_fields", |ui| {
        label(ui, "Nom / colorscheme");
        ui.add(
            TextEdit::singleline(&mut a.name)
                .desired_width(FIELD_WIDTH)
                .hint_text("Org.gnome.desktop / BreezeDark"),
        );
        ui.end_row();
        label(ui, "Thème GTK");
        ui.add(
            TextEdit::singleline(&mut a.gtk_theme)
                .desired_width(FIELD_WIDTH)
                .hint_text("Adwaita-dark"),
        );
        ui.end_row();
        label(ui, "Thème d'icônes");
        ui.add(
            TextEdit::singleline(&mut a.icon_theme)
                .desired_width(FIELD_WIDTH)
                .hint_text("Papirus-Dark"),
        );
        ui.end_row();
        label(ui, "Curseur");
        ui.add(
            TextEdit::singleline(&mut a.cursor_theme)
                .desired_width(FIELD_WIDTH)
                .hint_text("Bibata-Modern-Ice"),
        );
        ui.end_row();
    });
    ui.horizontal(|ui| {
        label(ui, "Mode sombre");
        let mut dark = match a.dark_mode {
            None => 0,
            Some(true) => 1,
            Some(false) => 2,
        };
        egui::ComboBox::from_id_salt("theme_dark_mode")
            .selected_text(match dark {
                0 => "Ne pas changer",
                1 => "Sombre",
                _ => "Clair",
            })
            .width(170.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut dark, 0, "Ne pas changer");
                ui.selectable_value(&mut dark, 1, "Sombre");
                ui.selectable_value(&mut dark, 2, "Clair");
            });
        a.dark_mode = match dark {
            0 => None,
            1 => Some(true),
            _ => Some(false),
        };
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut a.show_extensions, "Afficher les extensions");
        ui.checkbox(&mut a.show_hidden, "Fichiers cachés");
        ui.checkbox(&mut a.auto_hide_taskbar, "Barre des tâches masquée");
        ui.checkbox(&mut a.developer_mode, "Mode développeur");
    });
}

fn command_fields(ui: &mut Ui, index: usize, a: &mut CommandAction) {
    grid(ui, &format!("cmd_{index}"), |ui| {
        label(ui, "Programme");
        ui.add(
            TextEdit::singleline(&mut a.program)
                .desired_width(FIELD_WIDTH)
                .hint_text("bash / powershell / git"),
        );
        ui.end_row();
        label(ui, "Dossier de travail");
        ui.add(
            TextEdit::singleline(&mut a.cwd)
                .desired_width(FIELD_WIDTH)
                .hint_text("laisser vide = dossier courant"),
        );
        ui.end_row();
    });
    widgets::edit_string_list(
        ui,
        &format!("cmd_args_{index}"),
        "Arguments (un par ligne — les espaces sont conservés)",
        &mut a.args,
        "-lc\necho ok",
        3,
    );
}

// Keep `Color32`/`StrokeKind` used by downstream row styling without extra imports.
#[allow(dead_code)]
fn _keep(_: Color32, _: StrokeKind) {}
