use crate::models::{ProcessDetails, Rect};
use crate::win32::styles::is_strict_bordered_style;
use std::collections::HashSet;

#[cfg(windows)]
use windows::core::PWSTR;
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, RECT, WPARAM};
#[cfg(windows)]
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
#[cfg(windows)]
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowTextW, GetWindowThreadProcessId, IsWindow, IsWindowVisible, SendMessageTimeoutW,
    SetWindowTextW, GWL_EXSTYLE, GWL_STYLE, SMTO_ABORTIFHUNG, WM_GETTEXT, WM_GETTEXTLENGTH,
};

#[cfg(windows)]
const STILL_ACTIVE_CODE: u32 = 259;

#[cfg(windows)]
pub fn is_window(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    unsafe { IsWindow(HWND(hwnd as *mut _)).as_bool() }
}

#[cfg(not(windows))]
pub fn is_window(_hwnd: isize) -> bool {
    false
}

#[cfg(windows)]
pub fn is_window_visible(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    unsafe { IsWindowVisible(HWND(hwnd as *mut _)).as_bool() }
}

#[cfg(not(windows))]
pub fn is_window_visible(_hwnd: isize) -> bool {
    false
}

#[cfg(windows)]
pub fn get_window_styles(hwnd: isize) -> (u32, u32) {
    unsafe {
        let h = HWND(hwnd as *mut _);
        let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
        let ex_style = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        (style, ex_style)
    }
}

#[cfg(not(windows))]
pub fn get_window_styles(_hwnd: isize) -> (u32, u32) {
    (0, 0)
}

#[cfg(windows)]
pub fn get_window_rect(hwnd: isize) -> Option<Rect> {
    unsafe {
        let mut rect = RECT::default();
        if GetWindowRect(HWND(hwnd as *mut _), &mut rect).is_ok() {
            Some(Rect::from_ltrb(rect.left, rect.top, rect.right, rect.bottom))
        } else {
            None
        }
    }
}

#[cfg(not(windows))]
pub fn get_window_rect(_hwnd: isize) -> Option<Rect> {
    None
}

#[cfg(windows)]
pub fn get_window_pid(hwnd: isize) -> u32 {
    unsafe {
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(HWND(hwnd as *mut _), Some(&mut pid));
        pid
    }
}

#[cfg(not(windows))]
pub fn get_window_pid(_hwnd: isize) -> u32 {
    0
}

#[cfg(windows)]
pub fn get_foreground_window() -> isize {
    unsafe { GetForegroundWindow().0 as isize }
}

#[cfg(not(windows))]
pub fn get_foreground_window() -> isize {
    0
}

#[cfg(windows)]
pub fn get_window_class_name(hwnd: isize) -> String {
    unsafe {
        let mut buf = [0u16; 256];
        let len = GetClassNameW(HWND(hwnd as *mut _), &mut buf);
        if len > 0 {
            String::from_utf16_lossy(&buf[..len as usize])
        } else {
            String::new()
        }
    }
}

#[cfg(not(windows))]
pub fn get_window_class_name(_hwnd: isize) -> String {
    String::new()
}

/// Fetches window title via SendMessageTimeoutW(WM_GETTEXTLENGTH / WM_GETTEXT) so hung windows
/// never stall the watcher thread, with a fallback to GetWindowTextW (which works across UIPI
/// even when the target window is elevated).
#[cfg(windows)]
pub fn get_window_title(hwnd: isize, timeout_ms: u32) -> String {
    unsafe {
        let h = HWND(hwnd as *mut _);
        let mut text_len: usize = 0;
        let ok = SendMessageTimeoutW(
            h,
            WM_GETTEXTLENGTH,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            timeout_ms,
            Some(&mut text_len),
        );
        if ok.0 != 0 && text_len > 0 {
            let cap = (text_len + 1).min(4096);
            let mut buf = vec![0u16; cap];
            let mut copied: usize = 0;
            let ok2 = SendMessageTimeoutW(
                h,
                WM_GETTEXT,
                WPARAM(cap),
                LPARAM(buf.as_mut_ptr() as isize),
                SMTO_ABORTIFHUNG,
                timeout_ms,
                Some(&mut copied),
            );
            if ok2.0 != 0 && copied > 0 {
                let actual_len = copied.min(buf.len());
                let nul_pos = buf[..actual_len]
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(actual_len);
                let title = String::from_utf16_lossy(&buf[..nul_pos]);
                if !title.is_empty() {
                    return title;
                }
            }
        }

        // Fallback: GetWindowTextW reads the kernel-stored title without cross-process WM_GETTEXT.
        let mut buf = [0u16; 512];
        let len = GetWindowTextW(h, &mut buf);
        if len > 0 {
            String::from_utf16_lossy(&buf[..len as usize])
        } else {
            String::new()
        }
    }
}

#[cfg(not(windows))]
pub fn get_window_title(_hwnd: isize, _timeout_ms: u32) -> String {
    String::new()
}

#[cfg(windows)]
pub fn set_window_text(hwnd: isize, title: &str) -> bool {
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        SetWindowTextW(
            HWND(hwnd as *mut _),
            windows::core::PCWSTR::from_raw(wide.as_ptr()),
        )
        .is_ok()
    }
}

