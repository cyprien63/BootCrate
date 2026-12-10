//! "Scanner ce PC" window.
//!
//! The scanner runs in a background thread (see `App::start_scan`). This module
//! only renders the resulting checklist and converts the user's selection into
//! profile actions through `App::apply_scan_selection`.

use crate::app::App;
use crate::core::scan::{
    ConfigItem, ScanReport, ScanSection, SoftwareItem, SoftwareSource, WallpaperItem,
};
use crate::ui::{theme, widgets};
use eframe::egui::{
    self, Align, Align2, Color32, Frame, Layout, Margin, RichText, ScrollArea, Stroke, Ui, Vec2,
};

pub fn modal(app: &mut App, ctx: &egui::Context) {
    if !app.scan.open {
        return;
    }

    let mut open = app.scan.open;
    let mut apply = false;
    let mut close = false;
    let mut rescan = false;

    egui::Window::new("Scanner ce PC")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(780.0)
        .default_height(640.0)
        .min_width(660.0)
        .max_height(730.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_min_width(740.0);
            header(app, ui, &mut rescan);
            ui.add_space(10.0);
            if app.scan.report.is_none() {
                scanning(ui);
                return;
            }
            body(app, ui, &mut apply, &mut close);
        });

    if apply {
        app.apply_scan_selection();
        open = false;
    }
    if close {
        open = false;
    }
    if rescan {
        app.start_scan();
    }
    app.scan.open = open;
}

fn header(app: &mut App, ui: &mut Ui, rescan: &mut bool) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Analyse de cette machine")
                    .font(theme::card_title_font())
                    .color(theme::TEXT),
            );
            widgets::hint(
                ui,
                "Cochez les éléments à reproduire. Un export hors ligne copie les fichiers locaux dans l'archive.",
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !app.is_busy() && ui.add(theme::secondary_button("Relancer")).clicked() {
                *rescan = true;
            }
        });
    });

    let Some(report) = app.scan.report.as_ref() else {
        return;
    };
    let selected = report.selected_count();
    let total = report.total_count();
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        widgets::badge(ui, &format!("{selected} sélectionné(s)"), theme::ACCENT);
        widgets::badge(ui, &format!("{total} détecté(s)"), theme::MUTED);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            widgets::search_field(ui, &mut app.scan.search, "Filtrer les éléments…", 240.0);
        });
    });
}

fn scanning(ui: &mut Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(34.0);
        ui.add(egui::Spinner::new().size(24.0).color(theme::ACCENT));
        ui.add_space(12.0);
        ui.label(
            RichText::new("Analyse de cette machine…")
                .font(theme::body_font())
                .color(theme::TEXT),
        );
        widgets::hint(
            ui,
            "Paquets installés, fonds d'écran, thème du bureau et fichiers de configuration.",
        );
        ui.add_space(34.0);
    });
}

fn body(app: &mut App, ui: &mut Ui, apply: &mut bool, close: &mut bool) {
    let labels = {
        let report = app.scan.report.as_ref().expect("report checked by caller");
        ScanSection::ALL
            .map(|section| format!("{} ({})", section.label(), report.section_total(section)))
    };
    let options: Vec<(ScanSection, &str)> = ScanSection::ALL
        .iter()
        .zip(labels.iter())
        .map(|(section, label)| (*section, label.as_str()))
        .collect();
    widgets::segmented(ui, &mut app.scan.section, &options);
    ui.add_space(8.0);

    let section = app.scan.section;
    let needle = app.scan.search.trim().to_lowercase();
    let Some(report) = app.scan.report.as_mut() else {
        return;
    };

    section_controls(ui, report, section);
    ui.add_space(6.0);
    section_list(ui, report, section, &needle);
    ui.add_space(8.0);

    if !report.notes.is_empty() {
        for note in &report.notes {
            widgets::hint(ui, &format!("• {note}"));
        }
    }

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);
    footer(ui, report, apply, close);
}

fn section_controls(ui: &mut Ui, report: &mut ScanReport, section: ScanSection) {
    ui.horizontal(|ui| {
        if ui.add(theme::secondary_button("Tout cocher")).clicked() {
            report.select_section(section, true);
        }
        if ui.add(theme::secondary_button("Tout décocher")).clicked() {
            report.select_section(section, false);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            widgets::hint(
                ui,
                &format!(
                    "{} / {} sélectionné(s)",
                    report.section_selected(section),
                    report.section_total(section)
                ),
            );
        });
    });
}

