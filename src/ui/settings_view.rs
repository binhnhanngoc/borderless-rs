//! Categorized Settings & Utilities view: Appearance, Hotkeys, Startup/Tray, and Maintenance.

use crate::core::LanguageManager;
use crate::models::{AccentPreset, AppSettings, ThemeMode, UiExtras};
use crate::system::{AppEnvironment, AutoStart};
use crate::ui::theme::{accent_swatch, ThemePalette};
use crate::ui::widgets::{
    card_frame, keycap, pill_badge, secondary_button, segmented_control, toggle_switch,
};
use crate::win32::system_ui::{
    is_cursor_hidden, is_taskbar_hidden, toggle_mouse_cursor_visibility,
    toggle_windows_taskbar_visibility, BoolState,
};
use eframe::egui::{self, Color32, CornerRadius, Sense, Stroke, Vec2};

pub enum SettingsAction {
    UpdateAppSettings {
        settings: AppSettings,
        hotkeys_changed: bool,
        need_refresh: bool,
    },
    UpdateUiExtras(UiExtras),
    SetLanguage(String),
    RestoreHiddenProcesses,
    RequestConfirmHideCursor,
    AutoStartError(String),
}

pub fn render_settings_page(
    ui: &mut egui::Ui,
    settings: &AppSettings,
    extras: &UiExtras,
    languages: &LanguageManager,
    hidden_process_count: usize,
    palette: &ThemePalette,
) -> Vec<SettingsAction> {
    let mut actions = Vec::new();
    let mut next_settings = settings.clone();
    let mut settings_changed = false;
    let mut hotkeys_changed = false;
    let mut need_refresh = false;

    let mut next_extras = extras.clone();
    let mut extras_changed = false;

    egui::ScrollArea::vertical()
        .id_salt("settings_scroll")
        .show(ui, |ui| {
            // 1. Appearance & Language Card
            card_frame(palette, false).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    egui::RichText::new("Appearance & Language")
                        .size(14.5)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Theme Mode:")
                            .size(12.5)
                            .color(palette.text_secondary),
                    );
                    if segmented_control(
                        ui,
                        &mut next_extras.theme_mode,
                        &[(ThemeMode::Dark, "Dark"), (ThemeMode::Light, "Light")],
                        palette,
                    ) {
                        extras_changed = true;
                    }

                    ui.add_space(16.0);
                    ui.label(
                        egui::RichText::new("Accent:")
                            .size(12.5)
                            .color(palette.text_secondary),
                    );
                    for &preset in AccentPreset::ALL {
                        let color = accent_swatch(preset);
                        let active = next_extras.accent == preset;
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                        if ui.is_rect_visible(rect) {
                            if active {
                                ui.painter().circle_stroke(
                                    rect.center(),
                                    10.5,
                                    Stroke::new(2.0, palette.text_primary),
                                );
                            }
                            ui.painter().circle_filled(rect.center(), 7.5, color);
                        }
                        if resp.on_hover_text(preset.label()).clicked() && !active {
                            next_extras.accent = preset;
                            extras_changed = true;
                        }
                    }
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if toggle_switch(ui, &mut next_extras.show_toasts, palette).changed() {
                        extras_changed = true;
                    }
                    ui.label("Show floating Toast Notifications");

                    ui.add_space(24.0);
                    ui.label(
                        egui::RichText::new("Language:")
                            .size(12.5)
                            .color(palette.text_secondary),
                    );
                    let current_display = languages
                        .available_languages()
                        .into_iter()
                        .find(|(code, _)| *code == languages.current_culture)
                        .map(|(_, d)| d.to_string())
                        .unwrap_or_else(|| languages.current_culture.clone());

                    let mut selected_culture = languages.current_culture.clone();
                    egui::ComboBox::from_id_salt("settings_lang_combo")
                        .selected_text(current_display)
                        .width(210.0)
                        .show_ui(ui, |ui| {
                            for (code, display) in languages.available_languages() {
                                if ui
                                    .selectable_value(
                                        &mut selected_culture,
                                        code.to_string(),
                                        display,
                                    )
                                    .clicked()
                                {
                                    actions.push(SettingsAction::SetLanguage(code.to_string()));
                                }
                            }
                        });
                });
            });

            ui.add_space(10.0);

            // 2. Global Hotkeys Card
            card_frame(palette, false).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    egui::RichText::new("Global Hotkeys")
                        .size(14.5)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    if toggle_switch(ui, &mut next_settings.use_global_hotkey, palette).changed() {
                        settings_changed = true;
                        hotkeys_changed = true;
                    }
                    ui.label("Toggle Borderless on active window");
                    keycap(ui, "Win + F6", palette);
                });
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    if toggle_switch(ui, &mut next_settings.use_mouse_lock_hotkey, palette)
                        .changed()
                    {
                        settings_changed = true;
                        hotkeys_changed = true;
                    }
                    ui.label("Lock mouse cursor to active window");
                    keycap(ui, "Scroll Lock", palette);
                });
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    if toggle_switch(ui, &mut next_settings.use_mouse_hide_hotkey, palette)
                        .changed()
                    {
                        settings_changed = true;
                        hotkeys_changed = true;
                    }
                    ui.label("Toggle global mouse cursor visibility");
                    keycap(ui, "Win + Scroll Lock", palette);
                });
            });

            ui.add_space(10.0);

            // 3. Startup, Tray & Detection Card
            card_frame(palette, false).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    egui::RichText::new("Startup, Tray & Window Detection")
                        .size(14.5)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.add_space(8.0);

                egui::Grid::new("settings_startup_grid")
                    .num_columns(2)
                    .spacing([36.0, 8.0])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if toggle_switch(ui, &mut next_settings.run_on_startup, palette)
                                .changed()
                            {
                                if let Err(e) = AutoStart::setup(
                                    next_settings.run_on_startup,
                                    "--silent --minimize",
                                ) {
                                    actions.push(SettingsAction::AutoStartError(e));
                                }
                                settings_changed = true;
                            }
                            ui.label("Run on Windows Startup");
                        });
                        ui.horizontal(|ui| {
                            if toggle_switch(ui, &mut next_settings.start_minimized, palette)
                                .changed()
                            {
                                settings_changed = true;
                            }
                            ui.label("Start Minimized to Tray");
                        });
                        ui.end_row();

                        ui.horizontal(|ui| {
                            if toggle_switch(ui, &mut next_settings.close_to_tray, palette)
                                .changed()
                            {
                                settings_changed = true;
                            }
                            ui.label("Close Window to System Tray");
                        });
                        ui.horizontal(|ui| {
                            if toggle_switch(ui, &mut next_settings.hide_balloon_tips, palette)
                                .changed()
                            {
                                settings_changed = true;
                            }
                            ui.label("Hide Tray Balloon Tips");
                        });
                        ui.end_row();

                        ui.horizontal(|ui| {
                            if toggle_switch(
                                ui,
                                &mut next_settings.slow_window_detection,
                                palette,
                            )
                            .changed()
                            {
                                settings_changed = true;
                            }
                            ui.label("Slow Window Detection (10s interval)");
                        });
                        ui.horizontal(|ui| {
                            if toggle_switch(
                                ui,
                                &mut next_settings.view_all_process_details,
                                palette,
                            )
                            .changed()
                            {
                                settings_changed = true;
                                need_refresh = true;
                            }
                            ui.label("View Full Process & Style Details");
                        });
                        ui.end_row();
                    });
            });

            ui.add_space(10.0);

            // 4. System Tools & About Card
            card_frame(palette, false).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    egui::RichText::new("System Tools & Maintenance")
                        .size(14.5)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.add_space(8.0);

                ui.horizontal_wrapped(|ui| {
                    let taskbar_hidden = is_taskbar_hidden();
                    let tb_label = if taskbar_hidden {
                        "Show Windows Taskbar [Hidden]"
                    } else {
                        "Hide Windows Taskbar"
                    };
                    if secondary_button(ui, tb_label, palette).clicked() {
                        toggle_windows_taskbar_visibility(BoolState::Indeterminate);
                    }

                    let cursor_hidden = is_cursor_hidden();
                    let cur_label = if cursor_hidden {
                        "Show Mouse Cursor [Hidden]"
                    } else {
                        "Hide Mouse Cursor"
                    };
                    if secondary_button(ui, cur_label, palette).clicked() {
                        if cursor_hidden {
                            toggle_mouse_cursor_visibility(BoolState::True);
                        } else {
                            actions.push(SettingsAction::RequestConfirmHideCursor);
                        }
                    }

                    if secondary_button(ui, "Open Data Folder", palette).clicked() {
                        AppEnvironment::open_data_folder();
                    }

                    let restore_lbl = format!("Restore Hidden Processes ({hidden_process_count})");
                    ui.add_enabled_ui(hidden_process_count > 0, |ui| {
                        if secondary_button(ui, &restore_lbl, palette).clicked() {
                            actions.push(SettingsAction::RestoreHiddenProcesses);
                        }
                    });
                });

                ui.add_space(12.0);
                egui::Frame::new()
                    .fill(palette.bg_input)
                    .stroke(Stroke::new(1.0, palette.border_subtle))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "BorderlessRS v{}",
                                    env!("CARGO_PKG_VERSION")
                                ))
                                .size(13.0)
                                .strong()
                                .color(palette.text_primary),
                            );
                            pill_badge(ui, "GPL-2.0-or-later", palette.accent_soft, if palette.is_dark { palette.accent_hover } else { palette.accent });
                            ui.label(
                                egui::RichText::new("Native Rust Win32 borderless window utility")
                                    .size(12.0)
                                    .color(palette.text_secondary),
                            );
                        });
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for (lbl, url) in [
                                ("Documentation", "https://github.com/binhnhanngoc/borderless-rs#readme"),
                                ("RegEx Reference", "https://www.regular-expressions.info/reference.html"),
                                ("Report Issue", "https://github.com/binhnhanngoc/borderless-rs/issues"),
                            ] {
                                let link = egui::Button::new(
                                    egui::RichText::new(lbl)
                                        .size(12.0)
                                        .color(if palette.is_dark { palette.accent_hover } else { palette.accent }),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE);
                                if ui.add(link).clicked() {
                                    AppEnvironment::open_url(url);
                                }
                            }
                        });
                    });
            });
        });

    if settings_changed {
        actions.push(SettingsAction::UpdateAppSettings {
            settings: next_settings,
            hotkeys_changed,
            need_refresh,
        });
    }
    if extras_changed {
        actions.push(SettingsAction::UpdateUiExtras(next_extras));
    }

    actions
}
