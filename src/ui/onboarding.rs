//! First-run tutorial.
//!
//! Shown whenever the profile list is empty (fresh install or after
//! `./clean.sh`). The last step creates the first profile, which immediately
//! unlocks the normal application shell.

use crate::app::App;
use crate::model::OsTarget;
use crate::ui::theme;
use crate::ui::widgets::{self, Icon};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Sense,
    Stroke, TextEdit, Ui, Vec2,
};

const STEPS: [&str; 3] = ["Bienvenue", "Fonctionnement", "Premier profil"];

pub fn show(app: &mut App, ctx: &egui::Context) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(theme::BG).inner_margin(Margin::same(24)))
        .show(ctx, |ui| {
            ScrollArea::vertical()
                .id_salt("bootcrate_onboarding_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space((ui.available_height() * 0.05).clamp(8.0, 42.0));
                        let width = ui.available_width().min(760.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(width, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(width);
                                brand(ui);
                                ui.add_space(14.0);
                                Frame::new()
                                    .fill(theme::SURFACE)
                                    .stroke(Stroke::new(1.0_f32, theme::BORDER))
                                    .corner_radius(theme::card_radius())
                                    .inner_margin(Margin::same(26))
                                    .show(ui, |ui| {
                                        progress(ui, app.onboarding.step);
                                        ui.add_space(18.0);
                                        let step = app.onboarding.step;
                                        let t = ui.ctx().animate_bool_with_time(
                                            ui.id().with(("onboarding_step", step)),
                                            true,
                                            0.26,
                                        );
                                        let t = widgets::ease_out_cubic(t);
                                        ui.add_space((1.0 - t) * 12.0);
                                        ui.scope(|ui| {
                                            ui.multiply_opacity(0.15 + 0.85 * t);
                                            match step {
                                                0 => welcome(ui),
                                                1 => workflow(ui),
                                                _ => first_profile(app, ui),
                                            }
                                        });
                                        ui.add_space(20.0);
                                        navigation(app, ui);
                                    });
                                ui.add_space(14.0);
                                widgets::hint(
                                    ui,
                                    "Astuce : vous pourrez créer, dupliquer et supprimer des profils depuis la barre latérale.",
                                );
                                ui.add_space(24.0);
                            },
                        );
                    });
                });
        });
}

fn brand(ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            painter.rect_filled(rect, CornerRadius::same(9), theme::ACCENT);
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "B",
                theme::bold(25.0),
                theme::WHITE,
            );
        }
        ui.add_space(11.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(
                RichText::new("BootCrate")
                    .font(theme::semibold(21.0))
                    .color(theme::TEXT),
            );
            ui.label(
                RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                    .font(theme::mono(11.0))
                    .color(theme::MUTED),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            widgets::badge_bg(
                ui,
                "PREMIER LANCEMENT",
                theme::ACCENT,
                theme::tint(theme::ACCENT, 30),
            );
        });
    });
}

fn progress(ui: &mut Ui, step: usize) {
    let (track, track_response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 3.0), Sense::hover());
    let target = (step + 1) as f32 / STEPS.len() as f32;
    let filled = ui
        .ctx()
        .animate_value_with_time(track_response.id.with("line"), target, 0.32);
    if ui.is_rect_visible(track) {
        let painter = ui.painter();
        painter.rect_filled(track, CornerRadius::same(2), theme::CARD_ALT);
        if filled > 0.0 {
            let mut done = track;
            done.set_width(track.width() * filled.clamp(0.0, 1.0));
            painter.rect_filled(done, CornerRadius::same(2), theme::ACCENT);
        }
    }
    ui.add_space(11.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (index, label) in STEPS.iter().enumerate() {
            let active = index == step;
            let done = index < step;
            let fg = if active {
                theme::ACCENT
            } else if done {
                theme::GREEN
            } else {
                theme::MUTED
            };
            let bg = if active {
                theme::tint(theme::ACCENT, 30)
            } else if done {
                theme::tint(theme::GREEN, 24)
            } else {
                theme::CARD_ALT
            };
            widgets::badge_bg(ui, &format!("0{}  {label}", index + 1), fg, bg);
        }
    });
}

fn welcome(ui: &mut Ui) {
    ui.label(
        RichText::new("Bienvenue dans BootCrate")
            .font(theme::semibold(28.0))
            .color(theme::TEXT),
    );
    ui.add_space(7.0);
    ui.label(
        RichText::new(
            "Capturez, exportez et rejouez la configuration complète d'une machine Windows ou Linux. \
             Tout tient dans une seule archive .bcrate, y compris en hors ligne.",
        )
        .font(theme::body_font())
        .color(theme::MUTED),
    );
    ui.add_space(20.0);
    feature(
        ui,
        Icon::Package,
        "Paquets & installateurs",
        "winget, apt, npm, scripts, .exe, .msi, .deb et .AppImage — depuis un fichier local, une URL ou la dernière release GitHub.",
        theme::CYAN,
    );
    ui.add_space(11.0);
    feature(
        ui,
        Icon::Monitor,
        "Apparence de la machine",
        "Fond d'écran (image, couleur unie ou dégradé), thème GTK, icônes, curseur et préférences système.",
        theme::ACCENT,
    );
    ui.add_space(11.0);
    feature(
        ui,
        Icon::Archive,
        "Archive autonome",
        "Le mode hors ligne embarque tous les fichiers nécessaires, avec compression zstd et chiffrement optionnel.",
        theme::GREEN,
    );
}

