//! Window border removal, delayed engine handling, and restoration.

use crate::models::{Favorite, FavoriteSize, ProcessDetails, Rect};
use crate::win32::enumerate::{get_window_class_name, get_window_rect, get_window_styles};
use crate::win32::monitors::monitor_bounds_for_window;
use crate::win32::styles::{has_targetable_styles, strip_extended_styles, strip_standard_styles};
use crate::win32::system_ui::{
    toggle_mouse_cursor_visibility, toggle_windows_taskbar_visibility, BoolState,
};
use std::time::Duration;

#[cfg(windows)]
use windows::Win32::Foundation::{GetLastError, SetLastError, HWND, WIN32_ERROR};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    DrawMenuBar, GetMenu, GetMenuItemCount, RemoveMenu, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, GWL_EXSTYLE, GWL_STYLE, HWND_NOTOPMOST, HWND_TOPMOST, MF_BYPOSITION, MF_REMOVE,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSENDCHANGING,
    SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_MAXIMIZE,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BorderlessError {
    InvalidHandle,
    AccessDenied,
    Win32(u32),
}

impl std::fmt::Display for BorderlessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidHandle => write!(f, "Invalid window handle"),
            Self::AccessDenied => write!(
                f,
                "Access denied (UIPI): target runs elevated — run BorderlessRS as Administrator"
            ),
            Self::Win32(code) => write!(f, "Win32 error {code}"),
        }
    }
}

pub fn is_unreal_class(class_name: &str) -> bool {
    class_name.to_ascii_lowercase().contains("unreal")
}

pub fn needs_delay_for_class(class_name: &str) -> bool {
    is_unreal_class(class_name) || class_name == "YYGameMakerYY"
}

pub fn needs_delay(hwnd: isize) -> bool {
    let class_name = get_window_class_name(hwnd);
    needs_delay_for_class(&class_name)
}

#[cfg(windows)]
fn remove_window_menus(hwnd: HWND) {
    unsafe {
        let hmenu = GetMenu(hwnd);
        if !hmenu.0.is_null() {
            let count = GetMenuItemCount(hmenu);
            if count > 0 {
                for _ in 0..count {
                    let _ = RemoveMenu(hmenu, 0, MF_BYPOSITION | MF_REMOVE);
                }
                let _ = DrawMenuBar(hwnd);
            }
        }
    }
}