fn section_list(ui: &mut Ui, report: &mut ScanReport, section: ScanSection, needle: &str) {
    match section {
        ScanSection::Software => software_section(ui, report, needle),
        ScanSection::Wallpapers => wallpaper_section(ui, report, needle),
        ScanSection::Theme => theme_section(ui, report),
        ScanSection::Config => config_section(ui, report, needle),
    }
}

fn software_section(ui: &mut Ui, report: &mut ScanReport, needle: &str) {
    let indices: Vec<usize> = report
        .software
        .iter()
        .enumerate()
        .filter(|(_, item)| software_matches(item, needle))
        .map(|(index, _)| index)
        .collect();
    if indices.is_empty() {
        empty(
            ui,
            if needle.is_empty() {
                "Aucun logiciel détecté. apt, winget, npm, flatpak, snap et les fichiers locaux sont vérifiés."
            } else {
                "Aucun logiciel ne correspond à ce filtre."
            },
        );
        return;
    }
    ScrollArea::vertical()
        .id_salt("scan_software_scroll")
        .max_height(350.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            for index in indices {
                software_row(ui, &mut report.software[index]);
            }
        });
}

fn software_matches(item: &SoftwareItem, needle: &str) -> bool {
    needle.is_empty()
        || item.name.to_lowercase().contains(needle)
        || item.id.to_lowercase().contains(needle)
        || item.version.to_lowercase().contains(needle)
        || item.source.label().to_lowercase().contains(needle)
}

fn software_row(ui: &mut Ui, item: &mut SoftwareItem) {
    Frame::new()
        .fill(theme::CARD)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::control_radius())
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                widgets::checkbox(ui, &mut item.selected, "");
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&item.name)
                            .font(theme::semibold(12.5))
                            .color(theme::TEXT),
                    );
                    let detail = if let Some(path) = &item.path {
                        path.display().to_string()
                    } else if item.version.trim().is_empty() {
                        item.id.clone()
                    } else {
                        format!("{} · {}", item.id, item.version)
                    };
                    ui.label(
                        RichText::new(widgets::truncate(&detail, 94))
                            .font(theme::mono(10.5))
                            .color(theme::MUTED),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    widgets::badge(ui, item.source.label(), source_color(item.source));
                });
            });
        });
}

fn source_color(source: SoftwareSource) -> Color32 {
    match source {
        SoftwareSource::Cargo => theme::AMBER,
        SoftwareSource::Pip => theme::CYAN,
        SoftwareSource::Apt => theme::AMBER,
        SoftwareSource::Winget => theme::CYAN,
        SoftwareSource::Npm => theme::GREEN,
        SoftwareSource::Flatpak => theme::ACCENT,
        SoftwareSource::Snap => theme::AMBER,
        SoftwareSource::AppImage => theme::GREEN,
        SoftwareSource::Deb | SoftwareSource::Rpm => theme::CYAN,
        SoftwareSource::Exe | SoftwareSource::Msi => theme::MUTED,
    }
}

fn wallpaper_section(ui: &mut Ui, report: &mut ScanReport, needle: &str) {
    let indices: Vec<usize> = report
        .wallpapers
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            needle.is_empty()
                || item.name.to_lowercase().contains(needle)
                || item.path.to_string_lossy().to_lowercase().contains(needle)
        })
        .map(|(index, _)| index)
        .collect();
    if indices.is_empty() {
        empty(
            ui,
            if needle.is_empty() {
                "Aucun fond d'écran détecté. Le fond actuel et les dossiers Images/Pictures sont vérifiés."
            } else {
                "Aucun fond d'écran ne correspond à ce filtre."
            },
        );
        return;
    }
    ScrollArea::vertical()
        .id_salt("scan_wallpaper_scroll")
        .max_height(350.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            for index in indices {
                wallpaper_row(ui, &mut report.wallpapers[index]);
            }
        });
}

