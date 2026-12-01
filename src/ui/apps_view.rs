//! Running Applications view with real app icons, filter chips, and inline quick actions.

use crate::core::ProcessWatcher;
use crate::models::{Favorite, ProcessDetails};
use crate::ui::icons::IconCache;
use crate::ui::theme::ThemePalette;
use crate::ui::widgets::{
    app_avatar, card_frame, icon_button, pill_badge, primary_button, secondary_button,
    segmented_control, IconKind,
};
use crate::win32::audio::{is_muted, mute_process, unmute_process};
use crate::win32::monitors::{super_size_rect, MonitorInfo};
use eframe::egui::{self, CornerRadius, Stroke, Vec2};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppsFilterMode {
    #[default]
    All,
    Borderless,
    Favorited,
}

pub enum AppsViewAction {
    AddFavoriteProcess(String),
    OpenAddFavoriteModal(ProcessDetails),
    OpenFavoriteKey(String),
    OpenSetTitleModal(isize, String),
    HideProcess(String),
    ToggleViewAllDetails(bool),
    Refresh,
}

#[allow(clippy::too_many_arguments)]
pub fn render_apps_page(
    ui: &mut egui::Ui,
    processes: &[ProcessDetails],
    favorites: &[Favorite],
    filter_text: &mut String,
    filter_mode: &mut AppsFilterMode,
    view_all_details: bool,
    selected_hwnd: &mut Option<isize>,
    monitors: &[MonitorInfo],
    icons: &mut IconCache,
    watcher: &Arc<ProcessWatcher>,
    palette: &ThemePalette,
) -> Vec<AppsViewAction> {
    let mut actions = Vec::new();

    // Filter toolbar
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(filter_text)
                .desired_width(220.0)
                .hint_text("Search running windows or .exe..."),
        );
        if !filter_text.is_empty()
            && icon_button(ui, IconKind::Close, "Clear filter", false, false, palette).clicked()
        {
            filter_text.clear();
        }

        segmented_control(
            ui,
            filter_mode,
            &[
                (AppsFilterMode::All, "All"),
                (AppsFilterMode::Borderless, "Borderless"),
                (AppsFilterMode::Favorited, "Favorited"),
            ],
            palette,
        );

        let mut details = view_all_details;
        let details_btn = egui::Button::new(
            egui::RichText::new("Details")
                .size(12.0)
                .color(if details {
                    if palette.is_dark { palette.accent_hover } else { palette.accent }
                } else {
                    palette.text_secondary
                }),
        )
        .fill(if details { palette.accent_soft } else { palette.bg_elevated })
        .stroke(Stroke::new(
            1.0,
            if details { palette.accent } else { palette.border_subtle },
        ))
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(0.0, 26.0));
        if ui.add(details_btn).on_hover_text("Show PID and Win32 style flags").clicked() {
            details = !details;
            actions.push(AppsViewAction::ToggleViewAllDetails(details));
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, IconKind::Refresh, "Refresh running windows", false, false, palette)
                .clicked()
            {
                actions.push(AppsViewAction::Refresh);
            }
        });
    });

    ui.add_space(8.0);

    let q = filter_text.trim().to_lowercase();
    let filtered: Vec<&ProcessDetails> = processes
        .iter()
        .filter(|pd| {
            let matching_fav = favorites.iter().any(|f| f.matches(pd));
            let mode_ok = match filter_mode {
                AppsFilterMode::All => true,
                AppsFilterMode::Borderless => pd.made_borderless,
                AppsFilterMode::Favorited => matching_fav,
            };
            if !mode_ok {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            pd.window_title.to_lowercase().contains(&q)
                || pd.binary_name.to_lowercase().contains(&q)
        })
        .collect();

    if filtered.is_empty() {
        card_frame(palette, false).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(28.0);
                ui.label(
                    egui::RichText::new("No matching windows found")
                        .size(15.0)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.label(
                    egui::RichText::new("Try clearing the search filter or launch a game window, then click Refresh.")
                        .size(12.5)
                        .color(palette.text_secondary),
                );
                ui.add_space(12.0);
                if secondary_button(ui, "Refresh Windows", palette).clicked() {
                    actions.push(AppsViewAction::Refresh);
                }
                ui.add_space(28.0);
            });
        });
        return actions;
    }

    egui::ScrollArea::vertical()
        .id_salt("apps_cards_scroll")
        .show(ui, |ui| {
            for pd in filtered {
                icons.request_icon(&pd.binary_name, pd.hwnd, pd.pid);
                let matching_fav = favorites.iter().find(|f| f.matches(pd));
                let is_selected = *selected_hwnd == Some(pd.hwnd);
                let muted = pd.pid != 0 && is_muted(pd.pid);

                let frame_resp = card_frame(palette, is_selected).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        app_avatar(
                            ui,
                            icons.get(&pd.binary_name),
                            if pd.window_title.is_empty() {
                                &pd.binary_name
                            } else {
                                &pd.window_title
                            },
                            34.0,
                            palette,
                        );

                        ui.add_space(4.0);

                        // Title & metadata column
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            let primary_title = if pd.window_title.trim().is_empty() {
                                pd.binary_name.clone()
                            } else {
                                pd.window_title.trim().to_string()
                            };

                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    egui::RichText::new(primary_title)
                                        .size(13.5)
                                        .strong()
                                        .color(palette.text_primary),
                                );
                                if pd.made_borderless {
                                    pill_badge(
                                        ui,
                                        "BORDERLESS",
                                        palette.success_soft,
                                        palette.success,
                                    );
                                }
                                if matching_fav.is_some() {
                                    pill_badge(
                                        ui,
                                        "FAVORITE",
                                        palette.accent_soft,
                                        if palette.is_dark { palette.accent_hover } else { palette.accent },
                                    );
                                }
                                if muted {
                                    pill_badge(ui, "MUTED", palette.warning_soft, palette.warning);
                                }
                            });

                            let subtitle = if view_all_details {
                                format!(
                                    "{}.exe · PID {} · {:08X}.{:08X}",
                                    pd.binary_name,
                                    pd.pid,
                                    pd.current_style_standard,
                                    pd.current_style_extended
                                )
                            } else {
                                format!("{}.exe · PID {}", pd.binary_name, pd.pid)
                            };
                            ui.label(
                                egui::RichText::new(subtitle)
                                    .size(11.5)
                                    .color(palette.text_secondary),
                            );
                        });

                        // Right-aligned inline quick actions
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            // Context menu button ("...")
                            let more_resp = icon_button(
                                ui,
                                IconKind::More,
                                "More actions",
                                false,
                                false,
                                palette,
                            );
                            more_resp.context_menu(|ui| {
                                render_app_menu_items(
                                    ui,
                                    pd,
                                    monitors,
                                    muted,
                                    watcher,
                                    &mut actions,
                                );
                            });
                            if more_resp.clicked() {
                                *selected_hwnd = Some(pd.hwnd);
                                actions.push(AppsViewAction::OpenAddFavoriteModal(pd.clone()));
                            }

                            // Quick monitor target picker when >= 2 displays
                            if monitors.len() >= 2 {
                                ui.menu_button("Display", |ui| {
                                    for (idx, m) in monitors.iter().enumerate() {
                                        let lbl = format!(
                                            "Display {} ({}×{}){}",
                                            idx + 1,
                                            m.bounds.width,
                                            m.bounds.height,
                                            if m.is_primary { " [P]" } else { "" }
                                        );
                                        if ui.button(lbl).clicked() {
                                            watcher.remove_border_to_rect(
                                                pd.hwnd,
                                                m.bounds,
                                                None,
                                                false,
                                            );
                                            ui.close_menu();
                                        }
                                    }
                                    if ui.button("SuperSize! (All Displays)").clicked() {
                                        watcher.remove_border_to_rect(
                                            pd.hwnd,
                                            super_size_rect(),
                                            None,
                                            false,
                                        );
                                        ui.close_menu();
                                    }
                                });
                            }

                            // Quick favorite star button
                            let is_fav = matching_fav.is_some();
                            let star_resp = icon_button(
                                ui,
                                if is_fav {
                                    IconKind::StarFilled
                                } else {
                                    IconKind::Star
                                },
                                if is_fav {
                                    "Inspect Favorite rule"
                                } else {
                                    "Add process to Favorites (right-click for Title/Regex)"
                                },
                                is_fav,
                                false,
                                palette,
                            );
                            if star_resp.clicked() {
                                if let Some(fav) = matching_fav {
                                    actions.push(AppsViewAction::OpenFavoriteKey(
                                        fav.search_text.clone(),
                                    ));
                                } else {
                                    actions.push(AppsViewAction::AddFavoriteProcess(
                                        pd.binary_name.clone(),
                                    ));
                                }
                            }

                            // Borderless / Restore primary action
                            if pd.made_borderless {
                                if secondary_button(ui, "Restore", palette)
                                    .on_hover_text("Restore original window borders & size")
                                    .clicked()
                                {
                                    watcher.restore_window_by_hwnd(pd.hwnd);
                                }
                            } else if primary_button(ui, "Borderless", palette)
                                .on_hover_text("Make window borderless fullscreen")
                                .clicked()
                            {
                                watcher.remove_border(pd.hwnd, None, false);
                            }
                        });
                    });
                });

                let row_interact = frame_resp.response.interact(egui::Sense::click());
                if row_interact.clicked() || row_interact.secondary_clicked() {
                    *selected_hwnd = Some(pd.hwnd);
                }
                row_interact.context_menu(|ui| {
                    render_app_menu_items(ui, pd, monitors, muted, watcher, &mut actions);
                });

                ui.add_space(6.0);
            }
        });

    actions
}