/// Applies borderless window transformation matching Manipulation.MakeWindowBorderless
/// and Manipulation.MakeWindowBorderlessDelayed.
///
/// Updates `process_details` in-place with original styles/geometry and attempt counts.
pub fn make_window_borderless(
    process_details: Option<&mut ProcessDetails>,
    target_hwnd: isize,
    mut target_frame: Rect,
    fav: &Favorite,
) -> Result<(), BorderlessError> {
    if target_hwnd == 0 {
        return Err(BorderlessError::InvalidHandle);
    }

    let delayed_engine = needs_delay(target_hwnd);

    // Failsafe matching Manipulation.cs lines 48-57: prevent rapid thrashing, allow up to 4 attempts.
    if let Some(pd) = process_details.as_deref() {
        if pd.made_borderless {
            let (cur_std, cur_ext) = get_window_styles(target_hwnd);
            if pd.made_borderless_attempts > 3 || !has_targetable_styles(cur_std, cur_ext) {
                return Ok(());
            }
        }
    }

    if target_frame.is_empty() {
        target_frame = monitor_bounds_for_window(target_hwnd);
    }

    let (style_current_std, style_current_ext) = get_window_styles(target_hwnd);
    let orig_rect = get_window_rect(target_hwnd).unwrap_or_default();
    let style_new_std = strip_standard_styles(style_current_std, delayed_engine);
    let style_new_ext = strip_extended_styles(style_current_ext);

    #[cfg(windows)]
    unsafe {
        let hwnd = HWND(target_hwnd as *mut _);

        if fav.remove_menus || delayed_engine {
            remove_window_menus(hwnd);
        }

        if fav.hide_windows_taskbar {
            toggle_windows_taskbar_visibility(BoolState::False);
        }

        if fav.hide_mouse_cursor {
            toggle_mouse_cursor_visibility(BoolState::False);
        }

        if !delayed_engine {
            SetLastError(WIN32_ERROR(0));
            let prev_std = SetWindowLongPtrW(hwnd, GWL_STYLE, style_new_std as isize);
            if prev_std == 0 {
                let err = GetLastError().0;
                if err == 5 {
                    return Err(BorderlessError::AccessDenied);
                } else if err != 0 {
                    return Err(BorderlessError::Win32(err));
                }
            }

            SetLastError(WIN32_ERROR(0));
            let prev_ext = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style_new_ext as isize);
            if prev_ext == 0 {
                let err = GetLastError().0;
                if err == 5 {
                    return Err(BorderlessError::AccessDenied);
                }
            }
        }

        // Always include SWP_FRAMECHANGED so Windows 10/11 DWM flushes removed borders/titlebars.
        let base_flags =
            SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING;

        if fav.size != FavoriteSize::NoChange {
            let pos_res = if fav.size == FavoriteSize::FullScreen
                || fav.position_w == 0
                || fav.position_h == 0
            {
                let x = target_frame.x + fav.offset_l;
                let y = target_frame.y + fav.offset_t;
                let w = target_frame.width - fav.offset_l + fav.offset_r;
                let h = target_frame.height - fav.offset_t + fav.offset_b;
                let res = SetWindowPos(hwnd, HWND::default(), x, y, w, h, base_flags);

                if res.is_ok() && !delayed_engine && fav.should_maximize {
                    let _ = ShowWindow(hwnd, SW_MAXIMIZE);
                }
                res
            } else {
                SetWindowPos(
                    hwnd,
                    HWND::default(),
                    fav.position_x,
                    fav.position_y,
                    fav.position_w,
                    fav.position_h,
                    base_flags,
                )
            };

            if pos_res.is_err() {
                let err = GetLastError().0;
                if err == 5 {
                    return Err(BorderlessError::AccessDenied);
                }
            }
        } else {
            // Even when keeping window size, flush non-client frame changes with SWP_FRAMECHANGED.
            let _ = SetWindowPos(
                hwnd,
                HWND::default(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }

        if fav.top_most {
            let topmost_flags = SWP_FRAMECHANGED
                | SWP_SHOWWINDOW
                | SWP_NOMOVE
                | SWP_NOSIZE
                | SWP_NOSENDCHANGING;
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, topmost_flags);
        }

        if delayed_engine {
            // Unreal Engine / GameMaker: wait 4 seconds before applying stripped window styles.
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(4));
                let h = HWND(target_hwnd as *mut _);
                SetWindowLongPtrW(h, GWL_STYLE, style_new_std as isize);
                SetWindowLongPtrW(h, GWL_EXSTYLE, style_new_ext as isize);
                let _ = SetWindowPos(
                    h,
                    HWND::default(),
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            });
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (style_new_std, style_new_ext, fav, target_frame);
    }

    if let Some(pd) = process_details {
        if !pd.made_borderless || pd.original_style_standard == 0 {
            pd.original_style_standard = style_current_std;
            pd.original_style_extended = style_current_ext;
            pd.original_location = orig_rect;
        }
        pd.made_borderless = true;
        pd.made_borderless_attempts = pd.made_borderless_attempts.saturating_add(1);
        pd.current_style_standard = style_new_std;
        pd.current_style_extended = style_new_ext;
    }

    Ok(())
}

