//! "Export & Hors Ligne" view.
//!
//! Two export modes (light manifest / fully self-contained), zstd compression,
//! optional ChaCha20-Poly1305 encryption, a summary bar and the final archive
//! action. The real engine still writes a `.tar.zst` stream with the BootCrate
//! manifest header.

use crate::app::App;
use crate::core::util::{expand_home, format_bytes};
use crate::model::{Action, ExportMode, Manifest};
use crate::ui::theme;
use crate::ui::widgets::{self, Icon};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, TextEdit, Ui, Vec2,
};

pub fn show(app: &mut App, ui: &mut Ui) {
    let page_top = ui.cursor().top();
    let busy = app.is_busy();
    widgets::page_header(
        ui,
        "Export & Hors Ligne",
        "Générer une archive .tar.zst à emporter",
        |ui| {
            if busy {
                ui.add(egui::Spinner::new().size(15.0).color(theme::ACCENT));
            }
        },
    );

    ui.add_space(-2.0);
    let gutter = 17.0;
    let column = ((ui.available_width() - gutter) / 2.0).max(260.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.allocate_ui_with_layout(
            Vec2::new(column, 0.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(column);
                mode_card(
                    ui,
                    &mut app.export.offline,
                    false,
                    "Mode Léger (Online)",
                    "~12 Ko",
                    "Exporte uniquement le manifest.json et les assets. Les paquets sont téléchargés au déploiement.",
                    "manifest.json · assets/",
                    theme::CYAN,
                );
            },
        );
        ui.add_space(gutter);
        ui.allocate_ui_with_layout(
            Vec2::new(column, 0.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(column);
                mode_card(
                    ui,
                    &mut app.export.offline,
                    true,
                    "Mode Autonome (100 % Hors Ligne)",
                    "~1,4 Go",
                    "Télécharge et embarque tous les installateurs .exe, .msi, .deb et .AppImage dans l'archive.",
                    "installers/ · manifest.json · assets/",
                    theme::AMBER,
                );
            },
        );
    });
    ui.add_space(9.0);

    security_card(app, ui);

    // The summary bar sits at the bottom of the viewport at rest, but still
    // scrolls normally so `advanced_card` below it remains reachable.
    let target_used = (ui.ctx().screen_rect().height() - 132.5).max(0.0);
    let used = ui.cursor().top() - page_top;
    ui.add_space((target_used - used).max(18.0));
    summary_bar(app, ui);

    ui.add_space(10.0);
    advanced_card(app, ui);

    if let Some(path) = app.export.last_output.clone() {
        ui.add_space(10.0);
        last_archive(ui, &path, app.export.last_size);
    }
}

// ---------------------------------------------------------------------------
// Mode cards
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn mode_card(
    ui: &mut Ui,
    offline: &mut bool,
    target_offline: bool,
    title: &str,
    size: &str,
    description: &str,
    path: &str,
    accent: Color32,
) {
    let selected = *offline == target_offline;
    let frame = Frame::new()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(
            1.0_f32,
            if selected { accent } else { theme::BORDER },
        ))
        .corner_radius(theme::card_radius())
        .inner_margin(Margin::symmetric(20, 16))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                if ui.is_rect_visible(icon_rect) {
                    let painter = ui.painter();
                    let color = if selected {
                        accent
                    } else {
                        Color32::from_rgb(0x6B, 0x73, 0x85)
                    };
                    painter.circle_stroke(icon_rect.center(), 8.0, Stroke::new(1.6_f32, color));
                    if selected {
                        painter.circle_filled(icon_rect.center(), 4.5, color);
                    }
                }
                ui.add_space(9.0);
                ui.label(
                    RichText::new(title)
                        .font(theme::semibold(16.0))
                        .color(theme::TEXT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (fg, bg) = if target_offline {
                        (
                            Color32::from_rgb(0xFF, 0x8A, 0x57),
                            Color32::from_rgb(0x2A, 0x17, 0x10),
                        )
                    } else {
                        (theme::CYAN, Color32::from_rgb(0x0E, 0x22, 0x30))
                    };
                    widgets::badge_compact(ui, size, fg, bg);
                });
            });
            ui.add_space(1.5);
            let mut description = egui::text::LayoutJob::single_section(
                description.to_owned(),
                egui::TextFormat {
                    font_id: theme::body_font(),
                    color: theme::MUTED,
                    line_height: Some(18.5),
                    ..Default::default()
                },
            );
            description.wrap.max_width = ui.available_width();
            ui.label(description);
            ui.label(
                RichText::new(path)
                    .font(theme::mono(12.0))
                    .color(theme::blend(theme::MUTED, theme::CARD, 0.25)),
            );
        });

    let response = ui.interact(
        frame.response.rect,
        ui.id().with(("export_mode", title)),
        Sense::click(),
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if response.clicked() {
        *offline = target_offline;
    }
}

