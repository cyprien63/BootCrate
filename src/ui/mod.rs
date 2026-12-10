//! Main window shell: sidebar navigation, page content, live log console and
//! global overlays. The sidebar follows the BootCrate design system sheet.

mod editor;
mod export;
mod github;
mod install;
mod onboarding;
mod scan;
mod system;
pub mod theme;
pub mod widgets;

use crate::app::{human_duration, App, Tab};
use crate::core::events::LogLevel;
use crate::core::util::format_bytes;
use crate::model::OsTarget;
use crate::ui::theme::*;
use crate::ui::widgets::Icon;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use std::time::{Duration, Instant};

pub fn show(app: &mut App, ctx: &egui::Context) {
    if !app.has_profiles() {
        onboarding::show(app, ctx);
        return;
    }

    if let Some(toast) = &app.toast {
        if toast.at.elapsed() > Duration::from_secs(8) {
            app.toast = None;
        } else {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    sidebar(app, ctx);

    egui::CentralPanel::default()
        .frame(Frame::new().fill(BG).inner_margin(Margin {
            left: 28,
            right: 28,
            top: 27,
            bottom: 22,
        }))
        .show(ctx, |ui| {
            ScrollArea::both()
                .id_salt("bootcrate_page_scroll")
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let t = widgets::ease_out_cubic(ctx.animate_bool_with_time(
                        egui::Id::new(("bootcrate_page_fade", app.tab.number())),
                        true,
                        0.22,
                    ));
                    ui.add_space((1.0 - t) * 8.0);
                    ui.scope(|ui| {
                        ui.multiply_opacity(t);
                        match app.tab {
                            Tab::Editor => editor::show(app, ui),
                            Tab::System => system::show(app, ui),
                            Tab::Export => export::show(app, ui),
                            Tab::Install => install::show(app, ui),
                            Tab::Github => github::show(app, ui),
                        }
                    });
                    ui.add_space(24.0);
                });
        });

    toast(app, ctx);
    scan::modal(app, ctx);
}

// ---------------------------------------------------------------------------
// Sidebar
// ---------------------------------------------------------------------------

fn sidebar(app: &mut App, ctx: &egui::Context) {
    egui::SidePanel::left("bootcrate_sidebar")
        .exact_width(247.0)
        .resizable(false)
        .frame(Frame::new().fill(SURFACE).inner_margin(Margin {
            left: 16,
            right: 17,
            top: 16,
            bottom: 16,
        }))
        .show(ctx, |ui| {
            ui.set_width(ui.available_width());

            // 1 px separator on the sidebar edge, as in the mockup.
            let content = ui.max_rect();
            ui.painter().vline(
                content.right() + 16.5,
                content.y_range(),
                Stroke::new(1.0_f32, BORDER),
            );

            brand(ui);
            ui.add_space(9.0);
            profile_card(app, ui);
            if let Some(job) = &app.job {
                ui.add_space(8.0);
                job_indicator(app, ui, job.label.clone(), job.started);
            }
            ui.add_space(9.0);
            nav(app, ui);

            // Footer pinned to the bottom of the sidebar.
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                github_footer(app, ui);
                if app.dirty {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("modifications non enregistrées")
                                .font(small_font())
                                .color(AMBER),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Enregistrer").font(small_font()).color(TEXT),
                                    )
                                    .fill(CARD_ALT)
                                    .stroke(Stroke::new(1.0_f32, BORDER))
                                    .corner_radius(theme::control_radius()),
                                )
                                .clicked()
                            {
                                app.save_store();
                            }
                        });
                    });
                }
            });
        });
}

fn brand(ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            painter.rect_filled(rect, CornerRadius::same(7), ACCENT);
            painter.text(rect.center(), Align2::CENTER_CENTER, "B", bold(19.0), WHITE);
        }
        ui.add_space(9.0);
        ui.label(RichText::new("BootCrate").font(semibold(16.0)).color(TEXT));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                    .font(mono(11.0))
                    .color(MUTED),
            );
        });
    });
}

