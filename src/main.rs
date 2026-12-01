#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use borderless_rs::core::{ActivityCategory, ActivityLevel, ActivityLog, ProcessWatcher};
use borderless_rs::models::{Config, Favorite, UiExtras};
use borderless_rs::system::{AppEnvironment, CliCommand, StartupOptions};
use borderless_rs::ui::tray::load_app_icon_rgba;
use borderless_rs::ui::BorderlessApp;
use borderless_rs::win32::enumerate::query_processes_with_windows;
use borderless_rs::win32::hooks::{HookService, HotkeyConfig};
use borderless_rs::win32::manipulation::make_window_borderless;
use borderless_rs::win32::monitors::{enumerate_monitors, super_size_rect};
use borderless_rs::win32::system_ui::{toggle_windows_taskbar_visibility, BoolState};
use borderless_rs::win32::uac::is_elevated;
use clap::Parser;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

fn run_cli_subcommand(cmd: CliCommand, config: &Config) {
    match cmd {
        CliCommand::List { verbose } => {
            let procs = query_processes_with_windows(&HashSet::new(), 2_000);
            for pd in procs {
                if config.is_hidden(&pd.binary_name) {
                    continue;
                }
                println!("{}", pd.display_string(verbose));
            }
        }
        CliCommand::Monitors => {
            for m in enumerate_monitors() {
                println!(
                    "{}: bounds={}x{} at ({}, {}), work={}x{} at ({}, {})",
                    m.display_label(),
                    m.bounds.width,
                    m.bounds.height,
                    m.bounds.x,
                    m.bounds.y,
                    m.work_area.width,
                    m.work_area.height,
                    m.work_area.x,
                    m.work_area.y,
                );
            }
            let ss = super_size_rect();
            println!(
                "SuperSize: {}x{} at ({}, {})",
                ss.width, ss.height, ss.x, ss.y
            );
        }
        CliCommand::Borderless { query } => {
            let q = query.to_lowercase();
            let mut procs = query_processes_with_windows(&HashSet::new(), 2_000);
            if let Some(pd) = procs.iter_mut().find(|p| {
                p.binary_name.to_lowercase() == q || p.window_title.to_lowercase().contains(&q)
            }) {
                let fav = Favorite::from_window(Some(pd));
                let hwnd = pd.hwnd;
                match make_window_borderless(Some(pd), hwnd, Default::default(), &fav) {
                    Ok(()) => println!("Made borderless: {} (HWND 0x{:X})", pd.display_string(true), hwnd),
                    Err(e) => {
                        eprintln!("Failed to make borderless: {e}");
                        std::process::exit(1);
                    }
                }
            } else {
                eprintln!("No matching visible window found for '{query}'.");
                std::process::exit(1);
            }
        }
        CliCommand::ToggleTaskbar => {
            toggle_windows_taskbar_visibility(BoolState::Indeterminate);
            println!("Toggled Windows taskbar visibility.");
        }
    }
}

fn main() -> eframe::Result<()> {
    let startup = StartupOptions::parse();
    let _ = AppEnvironment::ensure_data_dir();
    let config = Config::load();

    if let Some(cmd) = startup.command.clone() {
        run_cli_subcommand(cmd, &config);
        return Ok(());
    }

    let initial_hotkeys = HotkeyConfig {
        use_global_hotkey: config.app_settings.use_global_hotkey,
        use_mouse_lock_hotkey: config.app_settings.use_mouse_lock_hotkey,
        use_mouse_hide_hotkey: config.app_settings.use_mouse_hide_hotkey,
    };

    let config = Arc::new(Mutex::new(config));
    let extras = Arc::new(Mutex::new(UiExtras::load()));
    let activity = ActivityLog::new();
    let elevated = is_elevated();
    activity.push_log_only(
        ActivityLevel::Info,
        ActivityCategory::System,
        "BorderlessRS Ready",
        format!(
            "v{}{}",
            env!("CARGO_PKG_VERSION"),
            if elevated { " (Administrator)" } else { "" }
        ),
    );
    let watcher = ProcessWatcher::new(
        Arc::clone(&config),
        Arc::clone(&extras),
        Arc::clone(&activity),
    );
    let _watcher_thread = watcher.start();
    let hooks = HookService::start(Arc::clone(&watcher), initial_hotkeys);

    let title = format!(
        "BorderlessRS {}{}",
        env!("CARGO_PKG_VERSION"),
        if elevated { " [Administrator]" } else { "" }
    );

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title(title)
        .with_inner_size([1060.0, 680.0])
        .with_min_inner_size([860.0, 540.0]);

    if let Some((rgba, width, height)) = load_app_icon_rgba() {
        viewport = viewport.with_icon(Arc::new(eframe::egui::IconData {
            rgba,
            width,
            height,
        }));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "BorderlessRS",
        options,
        Box::new(move |cc| {
            Ok(Box::new(BorderlessApp::new(
                cc,
                config,
                extras,
                activity,
                watcher,
                hooks,
                &startup,
            )))
        }),
    )
}