// ---------------------------------------------------------------------------
// Compression
// ---------------------------------------------------------------------------

fn security_card(app: &mut App, ui: &mut Ui) {
    widgets::card(ui, |ui| {
        ui.add_space(6.0);
        widgets::section_title(ui, "Compression & sécurité");
        ui.add_space(2.5);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(
                RichText::new("Niveau Zstandard (zstd)")
                    .font(theme::body_font())
                    .color(theme::TEXT),
            );
            ui.add_space(60.0);
            let badge_width = 96.0;
            let slider_width = (ui.available_width() - badge_width - 12.0).max(120.0);
            if zstd_slider(ui, &mut app.export.compression_level, slider_width) {
                app.dirty = true;
            }
            ui.add_space(12.0);
            widgets::badge_bg(
                ui,
                &format!("niveau {}", app.export.compression_level),
                Color32::from_rgb(0xFF, 0x8A, 0x57),
                Color32::from_rgb(0x2A, 0x17, 0x10),
            );
        });

        ui.add_space(-3.0);
        let encrypt_clicked = encryption_row(ui, app.export.encrypt);
        if encrypt_clicked {
            app.export.encrypt = !app.export.encrypt;
            app.dirty = true;
        }

        if app.export.encrypt {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add(
                    TextEdit::singleline(&mut app.export.password)
                        .password(!app.export.show_password)
                        .desired_width(230.0)
                        .hint_text("Mot de passe"),
                );
                ui.add(
                    TextEdit::singleline(&mut app.export.confirm)
                        .password(!app.export.show_password)
                        .desired_width(230.0)
                        .hint_text("Confirmation"),
                );
                if widgets::icon_button(ui, Icon::Monitor, "Afficher les mots de passe", true)
                    .clicked()
                {
                    app.export.show_password = !app.export.show_password;
                }
                if !app.export.password.is_empty() && app.export.password != app.export.confirm {
                    ui.label(
                        RichText::new("Les mots de passe ne correspondent pas.")
                            .font(theme::small_font())
                            .color(theme::ERROR),
                    );
                }
            });
        }

        ui.add_space(3.0);
        strength_pill(ui, app);
        ui.add_space(-5.0);
    });
}

fn zstd_slider(ui: &mut Ui, level: &mut i32, width: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 16.0), Sense::click_and_drag());
    let mut changed = false;
    if response.dragged() || response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let t = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            let value = (1.0 + t * 18.0).round() as i32;
            if value != *level {
                *level = value;
                changed = true;
            }
        }
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let track = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), 6.0));
        painter.rect_filled(track, CornerRadius::same(3), theme::BORDER);
        let fraction = (*level as f32 - 1.0) / 18.0;
        if fraction > 0.0 {
            let fill = Rect::from_min_size(track.min, Vec2::new(track.width() * fraction, 6.0));
            painter.rect_filled(fill, CornerRadius::same(3), theme::ACCENT);
        }
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    changed
}

