//! Win32 window style bitmasks and pure style transformation helpers.

pub const WS_OVERLAPPED: u32 = 0x0000_0000;
pub const WS_POPUP: u32 = 0x8000_0000;
pub const WS_CHILD: u32 = 0x4000_0000;
pub const WS_MINIMIZE: u32 = 0x2000_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_DISABLED: u32 = 0x0800_0000;
pub const WS_MAXIMIZE: u32 = 0x0100_0000;
pub const WS_BORDER: u32 = 0x0080_0000;
pub const WS_DLGFRAME: u32 = 0x0040_0000;
pub const WS_CAPTION: u32 = WS_BORDER | WS_DLGFRAME; // 0x00C0_0000
pub const WS_SYSMENU: u32 = 0x0008_0000;
pub const WS_THICKFRAME: u32 = 0x0004_0000;
pub const WS_MINIMIZEBOX: u32 = 0x0002_0000;
pub const WS_MAXIMIZEBOX: u32 = 0x0001_0000;
pub const WS_OVERLAPPEDWINDOW: u32 =
    WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;

pub const WS_EX_DLGMODALFRAME: u32 = 0x0000_0001;
pub const WS_EX_TOPMOST: u32 = 0x0000_0008;
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
pub const WS_EX_WINDOWEDGE: u32 = 0x0000_0100;
pub const WS_EX_CLIENTEDGE: u32 = 0x0000_0200;
pub const WS_EX_STATICEDGE: u32 = 0x0002_0000;
pub const WS_EX_APPWINDOW: u32 = 0x0004_0000;
pub const WS_EX_LAYERED: u32 = 0x0008_0000;
pub const WS_EX_COMPOSITED: u32 = 0x0200_0000;

/// Exact standard style bits stripped in Manipulation.MakeWindowBorderless.
pub const STRIP_STANDARD_MASK: u32 =
    WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MAXIMIZEBOX | WS_MINIMIZEBOX;

/// Exact standard style bits stripped in Manipulation.MakeWindowBorderlessDelayed.
pub const STRIP_STANDARD_DELAYED_MASK: u32 = STRIP_STANDARD_MASK | WS_OVERLAPPEDWINDOW;

/// Exact extended style bits stripped in Manipulation.MakeWindowBorderless.
pub const STRIP_EXTENDED_MASK: u32 = WS_EX_DLGMODALFRAME
    | WS_EX_COMPOSITED
    | WS_EX_WINDOWEDGE
    | WS_EX_CLIENTEDGE
    | WS_EX_LAYERED
    | WS_EX_STATICEDGE
    | WS_EX_TOOLWINDOW
    | WS_EX_APPWINDOW;

/// Standard styles checked by Native.HasTargetStyles.
pub const TARGET_STANDARD_STYLES: &[u32] = &[
    WS_BORDER,
    WS_DLGFRAME,
    WS_THICKFRAME,
    WS_SYSMENU,
    WS_MAXIMIZEBOX,
    WS_MINIMIZEBOX,
];

/// Extended styles checked by Native.HasExtendedStyles.
pub const TARGET_EXTENDED_STYLES: &[u32] = &[
    WS_EX_DLGMODALFRAME,
    WS_EX_COMPOSITED,
    WS_EX_WINDOWEDGE,
    WS_EX_CLIENTEDGE,
    WS_EX_LAYERED,
    WS_EX_STATICEDGE,
    WS_EX_TOOLWINDOW,
    WS_EX_APPWINDOW,
];

pub fn strip_standard_styles(style: u32, delayed_engine: bool) -> u32 {
    let mask = if delayed_engine {
        STRIP_STANDARD_DELAYED_MASK
    } else {
        STRIP_STANDARD_MASK
    };
    style & !mask
}

pub fn strip_extended_styles(ex_style: u32) -> u32 {
    ex_style & !STRIP_EXTENDED_MASK
}

pub fn has_target_styles(style: u32) -> bool {
    TARGET_STANDARD_STYLES.iter().any(|&bit| (style & bit) == bit)
}

pub fn has_extended_styles(ex_style: u32) -> bool {
    TARGET_EXTENDED_STYLES
        .iter()
        .any(|&bit| (ex_style & bit) == bit)
}

pub fn has_targetable_styles(style: u32, ex_style: u32) -> bool {
    has_target_styles(style) || has_extended_styles(ex_style)
}

/// Checks whether a window style satisfies pass-0 (strict) window enumeration criteria.
pub fn is_strict_bordered_style(style: u32) -> bool {
    (style & WS_CAPTION) != 0 && ((style & WS_BORDER) != 0 || (style & WS_THICKFRAME) != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stripping_standard_and_extended_styles_removes_all_chrome() {
        let std_style = WS_VISIBLE | WS_OVERLAPPEDWINDOW | WS_CLIP_SIBLINGS_TEST;
        let ex_style = WS_EX_APPWINDOW | WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_TOPMOST;

        assert!(has_targetable_styles(std_style, ex_style));

        let new_std = strip_standard_styles(std_style, false);
        let new_ex = strip_extended_styles(ex_style);

        assert!(!has_targetable_styles(new_std, new_ex));
        assert_eq!(new_std & WS_VISIBLE, WS_VISIBLE);
        assert_eq!(new_ex & WS_EX_TOPMOST, WS_EX_TOPMOST);
    }

    const WS_CLIP_SIBLINGS_TEST: u32 = 0x0400_0000;
}
