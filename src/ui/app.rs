//! Modern pure-Rust egui/eframe desktop UI for BorderlessRS.

use crate::core::{ActivityCategory, ActivityLevel, ActivityLog, LanguageManager, ProcessWatcher};
use crate::models::{
    export_favorites_json, import_favorites_json, AccentPreset, Config, Favorite, FavoriteType,
    ProcessDetails, ThemeMode, UiExtras,
};
use crate::system::{AppEnvironment, StartupOptions};
use crate::ui::activity_view::{render_activity_page, render_toast_overlay};
use crate::ui::apps_view::{render_apps_page, AppsFilterMode, AppsViewAction};
use crate::ui::favorites_view::{
    render_favorites_page, FavsFilterMode, FavoritesViewAction, InspectorEditBuffer,
};
use crate::ui::icons::IconCache;
use crate::ui::monitors_view::{render_monitors_page, MonitorSelection};
use crate::ui::settings_view::{render_settings_page, SettingsAction};
use crate::ui::theme::{apply_theme, install_fonts, ThemePalette};
use crate::ui::tray::{hide_window_to_tray, restore_window_from_tray, TrayAction, TrayController};
use crate::ui::widgets::{
    danger_button, icon_button, paint_icon, pill_badge, primary_button, secondary_button,
    segmented_control, status_dot, toggle_switch, IconKind,
};
use crate::win32::enumerate::set_window_text;
use crate::win32::file_dialog::{pick_open_json_file, pick_save_json_file};
use crate::win32::hooks::{HookService, HotkeyConfig};
use crate::win32::monitors::enumerate_monitors;
use crate::win32::system_ui::{
    cleanup_on_exit, is_taskbar_hidden, toggle_mouse_cursor_visibility,
    toggle_windows_taskbar_visibility, BoolState,
};
use crate::win32::uac::is_elevated;
use eframe::egui::{self, Color32, CornerRadius, Margin, Sense, Stroke, Vec2};
use regex::Regex;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Copy)]
struct SidebarCounts {
    apps: usize,
    favorites: usize,
    monitors: usize,
    activity: usize,
    errors: usize,
}

struct NavItem {
    tab: NavTab,
    icon: IconKind,
    label: &'static str,
    badge: Option<(usize, bool)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Apps,
    Favorites,
    Monitors,
    Activity,
    Settings,
}

enum ActiveModal {
    AddFavorite {
        fav_type: FavoriteType,
        pattern: String,
    },
    ImportExport {
        json_buffer: String,
        replace_existing: bool,
        status: Option<(bool, String)>,
    },
    SetWindowTitle {
        hwnd: isize,
        title: String,
    },
    ConfirmHideCursor,
    TaskbarExitBlocked,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct WindowTrayState {
    hidden_to_tray: bool,
    restoring_from_tray: bool,
}

impl WindowTrayState {
    fn mark_hidden(&mut self) {
        self.hidden_to_tray = true;
        self.restoring_from_tray = false;
    }

    fn begin_restore(&mut self) {
        self.hidden_to_tray = false;
        self.restoring_from_tray = true;
    }

    #[cfg(any(not(windows), test))]
    fn should_hide_on_minimize(
        &mut self,
        minimized: bool,
        has_tray: bool,
        taskbar_hidden: bool,
    ) -> bool {
        if !minimized {
            self.restoring_from_tray = false;
            return false;
        }

        if has_tray && !taskbar_hidden && !self.hidden_to_tray && !self.restoring_from_tray {
            self.hidden_to_tray = true;
            return true;
        }

        false
    }
}

pub struct BorderlessApp {
    config: Arc<Mutex<Config>>,
    extras: Arc<Mutex<UiExtras>>,
    activity: Arc<ActivityLog>,
    watcher: Arc<ProcessWatcher>,
    hooks: Option<HookService>,
    languages: LanguageManager,
    tray: Option<TrayController>,
    icons: IconCache,
    main_hwnd: Option<isize>,

    active_tab: NavTab,
    selected_process_hwnd: Option<isize>,
    selected_favorite_key: Option<String>,
    process_filter: String,
    favorite_filter: String,
    apps_filter_mode: AppsFilterMode,
    favs_filter_mode: FavsFilterMode,
    inspector_edit_buf: InspectorEditBuffer,

    selected_monitor_target: MonitorSelection,
    selected_monitor_window_hwnd: Option<isize>,

    activity_filter_level: Option<ActivityLevel>,
    activity_search: String,

