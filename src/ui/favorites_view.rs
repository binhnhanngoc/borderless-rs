//! Enhanced Favorites Manager with split Inspector Drawer, live running indicator,
//! per-favorite Enable/Disable & Pin toggles, Live Regex Tester, and Resolution Presets.

use crate::core::ProcessWatcher;
use crate::models::{Favorite, FavoriteSize, FavoriteType, PRectangle, ProcessDetails, Rect, UiExtras};
use crate::ui::icons::IconCache;
use crate::ui::monitors_view::{presets_for_monitor, render_monitor_canvas, MonitorSelection};
use crate::ui::theme::ThemePalette;
use crate::ui::widgets::{
    app_avatar, card_frame, icon_button, pill_badge, primary_button, secondary_button,
    segmented_control, status_dot, toggle_switch, IconKind,
};
use crate::win32::area_selector::select_desktop_area;
use crate::win32::audio::{is_muted, mute_process, unmute_process};
use crate::win32::monitors::{primary_monitor_bounds, super_size_rect, MonitorInfo};
use eframe::egui::{self, CornerRadius, Stroke};
use regex::Regex;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FavsFilterMode {
    #[default]
    All,
    Running,
    Paused,
}

#[derive(Debug, Default, Clone)]
pub struct InspectorEditBuffer {
    pub active_key: Option<String>,
    pub search_text: String,
    pub offset_l: i32,
    pub offset_r: i32,
    pub offset_t: i32,
    pub offset_b: i32,
    pub pos_x: i32,
    pub pos_y: i32,
    pub pos_w: i32,
    pub pos_h: i32,
}

impl InspectorEditBuffer {
    pub fn sync_from_favorite(&mut self, fav: &Favorite) {
        if self.active_key.as_deref() != Some(fav.search_text.as_str()) {
            self.active_key = Some(fav.search_text.clone());
            self.search_text = fav.search_text.clone();
            self.offset_l = fav.offset_l;
            self.offset_r = fav.offset_r;
            self.offset_t = fav.offset_t;
            self.offset_b = fav.offset_b;
            self.pos_x = fav.position_x;
            self.pos_y = fav.position_y;
            self.pos_w = fav.position_w;
            self.pos_h = fav.position_h;
        }
    }

    pub fn clear(&mut self) {
        self.active_key = None;
        self.search_text.clear();
    }
}

pub enum FavoritesViewAction {
    OpenAddModal,
    OpenImportExportModal,
    SelectFavorite(String),
    ToggleEnabled { key: String, enabled: bool },
    TogglePinned { key: String, pinned: bool },
    RenameFavorite { old_key: String, new_key: String },
    UpdateFavorite(String, Box<dyn FnOnce(&mut Favorite)>),
    RemoveFavorite(String),
    ApplyNow(Favorite),
    RestoreNow(Favorite),
}

