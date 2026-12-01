//! Win32 window and executable icon extraction converted to 32x32 RGBA.

#[derive(Debug, Clone)]
pub struct ExtractedIcon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[cfg(windows)]
pub fn extract_window_icon(hwnd: isize, pid: u32) -> Option<ExtractedIcon> {
    use crate::win32::enumerate::get_process_image_path;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
    };
    use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
    use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, GetClassLongPtrW, GetIconInfo, SendMessageTimeoutW, GCLP_HICON, GCLP_HICONSM,
        HICON, ICONINFO, ICON_BIG, ICON_SMALL, ICON_SMALL2, SMTO_ABORTIFHUNG, WM_GETICON,
    };

    if hwnd == 0 && pid == 0 {
        return None;
    }

    unsafe {
        let mut hicon = HICON::default();
        let mut owned = false;

        if hwnd != 0 {
            let h = HWND(hwnd as *mut _);
            for icon_type in [ICON_BIG, ICON_SMALL2, ICON_SMALL] {
                let mut result: usize = 0;
                let ok = SendMessageTimeoutW(
                    h,
                    WM_GETICON,
                    WPARAM(icon_type as usize),
                    LPARAM(0),
                    SMTO_ABORTIFHUNG,
                    150,
                    Some(&mut result),
                );
                if ok.0 != 0 && result != 0 {
                    hicon = HICON(result as *mut _);
                    break;
                }
            }

            if hicon.0.is_null() {
                let cls_icon = GetClassLongPtrW(h, GCLP_HICON);
                if cls_icon != 0 {
                    hicon = HICON(cls_icon as *mut _);
                }
            }

            if hicon.0.is_null() {
                let cls_small = GetClassLongPtrW(h, GCLP_HICONSM);
                if cls_small != 0 {
                    hicon = HICON(cls_small as *mut _);
                }
            }
        }

        if hicon.0.is_null() && pid != 0 {
            if let Some(exe_path) = get_process_image_path(pid) {
                let wide: Vec<u16> = exe_path.encode_utf16().chain(std::iter::once(0)).collect();
                let mut shfi = SHFILEINFOW::default();
                let res = SHGetFileInfoW(
                    PCWSTR::from_raw(wide.as_ptr()),
                    FILE_FLAGS_AND_ATTRIBUTES(0),
                    Some(&mut shfi),
                    std::mem::size_of::<SHFILEINFOW>() as u32,
                    SHGFI_ICON | SHGFI_LARGEICON,
                );
                if res != 0 && !shfi.hIcon.0.is_null() {
                    hicon = shfi.hIcon;
                    owned = true;
                }
            }
        }

        if hicon.0.is_null() {
            return None;
        }

        let extracted = hicon_to_rgba(hicon);
        if owned {
            let _ = DestroyIcon(hicon);
        }
        return extracted;
    }

    unsafe fn hicon_to_rgba(
        hicon: windows::Win32::UI::WindowsAndMessaging::HICON,
    ) -> Option<ExtractedIcon> {
        let mut info = ICONINFO::default();
        if GetIconInfo(hicon, &mut info).is_err() {
            return None;
        }

        struct IconBitmapGuard {
            color: HBITMAP,
            mask: HBITMAP,
        }
        impl Drop for IconBitmapGuard {
            fn drop(&mut self) {
                unsafe {
                    if !self.color.0.is_null() {
                        let _ = DeleteObject(self.color);
                    }
                    if !self.mask.0.is_null() {
                        let _ = DeleteObject(self.mask);
                    }
                }
            }
        }

        let _bmps = IconBitmapGuard {
            color: info.hbmColor,
            mask: info.hbmMask,
        };

        if info.hbmColor.0.is_null() {
            return None;
        }

        let mut bmp = BITMAP::default();
        if GetObjectW(
            info.hbmColor,
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut _ as *mut _),
        ) == 0
        {
            return None;
        }

        let w = bmp.bmWidth;
        let h = bmp.bmHeight.abs();
        if w <= 0 || h <= 0 || w > 512 || h > 512 {
            return None;
        }

        let hdc = GetDC(HWND::default());
        if hdc.0.is_null() {
            return None;
        }
        struct DcGuard(windows::Win32::Graphics::Gdi::HDC);
        impl Drop for DcGuard {
            fn drop(&mut self) {
                unsafe {
                    let _ = ReleaseDC(HWND::default(), self.0);
                }
            }
        }
        let _dc = DcGuard(hdc);

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let pixel_count = (w as usize) * (h as usize);
        let mut rgba = vec![0u8; pixel_count * 4];
        let lines = GetDIBits(
            hdc,
            info.hbmColor,
            0,
            h as u32,
            Some(rgba.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        );
        if lines == 0 {
            return None;
        }

        // Convert BGRA -> RGBA and detect legacy all-zero alpha channel.
        let mut all_alpha_zero = true;
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
            if px[3] != 0 {
                all_alpha_zero = false;
            }
        }

        if all_alpha_zero && !info.hbmMask.0.is_null() {
            let mut mask_buf = vec![0u8; pixel_count * 4];
            let mask_lines = GetDIBits(
                hdc,
                info.hbmMask,
                0,
                h as u32,
                Some(mask_buf.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            if mask_lines != 0 {
                for (px, mpx) in rgba.chunks_exact_mut(4).zip(mask_buf.chunks_exact(4)) {
                    px[3] = if mpx[0] > 127 { 0 } else { 255 };
                }
            } else {
                for px in rgba.chunks_exact_mut(4) {
                    px[3] = 255;
                }
            }
        }

        let (out_w, out_h, out_rgba) = if w != 32 || h != 32 {
            if let Some(img) = image::RgbaImage::from_raw(w as u32, h as u32, rgba) {
                let resized =
                    image::imageops::resize(&img, 32, 32, image::imageops::FilterType::Triangle);
                (32, 32, resized.into_raw())
            } else {
                return None;
            }
        } else {
            (w as u32, h as u32, rgba)
        };

        Some(ExtractedIcon {
            width: out_w,
            height: out_h,
            rgba: out_rgba,
        })
    }
}

#[cfg(not(windows))]
pub fn extract_window_icon(_hwnd: isize, _pid: u32) -> Option<ExtractedIcon> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_zero_handle_and_pid_returns_none() {
        assert!(extract_window_icon(0, 0).is_none());
    }
}