fn render_app_menu_items(
    ui: &mut egui::Ui,
    pd: &ProcessDetails,
    monitors: &[MonitorInfo],
    muted: bool,
    watcher: &Arc<ProcessWatcher>,
    actions: &mut Vec<AppsViewAction>,
) {
    if ui.button("Add Favorite by Process Name").clicked() {
        actions.push(AppsViewAction::AddFavoriteProcess(pd.binary_name.clone()));
        ui.close_menu();
    }
    if ui.button("Add Favorite (Custom Title / RegEx...)").clicked() {
        actions.push(AppsViewAction::OpenAddFavoriteModal(pd.clone()));
        ui.close_menu();
    }
    ui.separator();
    if pd.made_borderless {
        if ui.button("Restore Borders").clicked() {
            watcher.restore_window_by_hwnd(pd.hwnd);
            ui.close_menu();
        }
    } else if ui.button("Make Borderless").clicked() {
        watcher.remove_border(pd.hwnd, None, false);
        ui.close_menu();
    }
    if monitors.len() >= 2 {
        ui.menu_button("Borderless On...", |ui| {
            for m in monitors {
                if ui.button(m.display_label()).clicked() {
                    watcher.remove_border_to_rect(pd.hwnd, m.bounds, None, false);
                    ui.close_menu();
                }
            }
            if ui.button("SuperSize!").clicked() {
                watcher.remove_border_to_rect(pd.hwnd, super_size_rect(), None, false);
                ui.close_menu();
            }
        });
    }
    if pd.pid != 0 {
        let mute_lbl = if muted { "Unmute Audio" } else { "Mute Audio" };
        if ui.button(mute_lbl).clicked() {
            if muted {
                unmute_process(pd.pid);
            } else {
                mute_process(pd.pid);
            }
            ui.close_menu();
        }
    }
    if ui.button("Set Window Title...").clicked() {
        actions.push(AppsViewAction::OpenSetTitleModal(
            pd.hwnd,
            pd.window_title.clone(),
        ));
        ui.close_menu();
    }
    ui.separator();
    if ui.button("Hide Process").clicked() {
        actions.push(AppsViewAction::HideProcess(pd.binary_name.clone()));
        ui.close_menu();
    }
}
