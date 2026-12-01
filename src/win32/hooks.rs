//! Dedicated Win32 message-only window thread hosting:
//! 1. SetWinEventHook(EVENT_SYSTEM_FOREGROUND) -> background audio mute/unmute (ForegroundManager).
//! 2. RegisterHotKey / UnregisterHotKey -> Win+F6 (Borderless toggle), Scroll Lock (Mouse Lock),
//!    Win+Scroll Lock (Mouse Hide).

use crate::core::{ActivityCategory, ActivityLevel, ProcessWatcher};
use crate::win32::audio::{mute_process, unmute_process};
use crate::win32::enumerate::{
    get_foreground_window, get_process_name, get_window_pid, get_window_title,
};
use crate::win32::system_ui::{toggle_mouse_cursor_visibility, toggle_mouse_lock, BoolState};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};

pub const HOTKEY_BORDERLESS_ID: i32 = 1;
pub const HOTKEY_MOUSE_LOCK_ID: i32 = 2;
pub const HOTKEY_MOUSE_HIDE_ID: i32 = 3;

#[derive(Debug, Clone, Copy, Default)]
pub struct HotkeyConfig {
    pub use_global_hotkey: bool,
    pub use_mouse_lock_hotkey: bool,
    pub use_mouse_hide_hotkey: bool,
}

static GLOBAL_WATCHER: OnceLock<Arc<ProcessWatcher>> = OnceLock::new();
static HOOK_WINDOW_HWND: AtomicIsize = AtomicIsize::new(0);
static PENDING_HOTKEYS: std::sync::Mutex<HotkeyConfig> = std::sync::Mutex::new(HotkeyConfig {
    use_global_hotkey: false,
    use_mouse_lock_hotkey: false,
    use_mouse_hide_hotkey: false,
});

#[cfg(windows)]
const WM_APP_UPDATE_HOTKEYS: u32 = 0x8000 + 1;

pub struct HookService {
    handle: Option<JoinHandle<()>>,
}

impl HookService {
    pub fn start(watcher: Arc<ProcessWatcher>, initial_hotkeys: HotkeyConfig) -> Self {
        let _ = GLOBAL_WATCHER.set(watcher);
        if let Ok(mut guard) = PENDING_HOTKEYS.lock() {
            *guard = initial_hotkeys;
        }

        #[cfg(windows)]
        let handle = Some(thread::spawn(move || {
            run_win32_hook_loop();
        }));

        #[cfg(not(windows))]
        let handle = None;

        Self { handle }
    }

