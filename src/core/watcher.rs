//! Background process & window watcher.

use crate::core::{ActivityCategory, ActivityLevel, ActivityLog};
use crate::models::{Config, Favorite, ProcessDetails, Rect, UiExtras};
use crate::win32::enumerate::{
    get_window_styles, get_window_title, is_process_exited, is_window, query_processes_with_windows,
};
use crate::win32::manipulation::{make_window_borderless, restore_window};
use crate::win32::system_ui::{
    toggle_mouse_cursor_visibility, toggle_windows_taskbar_visibility, BoolState,
};
use chrono::{DateTime, Local};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub struct ProcessWatcher {
    config: Arc<Mutex<Config>>,
    extras: Arc<Mutex<UiExtras>>,
    activity: Arc<ActivityLog>,
    processes: Mutex<Vec<ProcessDetails>>,
    delayed_in_flight: Mutex<HashSet<isize>>,
    auto_handle_favorites: AtomicBool,
    app_visible: AtomicBool,
    running: AtomicBool,
    last_updated: Mutex<DateTime<Local>>,
    last_error: Mutex<Option<String>>,
    wake_signal: (Mutex<bool>, Condvar),
}

impl ProcessWatcher {
    pub fn new(
        config: Arc<Mutex<Config>>,
        extras: Arc<Mutex<UiExtras>>,
        activity: Arc<ActivityLog>,
    ) -> Arc<Self> {
        Arc::new(Self {
            config,
            extras,
            activity,
            processes: Mutex::new(Vec::new()),
            delayed_in_flight: Mutex::new(HashSet::new()),
            auto_handle_favorites: AtomicBool::new(true),
            app_visible: AtomicBool::new(true),
            running: AtomicBool::new(false),
            last_updated: Mutex::new(Local::now()),
            last_error: Mutex::new(None),
            wake_signal: (Mutex::new(false), Condvar::new()),
        })
    }

    pub fn activity(&self) -> &Arc<ActivityLog> {
        &self.activity
    }

    pub fn extras(&self) -> &Arc<Mutex<UiExtras>> {
        &self.extras
    }

    pub fn last_error(&self) -> Option<String> {
        self.last_error.lock().ok().and_then(|g| g.clone())
    }

    pub fn clear_last_error(&self) {
        if let Ok(mut g) = self.last_error.lock() {
            *g = None;
        }
    }

    pub fn config(&self) -> &Arc<Mutex<Config>> {
        &self.config
    }

    pub fn auto_handle_favorites(&self) -> bool {
        self.auto_handle_favorites.load(Ordering::SeqCst)
    }

    pub fn set_auto_handle_favorites(&self, enabled: bool) {
        self.auto_handle_favorites.store(enabled, Ordering::SeqCst);
        self.notify_wake();
    }

    pub fn set_app_visible(&self, visible: bool) {
        self.app_visible.store(visible, Ordering::SeqCst);
    }

    pub fn last_updated(&self) -> DateTime<Local> {
        self.last_updated
            .lock()
            .map(|g| *g)
            .unwrap_or_else(|_| Local::now())
    }

