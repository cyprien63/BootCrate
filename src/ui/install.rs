//! "Déploiement & Logs" view.
//!
//! Load an archive, inspect the embedded manifest, then replay the plan with a
//! two-column layout: action states on the left, a colourised console on the
//! right. The console is the only place logs are shown, matching the mockup.

use crate::app::App;
use crate::model::{Action, ActionRunState};
use crate::ui::editor::display_name;
use crate::ui::widgets::{self, Icon};
use crate::ui::{level_color, theme};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, TextEdit, Ui, Vec2,
};

pub fn show(app: &mut App, ui: &mut Ui) {
    let busy = app.is_busy();
    widgets::page_header(
        ui,
        "Déploiement & Logs",
        "Installation sur cette machine",
        |ui| {
            if busy {
                ui.add(egui::Spinner::new().size(15.0).color(theme::ACCENT));
            }
            widgets::badge_bg(
                ui,
                "winget 1.9",
                theme::CYAN,
                Color32::from_rgb(0x0E, 0x22, 0x30),
            );
        },
    );

    import_card(app, ui);
    ui.add_space(6.0);

    if app.install.manifest.is_none() {
        empty_archive(ui);
        return;
    }

    progress_card(app, ui);
    ui.add_space(7.0);

    let gap = 17.0;
    let left_width = ((ui.available_width() - gap) * 0.354).max(260.0);
    let bottom = ui.ctx().screen_rect().height() - 22.0;
    let panel_height = (bottom - ui.cursor().top()).max(260.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.allocate_ui_with_layout(
            Vec2::new(left_width, panel_height),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(left_width);
                ui.set_height(panel_height);
                actions_panel(app, ui, panel_height);
            },
        );
        ui.add_space(gap);
        let right = ui.available_width();
        ui.allocate_ui_with_layout(
            Vec2::new(right, panel_height),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(right);
                ui.set_height(panel_height);
                console_panel(app, ui, panel_height);
            },
        );
    });
}

// ---------------------------------------------------------------------------
// Archive import
// ---------------------------------------------------------------------------

fn import_card(app: &mut App, ui: &mut Ui) {
    Frame::new()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::card_radius())
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let busy = app.is_busy();
                let (btn, response) =
                    ui.allocate_exact_size(Vec2::new(209.0, 35.0), Sense::click());
                if ui.is_rect_visible(btn) {
                    let p = ui.painter();
                    let fill = if busy {
                        theme::CARD_ALT
                    } else if response.hovered() {
                        theme::blend(theme::ACCENT, theme::WHITE, 0.08)
                    } else {
                        theme::ACCENT
                    };
                    p.rect_filled(btn, theme::control_radius(), fill);
                    let text_color = if busy { theme::MUTED } else { theme::BG };
                    p.text(
                        egui::pos2(btn.center().x, btn.center().y - 7.0),
                        Align2::CENTER_CENTER,
                        "Importer une archive",
                        theme::semibold(12.0),
                        text_color,
                    );
                    p.text(
                        egui::pos2(btn.center().x, btn.center().y + 7.0),
                        Align2::CENTER_CENTER,
                        ".bcrate / .tar.zst",
                        theme::small_font(),
                        text_color,
                    );
                }
                if !busy && response.clicked() {
                    // Always open the file explorer, then import the selection.
                    if let Some(path) = widgets::pick_file(&["bcrate", "zst"]) {
                        app.install.archive_path = path;
                        app.start_inspect();
                    }
                }
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }

                if !app.install.archive_path.trim().is_empty() {
                    let path = app.install.archive_path.clone();
                    let name = std::path::Path::new(&path)
                        .file_name()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.clone());
                    ui.label(
                        RichText::new(name)
                            .font(theme::mono(11.0))
                            .color(theme::TEXT),
                    )
                    .on_hover_text(&path);
                    if !busy && ui.small_button("Réessayer").clicked() {
                        // Retry with the current path (for example after typing
                        // the password of an encrypted archive).
                        app.start_inspect();
                    }
                    let exists =
                        crate::core::util::expand_home(&app.install.archive_path).is_file();
                    widgets::ready_badge(ui, exists);
                } else {
                    widgets::hint(ui, "Clique sur le bouton pour parcourir tes fichiers.");
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_sized(
                        Vec2::new(257.0, 35.0),
                        TextEdit::singleline(&mut app.install.password)
                            .password(true)
                            .hint_text("mot de passe (archive chiffrée)"),
                    );
                });
            });
        });
}