fn profile_card(app: &mut App, ui: &mut Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 110.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, control_radius(), PROFILE_CARD);
        painter.rect_stroke(
            rect,
            control_radius(),
            Stroke::new(1.0_f32, BORDER),
            StrokeKind::Inside,
        );
        let mut x = rect.left() + 13.0;
        for ch in "PROFIL ACTIF".chars() {
            let galley = painter.layout_no_wrap(ch.to_string(), label_font(), MUTED);
            painter.galley(Pos2::new(x, rect.top() + 13.5), galley.clone(), MUTED);
            x += galley.size().x + 1.4;
        }
    }

    let name_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 13.0, rect.top() + 35.5),
        Vec2::new(rect.width() - 26.0, 20.0),
    );
    profile_selector(app, ui, name_rect);

    let os_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 13.0, rect.top() + 67.0),
        Vec2::new(rect.width() - 26.0, 30.0),
    );
    os_selector(app, ui, os_rect);
}

fn profile_selector(app: &mut App, ui: &mut Ui, rect: Rect) {
    let names: Vec<String> = app
        .store
        .profiles
        .iter()
        .map(|profile| profile.name.clone())
        .collect();
    let current = widgets::truncate(&app.current_profile().name, 27);
    let popup_id = ui.id().with("profile_popup");
    let response = ui.interact(rect, ui.id().with("profile_selector"), Sense::click());
    let ctx = ui.ctx().clone();
    let hover = widgets::ease_out_cubic(ctx.animate_bool_with_time(
        response.id.with("profile_hover"),
        response.hovered(),
        0.13,
    ));
    let open = widgets::ease_out_cubic(ctx.animate_bool_with_time(
        response.id.with("profile_open"),
        ctx.memory(|memory| memory.is_popup_open(popup_id)),
        0.18,
    ));
    if response.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if hover > 0.01 {
            painter.rect_filled(
                rect.expand2(Vec2::new(5.0, 1.0)),
                control_radius(),
                theme::tint(theme::CARD_ALT, (190.0 * hover) as u8),
            );
        }
        painter.text(
            Pos2::new(rect.left(), rect.center().y),
            Align2::LEFT_CENTER,
            current,
            semibold(14.0),
            theme::blend(TEXT, WHITE, hover),
        );
        let chevron = Pos2::new(rect.right() - 6.0, rect.center().y);
        let stroke = Stroke::new(1.4_f32, theme::blend(MUTED, ACCENT, open.max(hover * 0.6)));
        let angle = std::f32::consts::PI * open;
        let rotate = |x: f32, y: f32| {
            let (sin, cos) = angle.sin_cos();
            Pos2::new(chevron.x + x * cos - y * sin, chevron.y + x * sin + y * cos)
        };
        painter.line_segment([rotate(-4.0, -2.0), rotate(0.0, 2.0)], stroke);
        painter.line_segment([rotate(0.0, 2.0), rotate(4.0, -2.0)], stroke);
    }

    if response.clicked() {
        ui.memory_mut(|memory| memory.toggle_popup(popup_id));
    }

    let mut chosen = app.selected;
    let mut create = false;
    let mut duplicate = false;
    let mut delete = false;
    egui::popup::popup_below_widget(
        ui,
        popup_id,
        &response,
        egui::popup::PopupCloseBehavior::CloseOnClick,
        |ui| {
            ui.set_min_width(200.0);
            for (index, name) in names.iter().enumerate() {
                if ui.selectable_label(chosen == index, name).clicked() {
                    chosen = index;
                    ui.memory_mut(|memory| memory.close_popup());
                }
            }
            ui.separator();
            if ui.button("Nouveau profil").clicked() {
                create = true;
                ui.memory_mut(|memory| memory.close_popup());
            }
            if ui.button("Dupliquer le profil").clicked() {
                duplicate = true;
                ui.memory_mut(|memory| memory.close_popup());
            }
            if ui
                .add_enabled(names.len() > 1, egui::Button::new("Supprimer le profil"))
                .clicked()
            {
                delete = true;
                ui.memory_mut(|memory| memory.close_popup());
            }
        },
    );

    if create {
        let name = format!("Profil {}", app.store.profiles.len() + 1);
        let os = if cfg!(windows) {
            OsTarget::Windows
        } else {
            OsTarget::Linux
        };
        app.create_profile(name, os);
    }
    if duplicate {
        let mut copy = app.current_profile().clone();
        copy.id = format!("profile-{}", crate::model::now_millis());
        copy.name = format!("{} (copie)", copy.name);
        copy.created_at = crate::model::now_secs();
        copy.updated_at = copy.created_at;
        app.store.profiles.push(copy);
        let last = app.store.profiles.len() - 1;
        app.select_profile(last);
        app.dirty = true;
    }
    if delete && !app.store.profiles.is_empty() {
        app.store.profiles.remove(app.selected);
        app.selected = app.selected.min(app.store.profiles.len().saturating_sub(1));
        app.dirty = true;
        if app.store.profiles.is_empty() {
            app.tab = Tab::Editor;
            app.editor.expanded = None;
        }
    }
    if chosen != app.selected {
        app.select_profile(chosen);
        app.editor.expanded = None;
    }
}