/// Restores a window back to its original styles, geometry, and non-topmost Z-order
/// (matches Manipulation.RestoreWindow).
pub fn restore_window(pd: &mut ProcessDetails) {
    if !pd.made_borderless || pd.original_style_standard == 0 || pd.hwnd == 0 {
        return;
    }

    #[cfg(windows)]
    unsafe {
        let hwnd = HWND(pd.hwnd as *mut _);
        SetWindowLongPtrW(hwnd, GWL_STYLE, pd.original_style_standard as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, pd.original_style_extended as isize);
        let _ = SetWindowPos(
            hwnd,
            HWND::default(),
            pd.original_location.x,
            pd.original_location.y,
            pd.original_location.width,
            pd.original_location.height,
            SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOZORDER,
        );
        let _ = SetWindowPos(
            hwnd,
            HWND_NOTOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
        );
    }

    pd.current_style_standard = pd.original_style_standard;
    pd.current_style_extended = pd.original_style_extended;
    pd.made_borderless = false;
    pd.made_borderless_attempts = 0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_delay_detection_matches_unreal_and_gamemaker() {
        assert!(needs_delay_for_class("UnrealWindow"));
        assert!(needs_delay_for_class("LaunchUnrealUWindowsClient"));
        assert!(needs_delay_for_class("YYGameMakerYY"));
        assert!(!needs_delay_for_class("UnityWndClass"));
    }

    #[cfg(windows)]
    #[test]
    fn live_win32_window_borderless_and_restore_roundtrip() {
        use crate::win32::enumerate::{
            get_window_rect, get_window_styles, query_processes_with_windows,
        };
        use crate::win32::styles::{WS_CAPTION, WS_OVERLAPPEDWINDOW, WS_THICKFRAME, WS_VISIBLE};
        use std::collections::HashSet;
        use windows::core::w;
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WINDOW_EX_STYLE,
            WINDOW_STYLE, WNDCLASSW, WS_EX_APPWINDOW, WS_EX_WINDOWEDGE,
        };

        unsafe extern "system" fn test_wnd_proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }

        let hwnd_raw = unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let cls = w!("BorderlessRSTestWindowClass");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(test_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: cls,
                ..Default::default()
            };
            RegisterClassW(&wc);
            CreateWindowExW(
                WINDOW_EX_STYLE(WS_EX_APPWINDOW.0 | WS_EX_WINDOWEDGE.0),
                cls,
                w!("BorderlessRS_Integration_Test_Window"),
                WINDOW_STYLE(WS_OVERLAPPEDWINDOW | WS_VISIBLE),
                120,
                140,
                640,
                480,
                HWND::default(),
                None,
                hinst,
                None,
            )
            .expect("CreateWindowExW failed")
            .0 as isize
        };

        // 1. Verify our two-pass EnumWindows discovers this real Win32 window.
        let discovered = query_processes_with_windows(&HashSet::new(), 1_000);
        let mut pd = discovered
            .into_iter()
            .find(|p| p.hwnd == hwnd_raw)
            .expect("EnumWindows did not discover live test window");
        assert_eq!(pd.window_title, "BorderlessRS_Integration_Test_Window");
        assert_ne!(pd.current_style_standard & WS_CAPTION, 0);
        assert_ne!(pd.current_style_standard & WS_THICKFRAME, 0);

        let orig_rect = get_window_rect(hwnd_raw).expect("orig rect");

        // 2. Apply borderless to a specific target rectangle.
        let mut fav = Favorite::from_window_title("BorderlessRS_Integration_Test_Window");
        fav.should_maximize = false;
        let target = Rect::new(20, 30, 500, 400);
        make_window_borderless(Some(&mut pd), hwnd_raw, target, &fav)
            .expect("make_window_borderless failed");

        let (new_std, new_ext) = get_window_styles(hwnd_raw);
        assert_eq!(new_std & WS_CAPTION, 0, "WS_CAPTION should be stripped");
        assert_eq!(
            new_std & WS_THICKFRAME,
            0,
            "WS_THICKFRAME should be stripped"
        );
        assert!(!has_targetable_styles(new_std, new_ext));
        let borderless_rect = get_window_rect(hwnd_raw).expect("borderless rect");
        assert_eq!(borderless_rect, target);

        // 3. Restore original styles and geometry.
        restore_window(&mut pd);
        let (restored_std, _) = get_window_styles(hwnd_raw);
        assert_ne!(
            restored_std & WS_CAPTION,
            0,
            "WS_CAPTION should be restored"
        );
        let restored_rect = get_window_rect(hwnd_raw).expect("restored rect");
        assert_eq!(restored_rect, orig_rect);
        assert!(!pd.made_borderless);

        unsafe {
            let _ = DestroyWindow(HWND(hwnd_raw as *mut _));
        }
    }
}