    pub fn snapshot_processes(&self) -> Vec<ProcessDetails> {
        self.processes
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn running_muting_favorites(&self) -> Vec<Favorite> {
        self.config
            .lock()
            .map(|cfg| {
                cfg.favorites
                    .iter()
                    .filter(|f| f.is_running && f.mute_in_background)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn start(self: &Arc<Self>) -> JoinHandle<()> {
        self.running.store(true, Ordering::SeqCst);
        let watcher = Arc::clone(self);
        thread::spawn(move || {
            watcher.watch_loop();
        })
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.notify_wake();
    }

    pub fn notify_wake(&self) {
        let (lock, cvar) = &self.wake_signal;
        if let Ok(mut woken) = lock.lock() {
            *woken = true;
            cvar.notify_all();
        }
    }

    /// Clears the cached process list and rescans immediately.
    pub fn refresh(&self) {
        if let Ok(mut procs) = self.processes.lock() {
            procs.clear();
        }
        self.update_processes();
    }

    fn watch_loop(self: Arc<Self>) {
        while self.running.load(Ordering::SeqCst) {
            self.update_processes();

            if self.auto_handle_favorites() {
                self.process_favorites();
            }

            let delay_secs = self
                .config
                .lock()
                .map(|c| if c.app_settings.slow_window_detection { 10 } else { 3 })
                .unwrap_or(3);

            let (lock, cvar) = &self.wake_signal;
            if let Ok(woken) = lock.lock() {
                if !*woken && self.running.load(Ordering::SeqCst) {
                    let _ = cvar.wait_timeout(woken, Duration::from_secs(delay_secs));
                }
                if let Ok(mut w) = lock.lock() {
                    *w = false;
                }
            }
        }
    }

    pub fn update_processes(&self) {
        if !self.auto_handle_favorites() && !self.app_visible.load(Ordering::SeqCst) {
            return;
        }

        let slow = self
            .config
            .lock()
            .map(|c| c.app_settings.slow_window_detection)
            .unwrap_or(false);
        let timeout_ms = if slow { 10_000 } else { 2_000 };

        // 1. Prune exited processes or windows whose title changed.
        let mut pruned: Vec<ProcessDetails> = Vec::new();
        let existing_hwnds: HashSet<isize> = {
            let mut procs = match self.processes.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let mut kept = Vec::with_capacity(procs.len());
            for mut pd in procs.drain(..) {
                let mut should_prune = is_process_exited(pd.pid) || !is_window(pd.hwnd);
                if !should_prune && !pd.no_access {
                    let current_title = get_window_title(pd.hwnd, timeout_ms);
                    if current_title != pd.window_title {
                        should_prune = true;
                    } else {
                        let (s, e) = get_window_styles(pd.hwnd);
                        pd.current_style_standard = s;
                        pd.current_style_extended = e;
                    }
                }
                if should_prune {
                    pruned.push(pd);
                } else {
                    kept.push(pd);
                }
            }
            let set = kept.iter().map(|p| p.hwnd).collect();
            *procs = kept;
            set
        };

        for pd in &pruned {
            if pd.made_borderless {
                self.handle_pruned_process(pd);
            }
        }

        // 2. Enumerate new visible windows.
        let discovered = query_processes_with_windows(&existing_hwnds, timeout_ms);

        let mut changed = !pruned.is_empty();
        if !discovered.is_empty() {
            if let Ok(mut procs) = self.processes.lock() {
                for pd in discovered {
                    let hidden = self
                        .config
                        .lock()
                        .map(|c| c.is_hidden(&pd.binary_name))
                        .unwrap_or(false);
                    if hidden {
                        continue;
                    }
                    let dup = procs
                        .iter()
                        .any(|p| p.pid == pd.pid && p.window_title == pd.window_title);
                    if dup {
                        continue;
                    }
                    procs.push(pd);
                    changed = true;
                }
            }
        }

        if changed {
            if let Ok(mut ts) = self.last_updated.lock() {
                *ts = Local::now();
            }
        }
    }

    fn process_favorites(self: &Arc<Self>) {
        let snapshot = self.snapshot_processes();
        let disabled: HashSet<String> = self
            .extras
            .lock()
            .map(|e| e.disabled_favorites.clone())
            .unwrap_or_default();

        let mut to_apply: Vec<(isize, Favorite)> = Vec::new();

        if let Ok(mut cfg) = self.config.lock() {
            for fav in &mut cfg.favorites {
                fav.is_running = false;
                fav.running_pid = 0;
            }
            for pd in &snapshot {
                for fav in &mut cfg.favorites {
                    if fav.matches(pd) {
                        fav.is_running = true;
                        fav.running_pid = pd.pid;
                        if !disabled.contains(&fav.search_text) {
                            to_apply.push((pd.hwnd, fav.clone()));
                        }
                    }
                }
            }
        }

        for (hwnd, fav) in to_apply {
            self.remove_border(hwnd, Some(fav), false);
        }
    }

    fn handle_pruned_process(&self, pd: &ProcessDetails) {
        if let Ok(mut cfg) = self.config.lock() {
            for fav in &mut cfg.favorites {
                if fav.matches(pd) {
                    fav.is_running = false;
                    fav.running_pid = 0;
                    if fav.hide_windows_taskbar {
                        toggle_windows_taskbar_visibility(BoolState::True);
                    }
                    if fav.hide_mouse_cursor {
                        toggle_mouse_cursor_visibility(BoolState::True);
                    }
                }
            }
        }
    }

    /// Removes window border, optionally honoring `fav.delay_borderless` (10 seconds)
    /// and `fav.fav_screen` target rectangle.
    pub fn remove_border(
        self: &Arc<Self>,
        hwnd: isize,
        fav_details: Option<Favorite>,
        override_timeout: bool,
    ) {
        let target_rect = fav_details
            .as_ref()
            .and_then(|f| f.fav_screen)
            .filter(|r| !r.is_zero())
            .map(Rect::from)
            .unwrap_or_default();

        self.remove_border_to_rect(hwnd, target_rect, fav_details, override_timeout);
    }

    pub fn remove_border_to_rect(
        self: &Arc<Self>,
        hwnd: isize,
        target_frame: Rect,
        fav_details: Option<Favorite>,
        override_timeout: bool,
    ) {
        if let Some(ref fav) = fav_details {
            if fav.delay_borderless && !override_timeout {
                let already_waiting = self
                    .delayed_in_flight
                    .lock()
                    .map(|mut s| !s.insert(hwnd))
                    .unwrap_or(true);
                if already_waiting {
                    return;
                }
                let watcher = Arc::clone(self);
                let fav_clone = fav.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_secs(10));
                    if let Ok(mut s) = watcher.delayed_in_flight.lock() {
                        s.remove(&hwnd);
                    }
                    watcher.remove_border_to_rect(hwnd, target_frame, Some(fav_clone), true);
                });
                return;
            }
        }

        let is_fav_apply = fav_details.is_some();
        let (was_borderless, window_label, res) = if let Ok(mut procs) = self.processes.lock() {
            if let Some(pd) = procs.iter_mut().find(|p| p.hwnd == hwnd) {
                let was = pd.made_borderless;
                let label = pd.display_string(false);
                let fav = fav_details.unwrap_or_else(|| Favorite::from_window(Some(pd)));
                let r = make_window_borderless(Some(pd), hwnd, target_frame, &fav);
                (was, label, r)
            } else {
                let fav = fav_details.unwrap_or_default();
                let r = make_window_borderless(None, hwnd, target_frame, &fav);
                (false, format!("HWND 0x{hwnd:X}"), r)
            }
        } else {
            let fav = fav_details.unwrap_or_default();
            let r = make_window_borderless(None, hwnd, target_frame, &fav);
            (false, format!("HWND 0x{hwnd:X}"), r)
        };

        if let Ok(mut err_slot) = self.last_error.lock() {
            match res {
                Ok(()) => {
                    *err_slot = None;
                    if !was_borderless {
                        let category = if is_fav_apply {
                            ActivityCategory::Favorite
                        } else {
                            ActivityCategory::Borderless
                        };
                        self.activity.push(
                            ActivityLevel::Success,
                            category,
                            "Borderless Applied",
                            window_label,
                        );
                    }
                }
                Err(e) => {
                    let msg = e.to_string();
                    *err_slot = Some(msg.clone());
                    self.activity.push(
                        ActivityLevel::Error,
                        ActivityCategory::Borderless,
                        "Borderless Failed",
                        format!("{window_label}: {msg}"),
                    );
                }
            }
        }
    }

    pub fn restore_window_by_hwnd(&self, hwnd: isize) {
        let mut restored_label = None;
        if let Ok(mut procs) = self.processes.lock() {
            if let Some(pd) = procs.iter_mut().find(|p| p.hwnd == hwnd) {
                if pd.made_borderless {
                    let label = pd.display_string(false);
                    restore_window(pd);
                    restored_label = Some(label);
                }
            }
        }
        if let Some(label) = restored_label {
            self.activity.push(
                ActivityLevel::Info,
                ActivityCategory::Restore,
                "Window Restored",
                label,
            );
        }
    }

    pub fn apply_favorite_now(self: &Arc<Self>, fav: &Favorite) -> usize {
        let snapshot = self.snapshot_processes();
        let mut count = 0;
        for pd in snapshot {
            if fav.matches(&pd) {
                self.remove_border(pd.hwnd, Some(fav.clone()), true);
                count += 1;
            }
        }
        count
    }

    pub fn restore_favorite_windows(&self, fav: &Favorite) -> usize {
        let snapshot = self.snapshot_processes();
        let mut count = 0;
        for pd in snapshot {
            if fav.matches(&pd) && pd.made_borderless {
                self.restore_window_by_hwnd(pd.hwnd);
                count += 1;
            }
        }
        count
    }

    /// Global hotkey (Win+F6) handler: toggles borderless or restores the foreground window.
    pub fn toggle_borderless_for_hwnd(self: &Arc<Self>, hwnd: isize) {
        let mut found = self
            .processes
            .lock()
            .ok()
            .and_then(|procs| procs.iter().find(|p| p.hwnd == hwnd).cloned());

        if found.is_none() {
            self.refresh();
            found = self
                .processes
                .lock()
                .ok()
                .and_then(|procs| procs.iter().find(|p| p.hwnd == hwnd).cloned());
        }

        let Some(pd) = found else {
            return;
        };

        if pd.made_borderless {
            self.restore_window_by_hwnd(hwnd);
        } else {
            // Check if a matching favorite exists so we honor its settings.
            let matching_fav = self
                .config
                .lock()
                .ok()
                .and_then(|cfg| cfg.favorites.iter().find(|f| f.matches(&pd)).cloned());
            self.remove_border(hwnd, matching_fav, true);
        }
    }
}