fn os_selector(app: &mut App, ui: &mut Ui, rect: Rect) {
    let current = app.current_profile().os;
    let os = match current {
        OsTarget::Both => {
            if cfg!(windows) {
                OsTarget::Windows
            } else {
                OsTarget::Linux
            }
        }
        other => other,
    };
    let mut chosen = os;
    {
        let painter = ui.painter();
        painter.rect_filled(rect, control_radius(), BG);
        let inner = rect.shrink(2.5);
        let half = (inner.width() - 2.0) / 2.0;
        for (index, (target, label)) in [(OsTarget::Windows, "Windows"), (OsTarget::Linux, "Linux")]
            .into_iter()
            .enumerate()
        {
            let chip = Rect::from_min_size(
                Pos2::new(inner.left() + index as f32 * (half + 2.0), inner.top()),
                Vec2::new(half, inner.height()),
            );
            let response = ui.interact(chip, ui.id().with(("os_choice", index)), Sense::click());
            let active = os == target;
            if active {
                painter.rect_filled(chip, badge_radius(), BORDER);
            }
            painter.text(
                chip.center(),
                Align2::CENTER_CENTER,
                label,
                small_font(),
                if active { WHITE } else { MUTED },
            );
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if response.clicked() && !active {
                chosen = target;
            }
        }
    }
    if chosen != os {
        app.store.profiles[app.selected].os = chosen;
        app.store.profiles[app.selected].touch();
        app.dirty = true;
    }
}