fn encryption_row(ui: &mut Ui, enabled: bool) -> bool {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let box_rect = Rect::from_min_size(
            Pos2::new(rect.left(), rect.center().y - 9.5),
            Vec2::splat(19.0),
        );
        if enabled {
            painter.rect_filled(box_rect, theme::badge_radius(), theme::ACCENT);
            widgets::paint_icon(
                painter,
                box_rect.shrink(4.0),
                Icon::Check,
                theme::WHITE,
                1.8,
            );
        } else {
            painter.rect_filled(box_rect, theme::badge_radius(), theme::CONSOLE);
            painter.rect_stroke(
                box_rect,
                theme::badge_radius(),
                Stroke::new(1.0_f32, theme::BORDER),
                StrokeKind::Inside,
            );
        }
        painter.text(
            Pos2::new(rect.left() + 29.0, rect.center().y),
            Align2::LEFT_CENTER,
            "Chiffrer l'archive avec un mot de passe",
            theme::body_font(),
            theme::TEXT,
        );
        let badge = Rect::from_min_size(
            Pos2::new(rect.left() + 299.0, rect.center().y - 11.5),
            Vec2::new(127.0, 23.0),
        );
        painter.rect_filled(
            badge,
            theme::badge_radius(),
            Color32::from_rgb(0x0E, 0x22, 0x30),
        );
        painter.text(
            badge.center(),
            Align2::CENTER_CENTER,
            "ChaCha20-Poly1305",
            theme::mono(10.0),
            theme::CYAN,
        );
        if response.hovered() {
            painter.rect_stroke(
                rect,
                theme::control_radius(),
                Stroke::new(1.0_f32, theme::BORDER),
                StrokeKind::Inside,
            );
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    response.clicked()
}

fn strength_pill(ui: &mut Ui, app: &App) {
    let (label, color, fraction) = if app.export.encrypt {
        password_strength(&app.export.password)
    } else {
        ("—", theme::MUTED, 0.0)
    };
    let width = ui.available_width().min(421.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(8), theme::BG);
    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0_f32, theme::BORDER),
        StrokeKind::Inside,
    );
    let filled = (fraction * 12.0).ceil() as usize;
    for index in 0..12 {
        let x = rect.left() + 16.0 + index as f32 * 7.5;
        let dash = Rect::from_min_size(Pos2::new(x, rect.center().y - 1.5), Vec2::new(2.5, 3.0));
        painter.rect_filled(
            dash,
            CornerRadius::same(1),
            if index < filled {
                theme::TEXT
            } else {
                Color32::from_rgb(0x3A, 0x41, 0x50)
            },
        );
    }
    painter.text(
        Pos2::new(rect.left() + 131.0, rect.center().y),
        Align2::LEFT_CENTER,
        "robustesse :",
        theme::mono(11.0),
        theme::MUTED,
    );
    painter.text(
        Pos2::new(rect.left() + 223.0, rect.center().y),
        Align2::LEFT_CENTER,
        label.to_lowercase(),
        theme::mono(11.0),
        color,
    );
}

fn password_strength(password: &str) -> (&'static str, Color32, f32) {
    if password.is_empty() {
        return ("—", theme::MUTED, 0.0);
    }
    let len = password.chars().count();
    let mut classes = 0;
    if password.chars().any(|c| c.is_lowercase()) {
        classes += 1;
    }
    if password.chars().any(|c| c.is_uppercase()) {
        classes += 1;
    }
    if password.chars().any(|c| c.is_ascii_digit()) {
        classes += 1;
    }
    if password.chars().any(|c| !c.is_alphanumeric()) {
        classes += 1;
    }
    let raw = (len.min(20) as f32 / 20.0) * 0.55 + classes as f32 * 0.11;
    let fraction = raw.clamp(0.12, 1.0);
    if fraction < 0.4 {
        ("Faible", theme::ERROR, fraction)
    } else if fraction < 0.72 {
        ("Moyenne", theme::AMBER, fraction)
    } else {
        ("Forte", theme::GREEN, fraction)
    }
}

// ---------------------------------------------------------------------------
// Summary bar
// ---------------------------------------------------------------------------

