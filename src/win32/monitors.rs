use crate::models::Rect;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorInfo {
    pub device_name: String,
    pub bounds: Rect,
    pub work_area: Rect,
    pub is_primary: bool,
}

impl MonitorInfo {
    pub fn display_label(&self) -> String {
        if self.is_primary {
            format!("{} (P)", self.device_name)
        } else {
            self.device_name.clone()
        }
    }
}

#[cfg(windows)]
pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
    };
    use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

    unsafe extern "system" fn callback(
        hmonitor: HMONITOR,
        _hdc: HDC,
        _lprect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let monitors = &mut *(lparam.0 as *mut Vec<MonitorInfo>);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmonitor, &mut info.monitorInfo as *mut _ as *mut _).as_bool() {
            let rc = info.monitorInfo.rcMonitor;
            let wk = info.monitorInfo.rcWork;
            let raw_name = &info.szDevice;
            let nul_pos = raw_name
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(raw_name.len());
            let device_name = String::from_utf16_lossy(&raw_name[..nul_pos]);
            monitors.push(MonitorInfo {
                device_name,
                bounds: Rect::from_ltrb(rc.left, rc.top, rc.right, rc.bottom),
                work_area: Rect::from_ltrb(wk.left, wk.top, wk.right, wk.bottom),
                is_primary: (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0,
            });
        }
        BOOL(1)
    }

    let mut monitors: Vec<MonitorInfo> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(callback),
            LPARAM(&mut monitors as *mut Vec<MonitorInfo> as isize),
        );
    }
    monitors
}

#[cfg(not(windows))]
pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    vec![MonitorInfo {
        device_name: r"\\.\DISPLAY1".to_string(),
        bounds: Rect::new(0, 0, 1920, 1080),
        work_area: Rect::new(0, 0, 1920, 1040),
        is_primary: true,
    }]
}

#[cfg(windows)]
pub fn monitor_bounds_for_window(hwnd: isize) -> Rect {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };

    unsafe {
        let hmon = MonitorFromWindow(HWND(hwnd as *mut _), MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut info).as_bool() {
            let rc = info.rcMonitor;
            return Rect::from_ltrb(rc.left, rc.top, rc.right, rc.bottom);
        }
    }
    primary_monitor_bounds()
}

#[cfg(not(windows))]
pub fn monitor_bounds_for_window(_hwnd: isize) -> Rect {
    primary_monitor_bounds()
}

pub fn primary_monitor_bounds() -> Rect {
    let monitors = enumerate_monitors();
    monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
        .map(|m| m.bounds)
        .unwrap_or_else(|| Rect::new(0, 0, 1920, 1080))
}

/// Computes the combined bounding rectangle across all monitors ("SuperSize!").
pub fn super_size_rect() -> Rect {
    let monitors = enumerate_monitors();
    let mut acc = monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
        .map(|m| m.bounds)
        .unwrap_or_default();
    for m in &monitors {
        acc = acc.union_with(m.bounds);
    }
    acc
}

/// Computes the combined working area across all monitors (used by DesktopAreaSelector).
pub fn virtual_work_area_rect() -> Rect {
    let monitors = enumerate_monitors();
    let mut acc = monitors.first().map(|m| m.work_area).unwrap_or_default();
    for m in monitors.iter().skip(1) {
        acc = acc.union_with(m.work_area);
    }
    acc
}