#[cfg(not(windows))]
pub fn set_window_text(_hwnd: isize, _title: &str) -> bool {
    false
}

/// Fallback process name lookup via Toolhelp32 snapshot (works even when anti-cheat blocks OpenProcess).
#[cfg(windows)]
fn get_process_name_via_snapshot(target_pid: u32) -> Option<String> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = None;
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                if entry.th32ProcessID == target_pid {
                    let nul = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let exe = String::from_utf16_lossy(&entry.szExeFile[..nul]);
                    found = std::path::Path::new(&exe)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .map(|s| s.to_string());
                    break;
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        found
    }
}

/// Returns the full image path of a process when accessible.
#[cfg(windows)]
pub fn get_process_image_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 1024];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR::from_raw(buf.as_mut_ptr()),
                &mut size,
            )
            .is_ok();
            let _ = CloseHandle(handle);
            if ok && size > 0 {
                return Some(String::from_utf16_lossy(&buf[..size as usize]));
            }
        }
    }
    None
}

#[cfg(not(windows))]
pub fn get_process_image_path(_pid: u32) -> Option<String> {
    None
}

/// Returns the process binary name without `.exe` (matching .NET Process.ProcessName).
#[cfg(windows)]
pub fn get_process_name(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    if let Some(full_path) = get_process_image_path(pid) {
        if let Some(stem) = std::path::Path::new(&full_path)
            .file_stem()
            .and_then(|s| s.to_str())
        {
            return Some(stem.to_string());
        }
    }
    get_process_name_via_snapshot(pid)
}

#[cfg(not(windows))]
pub fn get_process_name(_pid: u32) -> Option<String> {
    None
}

#[cfg(windows)]
pub fn is_process_exited(pid: u32) -> bool {
    if pid == 0 {
        return true;
    }
    unsafe {
        match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(handle) => {
                let mut code: u32 = 0;
                let exited = if GetExitCodeProcess(handle, &mut code).is_ok() {
                    code != STILL_ACTIVE_CODE
                } else {
                    false
                };
                let _ = CloseHandle(handle);
                exited
            }
            Err(_) => {
                // Access denied or already exited — if GetLastError is ACCESS_DENIED (5),
                // keep it alive just like ProcessDetails.ProcessHasExited does.
                let err = windows::Win32::Foundation::GetLastError();
                err.0 != 5
            }
        }
    }
}

#[cfg(not(windows))]
pub fn is_process_exited(_pid: u32) -> bool {
    true
}

/// Two-pass EnumWindows matching Native.QueryProcessesWithWindows:
/// Pass 0: strict visible windows with WS_CAPTION and (WS_BORDER | WS_THICKFRAME).
/// Pass 1: loose visible windows with non-zero style.
#[cfg(windows)]
pub fn query_processes_with_windows(
    existing_hwnds: &HashSet<isize>,
    timeout_ms: u32,
) -> Vec<ProcessDetails> {
    struct EnumCtx {
        pass: u32,
        hwnds: Vec<isize>,
        seen: HashSet<isize>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut EnumCtx);
        let raw = hwnd.0 as isize;
        if ctx.seen.contains(&raw) || !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let accept = match ctx.pass {
            0 => is_strict_bordered_style(style),
            _ => style != 0,
        };
        if accept {
            ctx.seen.insert(raw);
            ctx.hwnds.push(raw);
        }
        BOOL(1)
    }

    let mut ctx = EnumCtx {
        pass: 0,
        hwnds: Vec::new(),
        seen: HashSet::new(),
    };

    unsafe {
        let _ = EnumWindows(
            Some(enum_proc),
            LPARAM(&mut ctx as *mut EnumCtx as isize),
        );
        ctx.pass = 1;
        let _ = EnumWindows(
            Some(enum_proc),
            LPARAM(&mut ctx as *mut EnumCtx as isize),
        );
    }

    let mut results = Vec::new();
    for hwnd in ctx.hwnds {
        if existing_hwnds.contains(&hwnd) {
            continue;
        }
        let Some(rect) = get_window_rect(hwnd) else {
            continue;
        };
        if rect.is_empty() {
            continue;
        }
        let pid = get_window_pid(hwnd);
        let Some(binary_name) = get_process_name(pid) else {
            continue;
        };
        if binary_name.trim().is_empty() {
            continue;
        }
        let window_title = get_window_title(hwnd, timeout_ms);
        let window_class = get_window_class_name(hwnd);
        let (style_std, style_ext) = get_window_styles(hwnd);

        results.push(ProcessDetails {
            hwnd,
            pid,
            binary_name,
            window_title,
            window_class,
            manageable: true,
            current_style_standard: style_std,
            current_style_extended: style_ext,
            ..Default::default()
        });
    }
    results
}

#[cfg(not(windows))]
pub fn query_processes_with_windows(
    _existing_hwnds: &HashSet<isize>,
    _timeout_ms: u32,
) -> Vec<ProcessDetails> {
    Vec::new()
}