fn feature(ui: &mut Ui, icon: Icon, title: &str, text: &str, color: Color32) {
    Frame::new()
        .fill(theme::CARD)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::control_radius())
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                if ui.is_rect_visible(rect) {
                    let painter = ui.painter();
                    painter.rect_filled(rect, theme::control_radius(), theme::tint(color, 28));
                    widgets::paint_icon(painter, rect.shrink(9.0), icon, color, 1.7);
                }
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        RichText::new(title)
                            .font(theme::semibold(14.0))
                            .color(theme::TEXT),
                    );
                    ui.label(
                        RichText::new(text)
                            .font(theme::small_font())
                            .color(theme::MUTED),
                    );
                });
            });
        });
}

fn workflow(ui: &mut Ui) {
    ui.label(
        RichText::new("Comment ça marche")
            .font(theme::semibold(28.0))
            .color(theme::TEXT),
    );
    ui.add_space(7.0);
    ui.label(
        RichText::new(
            "Quatre étapes suffisent pour préparer une nouvelle machine. Votre profil reste modifiable à tout moment.",
        )
        .font(theme::body_font())
        .color(theme::MUTED),
    );
    ui.add_space(20.0);

    step_row(
        ui,
        "01",
        "Créez un profil",
        "Choisissez le système cible (Windows, Linux ou les deux) et donnez-lui un nom clair.",
    );
    step_row(
        ui,
        "02",
        "Ajoutez les éléments",
        "Paquets, installateurs, scripts, fichiers de configuration et apparence. Chaque élément indique sa source.",
    );
    step_row(
        ui,
        "03",
        "Exportez l'archive",
        "Mode léger pour garder des liens, ou mode autonome pour tout embarquer dans un seul .bcrate.",
    );
    step_row(
        ui,
        "04",
        "Déployez",
        "Importez l'archive sur la machine cible, vérifiez le plan puis lancez tout ou seulement certaines actions.",
    );

    ui.add_space(8.0);
    widgets::hint(
        ui,
        "Les sources GitHub sont résolues automatiquement : collez simplement le lien du dépôt.",
    );
}

fn step_row(ui: &mut Ui, number: &str, title: &str, text: &str) {
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(38.0, 28.0), Sense::hover());
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            painter.rect_filled(rect, theme::badge_radius(), theme::tint(theme::ACCENT, 24));
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                number,
                theme::mono(12.0),
                theme::ACCENT,
            );
        }
        ui.add_space(10.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.5;
            ui.label(
                RichText::new(title)
                    .font(theme::semibold(14.0))
                    .color(theme::TEXT),
            );
            ui.label(
                RichText::new(text)
                    .font(theme::small_font())
                    .color(theme::MUTED),
            );
        });
    });
    ui.add_space(13.0);
}

fn first_profile(app: &mut App, ui: &mut Ui) {
    ui.label(
        RichText::new("Créez votre premier profil")
            .font(theme::semibold(28.0))
            .color(theme::TEXT),
    );
    ui.add_space(7.0);
    ui.label(
        RichText::new(
            "Le profil part de zéro : c'est vous qui choisissez les paquets et les ressources à installer. \
             Vous pourrez tout modifier ensuite dans l'éditeur.",
        )
        .font(theme::body_font())
        .color(theme::MUTED),
    );
    ui.add_space(22.0);

    ui.label(
        RichText::new("Nom du profil")
            .font(theme::small_font())
            .color(theme::MUTED),
    );
    ui.add_space(5.0);
    ui.add_sized(
        Vec2::new(ui.available_width().min(460.0), 36.0),
        TextEdit::singleline(&mut app.onboarding.name)
            .hint_text("Mon premier profil")
            .margin(Margin::symmetric(10, 8)),
    );

    ui.add_space(18.0);
    ui.label(
        RichText::new("Système cible")
            .font(theme::small_font())
            .color(theme::MUTED),
    );
    ui.add_space(6.0);
    let width = ui.available_width().min(460.0);
    ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(width);
        widgets::segmented(
            ui,
            &mut app.onboarding.os,
            &[
                (OsTarget::Windows, "Windows"),
                (OsTarget::Linux, "Linux"),
                (OsTarget::Both, "Les deux"),
            ],
        );
    });

    ui.add_space(18.0);
    Frame::new()
        .fill(theme::CARD)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::control_radius())
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                if ui.is_rect_visible(rect) {
                    widgets::paint_icon(
                        ui.painter(),
                        rect,
                        Icon::Info,
                        theme::CYAN,
                        1.5,
                    );
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Un profil vide sera créé et enregistré. Ajoutez ensuite vos premiers éléments depuis l'éditeur.",
                    )
                    .font(theme::small_font())
                    .color(theme::MUTED),
                );
            });
        });
}

fn navigation(app: &mut App, ui: &mut Ui) {
    let step = app.onboarding.step;
    ui.horizontal(|ui| {
        if step > 0 && ui.add(theme::secondary_button("← Retour")).clicked() {
            app.onboarding.step -= 1;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if step < STEPS.len() - 1 {
                if ui.add(theme::accent_button("Suivant  →")).clicked() {
                    app.onboarding.step += 1;
                }
            } else {
                let name = app.onboarding.name.trim();
                let enabled = !name.is_empty();
                let button = theme::accent_button("Créer mon profil");
                if ui.add_enabled(enabled, button).clicked() && enabled {
                    let name = name.to_string();
                    let os = app.onboarding.os;
                    app.create_profile(name, os);
                }
                if !enabled {
                    ui.add_space(8.0);
                    widgets::hint(ui, "Donnez un nom au profil pour continuer.");
                }
            }
        });
    });
}
