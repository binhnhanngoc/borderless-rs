//! Native Win32 system tray icon & minimize-to-tray controller.
//!
//! Runs on a dedicated Win32 message thread so tray clicks, context menus,
//! and minimize-to-tray events keep working reliably even when the main
//! eframe/winit window is hidden (`SW_HIDE`) or minimized (`IsIconic`) and no
//! longer receiving `WM_PAINT` / `eframe::App::update()`.

use crate::core::ProcessWatcher;
use eframe::egui;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const ICON_BYTES: &[u8] = include_bytes!("../../assets/icon.ico");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Open,
    Exit,
}

#[cfg(windows)]
pub struct TrayController {
    tray_hwnd: isize,
    thread: Option<std::thread::JoinHandle<()>>,
    pending_actions: Arc<Mutex<VecDeque<TrayAction>>>,
    icon_registered: Arc<AtomicBool>,
}

#[cfg(not(windows))]
pub struct TrayController {
    pending_actions: Arc<Mutex<VecDeque<TrayAction>>>,
    icon_registered: Arc<AtomicBool>,
}

impl TrayController {
    pub fn new(
        open_label: &str,
        exit_label: &str,
        egui_ctx: egui::Context,
        watcher: Arc<ProcessWatcher>,
        main_hwnd: Option<isize>,
    ) -> Option<Self> {
        #[cfg(windows)]
        {
            win32_impl::create_tray_controller(
                open_label.to_string(),
                exit_label.to_string(),
                egui_ctx,
                watcher,
                main_hwnd?,
            )
        }
        #[cfg(not(windows))]
        {
            let _ = (open_label, exit_label, egui_ctx, watcher, main_hwnd);
            Some(Self {
                pending_actions: Arc::new(Mutex::new(VecDeque::new())),
                icon_registered: Arc::new(AtomicBool::new(false)),
            })
        }
    }

    pub fn has_tray_icon(&self) -> bool {
        self.icon_registered.load(Ordering::SeqCst)
    }

    pub fn poll_action(&self) -> Option<TrayAction> {
        self.pending_actions
            .lock()
            .ok()
            .and_then(|mut queue| queue.pop_front())
    }
}

#[cfg(windows)]
impl Drop for TrayController {
    fn drop(&mut self) {
        win32_impl::shutdown_tray_window(self.tray_hwnd);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(windows)]
pub fn hide_window_to_tray(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};

    if hwnd == 0 {
        return;
    }

    unsafe {
        let _ = ShowWindow(HWND(hwnd as *mut _), SW_HIDE);
    }
}

#[cfg(not(windows))]
pub fn hide_window_to_tray(_hwnd: isize) {}

