//! Activity Log view and floating bottom-right Toast Notification overlay.

use crate::core::{ActivityEntry, ActivityLevel, ActivityLog};
use crate::ui::theme::ThemePalette;
use crate::ui::widgets::{
    card_frame, danger_button, icon_button, pill_badge, secondary_button, status_dot, IconKind,
};
use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke};
use std::time::Duration;

fn level_colors(level: ActivityLevel, palette: &ThemePalette) -> (Color32, Color32) {
    match level {
        ActivityLevel::Success => (palette.success, palette.success_soft),
        ActivityLevel::Info => (palette.info, palette.info_soft),
        ActivityLevel::Warning => (palette.warning, palette.warning_soft),
        ActivityLevel::Error => (palette.danger, palette.danger_soft),
    }
}

pub fn render_activity_page(
    ui: &mut egui::Ui,
    activity: &ActivityLog,
    filter_level: &mut Option<ActivityLevel>,
    search: &mut String,
    palette: &ThemePalette,
) {
    let entries = activity.snapshot_entries();

    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(search)
                .desired_width(210.0)
                .hint_text("Search activity log..."),
        );

        for (lbl, target) in [
            ("All", None),
            ("Success", Some(ActivityLevel::Success)),
            ("Info", Some(ActivityLevel::Info)),
            ("Warnings", Some(ActivityLevel::Warning)),
            ("Errors", Some(ActivityLevel::Error)),
        ] {
            let active = *filter_level == target;
            let btn = egui::Button::new(
                egui::RichText::new(lbl).size(12.0).color(if active {
                    palette.accent_text
                } else {
                    palette.text_secondary
                }),
            )
            .fill(if active { palette.accent } else { palette.bg_elevated })
            .stroke(Stroke::new(
                1.0,
                if active { palette.accent } else { palette.border_subtle },
            ))
            .corner_radius(CornerRadius::same(7));
            if ui.add(btn).clicked() {
                *filter_level = target;
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if danger_button(ui, "Clear", palette).clicked() {
                activity.clear_entries();
            }
            if secondary_button(ui, "Copy Log", palette).clicked() {
                let text = entries
                    .iter()
                    .map(|e| {
                        format!(
                            "[{}] [{}] [{}] {} — {}",
                            e.timestamp.format("%H:%M:%S"),
                            e.level.label(),
                            e.category.label(),
                            e.title,
                            e.detail
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                ui.ctx().copy_text(text);
            }
        });
    });

    ui.add_space(8.0);

    let q = search.trim().to_lowercase();
    let filtered: Vec<ActivityEntry> = entries
        .into_iter()
        .filter(|e| {
            let level_ok = filter_level.is_none_or(|lvl| e.level == lvl);
            if !level_ok {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            e.title.to_lowercase().contains(&q)
                || e.detail.to_lowercase().contains(&q)
                || e.category.label().to_lowercase().contains(&q)
        })
        .collect();

    if filtered.is_empty() {
        card_frame(palette, false).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(32.0);
                ui.label(
                    egui::RichText::new("No activity events yet")
                        .size(14.5)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.label(
                    egui::RichText::new("Borderless conversions, restores, favorite matches, and hotkey triggers will appear here.")
                        .size(12.0)
                        .color(palette.text_secondary),
                );
                ui.add_space(32.0);
            });
        });
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("activity_scroll")
        .show(ui, |ui| {
            for entry in filtered {
                let (fg, bg) = level_colors(entry.level, palette);
                card_frame(palette, false).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        status_dot(ui, fg, 8.0);
                        ui.label(
                            egui::RichText::new(entry.timestamp.format("%H:%M:%S").to_string())
                                .size(11.5)
                                .monospace()
                                .color(palette.text_muted),
                        );
                        pill_badge(ui, entry.category.label(), bg, fg);
                        ui.label(
                            egui::RichText::new(&entry.title)
                                .size(13.0)
                                .strong()
                                .color(palette.text_primary),
                        );
                        if !entry.detail.is_empty() {
                            ui.label(
                                egui::RichText::new(&entry.detail)
                                    .size(12.0)
                                    .color(palette.text_secondary),
                            );
                        }
                    });
                });
                ui.add_space(5.0);
            }
        });
}

pub fn render_toast_overlay(
    ctx: &egui::Context,
    activity: &ActivityLog,
    palette: &ThemePalette,
    enabled: bool,
) {
    if !enabled {
        return;
    }
    let toasts = activity.active_toasts();
    if toasts.is_empty() {
        return;
    }

    // Keep animating smoothly while toasts are visible.
    ctx.request_repaint_after(Duration::from_millis(100));

    egui::Area::new(egui::Id::new("toast_overlay"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::RIGHT_BOTTOM, [-18.0, -18.0])
        .show(ctx, |ui| {
            ui.set_max_width(320.0);
            for toast in toasts.iter().rev().take(4).rev() {
                let (accent_fg, _) = level_colors(toast.level, palette);
                egui::Frame::new()
                    .fill(palette.bg_elevated)
                    .stroke(Stroke::new(1.0, palette.border_strong))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_width(296.0);
                        ui.horizontal(|ui| {
                            let (bar_rect, _) = ui.allocate_exact_size(
                                egui::vec2(4.0, 32.0),
                                egui::Sense::hover(),
                            );
                            ui.painter()
                                .rect_filled(bar_rect, CornerRadius::same(2), accent_fg);

                            ui.vertical(|ui| {
                                ui.set_width(236.0);
                                ui.label(
                                    egui::RichText::new(&toast.title)
                                        .size(12.5)
                                        .strong()
                                        .color(palette.text_primary),
                                );
                                if !toast.detail.is_empty() {
                                    ui.label(
                                        egui::RichText::new(&toast.detail)
                                            .size(11.5)
                                            .color(palette.text_secondary),
                                    );
                                }
                            });

                            if icon_button(
                                ui,
                                IconKind::Close,
                                "Dismiss",
                                false,
                                false,
                                palette,
                            )
                            .clicked()
                            {
                                activity.dismiss_toast(toast.id);
                            }
                        });
                    });
                ui.add_space(6.0);
            }
        });
}