fn wallpaper_row(ui: &mut Ui, item: &mut WallpaperItem) {
    Frame::new()
        .fill(theme::CARD)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::control_radius())
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                widgets::checkbox(ui, &mut item.selected, "");
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&item.name)
                            .font(theme::semibold(12.5))
                            .color(theme::TEXT),
                    );
                    ui.label(
                        RichText::new(widgets::truncate(&item.path.to_string_lossy(), 94))
                            .font(theme::mono(10.5))
                            .color(theme::MUTED),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if item.current {
                        widgets::badge(ui, "fond actuel", theme::ACCENT);
                    }
                });
            });
        });
}

fn theme_section(ui: &mut Ui, report: &mut ScanReport) {
    let Some(item) = report.theme.as_mut() else {
        empty(
            ui,
            "Aucun thème détecté. Les valeurs GNOME (gsettings) et KDE (kreadconfig) sont vérifiées.",
        );
        return;
    };
    Frame::new()
        .fill(theme::CARD)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::card_radius())
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                widgets::checkbox(ui, &mut item.selected, "");
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&item.name)
                            .font(theme::semibold(14.0))
                            .color(theme::TEXT),
                    );
                    widgets::hint(ui, "Thème et apparence actuellement appliqués au bureau.");
                });
            });
            ui.add_space(8.0);
            theme_value(ui, "GTK", &item.gtk_theme);
            theme_value(ui, "Icônes", &item.icon_theme);
            theme_value(ui, "Curseur", &item.cursor_theme);
            theme_value(
                ui,
                "Mode",
                match item.dark_mode {
                    Some(true) => "Sombre",
                    Some(false) => "Clair",
                    None => "Non défini",
                },
            );
        });
}

fn theme_value(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(90.0, 18.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(
                    RichText::new(label)
                        .font(theme::small_font())
                        .color(theme::MUTED),
                );
            },
        );
        ui.label(
            RichText::new(if value.trim().is_empty() {
                "—"
            } else {
                value
            })
            .font(theme::mono(11.0))
            .color(theme::TEXT),
        );
    });
}

fn config_section(ui: &mut Ui, report: &mut ScanReport, needle: &str) {
    let indices: Vec<usize> = report
        .configs
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            needle.is_empty()
                || item.label.to_lowercase().contains(needle)
                || item.destination.to_lowercase().contains(needle)
        })
        .map(|(index, _)| index)
        .collect();
    if indices.is_empty() {
        empty(
            ui,
            if needle.is_empty() {
                "Aucun fichier de configuration courant détecté (shell, git, éditeurs, WM…)."
            } else {
                "Aucun fichier de configuration ne correspond à ce filtre."
            },
        );
        return;
    }
    ScrollArea::vertical()
        .id_salt("scan_config_scroll")
        .max_height(350.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            for index in indices {
                config_row(ui, &mut report.configs[index]);
            }
        });
}

fn config_row(ui: &mut Ui, item: &mut ConfigItem) {
    Frame::new()
        .fill(theme::CARD)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::control_radius())
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                widgets::checkbox(ui, &mut item.selected, "");
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&item.label)
                            .font(theme::semibold(12.5))
                            .color(theme::TEXT),
                    );
                    ui.label(
                        RichText::new(widgets::truncate(&item.path.to_string_lossy(), 94))
                            .font(theme::mono(10.5))
                            .color(theme::MUTED),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    widgets::badge(ui, "config", theme::CYAN);
                });
            });
        });
}

fn empty(ui: &mut Ui, text: &str) {
    Frame::new()
        .fill(theme::CARD)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .corner_radius(theme::control_radius())
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(10.0);
                widgets::hint(ui, text);
                ui.add_space(10.0);
            });
        });
}

fn footer(ui: &mut Ui, report: &mut ScanReport, apply: &mut bool, close: &mut bool) {
    let selected = report.selected_count();
    let total = report.total_count();
    ui.horizontal(|ui| {
        if ui
            .add(theme::secondary_button("Tout sélectionner"))
            .clicked()
        {
            for section in ScanSection::ALL {
                report.select_section(section, true);
            }
        }
        if ui.add(theme::secondary_button("Tout décocher")).clicked() {
            for section in ScanSection::ALL {
                report.select_section(section, false);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled(
                    selected > 0,
                    theme::accent_button(format!("Ajouter {selected} élément(s)")),
                )
                .clicked()
            {
                *apply = true;
            }
            if ui.add(theme::secondary_button("Annuler")).clicked() {
                *close = true;
            }
            widgets::hint(ui, &format!("{selected} / {total} sélectionné(s)"));
        });
    });
}
