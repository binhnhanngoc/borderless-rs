//! System UI controls matching Manipulation's taskbar, cursor visibility, and mouse clip routines.

use crate::models::Rect;
use crate::win32::monitors::enumerate_monitors;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

const BLANK_CURSOR_BYTES: &[u8] = include_bytes!("../../assets/blank.cur");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoolState {
    True,
    False,
    Indeterminate,
}

#[derive(Debug, Clone, Copy)]
struct SavedScreenWorkArea {
    bounds: Rect,
    work_area: Rect,
}

static TASKBAR_HIDDEN: AtomicBool = AtomicBool::new(false);
static CURSOR_HIDDEN: AtomicBool = AtomicBool::new(false);
static SAVED_WORK_AREAS: Mutex<Vec<SavedScreenWorkArea>> = Mutex::new(Vec::new());
static ORIGINAL_CURSOR_HANDLE: Mutex<isize> = Mutex::new(0);

pub fn is_taskbar_hidden() -> bool {
    TASKBAR_HIDDEN.load(Ordering::SeqCst)
}

pub fn is_cursor_hidden() -> bool {
    CURSOR_HIDDEN.load(Ordering::SeqCst)
}

/// Shows or hides the Windows taskbar (`Shell_TrayWnd`) and updates monitor work areas
/// via `SystemParametersInfoW(SPI_SETWORKAREA, ...)`.
#[cfg(windows)]
pub fn toggle_windows_taskbar_visibility(forced: BoolState) {
    use windows::core::w;
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsWindowVisible, ShowWindow, SystemParametersInfoW, SPIF_SENDCHANGE,
        SPI_SETWORKAREA, SW_HIDE, SW_SHOWNOACTIVATE,
    };

    unsafe {
        let Ok(h_taskbar) = FindWindowW(w!("Shell_TrayWnd"), None) else {
            return;
        };
        if h_taskbar.0.is_null() {
            return;
        }

        let currently_visible = IsWindowVisible(h_taskbar).as_bool();
        let want_visible = match forced {
            BoolState::True => true,
            BoolState::False => false,
            BoolState::Indeterminate => !currently_visible,
        };

        if want_visible == currently_visible {
            return;
        }

        if !want_visible {
            let monitors = enumerate_monitors();
            if let Ok(mut saved) = SAVED_WORK_AREAS.lock() {
                saved.clear();
                for m in monitors {
                    saved.push(SavedScreenWorkArea {
                        bounds: m.bounds,
                        work_area: m.work_area,
                    });
                }
            }
        }

        let _ = ShowWindow(
            h_taskbar,
            if want_visible {
                SW_SHOWNOACTIVATE
            } else {
                SW_HIDE
            },
        );
        TASKBAR_HIDDEN.store(!want_visible, Ordering::SeqCst);

        if want_visible {
            if let Ok(mut saved) = SAVED_WORK_AREAS.lock() {
                for s in saved.iter() {
                    let mut rc = RECT {
                        left: s.work_area.left(),
                        top: s.work_area.top(),
                        right: s.work_area.right(),
                        bottom: s.work_area.bottom(),
                    };
                    let _ = SystemParametersInfoW(
                        SPI_SETWORKAREA,
                        0,
                        Some(&mut rc as *mut _ as *mut _),
                        SPIF_SENDCHANGE,
                    );
                }
                saved.clear();
            }
            redraw_windows_system_tray_area();
        } else if let Ok(saved) = SAVED_WORK_AREAS.lock() {
            for s in saved.iter() {
                let mut rc = RECT {
                    left: s.bounds.left(),
                    top: s.bounds.top(),
                    right: s.bounds.right(),
                    bottom: s.bounds.bottom(),
                };
                let _ = SystemParametersInfoW(
                    SPI_SETWORKAREA,
                    0,
                    Some(&mut rc as *mut _ as *mut _),
                    SPIF_SENDCHANGE,
                );
            }
        }
    }
}

#[cfg(not(windows))]
pub fn toggle_windows_taskbar_visibility(_forced: BoolState) {}

/// Refreshes the Windows notification area by posting synthetic WM_MOUSEMOVE messages across it.
#[cfg(windows)]
fn redraw_windows_system_tray_area() {
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetClientRect, SendMessageW, WM_MOUSEMOVE,
    };

    unsafe {
        let Ok(tray) = FindWindowExW(HWND::default(), HWND::default(), w!("Shell_TrayWnd"), None)
        else {
            return;
        };
        let Ok(notify) = FindWindowExW(tray, HWND::default(), w!("TrayNotifyWnd"), None) else {
            return;
        };
        let Ok(pager) = FindWindowExW(notify, HWND::default(), w!("SysPager"), None) else {
            return;
        };
        let Ok(toolbar) = FindWindowExW(
            pager,
            HWND::default(),
            w!("ToolbarWindow32"),
            w!("User Promoted Notification Area"),
        ) else {
            return;
        };

        let mut rect = RECT::default();
        if GetClientRect(toolbar, &mut rect).is_err() {
            return;
        }
        let mut x = 0i32;
        while x < rect.right {
            let mut y = 0i32;
            while y < rect.bottom {
                let lparam = ((y as isize) << 16) | (x as isize & 0xFFFF);
                SendMessageW(toolbar, WM_MOUSEMOVE, WPARAM(0), LPARAM(lparam));
                y += 5;
            }
            x += 5;
        }
    }
}