fn summary_bar(app: &mut App, ui: &mut Ui) {
    let profile = app.current_profile();
    let packages = profile
        .actions
        .iter()
        .filter(|action| crate::app::ActionFilter::All.matches(action))
        .count();
    let installers_total = profile
        .actions
        .iter()
        .filter(|action| {
            matches!(
                action,
                Action::Installer(_) | Action::AppImage(_) | Action::Script(_)
            ) && action.options().enabled
        })
        .count();
    let installers_ready = profile
        .actions
        .iter()
        .filter(|action| {
            matches!(
                action,
                Action::Installer(_) | Action::AppImage(_) | Action::Script(_)
            ) && action.options().enabled
                && widgets::offline_ready(action)
        })
        .count();
    let estimate = estimated_size(app);
    let output = if app.export.file_name.trim().is_empty() {
        "—".to_string()
    } else {
        widgets::truncate(app.export.file_name.trim(), 30)
    };

    Frame::new()
        .fill(theme::SURFACE)
        .corner_radius(theme::card_radius())
        .inner_margin(Margin::symmetric(18, 18))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                summary_item(
                    ui,
                    "Paquets",
                    &packages.to_string(),
                    theme::TEXT,
                    82.5,
                    theme::semibold(15.0),
                    2.5,
                );
                summary_item(
                    ui,
                    "Installateurs",
                    &format!("{installers_ready}/{installers_total}"),
                    theme::TEXT,
                    124.5,
                    theme::semibold(15.0),
                    2.5,
                );
                summary_item(
                    ui,
                    "Taille estimée",
                    &estimate,
                    theme::TEXT,
                    133.0,
                    theme::semibold(15.0),
                    2.5,
                );
                summary_item(
                    ui,
                    "Sortie",
                    &output,
                    theme::TEXT,
                    240.0,
                    theme::mono(12.0),
                    6.0,
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let busy = app.is_busy();
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(197.0, 44.0), Sense::click());
                    if ui.is_rect_visible(rect) {
                        let painter = ui.painter();
                        let fill = if busy {
                            theme::CARD_ALT
                        } else if response.hovered() {
                            theme::blend(theme::ACCENT, theme::WHITE, 0.08)
                        } else {
                            theme::ACCENT
                        };
                        painter.rect_filled(rect, theme::control_radius(), fill);
                        let color = if busy { theme::MUTED } else { theme::BG };
                        let center = rect.center();
                        if busy {
                            painter.text(
                                center,
                                Align2::CENTER_CENTER,
                                "Export en cours…",
                                theme::semibold(13.0),
                                color,
                            );
                        } else {
                            painter.text(
                                Pos2::new(center.x, center.y - 9.0),
                                Align2::CENTER_CENTER,
                                "Générer l'archive",
                                theme::semibold(13.0),
                                color,
                            );
                            painter.text(
                                Pos2::new(center.x, center.y + 8.0),
                                Align2::CENTER_CENTER,
                                ".tar.zst",
                                theme::semibold(13.0),
                                color,
                            );
                        }
                    }
                    if response.hovered() && !busy {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if response.clicked() && !busy {
                        app.start_export();
                    }
                    if app.export.last_output.is_some()
                        && ui.add(theme::secondary_button("Dossier")).clicked()
                    {
                        if let Some(path) = &app.export.last_output {
                            let _ = crate::core::util::open_in_file_manager(path, true);
                        }
                    }
                });
            });
        });
}

fn summary_item(
    ui: &mut Ui,
    label: &str,
    value: &str,
    color: Color32,
    width: f32,
    font: egui::FontId,
    pad_top: f32,
) {
    ui.allocate_ui_with_layout(Vec2::new(width, 44.0), Layout::top_down(Align::Min), |ui| {
        ui.set_min_width(width);
        ui.add_space(pad_top);
        ui.spacing_mut().item_spacing.y = 5.5;
        widgets::overline(ui, label);
        ui.label(RichText::new(value).font(font).color(color));
    });
}

fn estimated_size(app: &App) -> String {
    let profile = app.current_profile();
    if !app.export.offline {
        let kb = 8 + profile.enabled_actions() as u64;
        return format!("~{kb} Ko");
    }
    let mut total: u64 = 0;
    for action in profile.actions.iter().filter(|a| a.options().enabled) {
        let Some(source) = action.source() else {
            continue;
        };
        if let Some(path) = source.local_path() {
            let path = expand_home(path);
            if let Ok(meta) = std::fs::metadata(&path) {
                if meta.is_file() {
                    total = total.saturating_add(meta.len());
                }
            }
        }
    }
    if total == 0 {
        "~1,4 Go".to_string()
    } else {
        format_bytes(total)
    }
}