    last_applied_theme: Option<(ThemeMode, AccentPreset)>,
    modal: Option<ActiveModal>,
    tray_state: WindowTrayState,
    force_exit: bool,
    initial_minimize_applied: bool,
    start_minimized_arg: bool,
    elevated: bool,
}

impl BorderlessApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        config: Arc<Mutex<Config>>,
        extras: Arc<Mutex<UiExtras>>,
        activity: Arc<ActivityLog>,
        watcher: Arc<ProcessWatcher>,
        hooks: HookService,
        startup: &StartupOptions,
    ) -> Self {
        install_fonts(&cc.egui_ctx);

        let default_culture = config
            .lock()
            .map(|c| c.app_settings.default_culture.clone())
            .unwrap_or_else(|_| "en-US".to_string());
        let languages = LanguageManager::load(&default_culture);
        let main_hwnd = extract_main_hwnd(cc);
        let tray = TrayController::new(
            "Open",
            "Exit",
            cc.egui_ctx.clone(),
            Arc::clone(&watcher),
            main_hwnd,
        );
        let start_minimized = startup.minimize
            || config
                .lock()
                .map(|c| c.app_settings.start_minimized)
                .unwrap_or(false);

        let (theme_mode, accent) = extras
            .lock()
            .map(|e| (e.theme_mode, e.accent))
            .unwrap_or_default();
        let palette = ThemePalette::new(theme_mode, accent);
        apply_theme(&cc.egui_ctx, &palette);

        Self {
            config,
            extras,
            activity,
            watcher,
            hooks: Some(hooks),
            languages,
            tray,
            icons: IconCache::new(),
            main_hwnd,
            active_tab: NavTab::Apps,
            selected_process_hwnd: None,
            selected_favorite_key: None,
            process_filter: String::new(),
            favorite_filter: String::new(),
            apps_filter_mode: AppsFilterMode::default(),
            favs_filter_mode: FavsFilterMode::default(),
            inspector_edit_buf: InspectorEditBuffer::default(),
            selected_monitor_target: MonitorSelection::Auto,
            selected_monitor_window_hwnd: None,
            activity_filter_level: None,
            activity_search: String::new(),
            last_applied_theme: Some((theme_mode, accent)),
            modal: None,
            tray_state: WindowTrayState::default(),
            force_exit: false,
            initial_minimize_applied: false,
            start_minimized_arg: start_minimized,
            elevated: is_elevated(),
        }
    }

    fn current_extras(&self) -> UiExtras {
        self.extras
            .lock()
            .map(|e| e.clone())
            .unwrap_or_default()
    }

    fn save_config(&self) {
        if let Ok(cfg) = self.config.lock() {
            let _ = cfg.save();
        }
    }

    fn save_extras(&self) {
        if let Ok(ext) = self.extras.lock() {
            let _ = ext.save();
        }
    }

    fn sync_hotkeys(&self) {
        if let (Some(hooks), Ok(cfg)) = (&self.hooks, self.config.lock()) {
            hooks.update_hotkeys(HotkeyConfig {
                use_global_hotkey: cfg.app_settings.use_global_hotkey,
                use_mouse_lock_hotkey: cfg.app_settings.use_mouse_lock_hotkey,
                use_mouse_hide_hotkey: cfg.app_settings.use_mouse_hide_hotkey,
            });
        }
    }

    fn add_favorite(&mut self, fav: Favorite) -> bool {
        let search_text = fav.search_text.clone();
        let added = if let Ok(mut cfg) = self.config.lock() {
            if cfg.add_favorite(fav) {
                let _ = cfg.save();
                true
            } else {
                false
            }
        } else {
            false
        };
        if added {
            self.selected_favorite_key = Some(search_text.clone());
            self.watcher.notify_wake();
            self.activity.push(
                ActivityLevel::Success,
                ActivityCategory::Favorite,
                "Favorite Added",
                search_text,
            );
        }
        added
    }

    fn remove_favorite(&mut self, search_text: &str) {
        let removed = if let Ok(mut cfg) = self.config.lock() {
            if cfg.remove_favorite(search_text) {
                let _ = cfg.save();
                true
            } else {
                false
            }
        } else {
            false
        };
        if removed {
            if let Ok(mut ext) = self.extras.lock() {
                ext.remove_favorite_key(search_text);
                let _ = ext.save();
            }
            if self.selected_favorite_key.as_deref() == Some(search_text) {
                self.selected_favorite_key = None;
                self.inspector_edit_buf.clear();
            }
            self.activity.push(
                ActivityLevel::Info,
                ActivityCategory::Favorite,
                "Favorite Removed",
                search_text.to_string(),
            );
        }
    }

    fn mutate_favorite(&mut self, search_text: &str, f: impl FnOnce(&mut Favorite)) {
        if let Ok(mut cfg) = self.config.lock() {
            if let Some(fav) = cfg
                .favorites
                .iter_mut()
                .find(|fav| fav.search_text == search_text)
            {
                f(fav);
                let _ = cfg.save();
                self.watcher.notify_wake();
            }
        }
    }

    fn rename_favorite(&mut self, old_key: &str, new_key: &str) {
        let new_trimmed = new_key.trim();
        if new_trimmed.is_empty() || old_key == new_trimmed {
            return;
        }
        let renamed = if let Ok(mut cfg) = self.config.lock() {
            if cfg.favorites.iter().any(|f| f.search_text == new_trimmed) {
                false
            } else if let Some(fav) = cfg
                .favorites
                .iter_mut()
                .find(|f| f.search_text == old_key)
            {
                fav.search_text = new_trimmed.to_string();
                let _ = cfg.save();
                true
            } else {
                false
            }
        } else {
            false
        };

        if renamed {
            if let Ok(mut ext) = self.extras.lock() {
                ext.rename_favorite_key(old_key, new_trimmed);
                let _ = ext.save();
            }
            self.selected_favorite_key = Some(new_trimmed.to_string());
            self.inspector_edit_buf.active_key = None;
            self.watcher.notify_wake();
            self.activity.push(
                ActivityLevel::Info,
                ActivityCategory::Favorite,
                "Rule Renamed",
                format!("{old_key} -> {new_trimmed}"),
            );
        } else {
            self.activity.push(
                ActivityLevel::Warning,
                ActivityCategory::Favorite,
                "Rename Skipped",
                format!("A favorite named '{new_trimmed}' already exists."),
            );
        }
    }

    fn hide_main_window(&mut self, ctx: &egui::Context) {
        self.tray_state.mark_hidden();
        self.watcher.set_app_visible(false);
        if let Some(hwnd) = self.main_hwnd {
            hide_window_to_tray(hwnd);
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }

    fn restore_main_window(&mut self, ctx: &egui::Context) {
        self.tray_state.begin_restore();
        self.watcher.set_app_visible(true);
        if let Some(hwnd) = self.main_hwnd {
            restore_window_from_tray(hwnd);
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    fn handle_tray_events(&mut self, ctx: &egui::Context) {
        let mut actions = Vec::new();
        if let Some(tray) = &self.tray {
            while let Some(action) = tray.poll_action() {
                actions.push(action);
            }
        }

        for action in actions {
            match action {
                TrayAction::Open => {
                    self.restore_main_window(ctx);
                }
                TrayAction::Exit => {
                    if is_taskbar_hidden() {
                        self.restore_main_window(ctx);
                        self.modal = Some(ActiveModal::TaskbarExitBlocked);
                    } else {
                        self.force_exit = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }
    }

    fn handle_window_lifecycle(&mut self, ctx: &egui::Context) {
        let has_tray = self.tray.as_ref().is_some_and(|t| t.has_tray_icon());

        if !self.initial_minimize_applied {
            self.initial_minimize_applied = true;
            if self.start_minimized_arg && has_tray && !is_taskbar_hidden() {
                self.hide_main_window(ctx);
            }
        }

        #[cfg(not(windows))]
        {
            let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
            if self
                .tray_state
                .should_hide_on_minimize(minimized, has_tray, is_taskbar_hidden())
            {
                self.hide_main_window(ctx);
            }
        }

        if ctx.input(|i| i.viewport().close_requested()) {
            if is_taskbar_hidden() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.modal = Some(ActiveModal::TaskbarExitBlocked);
                return;
            }

            cleanup_on_exit();

            let close_to_tray = self
                .config
                .lock()
                .map(|c| c.app_settings.close_to_tray)
                .unwrap_or(false);

            if !self.force_exit && close_to_tray && has_tray {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hide_main_window(ctx);
                return;
            }

            self.watcher.stop();
            if let Some(hooks) = self.hooks.take() {
                hooks.stop();
            }
        }
    }

    fn open_add_favorite_modal(&mut self, pd: Option<&ProcessDetails>) {
        let (fav_type, pattern) = if let Some(p) = pd {
            if !p.window_title.trim().is_empty() {
                (FavoriteType::Title, p.window_title.clone())
            } else {
                (FavoriteType::Process, p.binary_name.clone())
            }
        } else {
            (FavoriteType::Process, String::new())
        };
        self.modal = Some(ActiveModal::AddFavorite { fav_type, pattern });
    }

    fn open_import_export_modal(&mut self) {
        let json_buffer = {
            let ext = self.current_extras();
            self.config
                .lock()
                .ok()
                .and_then(|c| export_favorites_json(&c.favorites, &ext).ok())
                .unwrap_or_default()
        };
        self.modal = Some(ActiveModal::ImportExport {
            json_buffer,
            replace_existing: false,
            status: None,
        });
    }

    fn render_sidebar(
        &mut self,
        ctx: &egui::Context,
        counts: SidebarCounts,
        palette: &ThemePalette,
    ) {
        egui::SidePanel::left("nav_sidebar")
            .resizable(false)
            .exact_width(210.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.bg_sidebar)
                    .stroke(Stroke::new(1.0, palette.border_subtle))
                    .inner_margin(Margin::symmetric(12, 14)),
            )
            .show(ctx, |ui| {
                // Brand Header
                ui.horizontal(|ui| {
                    let (badge_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                    ui.painter().rect_filled(
                        badge_rect,
                        CornerRadius::same(8),
                        palette.accent,
                    );
                    paint_icon(
                        ui.painter(),
                        badge_rect.shrink(6.0),
                        IconKind::Borderless,
                        palette.accent_text,
                    );

                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            egui::RichText::new("BorderlessRS")
                                .size(15.0)
                                .strong()
                                .color(palette.text_primary),
                        );
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                    .size(11.0)
                                    .color(palette.text_muted),
                            );
                            if self.elevated {
                                pill_badge(ui, "ADMIN", palette.warning_soft, palette.warning);
                            }
                        });
                    });
                });

                ui.add_space(18.0);

                // Navigation Links
                let nav_items = [
                    NavItem {
                        tab: NavTab::Apps,
                        icon: IconKind::Apps,
                        label: "Running Apps",
                        badge: Some((counts.apps, false)),
                    },
                    NavItem {
                        tab: NavTab::Favorites,
                        icon: IconKind::StarFilled,
                        label: "Favorites",
                        badge: Some((counts.favorites, false)),
                    },
                    NavItem {
                        tab: NavTab::Monitors,
                        icon: IconKind::Monitors,
                        label: "Displays",
                        badge: Some((counts.monitors, false)),
                    },
                    NavItem {
                        tab: NavTab::Activity,
                        icon: IconKind::Activity,
                        label: "Activity Log",
                        badge: Some((
                            if counts.errors > 0 {
                                counts.errors
                            } else {
                                counts.activity
                            },
                            counts.errors > 0,
                        )),
                    },
                    NavItem {
                        tab: NavTab::Settings,
                        icon: IconKind::Settings,
                        label: "Settings",
                        badge: None,
                    },
                ];

                for item in nav_items {
                    let NavItem {
                        tab,
                        icon,
                        label,
                        badge,
                    } = item;
                    let active = self.active_tab == tab;
                    let desired = Vec2::new(ui.available_width(), 36.0);
                    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

                    if ui.is_rect_visible(rect) {
                        let fill = if active {
                            palette.accent_soft
                        } else if resp.hovered() {
                            palette.bg_card_hover
                        } else {
                            Color32::TRANSPARENT
                        };
                        let stroke = if active {
                            Stroke::new(1.0, palette.accent)
                        } else {
                            Stroke::NONE
                        };
                        ui.painter().rect(
                            rect,
                            CornerRadius::same(8),
                            fill,
                            stroke,
                            egui::StrokeKind::Middle,
                        );

                        if active {
                            let bar = egui::Rect::from_min_size(
                                egui::pos2(rect.left() + 2.0, rect.top() + 7.0),
                                Vec2::new(3.0, rect.height() - 14.0),
                            );
                            ui.painter().rect_filled(bar, CornerRadius::same(2), palette.accent);
                        }

                        let fg = if active {
                            if palette.is_dark { palette.accent_hover } else { palette.accent }
                        } else if resp.hovered() {
                            palette.text_primary
                        } else {
                            palette.text_secondary
                        };

                        let icon_rect = egui::Rect::from_min_size(
                            egui::pos2(rect.left() + 12.0, rect.center().y - 9.0),
                            Vec2::splat(18.0),
                        );
                        paint_icon(ui.painter(), icon_rect, icon, fg);

                        ui.painter().text(
                            egui::pos2(rect.left() + 38.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            label,
                            egui::FontId::proportional(13.0),
                            if active { palette.text_primary } else { fg },
                        );

                        if let Some((count, is_err)) = badge {
                            let badge_text = count.to_string();
                            let badge_fg = if is_err {
                                palette.danger
                            } else if active {
                                if palette.is_dark { palette.accent_hover } else { palette.accent }
                            } else {
                                palette.text_muted
                            };
                            let badge_bg = if is_err {
                                palette.danger_soft
                            } else {
                                palette.bg_input
                            };
                            let pill_r = egui::Rect::from_min_size(
                                egui::pos2(rect.right() - 34.0, rect.center().y - 9.0),
                                Vec2::new(24.0, 18.0),
                            );
                            ui.painter().rect_filled(pill_r, CornerRadius::same(9), badge_bg);
                            ui.painter().text(
                                pill_r.center(),
                                egui::Align2::CENTER_CENTER,
                                badge_text,
                                egui::FontId::proportional(10.5),
                                badge_fg,
                            );
                        }
                    }

                    if resp.clicked() {
                        self.active_tab = tab;
                    }
                    ui.add_space(3.0);
                }

                // Bottom pinned status & theme toggle
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.horizontal(|ui| {
                        let is_dark = palette.is_dark;
                        if icon_button(
                            ui,
                            if is_dark { IconKind::Sun } else { IconKind::Moon },
                            if is_dark {
                                "Switch to Light Theme"
                            } else {
                                "Switch to Dark Theme"
                            },
                            false,
                            false,
                            palette,
                        )
                        .clicked()
                        {
                            if let Ok(mut ext) = self.extras.lock() {
                                ext.theme_mode = if is_dark {
                                    ThemeMode::Light
                                } else {
                                    ThemeMode::Dark
                                };
                                let _ = ext.save();
                            }
                        }

                        if icon_button(
                            ui,
                            IconKind::Refresh,
                            "Refresh windows",
                            false,
                            false,
                            palette,
                        )
                        .clicked()
                        {
                            self.watcher.refresh();
                        }

                        if icon_button(
                            ui,
                            IconKind::Folder,
                            "Open BorderlessRS data folder",
                            false,
                            false,
                            palette,
                        )
                        .clicked()
                        {
                            AppEnvironment::open_data_folder();
                        }
                    });

                    ui.add_space(6.0);

                    let mut auto_active = self.watcher.auto_handle_favorites();
                    egui::Frame::new()
                        .fill(palette.bg_card)
                        .stroke(Stroke::new(1.0, palette.border_subtle))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                status_dot(
                                    ui,
                                    if auto_active {
                                        palette.success
                                    } else {
                                        palette.warning
                                    },
                                    8.0,
                                );
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(
                                        egui::RichText::new("Auto-Favorites")
                                            .size(12.0)
                                            .strong()
                                            .color(palette.text_primary),
                                    );
                                    ui.label(
                                        egui::RichText::new(if auto_active {
                                            "Active"
                                        } else {
                                            "Paused"
                                        })
                                        .size(11.0)
                                        .color(if auto_active {
                                            palette.success
                                        } else {
                                            palette.warning
                                        }),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if toggle_switch(ui, &mut auto_active, palette).changed() {
                                            self.watcher.set_auto_handle_favorites(auto_active);
                                            self.activity.push(
                                                ActivityLevel::Info,
                                                ActivityCategory::System,
                                                if auto_active {
                                                    "Auto-Processing Resumed"
                                                } else {
                                                    "Auto-Processing Paused"
                                                },
                                                "",
                                            );
                                        }
                                    },
                                );
                            });
                        });
                });
            });
    }

    fn render_header_bar(&mut self, ctx: &egui::Context, palette: &ThemePalette) {
        let (title, subtitle) = match self.active_tab {
            NavTab::Apps => (
                "Running Applications",
                "Convert active windows to borderless fullscreen or add automatic rules.",
            ),
            NavTab::Favorites => (
                "Favorites & Rules",
                "Manage automatic borderless profiles, per-app geometry, audio muting, and regex matching.",
            ),
            NavTab::Monitors => (
                "Display Topology & Presets",
                "Inspect connected monitors, span all screens with SuperSize!, or apply resolution presets.",
            ),
            NavTab::Activity => (
                "Activity Log",
                "Live history of borderless conversions, restores, hotkeys, and system events.",
            ),
            NavTab::Settings => (
                "Settings & Utilities",
                "Customize theme, hotkeys, startup behavior, languages, and Windows tools.",
            ),
        };

        egui::TopBottomPanel::top("header_bar")
            .frame(
                egui::Frame::new()
                    .fill(palette.bg_header)
                    .stroke(Stroke::new(1.0, palette.border_subtle))
                    .inner_margin(Margin::symmetric(18, 12)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(
                            egui::RichText::new(title)
                                .size(17.0)
                                .strong()
                                .color(palette.text_primary),
                        );
                        ui.label(
                            egui::RichText::new(subtitle)
                                .size(12.0)
                                .color(palette.text_secondary),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary_button(ui, "+ New Rule", palette).clicked() {
                            let pd = self.selected_process_hwnd.and_then(|h| {
                                self.watcher
                                    .snapshot_processes()
                                    .into_iter()
                                    .find(|p| p.hwnd == h)
                            });
                            self.open_add_favorite_modal(pd.as_ref());
                        }

                        let ts = self.watcher.last_updated().format("%H:%M:%S");
                        pill_badge(
                            ui,
                            &format!("Synced {ts}"),
                            palette.bg_input,
                            palette.text_muted,
                        );
                    });
                });
            });
    }

    fn render_modals(&mut self, ctx: &egui::Context, processes: &[ProcessDetails], palette: &ThemePalette) {
        let mut next_modal: Option<Option<ActiveModal>> = None;

        if let Some(modal) = &mut self.modal {
            match modal {
                ActiveModal::AddFavorite { fav_type, pattern } => {
                    egui::Window::new("Add Favorite Rule")
                        .collapsible(false)
                        .resizable(false)
                        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                        .show(ctx, |ui| {
                            ui.set_min_width(390.0);
                            segmented_control(
                                ui,
                                fav_type,
                                &[
                                    (FavoriteType::Process, "Process Name"),
                                    (FavoriteType::Title, "Window Title"),
                                    (FavoriteType::Regex, "RegEx"),
                                ],
                                palette,
                            );
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new(match fav_type {
                                    FavoriteType::Process => "Executable name without .exe (e.g. eldenring):",
                                    FavoriteType::Title => "Exact window title:",
                                    FavoriteType::Regex => "Regular expression matched against window titles:",
                                })
                                .size(12.0)
                                .color(palette.text_secondary),
                            );
                            ui.add(
                                egui::TextEdit::singleline(pattern)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("Enter match pattern..."),
                            );

                            let trimmed = pattern.trim();
                            let regex_ok = *fav_type != FavoriteType::Regex
                                || Regex::new(trimmed).is_ok();

                            if *fav_type == FavoriteType::Regex {
                                ui.add_space(4.0);
                                match Regex::new(trimmed) {
                                    Ok(re) => {
                                        let matches = processes
                                            .iter()
                                            .filter(|p| re.is_match(&p.window_title))
                                            .count();
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "Valid regex — matches {matches} running window(s)"
                                            ))
                                            .size(11.5)
                                            .color(palette.success),
                                        );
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

                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                let can_add = !trimmed.is_empty() && regex_ok;
                                ui.add_enabled_ui(can_add, |ui| {
                                    if primary_button(ui, "Add Favorite", palette).clicked() {
                                        let fav = match fav_type {
                                            FavoriteType::Process => {
                                                Favorite::from_process_name(trimmed)
                                            }
                                            FavoriteType::Title => {
                                                Favorite::from_window_title(trimmed)
                                            }
                                            FavoriteType::Regex => Favorite::from_regex(trimmed),
                                        };
                                        let key = fav.search_text.clone();
                                        let added = if let Ok(mut cfg) = self.config.lock() {
                                            if cfg.add_favorite(fav) {
                                                let _ = cfg.save();
                                                true
                                            } else {
                                                false
                                            }
                                        } else {
                                            false
                                        };
                                        if added {
                                            self.selected_favorite_key = Some(key.clone());
                                            self.active_tab = NavTab::Favorites;
                                            self.watcher.notify_wake();
                                            self.activity.push(
                                                ActivityLevel::Success,
                                                ActivityCategory::Favorite,
                                                "Favorite Added",
                                                key,
                                            );
                                        }
                                        next_modal = Some(None);
                                    }
                                });
                                if secondary_button(ui, "Cancel", palette).clicked() {
                                    next_modal = Some(None);
                                }
                            });
                        });
                }
                ActiveModal::ImportExport {
                    json_buffer,
                    replace_existing,
                    status,
                } => {
                    egui::Window::new("Import / Export Favorites (JSON)")
                        .collapsible(false)
                        .resizable(true)
                        .default_size([540.0, 400.0])
                        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                        .show(ctx, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                if secondary_button(ui, "Save to File...", palette).clicked() {
                                    if let Some(path) =
                                        pick_save_json_file("borderless-rs-favorites.json")
                                    {
                                        match std::fs::write(&path, json_buffer.as_bytes()) {
                                            Ok(()) => {
                                                *status = Some((
                                                    true,
                                                    format!("Saved to {}", path.display()),
                                                ));
                                            }
                                            Err(e) => {
                                                *status =
                                                    Some((false, format!("Save failed: {e}")));
                                            }
                                        }
                                    }
                                }
                                if secondary_button(ui, "Load from File...", palette).clicked() {
                                    if let Some(path) = pick_open_json_file() {
                                        match std::fs::read_to_string(&path) {
                                            Ok(contents) => {
                                                *json_buffer = contents;
                                                *status = Some((
                                                    true,
                                                    format!("Loaded {}", path.display()),
                                                ));
                                            }
                                            Err(e) => {
                                                *status =
                                                    Some((false, format!("Read failed: {e}")));
                                            }
                                        }
                                    }
                                }
                                if secondary_button(ui, "Copy JSON", palette).clicked() {
                                    ctx.copy_text(json_buffer.clone());
                                    *status = Some((true, "Copied JSON to clipboard.".into()));
                                }
                            });

                            ui.add_space(6.0);
                            egui::ScrollArea::vertical()
                                .max_height(220.0)
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::TextEdit::multiline(json_buffer)
                                            .code_editor()
                                            .desired_width(f32::INFINITY)
                                            .desired_rows(12),
                                    );
                                });

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                toggle_switch(ui, replace_existing, palette);
                                ui.label("Replace all existing favorites on import (otherwise merge)");
                            });

                            if let Some((ok, msg)) = status {
                                ui.label(
                                    egui::RichText::new(msg.as_str())
                                        .size(12.0)
                                        .color(if *ok { palette.success } else { palette.danger }),
                                );
                            }

                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if primary_button(ui, "Import JSON", palette).clicked() {
                                    let res = match (self.config.lock(), self.extras.lock()) {
                                        (Ok(mut cfg), Ok(mut ext)) => {
                                            let r = import_favorites_json(
                                                json_buffer,
                                                &mut cfg,
                                                &mut ext,
                                                *replace_existing,
                                            );
                                            if r.is_ok() {
                                                let _ = cfg.save();
                                                let _ = ext.save();
                                            }
                                            r
                                        }
                                        _ => Err("Failed to lock configuration.".into()),
                                    };
                                    match res {
                                        Ok(sum) => {
                                            self.watcher.notify_wake();
                                            self.inspector_edit_buf.active_key = None;
                                            self.activity.push(
                                                ActivityLevel::Success,
                                                ActivityCategory::Favorite,
                                                "Favorites Imported",
                                                format!(
                                                    "{} added, {} updated",
                                                    sum.added, sum.updated
                                                ),
                                            );
                                            next_modal = Some(None);
                                        }
                                        Err(err) => {
                                            *status = Some((false, err));
                                        }
                                    }
                                }
                                if secondary_button(ui, "Close", palette).clicked() {
                                    next_modal = Some(None);
                                }
                            });
                        });
                }
                ActiveModal::SetWindowTitle { hwnd, title } => {
                    let h = *hwnd;
                    egui::Window::new(self.languages.t("setWindowTitleTitle"))
                        .collapsible(false)
                        .resizable(false)
                        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                        .show(ctx, |ui| {
                            ui.set_min_width(340.0);
                            ui.label(self.languages.t("setWindowTitlePrompt"));
                            ui.add(
                                egui::TextEdit::singleline(title).desired_width(f32::INFINITY),
                            );
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if primary_button(ui, "Apply", palette).clicked() {
                                    set_window_text(h, title);
                                    self.watcher.refresh();
                                    self.activity.push(
                                        ActivityLevel::Info,
                                        ActivityCategory::System,
                                        "Window Title Updated",
                                        title.clone(),
                                    );
                                    next_modal = Some(None);
                                }
                                if secondary_button(ui, "Cancel", palette).clicked() {
                                    next_modal = Some(None);
                                }
                            });
                        });
                }
                ActiveModal::ConfirmHideCursor => {
                    egui::Window::new(self.languages.t("toggleMouseCursorVisibilityTitle"))
                        .collapsible(false)
                        .resizable(false)
                        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                        .show(ctx, |ui| {
                            ui.label(self.languages.t("toggleMouseCursorVisibilityPrompt"));
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                if danger_button(ui, "Yes, Hide Cursor", palette).clicked() {
                                    toggle_mouse_cursor_visibility(BoolState::False);
                                    next_modal = Some(None);
                                }
                                if secondary_button(ui, "Cancel", palette).clicked() {
                                    next_modal = Some(None);
                                }
                            });
                        });
                }
                ActiveModal::TaskbarExitBlocked => {
                    egui::Window::new("Windows Taskbar Hidden")
                        .collapsible(false)
                        .resizable(false)
                        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                        .show(ctx, |ui| {
                            ui.label(
                                "The Windows taskbar is currently hidden by BorderlessRS.\n\
                                 Restore the taskbar before exiting so you don't lose access to it.",
                            );
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                if secondary_button(ui, "Restore Taskbar & Stay Open", palette)
                                    .clicked()
                                {
                                    toggle_windows_taskbar_visibility(BoolState::True);
                                    next_modal = Some(None);
                                }
                                if primary_button(ui, "Restore Taskbar & Exit", palette).clicked() {
                                    toggle_windows_taskbar_visibility(BoolState::True);
                                    self.force_exit = true;
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    next_modal = Some(None);
                                }
                                if secondary_button(ui, "Cancel", palette).clicked() {
                                    next_modal = Some(None);
                                }
                            });
                        });
                }
            }
        }

        if let Some(replacement) = next_modal {
            self.modal = replacement;
        }
    }
}