#[cfg(windows)]
pub fn restore_window_from_tray(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    if hwnd == 0 {
        return;
    }

    unsafe {
        let h = HWND(hwnd as *mut _);
        let cmd = if IsIconic(h).as_bool() {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        let _ = ShowWindow(h, cmd);
        let _ = BringWindowToTop(h);
        let _ = SetForegroundWindow(h);
    }
}

#[cfg(not(windows))]
pub fn restore_window_from_tray(_hwnd: isize) {}

pub fn load_app_icon_rgba() -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory(ICON_BYTES).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

#[cfg(windows)]
mod win32_impl {
    use super::{
        hide_window_to_tray, restore_window_from_tray, TrayAction, TrayController, ICON_BYTES,
    };
    use crate::core::ProcessWatcher;
    use crate::win32::system_ui::is_taskbar_hidden;
    use eframe::egui;
    use std::cell::Cell;
    use std::collections::VecDeque;
    use std::mem::size_of;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc, Mutex};
    use std::thread;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
        GetSystemMetrics, GetWindowLongPtrW, IsWindowVisible, PostMessageW, PostQuitMessage,
        RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, SetMenuDefaultItem,
        SetWindowLongPtrW, ShowWindow, TrackPopupMenu, TranslateMessage, CREATESTRUCTW,
        EVENT_SYSTEM_MINIMIZESTART, GWLP_USERDATA, HICON, LR_DEFAULTCOLOR, MF_SEPARATOR,
        MF_STRING, MSG, SM_CXSMICON, SM_CYSMICON, SW_SHOWNOACTIVATE, TPM_BOTTOMALIGN,
        TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WINEVENT_OUTOFCONTEXT,
        WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP,
        WM_NCCREATE, WM_NULL, WM_RBUTTONUP, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_OVERLAPPED,
    };

    pub(super) const TRAY_UID: u32 = 1;
    pub(super) const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
    const CMD_OPEN: u32 = 1001;
    const CMD_EXIT: u32 = 1002;

    struct TrayThreadState {
        main_hwnd: isize,
        hicon: HICON,
        taskbar_created_msg: u32,
        open_label: Vec<u16>,
        exit_label: Vec<u16>,
        egui_ctx: egui::Context,
        watcher: Arc<ProcessWatcher>,
        pending_actions: Arc<Mutex<VecDeque<TrayAction>>>,
        icon_registered: Arc<AtomicBool>,
    }

    thread_local! {
        static THREAD_STATE_PTR: Cell<*const TrayThreadState> = const { Cell::new(std::ptr::null()) };
    }

    impl TrayThreadState {
        fn trigger_open(&self) {
            if let Ok(mut q) = self.pending_actions.lock() {
                q.push_back(TrayAction::Open);
            }
            self.watcher.set_app_visible(true);
            restore_window_from_tray(self.main_hwnd);
            self.egui_ctx.request_repaint();
        }

        fn trigger_exit(&self) {
            if let Ok(mut q) = self.pending_actions.lock() {
                q.push_back(TrayAction::Exit);
            }
            wake_window_for_exit(self.main_hwnd);
            self.egui_ctx.request_repaint();
        }
    }

    pub fn create_tray_controller(
        open_label: String,
        exit_label: String,
        egui_ctx: egui::Context,
        watcher: Arc<ProcessWatcher>,
        main_hwnd: isize,
    ) -> Option<TrayController> {
        let pending_actions = Arc::new(Mutex::new(VecDeque::new()));
        let icon_registered = Arc::new(AtomicBool::new(false));
        let thread_actions = Arc::clone(&pending_actions);
        let thread_registered = Arc::clone(&icon_registered);
        let (tx, rx) = mpsc::sync_channel::<Option<isize>>(1);

        let handle = thread::Builder::new()
            .name("bg-tray".to_string())
            .spawn(move || {
                run_tray_thread(
                    open_label,
                    exit_label,
                    egui_ctx,
                    watcher,
                    main_hwnd,
                    thread_actions,
                    thread_registered,
                    tx,
                );
            })
            .ok()?;

        let tray_hwnd = rx.recv().ok()??;

        Some(TrayController {
            tray_hwnd,
            thread: Some(handle),
            pending_actions,
            icon_registered,
        })
    }

    pub fn shutdown_tray_window(tray_hwnd: isize) {
        if tray_hwnd != 0 {
            unsafe {
                let _ = PostMessageW(HWND(tray_hwnd as *mut _), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub(super) fn load_native_hicon() -> Option<HICON> {
        if ICON_BYTES.len() < 6 {
            return None;
        }
        let count = u16::from_le_bytes([ICON_BYTES[4], ICON_BYTES[5]]) as usize;
        if count == 0 || ICON_BYTES.len() < 6 + count * 16 {
            return None;
        }

        let target_cx = unsafe { GetSystemMetrics(SM_CXSMICON).max(16) };
        let target_cy = unsafe { GetSystemMetrics(SM_CYSMICON).max(16) };

        let mut best: Option<(usize, usize, i32)> = None;
        for i in 0..count {
            let entry = 6 + i * 16;
            let raw_w = ICON_BYTES[entry] as i32;
            let w = if raw_w == 0 { 256 } else { raw_w };
            let size = u32::from_le_bytes([
                ICON_BYTES[entry + 8],
                ICON_BYTES[entry + 9],
                ICON_BYTES[entry + 10],
                ICON_BYTES[entry + 11],
            ]) as usize;
            let offset = u32::from_le_bytes([
                ICON_BYTES[entry + 12],
                ICON_BYTES[entry + 13],
                ICON_BYTES[entry + 14],
                ICON_BYTES[entry + 15],
            ]) as usize;

            if offset
                .checked_add(size)
                .is_none_or(|end| end > ICON_BYTES.len())
            {
                continue;
            }
            let diff = (w - target_cx).abs();
            if best.is_none_or(|(_, _, best_diff)| diff < best_diff) {
                best = Some((offset, size, diff));
            }
        }

        let (offset, size, _) = best?;
        let slice = &ICON_BYTES[offset..offset + size];
        unsafe {
            CreateIconFromResourceEx(
                slice,
                true,
                0x0003_0000,
                target_cx,
                target_cy,
                LR_DEFAULTCOLOR,
            )
            .ok()
        }
    }

    unsafe fn add_tray_icon(hwnd: HWND, hicon: HICON) -> bool {
        let mut nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_UID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY_CALLBACK,
            hIcon: hicon,
            ..Default::default()
        };

        for (dst, src) in nid
            .szTip
            .iter_mut()
            .zip("BorderlessRS".encode_utf16())
        {
            *dst = src;
        }

        Shell_NotifyIconW(NIM_ADD, &nid).as_bool()
    }

    unsafe fn remove_tray_icon(hwnd: HWND) {
        let nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_UID,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }

    fn wake_window_for_exit(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        if is_taskbar_hidden() {
            restore_window_from_tray(hwnd);
            return;
        }
        unsafe {
            let h = HWND(hwnd as *mut _);
            if !IsWindowVisible(h).as_bool() {
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn run_tray_thread(
        open_label: String,
        exit_label: String,
        egui_ctx: egui::Context,
        watcher: Arc<ProcessWatcher>,
        main_hwnd: isize,
        pending_actions: Arc<Mutex<VecDeque<TrayAction>>>,
        icon_registered: Arc<AtomicBool>,
        ready_tx: mpsc::SyncSender<Option<isize>>,
    ) {
        unsafe {
            let com_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let Some(hicon) = load_native_hicon() else {
                if com_ok {
                    CoUninitialize();
                }
                let _ = ready_tx.send(None);
                return;
            };

            let hinstance = GetModuleHandleW(None).unwrap_or_default();
            let class_name = w!("BorderlessRSTrayWnd");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(tray_wnd_proc),
                hInstance: hinstance.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);

            let taskbar_created_msg = RegisterWindowMessageW(w!("TaskbarCreated"));

            let state = Box::new(TrayThreadState {
                main_hwnd,
                hicon,
                taskbar_created_msg,
                open_label: to_wide_null(&open_label),
                exit_label: to_wide_null(&exit_label),
                egui_ctx,
                watcher,
                pending_actions,
                icon_registered: Arc::clone(&icon_registered),
            });
            let state_ptr = Box::into_raw(state);

            let Ok(hwnd) = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class_name,
                w!(""),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                hinstance,
                Some(state_ptr as *const _),
            ) else {
                drop(Box::from_raw(state_ptr));
                let _ = DestroyIcon(hicon);
                if com_ok {
                    CoUninitialize();
                }
                let _ = ready_tx.send(None);
                return;
            };

            if add_tray_icon(hwnd, hicon) {
                icon_registered.store(true, Ordering::SeqCst);
            }

            THREAD_STATE_PTR.with(|slot| slot.set(state_ptr));

            // Hook EVENT_SYSTEM_MINIMIZESTART for our own process so minimizing the
            // main window hides it to the system tray immediately without depending
            // on eframe's WM_PAINT loop (which Windows pauses for iconic windows).
            let pid = GetCurrentProcessId();
            let hook = SetWinEventHook(
                EVENT_SYSTEM_MINIMIZESTART,
                EVENT_SYSTEM_MINIMIZESTART,
                None,
                Some(minimize_win_event_proc),
                pid,
                0,
                WINEVENT_OUTOFCONTEXT,
            );

            let _ = ready_tx.send(Some(hwnd.0 as isize));

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if !hook.is_invalid() {
                let _ = UnhookWinEvent(hook);
            }
            THREAD_STATE_PTR.with(|slot| slot.set(std::ptr::null()));
            let _ = DestroyIcon(hicon);
            if com_ok {
                CoUninitialize();
            }
        }
    }

    unsafe extern "system" fn minimize_win_event_proc(
        _hook: HWINEVENTHOOK,
        event: u32,
        hwnd: HWND,
        _id_object: i32,
        _id_child: i32,
        _event_thread: u32,
        _event_time: u32,
    ) {
        if event != EVENT_SYSTEM_MINIMIZESTART {
            return;
        }
        THREAD_STATE_PTR.with(|slot| {
            let ptr = slot.get();
            if ptr.is_null() {
                return;
            }
            let state = &*ptr;
            if hwnd.0 as isize == state.main_hwnd
                && state.icon_registered.load(Ordering::SeqCst)
                && !is_taskbar_hidden()
            {
                hide_window_to_tray(state.main_hwnd);
                state.watcher.set_app_visible(false);
            }
        });
    }

    unsafe fn show_context_menu(hwnd: HWND, state: &TrayThreadState) {
        let Ok(hmenu) = CreatePopupMenu() else {
            return;
        };

        let _ = AppendMenuW(
            hmenu,
            MF_STRING,
            CMD_OPEN as usize,
            PCWSTR(state.open_label.as_ptr()),
        );
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(
            hmenu,
            MF_STRING,
            CMD_EXIT as usize,
            PCWSTR(state.exit_label.as_ptr()),
        );
        let _ = SetMenuDefaultItem(hmenu, CMD_OPEN, 0);

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);

        let cmd = TrackPopupMenu(
            hmenu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        )
        .0 as u32;

        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(hmenu);

        match cmd {
            CMD_OPEN => state.trigger_open(),
            CMD_EXIT => state.trigger_exit(),
            _ => {}
        }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_NCCREATE {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }

        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayThreadState;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let state = &*ptr;

        if msg == WM_TRAY_CALLBACK {
            let mouse_msg = (lparam.0 & 0xFFFF) as u32;
            match mouse_msg {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                    state.trigger_open();
                    return LRESULT(0);
                }
                WM_RBUTTONUP | WM_CONTEXTMENU => {
                    show_context_menu(hwnd, state);
                    return LRESULT(0);
                }
                _ => return LRESULT(0),
            }
        }

        if state.taskbar_created_msg != 0 && msg == state.taskbar_created_msg {
            if add_tray_icon(hwnd, state.hicon) {
                state.icon_registered.store(true, Ordering::SeqCst);
            }
            return LRESULT(0);
        }

        match msg {
            WM_CLOSE => {
                remove_tray_icon(hwnd);
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                remove_tray_icon(hwnd);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

#[cfg(test)]
mod icon_tests {
    use super::load_app_icon_rgba;

    #[test]
    fn app_icon_rgba_decodes_brand_logo() {
        let (rgba, w, h) = load_app_icon_rgba().expect("load_app_icon_rgba returned None");
        assert_eq!(w, h, "app icon should be square");
        assert!(w >= 64, "expected high-res app icon >= 64px, got {w}x{h}");
        assert_eq!(rgba.len(), (w * h * 4) as usize);

        let mut has_cyan = false;
        let mut has_dark_bracket = false;
        let mut has_transparent = false;

        for px in rgba.chunks_exact(4) {
            let [r, g, b, a] = [px[0], px[1], px[2], px[3]];
            if a == 0 {
                has_transparent = true;
            } else if a == 255 {
                if r.abs_diff(6) <= 2 && g.abs_diff(182) <= 2 && b.abs_diff(212) <= 2 {
                    has_cyan = true;
                }
                if r.abs_diff(7) <= 2 && g.abs_diff(16) <= 2 && b.abs_diff(24) <= 2 {
                    has_dark_bracket = true;
                }
            }
        }

        assert!(has_cyan, "app icon missing cyan brand background pixels");
        assert!(
            has_dark_bracket,
            "app icon missing dark corner-bracket pixels"
        );
        assert!(
            has_transparent,
            "app icon missing transparent corner pixels"
        );
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, IsIconic,
        IsWindowVisible, PeekMessageW, PostMessageW, RegisterClassW, ShowWindow, TranslateMessage,
        MSG, PM_REMOVE, SW_MINIMIZE, WINDOW_EX_STYLE, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WNDCLASSW,
        WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    };

    unsafe extern "system" fn test_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    fn pump_messages(ms: u64) {
        let deadline = Instant::now() + Duration::from_millis(ms);
        unsafe {
            let mut msg = MSG::default();
            while Instant::now() < deadline {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    #[test]
    fn live_win32_minimize_hide_and_tray_reopen_roundtrip() {
        let hicon = win32_impl::load_native_hicon();
        assert!(hicon.is_some(), "load_native_hicon returned None");
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyIcon(hicon.unwrap());
        }

        unsafe {
            let hinst = GetModuleHandleW(None).unwrap();
            let cls = w!("BG_TrayTestMainWnd");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(test_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: cls,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);

            let main_hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                cls,
                w!("BG Tray Test"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                100,
                100,
                400,
                300,
                None,
                None,
                hinst,
                None,
            )
            .expect("create test main window");

            let cfg = Arc::new(Mutex::new(crate::models::Config::default()));
            let extras = Arc::new(Mutex::new(crate::models::UiExtras::default()));
            let activity = crate::core::ActivityLog::new();
            let watcher = ProcessWatcher::new(cfg, extras, activity);
            let ctx = egui::Context::default();
            let tray = TrayController::new("Open", "Exit", ctx, watcher, Some(main_hwnd.0 as isize))
                .expect("TrayController::new should succeed");

            // Simulate registered tray icon in headless/isolated test desktops where Shell_TrayWnd is absent.
            tray.icon_registered.store(true, Ordering::SeqCst);

            // 1. Minimize -> EVENT_SYSTEM_MINIMIZESTART hides window to tray.
            let _ = ShowWindow(main_hwnd, SW_MINIMIZE);
            pump_messages(250);
            assert!(
                !IsWindowVisible(main_hwnd).as_bool(),
                "window should hide to tray after minimize"
            );

            // 2. Left-click tray icon -> restores and shows window.
            let _ = PostMessageW(
                HWND(tray.tray_hwnd as *mut _),
                win32_impl::WM_TRAY_CALLBACK,
                WPARAM(win32_impl::TRAY_UID as usize),
                LPARAM(WM_LBUTTONUP as isize),
            );
            pump_messages(250);
            assert!(
                IsWindowVisible(main_hwnd).as_bool(),
                "window should be visible after tray left-click"
            );
            assert!(
                !IsIconic(main_hwnd).as_bool(),
                "window should not be minimized after tray left-click"
            );
            assert_eq!(tray.poll_action(), Some(TrayAction::Open));

            // 3. Minimize a second time -> hides to tray again.
            let _ = ShowWindow(main_hwnd, SW_MINIMIZE);
            pump_messages(250);
            assert!(
                !IsWindowVisible(main_hwnd).as_bool(),
                "window should hide to tray on second minimize"
            );

            // 4. Double-click tray icon -> restores again.
            let _ = PostMessageW(
                HWND(tray.tray_hwnd as *mut _),
                win32_impl::WM_TRAY_CALLBACK,
                WPARAM(win32_impl::TRAY_UID as usize),
                LPARAM(WM_LBUTTONDBLCLK as isize),
            );
            pump_messages(250);
            assert!(
                IsWindowVisible(main_hwnd).as_bool(),
                "window should be visible after tray double-click"
            );
            assert!(
                !IsIconic(main_hwnd).as_bool(),
                "window should not be minimized after tray double-click"
            );
            assert_eq!(tray.poll_action(), Some(TrayAction::Open));

            drop(tray);
            let _ = DestroyWindow(main_hwnd);
        }
    }
}