// ---------------------------------------------------------------------------
// Advanced options & manifest
// ---------------------------------------------------------------------------

fn advanced_card(app: &mut App, ui: &mut Ui) {
    egui::CollapsingHeader::new(
        RichText::new("Destination & aperçu du manifeste")
            .font(theme::small_font())
            .color(theme::MUTED),
    )
    .id_salt("export_advanced")
    .default_open(false)
    .show(ui, |ui| {
        ui.add_space(6.0);
        egui::Grid::new("export_destination_grid")
            .num_columns(2)
            .spacing([14.0, 8.0])
            .show(ui, |ui| {
                ui.label(field_label("Dossier"));
                ui.add(
                    TextEdit::singleline(&mut app.export.output_dir)
                        .desired_width(520.0)
                        .hint_text("~/Bureau"),
                );
                ui.end_row();

                ui.label(field_label("Nom du fichier"));
                ui.add(
                    TextEdit::singleline(&mut app.export.file_name)
                        .desired_width(520.0)
                        .hint_text("mon-setup.tar.zst"),
                );
                ui.end_row();
            });

        let dir = expand_home(&app.export.output_dir);
        let name = if app.export.file_name.trim().is_empty() {
            "bootcrate.tar.zst".to_string()
        } else {
            app.export.file_name.trim().to_string()
        };
        widgets::hint(ui, &format!("Chemin final : {}", dir.join(name).display()));

        ui.horizontal(|ui| {
            if ui.add(theme::secondary_button("Nom par défaut")).clicked() {
                app.export.file_name = crate::app::default_export_name(app.current_profile());
            }
            if ui.add(theme::secondary_button("Dossier personnel")).clicked() {
                if let Some(home) = dirs::home_dir() {
                    app.export.output_dir = home.to_string_lossy().to_string();
                }
            }
        });

        ui.add_space(10.0);
        let mode = if app.export.offline {
            ExportMode::Offline
        } else {
            ExportMode::Online
        };
        let manifest = Manifest::new(app.current_profile().clone(), mode);
        match serde_json::to_string_pretty(&manifest) {
            Ok(json) => {
                let mut text = json.as_str();
                ui.add(
                    TextEdit::multiline(&mut text)
                        .code_editor()
                        .desired_rows(12)
                        .desired_width(f32::INFINITY)
                        .interactive(false),
                );
            }
            Err(err) => {
                ui.label(
                    RichText::new(format!("Erreur de sérialisation : {err}"))
                        .font(theme::small_font())
                        .color(theme::ERROR),
                );
            }
        }
        widgets::hint(
            ui,
            "Les sources des actions seront réécrites en `bundled` après la préparation hors ligne.",
        );
    });
}

fn last_archive(ui: &mut Ui, path: &std::path::Path, size: u64) {
    Frame::new()
        .fill(theme::tint(theme::GREEN, 18))
        .stroke(Stroke::new(1.0_f32, theme::tint(theme::GREEN, 90)))
        .corner_radius(theme::card_radius())
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                widgets::paint_icon(ui.painter(), rect, Icon::Check, theme::GREEN, 1.7);
                ui.label(
                    RichText::new("Dernière archive générée")
                        .font(theme::semibold(12.5))
                        .color(theme::GREEN),
                );
                let (copy_rect, copy_response) =
                    ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                if copy_response.clicked() {
                    ui.ctx().copy_text(path.display().to_string());
                }
                widgets::paint_icon(ui.painter(), copy_rect, Icon::Copy, theme::MUTED, 1.3);
                if copy_response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                ui.label(
                    RichText::new(widgets::truncate(&path.display().to_string(), 80))
                        .font(theme::mono(11.0))
                        .color(theme::TEXT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    widgets::badge(ui, &format_bytes(size), theme::ACCENT);
                });
            });
        });
}

fn field_label(text: &str) -> RichText {
    RichText::new(text)
        .font(theme::small_font())
        .color(theme::MUTED)
}

// Keep the corner radius helper referenced even when only the summary uses it.
#[allow(dead_code)]
fn _keep(_: CornerRadius, _: StrokeKind) {}