fn job_indicator(app: &mut App, ui: &mut Ui, label: String, started: Instant) {
    let elapsed = human_duration(started.elapsed());
    let width = ui.available_width();
    let progress = app.progress.clone();
    let detailed = progress
        .as_ref()
        .filter(|p| p.bytes_total > 0 || p.total > 0)
        .cloned();
    let height = if detailed.is_some() { 78.0 } else { 34.0 };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, control_radius(), CARD);
        painter.rect_stroke(
            rect,
            control_radius(),
            Stroke::new(1.0_f32, BORDER),
            StrokeKind::Inside,
        );
        painter.text(
            Pos2::new(rect.left() + 32.0, rect.top() + 17.0),
            Align2::LEFT_CENTER,
            widgets::truncate(&label, 20),
            small_font(),
            TEXT,
        );
        painter.text(
            Pos2::new(rect.right() - 10.0, rect.top() + 17.0),
            Align2::RIGHT_CENTER,
            elapsed,
            mono(10.0),
            MUTED,
        );

        if let Some(progress) = &detailed {
            let fraction = if progress.bytes_total > 0 {
                progress.bytes_done as f32 / progress.bytes_total as f32
            } else {
                progress.done as f32 / progress.total.max(1) as f32
            }
            .clamp(0.0, 1.0);
            let percent = (fraction * 100.0).round() as u32;

            let track = Rect::from_min_max(
                Pos2::new(rect.left() + 10.0, rect.top() + 31.0),
                Pos2::new(rect.right() - 42.0, rect.top() + 37.0),
            );
            painter.rect_filled(track, CornerRadius::same(3), theme::BORDER);
            if fraction > 0.0 {
                let filled = Rect::from_min_max(
                    track.left_top(),
                    Pos2::new(track.left() + track.width() * fraction, track.bottom()),
                );
                painter.rect_filled(filled, CornerRadius::same(3), ACCENT);
            }
            painter.text(
                Pos2::new(rect.right() - 10.0, track.center().y),
                Align2::RIGHT_CENTER,
                format!("{percent} %"),
                mono(10.0),
                theme::blend(MUTED, ACCENT, fraction),
            );

            let mut detail = String::new();
            if progress.bytes_total > 0 {
                detail.push_str(&format!(
                    "{} / {}",
                    format_bytes(progress.bytes_done),
                    format_bytes(progress.bytes_total)
                ));
            } else {
                detail.push_str(&format!("{} / {}", progress.done, progress.total));
            }
            if progress.output_bytes > 0 {
                detail.push_str(&format!(
                    " · compressé {}",
                    format_bytes(progress.output_bytes)
                ));
            }
            painter.text(
                Pos2::new(rect.left() + 10.0, rect.top() + 48.0),
                Align2::LEFT_CENTER,
                widgets::truncate(&detail, 34),
                mono(10.0),
                MUTED,
            );
            if let Some(file) = progress.file.as_deref().filter(|file| !file.is_empty()) {
                painter.text(
                    Pos2::new(rect.left() + 10.0, rect.top() + 64.0),
                    Align2::LEFT_CENTER,
                    widgets::truncate(file, 36),
                    mono(9.0),
                    theme::blend(MUTED, TEXT, 0.35),
                );
            }
        }
    }
    let spinner = Rect::from_center_size(
        Pos2::new(rect.left() + 18.0, rect.top() + 17.0),
        Vec2::splat(14.0),
    );
    ui.put(spinner, egui::Spinner::new().size(12.0));
    if app.job.is_some() {
        if detailed.is_none() {
            // Thin indeterminate bar sliding along the bottom of the card.
            let phase = (ui.input(|input| input.time) as f32 * 0.8) % 1.0;
            let bar_w = rect.width() * 0.38;
            let x = rect.left() - bar_w + (rect.width() + bar_w) * phase;
            let bar = Rect::from_min_size(Pos2::new(x, rect.bottom() - 2.0), Vec2::new(bar_w, 2.0));
            ui.painter().with_clip_rect(rect).rect_filled(
                bar,
                CornerRadius::same(1),
                theme::tint(ACCENT, 190),
            );
        }
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    }
}

fn nav(app: &mut App, ui: &mut Ui) {
    ui.spacing_mut().item_spacing.y = 6.0;
    for tab in Tab::NAV {
        let selected = app.tab == tab;
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 39.0), Sense::click());
        let ctx = ui.ctx().clone();
        let hover = widgets::ease_out_cubic(ctx.animate_bool_with_time(
            response.id.with("nav_hover"),
            response.hovered(),
            0.13,
        ));
        let active = widgets::ease_out_cubic(ctx.animate_bool_with_time(
            response.id.with("nav_selected"),
            selected,
            0.2,
        ));
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let body = Rect::from_min_max(
                Pos2::new(rect.left() + 3.0, rect.top()),
                Pos2::new(rect.right(), rect.bottom()),
            );
            if hover > 0.01 || active > 0.01 {
                let fill = crate::ui::theme::blend(
                    crate::ui::theme::blend(SURFACE, Color32::from_rgb(0x1B, 0x1F, 0x27), hover),
                    HOVER,
                    active,
                );
                painter.rect_filled(body, control_radius(), fill);
            }
            if active > 0.01 {
                let bar = Rect::from_center_size(
                    Pos2::new(rect.left() + 1.5, rect.center().y),
                    Vec2::new(3.0, rect.height() * active),
                );
                painter.rect_filled(
                    bar,
                    CornerRadius::same(2),
                    theme::tint(ACCENT, (255.0 * active) as u8),
                );
            }
            painter.text(
                Pos2::new(rect.left() + 12.0, rect.center().y),
                Align2::LEFT_CENTER,
                tab.number(),
                mono(11.0),
                theme::blend(MUTED, ACCENT, active.max(hover * 0.35)),
            );
            painter.text(
                Pos2::new(rect.left() + 32.0, rect.center().y),
                Align2::LEFT_CENTER,
                tab.label(),
                body_font(),
                theme::blend(MUTED, WHITE, active.max(hover * 0.55)),
            );
        }
        if response.clicked() {
            app.tab = tab;
        }
    }
}