/// Toggles global system arrow cursor visibility using SetSystemCursor + embedded blank.cur.
#[cfg(windows)]
pub fn toggle_mouse_cursor_visibility(forced: BoolState) {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::{
        CopyIcon, DestroyIcon, LoadCursorFromFileW, LoadCursorW, SetSystemCursor, HCURSOR, HICON,
        IDC_ARROW, OCR_NORMAL,
    };

    let currently_hidden = is_cursor_hidden();
    if (forced == BoolState::True && !currently_hidden)
        || (forced == BoolState::False && currently_hidden)
    {
        return;
    }

    if forced == BoolState::True || currently_hidden {
        if let Ok(mut orig_guard) = ORIGINAL_CURSOR_HANDLE.lock() {
            let orig = *orig_guard;
            if orig != 0 {
                unsafe {
                    let hcur = HCURSOR(orig as *mut _);
                    let _ = SetSystemCursor(hcur, OCR_NORMAL);
                    let _ = DestroyIcon(HICON(orig as *mut _));
                }
                *orig_guard = 0;
            }
        }
        CURSOR_HIDDEN.store(false, Ordering::SeqCst);
        return;
    }

    // Hide cursor: back up current IDC_ARROW, load embedded blank.cur via temp file, swap system cursor.
    let temp_path = std::env::temp_dir().join(format!(
        "bg_blank_{}.cur",
        std::process::id()
    ));
    if std::fs::write(&temp_path, BLANK_CURSOR_BYTES).is_err() {
        return;
    }

    let wide: Vec<u16> = temp_path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        if let Ok(current_arrow) = LoadCursorW(None, IDC_ARROW) {
            if let Ok(saved_copy) = CopyIcon(HICON(current_arrow.0)) {
                if let Ok(blank_cur) = LoadCursorFromFileW(PCWSTR::from_raw(wide.as_ptr())) {
                    if let Ok(blank_copy) = CopyIcon(HICON(blank_cur.0)) {
                        if SetSystemCursor(HCURSOR(blank_copy.0), OCR_NORMAL).is_ok() {
                            if let Ok(mut orig_guard) = ORIGINAL_CURSOR_HANDLE.lock() {
                                *orig_guard = saved_copy.0 as isize;
                            }
                            CURSOR_HIDDEN.store(true, Ordering::SeqCst);
                        } else {
                            let _ = DestroyIcon(blank_copy);
                            let _ = DestroyIcon(saved_copy);
                        }
                    } else {
                        let _ = DestroyIcon(saved_copy);
                    }
                    let _ = DestroyIcon(HICON(blank_cur.0));
                } else {
                    let _ = DestroyIcon(saved_copy);
                }
            }
        }
    }

    let _ = std::fs::remove_file(&temp_path);
}

#[cfg(not(windows))]
pub fn toggle_mouse_cursor_visibility(_forced: BoolState) {}

/// Locks or unlocks the mouse cursor to the foreground window's client rectangle
/// (matches MainWindow's Scroll Lock hotkey handler).
#[cfg(windows)]
pub fn toggle_mouse_lock() {
    use windows::Win32::Foundation::{POINT, RECT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::WindowsAndMessaging::{
        ClipCursor, GetClientRect, GetClipCursor, GetForegroundWindow,
    };

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return;
        }
        let mut client = RECT::default();
        if GetClientRect(hwnd, &mut client).is_err() {
            return;
        }
        let mut origin = POINT { x: 0, y: 0 };
        if !ClientToScreen(hwnd, &mut origin).as_bool() {
            return;
        }
        let target_clip = RECT {
            left: origin.x,
            top: origin.y,
            right: origin.x + (client.right - client.left),
            bottom: origin.y + (client.bottom - client.top),
        };

        let mut current_clip = RECT::default();
        if GetClipCursor(&mut current_clip).is_ok()
            && current_clip.left == target_clip.left
            && current_clip.top == target_clip.top
            && current_clip.right == target_clip.right
            && current_clip.bottom == target_clip.bottom
        {
            let _ = ClipCursor(None);
        } else {
            let _ = ClipCursor(Some(&target_clip));
        }
    }
}

#[cfg(not(windows))]
pub fn toggle_mouse_lock() {}

#[cfg(windows)]
pub fn unclip_cursor() {
    use windows::Win32::UI::WindowsAndMessaging::ClipCursor;
    unsafe {
        let _ = ClipCursor(None);
    }
}

#[cfg(not(windows))]
pub fn unclip_cursor() {}

/// Restores mouse cursor and unclips cursor before exit.
pub fn cleanup_on_exit() {
    toggle_mouse_cursor_visibility(BoolState::True);
    unclip_cursor();
}