    pub fn update_hotkeys(&self, config: HotkeyConfig) {
        if let Ok(mut guard) = PENDING_HOTKEYS.lock() {
            *guard = config;
        }
        #[cfg(windows)]
        {
            let hwnd = HOOK_WINDOW_HWND.load(Ordering::SeqCst);
            if hwnd != 0 {
                unsafe {
                    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
                    use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
                    let _ = PostMessageW(
                        HWND(hwnd as *mut _),
                        WM_APP_UPDATE_HOTKEYS,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        }
    }

    pub fn stop(mut self) {
        #[cfg(windows)]
        {
            let hwnd = HOOK_WINDOW_HWND.swap(0, Ordering::SeqCst);
            if hwnd != 0 {
                unsafe {
                    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
                    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
                    let _ = PostMessageW(HWND(hwnd as *mut _), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

#[cfg(windows)]
fn run_win32_hook_loop() {
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_WIN, VK_F6, VK_SCROLL,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        PostQuitMessage, RegisterClassW, TranslateMessage, EVENT_SYSTEM_FOREGROUND, HWND_MESSAGE,
        MSG, WINDOW_EX_STYLE, WINDOW_STYLE, WINEVENT_OUTOFCONTEXT, WM_CLOSE, WM_DESTROY, WM_HOTKEY,
        WNDCLASSW,
    };

    fn apply_hotkeys(hwnd: HWND) {
        let cfg = PENDING_HOTKEYS
            .lock()
            .map(|g| *g)
            .unwrap_or_default();
        unsafe {
            let _ = UnregisterHotKey(hwnd, HOTKEY_BORDERLESS_ID);
            let _ = UnregisterHotKey(hwnd, HOTKEY_MOUSE_LOCK_ID);
            let _ = UnregisterHotKey(hwnd, HOTKEY_MOUSE_HIDE_ID);

            if cfg.use_global_hotkey {
                let _ = RegisterHotKey(hwnd, HOTKEY_BORDERLESS_ID, MOD_WIN, VK_F6.0 as u32);
            }
            if cfg.use_mouse_lock_hotkey {
                let _ = RegisterHotKey(
                    hwnd,
                    HOTKEY_MOUSE_LOCK_ID,
                    HOT_KEY_MODIFIERS(0),
                    VK_SCROLL.0 as u32,
                );
            }
            if cfg.use_mouse_hide_hotkey {
                let _ = RegisterHotKey(hwnd, HOTKEY_MOUSE_HIDE_ID, MOD_WIN, VK_SCROLL.0 as u32);
            }
        }
    }

    unsafe extern "system" fn win_event_proc(
        _hook: HWINEVENTHOOK,
        _event: u32,
        _hwnd: HWND,
        _id_object: i32,
        _id_child: i32,
        _event_thread: u32,
        _event_time: u32,
    ) {
        let Some(watcher) = GLOBAL_WATCHER.get() else {
            return;
        };
        let fg_hwnd = get_foreground_window();
        if fg_hwnd == 0 {
            return;
        }
        let fg_pid = get_window_pid(fg_hwnd);
        let Some(binary_name) = get_process_name(fg_pid) else {
            return;
        };
        let window_title = get_window_title(fg_hwnd, 500);
        let fg_details = crate::models::ProcessDetails {
            hwnd: fg_hwnd,
            pid: fg_pid,
            binary_name,
            window_title,
            manageable: true,
            ..Default::default()
        };

        let muting_favs = watcher.running_muting_favorites();
        for fav in muting_favs {
            if fav.matches(&fg_details) {
                unmute_process(fg_pid);
            } else if fav.running_pid != 0 {
                mute_process(fav.running_pid);
            }
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_APP_UPDATE_HOTKEYS => {
                apply_hotkeys(hwnd);
                LRESULT(0)
            }
            WM_HOTKEY => {
                match wparam.0 as i32 {
                    HOTKEY_BORDERLESS_ID => {
                        if let Some(watcher) = GLOBAL_WATCHER.get() {
                            let fg = get_foreground_window();
                            let fg_pid = get_window_pid(fg);
                            if fg != 0 && fg_pid != std::process::id() {
                                watcher.activity().push(
                                    ActivityLevel::Info,
                                    ActivityCategory::Hotkey,
                                    "Hotkey Triggered",
                                    "Win+F6: Toggle borderless on foreground window",
                                );
                                watcher.toggle_borderless_for_hwnd(fg);
                            }
                        }
                    }
                    HOTKEY_MOUSE_LOCK_ID => {
                        toggle_mouse_lock();
                        if let Some(watcher) = GLOBAL_WATCHER.get() {
                            watcher.activity().push(
                                ActivityLevel::Info,
                                ActivityCategory::Hotkey,
                                "Hotkey Triggered",
                                "Scroll Lock: Toggled mouse cursor lock",
                            );
                        }
                    }
                    HOTKEY_MOUSE_HIDE_ID => {
                        toggle_mouse_cursor_visibility(BoolState::Indeterminate);
                        if let Some(watcher) = GLOBAL_WATCHER.get() {
                            watcher.activity().push(
                                ActivityLevel::Info,
                                ActivityCategory::Hotkey,
                                "Hotkey Triggered",
                                "Win+Scroll Lock: Toggled mouse cursor visibility",
                            );
                        }
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = UnregisterHotKey(hwnd, HOTKEY_BORDERLESS_ID);
                let _ = UnregisterHotKey(hwnd, HOTKEY_MOUSE_LOCK_ID);
                let _ = UnregisterHotKey(hwnd, HOTKEY_MOUSE_HIDE_ID);
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe {
        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let class_name = w!("BorderlessRSHookWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("BorderlessRS_Hook"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            None,
            hinstance,
            None,
        ) else {
            return;
        };

        HOOK_WINDOW_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
        apply_hotkeys(hwnd);

        let win_hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if !win_hook.is_invalid() {
            let _ = UnhookWinEvent(win_hook);
        }
        HOOK_WINDOW_HWND.store(0, Ordering::SeqCst);
    }
}