impl eframe::App for BorderlessApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_tray_events(ctx);
        self.handle_window_lifecycle(ctx);
        self.icons.poll(ctx);

        // Poll snapshots and tray events at a light cadence.
        ctx.request_repaint_after(Duration::from_millis(250));

        let extras = self.current_extras();
        if self.last_applied_theme != Some((extras.theme_mode, extras.accent)) {
            let palette = ThemePalette::new(extras.theme_mode, extras.accent);
            apply_theme(ctx, &palette);
            self.last_applied_theme = Some((extras.theme_mode, extras.accent));
        }
        let palette = ThemePalette::new(extras.theme_mode, extras.accent);

        let processes = self.watcher.snapshot_processes();
        let monitors = enumerate_monitors();
        let (favorites, app_settings, hidden_count) = self
            .config
            .lock()
            .map(|c| {
                (
                    c.favorites.clone(),
                    c.app_settings.clone(),
                    c.hidden_processes.len(),
                )
            })
            .unwrap_or_default();

        self.render_sidebar(
            ctx,
            SidebarCounts {
                apps: processes.len(),
                favorites: favorites.len(),
                monitors: monitors.len(),
                activity: self.activity.entry_count(),
                errors: self.activity.unread_error_count(),
            },
            &palette,
        );
        self.render_header_bar(ctx, &palette);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palette.bg_base)
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| match self.active_tab {
                NavTab::Apps => {
                    let actions = render_apps_page(
                        ui,
                        &processes,
                        &favorites,
                        &mut self.process_filter,
                        &mut self.apps_filter_mode,
                        app_settings.view_all_process_details,
                        &mut self.selected_process_hwnd,
                        &monitors,
                        &mut self.icons,
                        &self.watcher,
                        &palette,
                    );
                    for act in actions {
                        match act {
                            AppsViewAction::AddFavoriteProcess(bin) => {
                                self.add_favorite(Favorite::from_process_name(bin));
                            }
                            AppsViewAction::OpenAddFavoriteModal(pd) => {
                                self.open_add_favorite_modal(Some(&pd));
                            }
                            AppsViewAction::OpenFavoriteKey(key) => {
                                self.selected_favorite_key = Some(key);
                                self.active_tab = NavTab::Favorites;
                            }
                            AppsViewAction::OpenSetTitleModal(hwnd, title) => {
                                self.modal = Some(ActiveModal::SetWindowTitle { hwnd, title });
                            }
                            AppsViewAction::HideProcess(bin) => {
                                if let Ok(mut cfg) = self.config.lock() {
                                    cfg.exclude_process(&bin);
                                    let _ = cfg.save();
                                }
                                self.watcher.refresh();
                                self.activity.push(
                                    ActivityLevel::Info,
                                    ActivityCategory::System,
                                    "Process Hidden",
                                    bin,
                                );
                            }
                            AppsViewAction::ToggleViewAllDetails(val) => {
                                if let Ok(mut cfg) = self.config.lock() {
                                    cfg.app_settings.view_all_process_details = val;
                                    let _ = cfg.save();
                                }
                                self.watcher.refresh();
                            }
                            AppsViewAction::Refresh => {
                                self.watcher.refresh();
                            }
                        }
                    }
                }
                NavTab::Favorites => {
                    let actions = render_favorites_page(
                        ui,
                        &favorites,
                        &processes,
                        &extras,
                        &monitors,
                        &mut self.favorite_filter,
                        &mut self.favs_filter_mode,
                        &mut self.selected_favorite_key,
                        &mut self.inspector_edit_buf,
                        &mut self.icons,
                        &self.watcher,
                        &palette,
                    );
                    for act in actions {
                        match act {
                            FavoritesViewAction::OpenAddModal => {
                                self.open_add_favorite_modal(None);
                            }
                            FavoritesViewAction::OpenImportExportModal => {
                                self.open_import_export_modal();
                            }
                            FavoritesViewAction::SelectFavorite(key) => {
                                self.selected_favorite_key = Some(key);
                            }
                            FavoritesViewAction::ToggleEnabled { key, enabled } => {
                                if let Ok(mut ext) = self.extras.lock() {
                                    ext.set_favorite_enabled(&key, enabled);
                                    let _ = ext.save();
                                }
                                self.watcher.notify_wake();
                                self.activity.push(
                                    ActivityLevel::Info,
                                    ActivityCategory::Favorite,
                                    if enabled { "Favorite Enabled" } else { "Favorite Paused" },
                                    key,
                                );
                            }
                            FavoritesViewAction::TogglePinned { key, pinned } => {
                                if let Ok(mut ext) = self.extras.lock() {
                                    ext.set_favorite_pinned(&key, pinned);
                                    let _ = ext.save();
                                }
                            }
                            FavoritesViewAction::RenameFavorite { old_key, new_key } => {
                                self.rename_favorite(&old_key, &new_key);
                            }
                            FavoritesViewAction::UpdateFavorite(key, mutator) => {
                                self.mutate_favorite(&key, mutator);
                            }
                            FavoritesViewAction::RemoveFavorite(key) => {
                                self.remove_favorite(&key);
                            }
                            FavoritesViewAction::ApplyNow(fav) => {
                                let count = self.watcher.apply_favorite_now(&fav);
                                if count == 0 {
                                    self.activity.push(
                                        ActivityLevel::Warning,
                                        ActivityCategory::Favorite,
                                        "No Matching Window",
                                        fav.search_text,
                                    );
                                }
                            }
                            FavoritesViewAction::RestoreNow(fav) => {
                                self.watcher.restore_favorite_windows(&fav);
                            }
                        }
                    }
                }
                NavTab::Monitors => {
                    render_monitors_page(
                        ui,
                        &monitors,
                        &processes,
                        &mut self.selected_monitor_target,
                        &mut self.selected_monitor_window_hwnd,
                        &self.watcher,
                        &palette,
                    );
                }
                NavTab::Activity => {
                    render_activity_page(
                        ui,
                        &self.activity,
                        &mut self.activity_filter_level,
                        &mut self.activity_search,
                        &palette,
                    );
                }
                NavTab::Settings => {
                    let actions = render_settings_page(
                        ui,
                        &app_settings,
                        &extras,
                        &self.languages,
                        hidden_count,
                        &palette,
                    );
                    for act in actions {
                        match act {
                            SettingsAction::UpdateAppSettings {
                                settings,
                                hotkeys_changed,
                                need_refresh,
                            } => {
                                if let Ok(mut cfg) = self.config.lock() {
                                    cfg.app_settings = settings;
                                }
                                self.save_config();
                                if hotkeys_changed {
                                    self.sync_hotkeys();
                                }
                                if need_refresh {
                                    self.watcher.refresh();
                                }
                            }
                            SettingsAction::UpdateUiExtras(next_ext) => {
                                if let Ok(mut ext) = self.extras.lock() {
                                    *ext = next_ext;
                                }
                                self.save_extras();
                            }
                            SettingsAction::SetLanguage(code) => {
                                self.languages.set_culture(&code);
                                if let Ok(mut cfg) = self.config.lock() {
                                    cfg.app_settings.default_culture = code;
                                }
                                self.save_config();
                            }
                            SettingsAction::RestoreHiddenProcesses => {
                                if let Ok(mut cfg) = self.config.lock() {
                                    cfg.reset_hidden_processes();
                                    let _ = cfg.save();
                                }
                                self.watcher.refresh();
                                self.activity.push(
                                    ActivityLevel::Info,
                                    ActivityCategory::System,
                                    "Hidden Processes Restored",
                                    "All custom hidden processes are visible again.",
                                );
                            }
                            SettingsAction::RequestConfirmHideCursor => {
                                self.modal = Some(ActiveModal::ConfirmHideCursor);
                            }
                            SettingsAction::AutoStartError(err) => {
                                self.activity.push(
                                    ActivityLevel::Error,
                                    ActivityCategory::System,
                                    "AutoStart Error",
                                    err,
                                );
                            }
                        }
                    }
                }
            });

        self.render_modals(ctx, &processes, &palette);
        render_toast_overlay(ctx, &self.activity, &palette, extras.show_toasts);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        cleanup_on_exit();
        self.watcher.stop();
        if let Some(hooks) = self.hooks.take() {
            hooks.stop();
        }
    }
}

