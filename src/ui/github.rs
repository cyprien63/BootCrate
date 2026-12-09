//! GitHub sync tab: push/pull a profile JSON or a full archive.

use crate::app::App;
use crate::ui::widgets::Icon;
use crate::ui::{theme, widgets};
use eframe::egui::{self, Align, Align2, Color32, RichText, Sense, Stroke, TextEdit, Ui, Vec2};

pub fn show(app: &mut App, ui: &mut Ui) {
    widgets::page_header(
        ui,
        "Synchronisation GitHub",
        "Sauvegardez vos profils ou vos archives dans un dépôt privé",
        |ui| {
            let configured = !app.github.token.trim().is_empty()
                && !app.github.owner.trim().is_empty()
                && !app.github.repo.trim().is_empty();
            if configured {
                widgets::badge(ui, "connecté", theme::GREEN);
            } else {
                widgets::badge(ui, "non configuré", theme::AMBER);
            }
        },
    );

    widgets::card(ui, |ui| connection_card(app, ui));
    ui.add_space(12.0);
    widgets::card(ui, |ui| profile_sync_card(app, ui));
    ui.add_space(12.0);
    widgets::card(ui, |ui| archive_sync_card(app, ui));
    ui.add_space(12.0);
    widgets::card(ui, help_card);
}

fn connection_card(app: &mut App, ui: &mut Ui) {
    widgets::section_title(ui, "Connexion");
    ui.add_space(6.0);
    egui::Grid::new("github_connection")
        .num_columns(2)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            ui.label(RichText::new("Token (PAT)").small().color(theme::MUTED));
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut app.github.token)
                        .password(!app.github.show_token)
                        .desired_width(420.0)
                        .hint_text("ghp_… (scope repo)"),
                );
                widgets::checkbox(ui, &mut app.github.show_token, "Afficher");
            });
            ui.end_row();

            ui.label(RichText::new("Propriétaire").small().color(theme::MUTED));
            ui.add(
                TextEdit::singleline(&mut app.github.owner)
                    .desired_width(420.0)
                    .hint_text("cyprien63"),
            );
            ui.end_row();

            ui.label(RichText::new("Dépôt").small().color(theme::MUTED));
            ui.add(
                TextEdit::singleline(&mut app.github.repo)
                    .desired_width(420.0)
                    .hint_text("bootcrate-backups"),
            );
            ui.end_row();

            ui.label(RichText::new("Branche").small().color(theme::MUTED));
            ui.add(
                TextEdit::singleline(&mut app.github.branch)
                    .desired_width(420.0)
                    .hint_text("main"),
            );
            ui.end_row();

            ui.label(RichText::new("Dossier distant").small().color(theme::MUTED));
            ui.add(
                TextEdit::singleline(&mut app.github.path)
                    .desired_width(420.0)
                    .hint_text("bootcrate/profiles"),
            );
            ui.end_row();
        });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if action_pill_button(ui, Icon::Save, "Enregistrer la connexion", false, true).clicked() {
            app.sync_settings_to_store();
            app.save_store();
        }
        let configured = !app.github.token.trim().is_empty()
            && !app.github.owner.trim().is_empty()
            && !app.github.repo.trim().is_empty();
        if configured {
            widgets::badge(ui, "configuré", theme::GREEN);
        } else {
            widgets::badge(ui, "token / dépôt manquant", theme::YELLOW);
        }
        widgets::hint(
            ui,
            "Le dépôt, la branche et le dossier sont mémorisés. Le token, lui, est oublié à la fermeture.",
        );
    });
}

fn profile_sync_card(app: &mut App, ui: &mut Ui) {
    let profile = app.current_profile();
    let name = profile.name.clone();
    let slug = crate::model::slugify(&name);
    let base = app.github.path.trim().trim_end_matches('/');
    let remote = if base.is_empty() {
        format!("{slug}.json")
    } else {
        format!("{base}/{slug}.json")
    };

    widgets::section_title(ui, "Profil courant");
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("« {name} »"))
                .strong()
                .color(theme::ACCENT),
        );
        widgets::badge(
            ui,
            &format!("{} action(s)", profile.actions.len()),
            theme::BLUE,
        );
        widgets::badge(ui, profile.os.label(), theme::GREEN);
    });
    widgets::hint(ui, &format!("Fichier distant : {remote}"));

    ui.add_space(6.0);
    let busy = app.is_busy();
    ui.horizontal(|ui| {
        if action_pill_button(
            ui,
            Icon::Upload,
            if busy {
                "En cours…"
            } else {
                "Envoyer vers GitHub"
            },
            true,
            !busy,
        )
        .clicked()
        {
            app.start_github_push_profile();
        }
        if action_pill_button(ui, Icon::Download, "Récupérer ce profil", false, !busy).clicked() {
            app.start_github_pull_profile();
        }
        widgets::hint(
            ui,
            "La récupération ajoute une copie du profil distant dans l'éditeur.",
        );
    });
}