fn empty_archive(ui: &mut Ui) {
    widgets::card(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
            widgets::paint_icon(ui.painter(), rect, Icon::Archive, theme::MUTED, 1.4);
            ui.add_space(6.0);
            ui.label(
                RichText::new("Aucune archive chargée")
                    .font(theme::semibold(15.0))
                    .color(theme::TEXT),
            );
            ui.label(
                RichText::new(
                    "Clique sur « Importer une archive » pour choisir un fichier \
                     .bcrate / .tar.zst. Le manifeste est extrait dans un dossier temporaire.",
                )
                .font(theme::small_font())
                .color(theme::MUTED),
            );
            ui.add_space(24.0);
        });
    });
}

// ---------------------------------------------------------------------------
// Progress summary
// ---------------------------------------------------------------------------

fn progress_card(app: &mut App, ui: &mut Ui) {
    let Some(manifest) = app.install.manifest.clone() else {
        return;
    };
    let total = manifest.profile.actions.len();
    let done = app
        .install
        .statuses
        .iter()
        .filter(|state| matches!(state, ActionRunState::Ok | ActionRunState::Skipped))
        .count();
    let percent = if total == 0 {
        0.0
    } else {
        done as f32 / total as f32
    };

    Frame::new()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::card_radius())
        .inner_margin(Margin {
            left: 16,
            right: 16,
            top: 15,
            bottom: 12,
        })
        .show(ui, |ui| {
            let width = ui.available_width();
            ui.allocate_ui_with_layout(
                Vec2::new(width, 20.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.label(
                        RichText::new("Progression globale")
                            .font(theme::card_title_font())
                            .color(theme::TEXT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{done} / {total} · {:.0} %", percent * 100.0))
                                .font(theme::mono(12.5))
                                .color(theme::TEXT),
                        );
                    });
                },
            );
            ui.spacing_mut().item_spacing.y = 6.5;
            widgets::progress_bar(ui, percent, 8.0);
        });
}

// ---------------------------------------------------------------------------
// Actions panel
// ---------------------------------------------------------------------------

fn actions_panel(app: &mut App, ui: &mut Ui, panel_height: f32) {
    let Some(manifest) = app.install.manifest.clone() else {
        return;
    };
    let busy = app.is_busy();
    let mut run_index = None;

    Frame::new()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::card_radius())
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                widgets::section_title(ui, "Plan d'exécution");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if widgets::icon_button(ui, Icon::Folder, "Dossier extrait", true).clicked() {
                        app.reveal_install_dir();
                    }
                    if widgets::icon_button(ui, Icon::Sync, "Recharger l'archive", !busy).clicked()
                    {
                        app.start_inspect();
                    }
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(
                                RichText::new("Tout installer")
                                    .font(theme::semibold(12.0))
                                    .color(if busy { theme::MUTED } else { theme::BG }),
                            )
                            .fill(if busy { theme::CARD_ALT } else { theme::ACCENT })
                            .stroke(Stroke::NONE)
                            .corner_radius(theme::control_radius())
                            .min_size(Vec2::new(0.0, 28.0)),
                        )
                        .clicked()
                    {
                        app.start_install_all();
                    }
                });
            });
            ui.add_space(8.0);

            ScrollArea::vertical()
                .id_salt("deploy_actions_scroll")
                .max_height((panel_height - 62.0).max(160.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for (index, action) in manifest.profile.actions.iter().enumerate() {
                        let state = app
                            .install
                            .statuses
                            .get(index)
                            .copied()
                            .unwrap_or(ActionRunState::Pending);
                        let message = app.install.messages.get(index).cloned().unwrap_or_default();
                        action_row(ui, index, action, state, &message, busy, &mut run_index);
                        ui.add_space(5.0);
                    }
                    if manifest.profile.actions.is_empty() {
                        widgets::hint(ui, "Ce profil ne contient aucune action.");
                    }
                });
        });

    if let Some(index) = run_index {
        app.start_install_one(index);
    }
}