#[allow(clippy::too_many_arguments)]
pub fn render_favorites_page(
    ui: &mut egui::Ui,
    favorites: &[Favorite],
    processes: &[ProcessDetails],
    extras: &UiExtras,
    monitors: &[MonitorInfo],
    filter_text: &mut String,
    filter_mode: &mut FavsFilterMode,
    selected_key: &mut Option<String>,
    edit_buf: &mut InspectorEditBuffer,
    icons: &mut IconCache,
    _watcher: &Arc<ProcessWatcher>,
    palette: &ThemePalette,
) -> Vec<FavoritesViewAction> {
    let mut actions = Vec::new();

    if selected_key.is_none() && !favorites.is_empty() {
        *selected_key = Some(favorites[0].search_text.clone());
    }

    let avail = ui.available_size();
    let list_w = (avail.x * 0.42).clamp(270.0, 390.0);
    let inspector_w = (avail.x - list_w - 14.0).max(280.0);

    ui.horizontal_top(|ui| {
        // LEFT COLUMN: Favorites list
        ui.vertical(|ui| {
            ui.set_width(list_w);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(filter_text)
                        .desired_width((list_w - 132.0).max(90.0))
                        .hint_text("Filter favorites..."),
                );
                if primary_button(ui, "+ Add", palette).clicked() {
                    actions.push(FavoritesViewAction::OpenAddModal);
                }
                if icon_button(
                    ui,
                    IconKind::Upload,
                    "Import / Export JSON",
                    false,
                    false,
                    palette,
                )
                .clicked()
                {
                    actions.push(FavoritesViewAction::OpenImportExportModal);
                }
            });

            ui.add_space(6.0);
            segmented_control(
                ui,
                filter_mode,
                &[
                    (FavsFilterMode::All, "All"),
                    (FavsFilterMode::Running, "Running"),
                    (FavsFilterMode::Paused, "Paused"),
                ],
                palette,
            );

            ui.add_space(8.0);

            let q = filter_text.trim().to_lowercase();
            let mut sorted: Vec<&Favorite> = favorites
                .iter()
                .filter(|fav| {
                    let enabled = extras.is_favorite_enabled(&fav.search_text);
                    let mode_ok = match filter_mode {
                        FavsFilterMode::All => true,
                        FavsFilterMode::Running => fav.is_running,
                        FavsFilterMode::Paused => !enabled,
                    };
                    if !mode_ok {
                        return false;
                    }
                    if q.is_empty() {
                        return true;
                    }
                    fav.search_text.to_lowercase().contains(&q)
                        || fav.fav_type.label().to_lowercase().contains(&q)
                })
                .collect();

            sorted.sort_by_key(|f| !extras.is_favorite_pinned(&f.search_text));

            egui::ScrollArea::vertical()
                .id_salt("favs_list_scroll")
                .max_height((avail.y - 76.0).max(160.0))
                .show(ui, |ui| {
                    ui.set_min_width(list_w - 8.0);
                    if sorted.is_empty() {
                        card_frame(palette, false).show(ui, |ui| {
                            ui.vertical_centered(|ui| {
                                ui.add_space(20.0);
                                ui.label(
                                    egui::RichText::new("No favorites match")
                                        .size(13.5)
                                        .strong()
                                        .color(palette.text_primary),
                                );
                                ui.label(
                                    egui::RichText::new("Add a rule from Running Apps or click + Add.")
                                        .size(12.0)
                                        .color(palette.text_secondary),
                                );
                                ui.add_space(16.0);
                            });
                        });
                        return;
                    }

                    for fav in sorted {
                        let key = fav.search_text.clone();
                        let is_selected = selected_key.as_deref() == Some(key.as_str());
                        let mut enabled = extras.is_favorite_enabled(&key);
                        let pinned = extras.is_favorite_pinned(&key);

                        let icon_key = processes
                            .iter()
                            .find(|p| fav.matches(p))
                            .map(|p| {
                                icons.request_icon(&p.binary_name, p.hwnd, p.pid);
                                p.binary_name.clone()
                            })
                            .unwrap_or_else(|| key.clone());

                        let frame_resp = card_frame(palette, is_selected).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                app_avatar(ui, icons.get(&icon_key), &key, 30.0, palette);

                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 3.0;
                                    ui.horizontal(|ui| {
                                        if fav.is_running {
                                            status_dot(ui, palette.success, 7.0);
                                        }
                                        ui.label(
                                            egui::RichText::new(&fav.search_text)
                                                .size(13.0)
                                                .strong()
                                                .color(if enabled {
                                                    palette.text_primary
                                                } else {
                                                    palette.text_muted
                                                }),
                                        );
                                    });

                                    ui.horizontal_wrapped(|ui| {
                                        pill_badge(
                                            ui,
                                            fav.fav_type.label(),
                                            palette.bg_input,
                                            palette.text_secondary,
                                        );
                                        if !enabled {
                                            pill_badge(
                                                ui,
                                                "PAUSED",
                                                palette.warning_soft,
                                                palette.warning,
                                            );
                                        } else if fav.size == FavoriteSize::SpecificSize {
                                            pill_badge(
                                                ui,
                                                &format!("{}×{}", fav.position_w, fav.position_h),
                                                palette.accent_soft,
                                                if palette.is_dark {
                                                    palette.accent_hover
                                                } else {
                                                    palette.accent
                                                },
                                            );
                                        } else if fav.size == FavoriteSize::NoChange {
                                            pill_badge(
                                                ui,
                                                "No Size",
                                                palette.bg_input,
                                                palette.text_muted,
                                            );
                                        }
                                        if fav.mute_in_background {
                                            pill_badge(
                                                ui,
                                                "Mute",
                                                palette.info_soft,
                                                palette.info,
                                            );
                                        }
                                        if fav.top_most {
                                            pill_badge(
                                                ui,
                                                "Top",
                                                palette.bg_input,
                                                palette.text_secondary,
                                            );
                                        }
                                    });
                                });

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if toggle_switch(ui, &mut enabled, palette).changed() {
                                            actions.push(FavoritesViewAction::ToggleEnabled {
                                                key: key.clone(),
                                                enabled,
                                            });
                                        }
                                        if icon_button(
                                            ui,
                                            IconKind::Pin,
                                            if pinned { "Unpin" } else { "Pin to top" },
                                            pinned,
                                            false,
                                            palette,
                                        )
                                        .clicked()
                                        {
                                            actions.push(FavoritesViewAction::TogglePinned {
                                                key: key.clone(),
                                                pinned: !pinned,
                                            });
                                        }
                                    },
                                );
                            });
                        });

                        let card_click = frame_resp.response.interact(egui::Sense::click());
                        if card_click.clicked() || card_click.secondary_clicked() {
                            actions.push(FavoritesViewAction::SelectFavorite(key.clone()));
                        }

                        ui.add_space(6.0);
                    }
                });
        });

        ui.add_space(6.0);

        // RIGHT COLUMN: Inspector Drawer
        ui.vertical(|ui| {
            ui.set_width(inspector_w);
            let selected_fav = selected_key
                .as_ref()
                .and_then(|k| favorites.iter().find(|f| &f.search_text == k))
                .cloned();

            let Some(fav) = selected_fav else {
                edit_buf.clear();
                card_frame(palette, false).show(ui, |ui| {
                    ui.set_min_width(inspector_w - 24.0);
                    ui.vertical_centered(|ui| {
                        ui.add_space(48.0);
                        ui.label(
                            egui::RichText::new("No Favorite Selected")
                                .size(16.0)
                                .strong()
                                .color(palette.text_primary),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("Select a favorite on the left to configure its match rule, display target, size presets, and window options.")
                                .size(12.5)
                                .color(palette.text_secondary),
                        );
                        ui.add_space(16.0);
                        ui.horizontal(|ui| {
                            if primary_button(ui, "+ Create Favorite", palette).clicked() {
                                actions.push(FavoritesViewAction::OpenAddModal);
                            }
                            if secondary_button(ui, "Import JSON", palette).clicked() {
                                actions.push(FavoritesViewAction::OpenImportExportModal);
                            }
                        });
                        ui.add_space(48.0);
                    });
                });
                return;
            };

            edit_buf.sync_from_favorite(&fav);
            let key = fav.search_text.clone();
            let mut enabled = extras.is_favorite_enabled(&key);
            let pinned = extras.is_favorite_pinned(&key);

            let icon_key = processes
                .iter()
                .find(|p| fav.matches(p))
                .map(|p| p.binary_name.clone())
                .unwrap_or_else(|| key.clone());

            egui::ScrollArea::vertical()
                .id_salt("fav_inspector_scroll")
                .max_height((avail.y - 12.0).max(180.0))
                .show(ui, |ui| {
                    // 1. Header Card
                    card_frame(palette, false).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            app_avatar(ui, icons.get(&icon_key), &key, 38.0, palette);
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(&fav.search_text)
                                        .size(15.5)
                                        .strong()
                                        .color(palette.text_primary),
                                );
                                ui.horizontal(|ui| {
                                    if fav.is_running {
                                        status_dot(ui, palette.success, 7.0);
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "Running · PID {}",
                                                fav.running_pid
                                            ))
                                            .size(12.0)
                                            .color(palette.success),
                                        );
                                    } else {
                                        status_dot(ui, palette.text_muted, 7.0);
                                        ui.label(
                                            egui::RichText::new("Waiting for window")
                                                .size(12.0)
                                                .color(palette.text_muted),
                                        );
                                    }
                                });
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if icon_button(
                                        ui,
                                        IconKind::Trash,
                                        "Remove Favorite",
                                        false,
                                        true,
                                        palette,
                                    )
                                    .clicked()
                                    {
                                        actions.push(FavoritesViewAction::RemoveFavorite(
                                            key.clone(),
                                        ));
                                    }
                                    if icon_button(
                                        ui,
                                        IconKind::Pin,
                                        if pinned { "Unpin" } else { "Pin to top" },
                                        pinned,
                                        false,
                                        palette,
                                    )
                                    .clicked()
                                    {
                                        actions.push(FavoritesViewAction::TogglePinned {
                                            key: key.clone(),
                                            pinned: !pinned,
                                        });
                                    }
                                    if toggle_switch(ui, &mut enabled, palette)
                                        .on_hover_text("Enable or pause automatic processing for this rule")
                                        .changed()
                                    {
                                        actions.push(FavoritesViewAction::ToggleEnabled {
                                            key: key.clone(),
                                            enabled,
                                        });
                                    }
                                },
                            );
                        });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.add_enabled_ui(fav.is_running, |ui| {
                                if primary_button(ui, "Apply Now", palette).clicked() {
                                    actions.push(FavoritesViewAction::ApplyNow(fav.clone()));
                                }
                                if secondary_button(ui, "Restore Window", palette).clicked() {
                                    actions.push(FavoritesViewAction::RestoreNow(fav.clone()));
                                }
                            });
                        });
                    });

                    ui.add_space(8.0);

                    // 2. Match Rule & Live Regex Tester Card
                    card_frame(palette, false).show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Match Rule")
                                .size(13.5)
                                .strong()
                                .color(palette.text_primary),
                        );
                        ui.add_space(4.0);

                        let mut ftype = fav.fav_type;
                        if segmented_control(
                            ui,
                            &mut ftype,
                            &[
                                (FavoriteType::Process, "Process Name"),
                                (FavoriteType::Title, "Window Title"),
                                (FavoriteType::Regex, "RegEx"),
                            ],
                            palette,
                        ) {
                            actions.push(FavoritesViewAction::UpdateFavorite(
                                key.clone(),
                                Box::new(move |f| f.fav_type = ftype),
                            ));
                        }

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut edit_buf.search_text)
                                    .desired_width((inspector_w - 115.0).max(140.0)),
                            );
                            let dirty = edit_buf.search_text.trim() != fav.search_text;
                            let valid_name = !edit_buf.search_text.trim().is_empty()
                                && (fav.fav_type != FavoriteType::Regex
                                    || Regex::new(edit_buf.search_text.trim()).is_ok());
                            ui.add_enabled_ui(dirty && valid_name, |ui| {
                                if primary_button(ui, "Save", palette).clicked() {
                                    actions.push(FavoritesViewAction::RenameFavorite {
                                        old_key: key.clone(),
                                        new_key: edit_buf.search_text.trim().to_string(),
                                    });
                                }
                            });
                        });

                        // Live Regex Tester when RegEx mode is active
                        if fav.fav_type == FavoriteType::Regex {
                            ui.add_space(6.0);
                            let pattern = edit_buf.search_text.trim();
                            match Regex::new(pattern) {
                                Ok(re) => {
                                    let matched: Vec<&ProcessDetails> = processes
                                        .iter()
                                        .filter(|p| re.is_match(&p.window_title))
                                        .collect();
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Valid regex — matches {} running window(s)",
                                            matched.len()
                                        ))
                                        .size(12.0)
                                        .color(palette.success),
                                    );
                                    for m in matched.iter().take(4) {
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "  • {} ({}.exe)",
                                                m.window_title, m.binary_name
                                            ))
                                            .size(11.5)
                                            .color(palette.text_secondary),
                                        );
                                    }
                                }
                                Err(err) => {
                                    ui.label(
                                        egui::RichText::new(format!("Invalid regex: {err}"))
                                            .size(11.5)
                                            .color(palette.danger),
                                    );
                                }
                            }
                        }
                    });

                    ui.add_space(8.0);

                    // 3. Size & Monitor Target Card
                    card_frame(palette, false).show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Window Geometry & Display")
                                .size(13.5)
                                .strong()
                                .color(palette.text_primary),
                        );
                        ui.add_space(4.0);

                        let mut size_mode = fav.size;
                        if segmented_control(
                            ui,
                            &mut size_mode,
                            &[
                                (FavoriteSize::FullScreen, "Full Screen"),
                                (FavoriteSize::SpecificSize, "Custom Size"),
                                (FavoriteSize::NoChange, "No Size Change"),
                            ],
                            palette,
                        ) {
                            actions.push(FavoritesViewAction::UpdateFavorite(
                                key.clone(),
                                Box::new(move |f| {
                                    f.size = size_mode;
                                    match size_mode {
                                        FavoriteSize::FullScreen => {
                                            f.position_x = 0;
                                            f.position_y = 0;
                                            f.position_w = 0;
                                            f.position_h = 0;
                                        }
                                        FavoriteSize::SpecificSize => {
                                            f.should_maximize = false;
                                            if f.position_w == 0 || f.position_h == 0 {
                                                f.position_w = 1280;
                                                f.position_h = 720;
                                            }
                                        }
                                        FavoriteSize::NoChange => {
                                            f.should_maximize = false;
                                        }
                                    }
                                }),
                            ));
                        }

                        ui.add_space(8.0);

                        if fav.size == FavoriteSize::FullScreen {
                            let mut auto_max = fav.should_maximize;
                            ui.horizontal(|ui| {
                                if toggle_switch(ui, &mut auto_max, palette).changed() {
                                    actions.push(FavoritesViewAction::UpdateFavorite(
                                        key.clone(),
                                        Box::new(move |f| f.should_maximize = auto_max),
                                    ));
                                }
                                ui.label(
                                    egui::RichText::new("Auto-Maximize Window")
                                        .size(12.5)
                                        .color(palette.text_primary),
                                );
                            });

                            ui.add_enabled_ui(!fav.should_maximize, |ui| {
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        egui::RichText::new("Pixel Bounds (L/R/T/B):")
                                            .size(12.0)
                                            .color(palette.text_secondary),
                                    );
                                    let mut changed = false;
                                    for (lbl, val) in [
                                        ("L", &mut edit_buf.offset_l),
                                        ("R", &mut edit_buf.offset_r),
                                        ("T", &mut edit_buf.offset_t),
                                        ("B", &mut edit_buf.offset_b),
                                    ] {
                                        ui.label(lbl);
                                        if ui
                                            .add(egui::DragValue::new(val).range(-4000..=4000))
                                            .changed()
                                        {
                                            changed = true;
                                        }
                                    }
                                    if changed {
                                        let (l, r, t, b) = (
                                            edit_buf.offset_l,
                                            edit_buf.offset_r,
                                            edit_buf.offset_t,
                                            edit_buf.offset_b,
                                        );
                                        actions.push(FavoritesViewAction::UpdateFavorite(
                                            key.clone(),
                                            Box::new(move |f| {
                                                f.offset_l = l;
                                                f.offset_r = r;
                                                f.offset_t = t;
                                                f.offset_b = b;
                                            }),
                                        ));
                                    }
                                });
                            });
                        } else if fav.size == FavoriteSize::SpecificSize {
                            let target_mon = fav
                                .fav_screen
                                .filter(|r| !r.is_zero())
                                .map(Rect::from)
                                .unwrap_or_else(primary_monitor_bounds);

                            ui.horizontal_wrapped(|ui| {
                                if secondary_button(ui, "Draw Area with Mouse", palette).clicked() {
                                    if let Some(rect) = select_desktop_area() {
                                        edit_buf.pos_x = rect.x;
                                        edit_buf.pos_y = rect.y;
                                        edit_buf.pos_w = rect.width;
                                        edit_buf.pos_h = rect.height;
                                        actions.push(FavoritesViewAction::UpdateFavorite(
                                            key.clone(),
                                            Box::new(move |f| {
                                                f.position_x = rect.x;
                                                f.position_y = rect.y;
                                                f.position_w = rect.width;
                                                f.position_h = rect.height;
                                                f.size = FavoriteSize::SpecificSize;
                                                f.should_maximize = false;
                                            }),
                                        ));
                                    }
                                }
                            });

                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new("Quick Presets:")
                                    .size(12.0)
                                    .color(palette.text_secondary),
                            );
                            ui.horizontal_wrapped(|ui| {
                                for preset in presets_for_monitor(target_mon) {
                                    let pbtn = egui::Button::new(
                                        egui::RichText::new(&preset.label)
                                            .size(11.5)
                                            .color(palette.text_primary),
                                    )
                                    .fill(palette.bg_elevated)
                                    .stroke(Stroke::new(1.0, palette.border_subtle))
                                    .corner_radius(CornerRadius::same(6));
                                    if ui.add(pbtn).clicked() {
                                        edit_buf.pos_x = preset.rect.x;
                                        edit_buf.pos_y = preset.rect.y;
                                        edit_buf.pos_w = preset.rect.width;
                                        edit_buf.pos_h = preset.rect.height;
                                        let r = preset.rect;
                                        actions.push(FavoritesViewAction::UpdateFavorite(
                                            key.clone(),
                                            Box::new(move |f| {
                                                f.position_x = r.x;
                                                f.position_y = r.y;
                                                f.position_w = r.width;
                                                f.position_h = r.height;
                                                f.size = FavoriteSize::SpecificSize;
                                                f.should_maximize = false;
                                            }),
                                        ));
                                    }
                                }
                            });

                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                let mut changed = false;
                                for (lbl, val) in [
                                    ("X", &mut edit_buf.pos_x),
                                    ("Y", &mut edit_buf.pos_y),
                                    ("W", &mut edit_buf.pos_w),
                                    ("H", &mut edit_buf.pos_h),
                                ] {
                                    ui.label(lbl);
                                    if ui
                                        .add(egui::DragValue::new(val).range(-10000..=20000))
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                                if changed {
                                    let (x, y, w, h) = (
                                        edit_buf.pos_x,
                                        edit_buf.pos_y,
                                        edit_buf.pos_w,
                                        edit_buf.pos_h,
                                    );
                                    actions.push(FavoritesViewAction::UpdateFavorite(
                                        key.clone(),
                                        Box::new(move |f| {
                                            f.position_x = x;
                                            f.position_y = y;
                                            f.position_w = w;
                                            f.position_h = h;
                                        }),
                                    ));
                                }
                            });
                        }

                        if monitors.len() >= 2 {
                            ui.add_space(10.0);
                            ui.label(
                                egui::RichText::new("Target Monitor")
                                    .size(12.5)
                                    .strong()
                                    .color(palette.text_secondary),
                            );
                            ui.add_space(4.0);
                            let ss_rect = super_size_rect();
                            let current_sel = match fav.fav_screen.filter(|r| !r.is_zero()) {
                                None => MonitorSelection::Auto,
                                Some(pr) if Rect::from(pr) == ss_rect => MonitorSelection::SuperSize,
                                Some(pr) => MonitorSelection::Screen(Rect::from(pr)),
                            };
                            if let Some(next_sel) = render_monitor_canvas(
                                ui,
                                monitors,
                                &current_sel,
                                processes,
                                palette,
                                115.0,
                                true,
                            ) {
                                let next_screen = match next_sel {
                                    MonitorSelection::Auto => None,
                                    MonitorSelection::SuperSize => Some(PRectangle::from(ss_rect)),
                                    MonitorSelection::Screen(r) => Some(PRectangle::from(r)),
                                };
                                actions.push(FavoritesViewAction::UpdateFavorite(
                                    key.clone(),
                                    Box::new(move |f| f.fav_screen = next_screen),
                                ));
                            }
                        }
                    });

                    ui.add_space(8.0);

                    // 4. Behavior & Audio Options Card
                    card_frame(palette, false).show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Behavior & Audio")
                                .size(13.5)
                                .strong()
                                .color(palette.text_primary),
                        );
                        ui.add_space(6.0);

                        let mut top_most = fav.top_most;
                        let mut mute_bg = fav.mute_in_background;
                        let mut delay = fav.delay_borderless;
                        let mut remove_menus = fav.remove_menus;
                        let mut hide_cursor = fav.hide_mouse_cursor;
                        let mut hide_taskbar = fav.hide_windows_taskbar;

                        egui::Grid::new("fav_behavior_grid")
                            .num_columns(2)
                            .spacing([24.0, 8.0])
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if toggle_switch(ui, &mut top_most, palette).changed() {
                                        actions.push(FavoritesViewAction::UpdateFavorite(
                                            key.clone(),
                                            Box::new(move |f| f.top_most = top_most),
                                        ));
                                    }
                                    ui.label("Always On Top");
                                });
                                ui.horizontal(|ui| {
                                    if toggle_switch(ui, &mut mute_bg, palette).changed() {
                                        let running = fav.is_running;
                                        let pid = fav.running_pid;
                                        actions.push(FavoritesViewAction::UpdateFavorite(
                                            key.clone(),
                                            Box::new(move |f| f.mute_in_background = mute_bg),
                                        ));
                                        if running && pid != 0 {
                                            if mute_bg && !is_muted(pid) {
                                                mute_process(pid);
                                            } else if !mute_bg && is_muted(pid) {
                                                unmute_process(pid);
                                            }
                                        }
                                    }
                                    ui.label("Mute in Background");
                                });
                                ui.end_row();

                                ui.horizontal(|ui| {
                                    if toggle_switch(ui, &mut delay, palette).changed() {
                                        actions.push(FavoritesViewAction::UpdateFavorite(
                                            key.clone(),
                                            Box::new(move |f| f.delay_borderless = delay),
                                        ));
                                    }
                                    ui.label("Delay Borderless (10s)");
                                });
                                ui.horizontal(|ui| {
                                    if toggle_switch(ui, &mut remove_menus, palette).changed() {
                                        actions.push(FavoritesViewAction::UpdateFavorite(
                                            key.clone(),
                                            Box::new(move |f| f.remove_menus = remove_menus),
                                        ));
                                    }
                                    ui.label("Remove Menus");
                                });
                                ui.end_row();

                                ui.horizontal(|ui| {
                                    if toggle_switch(ui, &mut hide_cursor, palette).changed() {
                                        actions.push(FavoritesViewAction::UpdateFavorite(
                                            key.clone(),
                                            Box::new(move |f| f.hide_mouse_cursor = hide_cursor),
                                        ));
                                    }
                                    ui.label("Hide Mouse Cursor");
                                });
                                ui.horizontal(|ui| {
                                    if toggle_switch(ui, &mut hide_taskbar, palette).changed() {
                                        actions.push(FavoritesViewAction::UpdateFavorite(
                                            key.clone(),
                                            Box::new(move |f| f.hide_windows_taskbar = hide_taskbar),
                                        ));
                                    }
                                    ui.label("Hide Windows Taskbar");
                                });
                                ui.end_row();
                            });
                    });
                });
        });
    });

    actions
}