fn extract_main_hwnd(cc: &eframe::CreationContext<'_>) -> Option<isize> {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(handle) = cc.window_handle() {
            if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                return Some(win32.hwnd.get());
            }
        }
    }
    #[cfg(not(windows))]
    let _ = cc;
    None
}

#[cfg(test)]
mod tests {
    use super::WindowTrayState;

    #[test]
    fn minimize_restore_and_reminimize_does_not_rehide_during_restore() {
        let mut state = WindowTrayState::default();

        // User minimizes window -> hides to tray.
        assert!(state.should_hide_on_minimize(true, true, false));
        assert!(state.hidden_to_tray);

        // User opens window from tray; on the same frame `minimized` may still be true.
        state.begin_restore();
        assert!(!state.should_hide_on_minimize(true, true, false));
        assert!(!state.hidden_to_tray);
        assert!(state.restoring_from_tray);

        // Once the window finishes restoring, minimized becomes false and guard clears.
        assert!(!state.should_hide_on_minimize(false, true, false));
        assert!(!state.restoring_from_tray);

        // Minimizing again hides to tray cleanly.
        assert!(state.should_hide_on_minimize(true, true, false));
        assert!(state.hidden_to_tray);
    }

    #[test]
    fn never_hides_without_tray_or_when_taskbar_hidden() {
        let mut state = WindowTrayState::default();
        assert!(!state.should_hide_on_minimize(true, false, false));
        assert!(!state.should_hide_on_minimize(true, true, true));
        assert!(!state.hidden_to_tray);
    }
}