fn github_footer(app: &mut App, ui: &mut Ui) {
    let configured = !app.github.token.trim().is_empty()
        || (!app.github.owner.trim().is_empty() && !app.github.repo.trim().is_empty());
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
    let ctx = ui.ctx().clone();
    let hover = widgets::ease_out_cubic(ctx.animate_bool_with_time(
        response.id.with("footer_hover"),
        response.hovered(),
        0.13,
    ));
    let active = widgets::ease_out_cubic(ctx.animate_bool_with_time(
        response.id.with("footer_active"),
        app.tab == Tab::Github,
        0.2,
    ));
    if response.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = crate::ui::theme::blend(
            crate::ui::theme::blend(CARD, Color32::from_rgb(0x1B, 0x1F, 0x27), hover),
            HOVER,
            active,
        );
        painter.rect_filled(rect, control_radius(), fill);
        painter.rect_stroke(
            rect,
            control_radius(),
            Stroke::new(
                1.0_f32,
                crate::ui::theme::blend(
                    BORDER,
                    crate::ui::theme::blend(BORDER, ACCENT, 0.55),
                    active.max(hover * 0.5),
                ),
            ),
            StrokeKind::Inside,
        );
        painter.circle_filled(
            Pos2::new(rect.left() + 19.0, rect.center().y),
            3.5,
            if configured { GREEN } else { MUTED },
        );
        let cx = rect.left() + 70.0;
        painter.text(
            Pos2::new(cx, rect.center().y - 8.0),
            Align2::CENTER_CENTER,
            "Sync",
            semibold(12.5),
            TEXT,
        );
        painter.text(
            Pos2::new(cx, rect.center().y + 8.0),
            Align2::CENTER_CENTER,
            "GitHub",
            semibold(12.5),
            TEXT,
        );
        painter.text(
            Pos2::new(rect.right() - 12.0, rect.center().y),
            Align2::RIGHT_CENTER,
            if configured {
                "connecté"
            } else {
                "configurer"
            },
            small_font(),
            MUTED,
        );
    }
    if response.clicked() {
        app.tab = Tab::Github;
    }
}

// ---------------------------------------------------------------------------
// Global overlays
// ---------------------------------------------------------------------------

fn toast(app: &App, ctx: &egui::Context) {
    let Some(toast) = &app.toast else {
        return;
    };
    let color = level_color(toast.level);
    let t = widgets::ease_out_cubic((toast.at.elapsed().as_secs_f32() / 0.22).min(1.0));
    egui::Area::new("bootcrate_toast".into())
        .anchor(Align2::RIGHT_TOP, Vec2::new(-20.0 - (1.0 - t) * 24.0, 18.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.multiply_opacity(t);
            Frame::new()
                .fill(CARD)
                .stroke(Stroke::new(1.0_f32, color))
                .corner_radius(card_radius())
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        let icon = match toast.level {
                            LogLevel::Success => Icon::Check,
                            LogLevel::Warn => Icon::Warning,
                            LogLevel::Error => Icon::Warning,
                            _ => Icon::Info,
                        };
                        widgets::paint_icon(ui.painter(), rect, icon, color, 1.6);
                        ui.label(
                            RichText::new(widgets::truncate(&toast.message, 90))
                                .font(small_font())
                                .color(TEXT),
                        );
                    });
                });
        });
}

// ---------------------------------------------------------------------------
// Live logs (used by the deployment view)
// ---------------------------------------------------------------------------

pub fn level_color(level: LogLevel) -> Color32 {
    match level {
        LogLevel::Info => TEXT,
        LogLevel::Success => GREEN,
        LogLevel::Warn => AMBER,
        LogLevel::Error => ERROR,
        LogLevel::Command => CYAN,
    }
}