fn action_row(
    ui: &mut Ui,
    index: usize,
    action: &Action,
    state: ActionRunState,
    message: &str,
    busy: bool,
    run_index: &mut Option<usize>,
) {
    let enabled = action.options().enabled;
    Frame::new()
        .fill(theme::CARD_ALT)
        .stroke(Stroke::new(
            1.0_f32,
            if state == ActionRunState::Running {
                theme::tint(theme::CYAN, 110)
            } else {
                theme::BORDER
            },
        ))
        .corner_radius(theme::control_radius())
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 9.0;
                state_icon(ui, state);

                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        RichText::new(display_name(action))
                            .font(theme::semibold(12.5))
                            .color(if enabled { theme::TEXT } else { theme::MUTED }),
                    );
                    if state == ActionRunState::Failed && !message.trim().is_empty() {
                        ui.label(
                            RichText::new(widgets::truncate(message, 80))
                                .font(theme::mono(10.0))
                                .color(theme::ERROR),
                        );
                    }
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if widgets::icon_button(
                        ui,
                        Icon::Play,
                        "Relancer cette action",
                        !busy && enabled,
                    )
                    .clicked()
                    {
                        *run_index = Some(index);
                    }
                    widgets::state_chip(ui, state);
                });
            });
        });
}

fn state_icon(ui: &mut Ui, state: ActionRunState) {
    if state == ActionRunState::Running {
        ui.add(egui::Spinner::new().size(15.0).color(theme::CYAN));
        return;
    }
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
    let painter = ui.painter();
    match state {
        ActionRunState::Ok => {
            painter.circle_filled(rect.center(), 8.0, theme::tint(theme::GREEN, 40));
            widgets::paint_icon(painter, rect.shrink(3.0), Icon::Check, theme::GREEN, 1.7);
        }
        ActionRunState::Failed => {
            painter.circle_filled(rect.center(), 8.0, theme::tint(theme::ERROR, 40));
            widgets::paint_icon(painter, rect.shrink(4.0), Icon::Close, theme::ERROR, 1.6);
        }
        ActionRunState::Skipped => {
            painter.circle_stroke(rect.center(), 7.0, Stroke::new(1.4_f32, theme::AMBER));
            painter.circle_filled(rect.center(), 2.5, theme::AMBER);
        }
        _ => {
            painter.circle_stroke(rect.center(), 7.0, Stroke::new(1.4_f32, theme::MUTED));
        }
    }
}

// ---------------------------------------------------------------------------
// Live console
// ---------------------------------------------------------------------------

fn console_panel(app: &mut App, ui: &mut Ui, panel_height: f32) {
    Frame::new()
        .fill(theme::CONSOLE)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::card_radius())
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_min_height((panel_height - 26.0).max(180.0));
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                widgets::paint_icon(ui.painter(), rect, Icon::Terminal, theme::CYAN, 1.5);
                ui.label(
                    RichText::new("Console")
                        .font(theme::semibold(13.0))
                        .color(theme::TEXT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Vider").font(theme::small_font()))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE),
                        )
                        .clicked()
                    {
                        app.logs.clear();
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Copier").font(theme::small_font()))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE),
                        )
                        .clicked()
                    {
                        let text = app
                            .logs
                            .iter()
                            .map(|line| format!("[{}] {}", line.time, line.message))
                            .collect::<Vec<_>>()
                            .join("\n");
                        ui.ctx().copy_text(text);
                    }
                });
            });
            ui.add_space(8.0);

            let start = app.logs.len().saturating_sub(500);
            ScrollArea::vertical()
                .id_salt("deploy_console_scroll")
                .stick_to_bottom(true)
                .max_height((panel_height - 62.0).max(160.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(400.0);
                    ui.spacing_mut().item_spacing.y = 3.0;
                    if app.logs.is_empty() {
                        ui.label(
                            RichText::new("$ en attente d'une action…")
                                .font(theme::mono(11.0))
                                .color(theme::MUTED),
                        );
                    }
                    for line in &app.logs[start..] {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(
                                RichText::new(format!("[{}]", line.time))
                                    .font(theme::mono(10.0))
                                    .color(Color32::from_rgb(0x60, 0x69, 0x7A)),
                            );
                            if line.level == crate::core::events::LogLevel::Command {
                                ui.label(
                                    RichText::new("$")
                                        .font(theme::mono(11.0))
                                        .color(theme::ACCENT),
                                );
                            }
                            ui.label(
                                RichText::new(&line.message)
                                    .font(theme::mono(11.0))
                                    .color(level_color(line.level)),
                            );
                        });
                    }
                });
        });
}

// Keep the corner radius helper referenced without extra warnings.
#[allow(dead_code)]
fn _keep(_: CornerRadius, _: StrokeKind) {}