fn archive_sync_card(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        widgets::section_title(ui, "Archive complète");
        widgets::badge(ui, "limite API : ~95 Mo", theme::YELLOW);
    });
    ui.add_space(4.0);
    egui::Grid::new("github_archive")
        .num_columns(2)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            ui.label(RichText::new("Fichier .bcrate").small().color(theme::MUTED));
            ui.add(
                TextEdit::singleline(&mut app.github.archive_path)
                    .desired_width(520.0)
                    .hint_text("/chemin/vers/bootcrate-mon-pc.bcrate"),
            );
            ui.end_row();
        });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui
            .add(theme::secondary_button(
                "Utiliser la dernière archive exportée",
            ))
            .clicked()
        {
            if let Some(path) = &app.export.last_output {
                app.github.archive_path = path.to_string_lossy().to_string();
            }
        }
        if ui.add(theme::secondary_button("Parcourir…")).clicked() {
            if let Some(path) = widgets::pick_file(&["bcrate", "zst"]) {
                app.github.archive_path = path;
            }
        }
        if !app.github.archive_path.trim().is_empty()
            && ui
                .add(theme::secondary_button("Ouvrir le dossier"))
                .clicked()
        {
            let path = crate::core::util::expand_home(&app.github.archive_path);
            let _ = crate::core::util::open_in_file_manager(&path, true);
        }
    });

    ui.add_space(6.0);
    let exists = crate::core::util::expand_home(&app.github.archive_path).is_file();
    let busy = app.is_busy();
    ui.horizontal(|ui| {
        if action_pill_button(ui, Icon::Upload, "Envoyer l'archive", true, !busy && exists)
            .clicked()
        {
            app.start_github_push_archive();
        }
        if exists {
            widgets::badge(ui, "fichier trouvé", theme::GREEN);
        } else if !app.github.archive_path.trim().is_empty() {
            widgets::badge(ui, "fichier introuvable", theme::RED);
        }
        widgets::hint(
            ui,
            "Les archives chiffrées sont stockées telles quelles : le mot de passe reste requis pour les restaurer.",
        );
    });
    if !exists && !app.github.archive_path.trim().is_empty() {
        widgets::hint(
            ui,
            &format!(
                "Chemin résolu : {}",
                crate::core::util::expand_home(&app.github.archive_path).display()
            ),
        );
    }
}

fn help_card(ui: &mut Ui) {
    egui::CollapsingHeader::new(
        RichText::new("Comment créer un token et un dépôt ?").color(theme::TEXT),
    )
    .default_open(false)
    .show(ui, |ui| {
        widgets::hint(
            ui,
            "1. GitHub → Settings → Developer settings → Personal access tokens → \
             Fine-grained tokens (ou Tokens (classic)).",
        );
        widgets::hint(
            ui,
            "2. Scope minimum : accès en lecture/écriture au contenu du dépôt ciblé \
             (Contents: Read and write).",
        );
        widgets::hint(
            ui,
            "3. Créez un dépôt privé (par exemple « bootcrate-backups »), puis renseignez \
             owner / repo / branche ci-dessus.",
        );
        widgets::hint(
            ui,
            "4. Le dossier distant peut rester « bootcrate/profiles » : il sera créé \
             automatiquement au premier envoi.",
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
            widgets::paint_icon(ui.painter(), rect, Icon::Warning, theme::YELLOW, 1.5);
            ui.label(
                RichText::new(
                    "N'utilisez jamais un token à scope complet, et révoquez-le si vous pensez \
                     qu'il a fuité. BootCrate ne l'écrit jamais dans ses fichiers de configuration.",
                )
                .small()
                .color(theme::YELLOW),
            );
        });
    });
}

fn action_pill_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    primary: bool,
    enabled: bool,
) -> egui::Response {
    let font = if primary {
        theme::semibold(13.0)
    } else {
        theme::body_font()
    };
    let text_width = ui.fonts(|f| {
        f.layout_no_wrap(label.to_string(), font.clone(), theme::TEXT)
            .size()
            .x
    });
    let width = (text_width + 44.0).max(150.0);
    let height = if primary { 36.0 } else { 32.0 };
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let (fill, stroke, fg) = if !enabled {
            (
                theme::CARD_ALT,
                Stroke::new(1.0_f32, theme::BORDER),
                theme::MUTED,
            )
        } else if primary {
            let fill = if response.hovered() {
                theme::blend(theme::ACCENT, theme::WHITE, 0.08)
            } else {
                theme::ACCENT
            };
            (fill, Stroke::NONE, theme::BG)
        } else {
            let fill = if response.hovered() {
                theme::HOVER
            } else {
                theme::CARD_ALT
            };
            (fill, Stroke::new(1.0_f32, theme::BORDER), theme::TEXT)
        };
        painter.rect_filled(rect, theme::control_radius(), fill);
        if stroke != Stroke::NONE {
            painter.rect_stroke(
                rect,
                theme::control_radius(),
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 18.0, rect.center().y),
            Vec2::splat(14.0),
        );
        widgets::paint_icon(painter, icon_rect, icon, fg, 1.6);
        painter.text(
            egui::pos2(rect.left() + 32.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            fg,
        );
    }
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

#[allow(dead_code)]
fn _keep_align(_: Align, _: Color32) {}
