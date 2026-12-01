//! Visual virtual-desktop rectangle selector overlay.
//! Spans the virtual desktop working area as a semi-transparent topmost overlay where the user
//! can drag to draw a rectangle, move or resize it, double-click inside to confirm, or press Esc.

use crate::models::Rect;

#[cfg(windows)]
pub fn select_desktop_area() -> Option<Rect> {
    use crate::win32::monitors::virtual_work_area_rect;
    use std::cell::RefCell;
    use windows::core::w;
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, CreatePen, CreateSolidBrush, DeleteObject, EndPaint, FillRect, FrameRect,
        InvalidateRect, SelectObject, SetBkMode, TextOutW, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos,
        GetMessageW, LoadCursorW, PostQuitMessage, RegisterClassW, SetCursor,
        SetLayeredWindowAttributes, ShowWindow, TranslateMessage, CS_DBLCLKS, IDC_CROSS,
        IDC_HAND, IDC_NO, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, LWA_ALPHA, MSG,
        SW_SHOW, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP,
        WM_MOUSEMOVE, WM_PAINT, WNDCLASSW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_POPUP, WS_VISIBLE,
    };

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum DragMode {
        None,
        Drawing,
        Moving,
        ResizeL,
        ResizeR,
        ResizeT,
        ResizeB,
        ResizeTL,
        ResizeTR,
        ResizeBL,
        ResizeBR,
    }

    struct SelectorState {
        origin_x: i32,
        origin_y: i32,
        drawn: bool,
        top_left: (i32, i32),
        bottom_right: (i32, i32),
        click_pt: (i32, i32),
        drag_orig_tl: (i32, i32),
        drag_orig_br: (i32, i32),
        mode: DragMode,
        confirmed: Option<Rect>,
    }

    impl SelectorState {
        fn hit_test(&self, x: i32, y: i32) -> DragMode {
            let (l, t) = self.top_left;
            let (r, b) = self.bottom_right;
            let m = 10;
            let near_l = (x - l).abs() <= m;
            let near_r = (x - r).abs() <= m;
            let near_t = (y - t).abs() <= m;
            let near_b = (y - b).abs() <= m;

            if near_l && near_t {
                DragMode::ResizeTL
            } else if near_r && near_t {
                DragMode::ResizeTR
            } else if near_l && near_b {
                DragMode::ResizeBL
            } else if near_r && near_b {
                DragMode::ResizeBR
            } else if near_l && y > t + m && y < b - m {
                DragMode::ResizeL
            } else if near_r && y > t + m && y < b - m {
                DragMode::ResizeR
            } else if near_t && x > l + m && x < r - m {
                DragMode::ResizeT
            } else if near_b && x > l + m && x < r - m {
                DragMode::ResizeB
            } else if x >= l + m && x <= r - m && y >= t + m && y <= b - m {
                DragMode::Moving
            } else {
                DragMode::None
            }
        }
    }

    thread_local! {
        static STATE: RefCell<Option<SelectorState>> = const { RefCell::new(None) };
    }

    fn cursor_pos() -> (i32, i32) {
        let mut pt = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut pt);
        }
        (pt.x, pt.y)
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_KEYDOWN => {
                if wparam.0 as u16 == VK_ESCAPE.0 {
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_LBUTTONDBLCLK => {
                let (cx, cy) = cursor_pos();
                STATE.with(|s| {
                    if let Some(st) = s.borrow_mut().as_mut() {
                        if st.drawn && st.hit_test(cx, cy) == DragMode::Moving {
                            st.confirmed = Some(Rect::from_ltrb(
                                st.top_left.0,
                                st.top_left.1,
                                st.bottom_right.0,
                                st.bottom_right.1,
                            ));
                        }
                    }
                });
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let (cx, cy) = cursor_pos();
                SetCapture(hwnd);
                STATE.with(|s| {
                    if let Some(st) = s.borrow_mut().as_mut() {
                        st.click_pt = (cx, cy);
                        if !st.drawn {
                            st.top_left = (cx, cy);
                            st.bottom_right = (cx, cy);
                            st.mode = DragMode::Drawing;
                        } else {
                            st.mode = st.hit_test(cx, cy);
                            st.drag_orig_tl = st.top_left;
                            st.drag_orig_br = st.bottom_right;
                        }
                    }
                });
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                STATE.with(|s| {
                    if let Some(st) = s.borrow_mut().as_mut() {
                        if st.mode == DragMode::Drawing
                            && (st.bottom_right.0 - st.top_left.0) > 20
                            && (st.bottom_right.1 - st.top_left.1) > 20
                        {
                            st.drawn = true;
                        }
                        st.mode = DragMode::None;
                    }
                });
                let _ = InvalidateRect(hwnd, None, false);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let (cx, cy) = cursor_pos();
                let mut need_repaint = false;
                let mut cursor_id = IDC_CROSS;
                STATE.with(|s| {
                    if let Some(st) = s.borrow_mut().as_mut() {
                        match st.mode {
                            DragMode::Drawing => {
                                st.top_left = (cx.min(st.click_pt.0), cy.min(st.click_pt.1));
                                st.bottom_right = (cx.max(st.click_pt.0), cy.max(st.click_pt.1));
                                need_repaint = true;
                            }
                            DragMode::Moving => {
                                let dx = cx - st.click_pt.0;
                                let dy = cy - st.click_pt.1;
                                st.top_left = (st.drag_orig_tl.0 + dx, st.drag_orig_tl.1 + dy);
                                st.bottom_right = (st.drag_orig_br.0 + dx, st.drag_orig_br.1 + dy);
                                cursor_id = IDC_HAND;
                                need_repaint = true;
                            }
                            DragMode::ResizeL => {
                                if cx < st.bottom_right.0 - 20 {
                                    st.top_left.0 = cx;
                                    need_repaint = true;
                                }
                                cursor_id = IDC_SIZEWE;
                            }
                            DragMode::ResizeR => {
                                if cx > st.top_left.0 + 20 {
                                    st.bottom_right.0 = cx;
                                    need_repaint = true;
                                }
                                cursor_id = IDC_SIZEWE;
                            }
                            DragMode::ResizeT => {
                                if cy < st.bottom_right.1 - 20 {
                                    st.top_left.1 = cy;
                                    need_repaint = true;
                                }
                                cursor_id = IDC_SIZENS;
                            }
                            DragMode::ResizeB => {
                                if cy > st.top_left.1 + 20 {
                                    st.bottom_right.1 = cy;
                                    need_repaint = true;
                                }
                                cursor_id = IDC_SIZENS;
                            }
                            DragMode::ResizeTL => {
                                if cx < st.bottom_right.0 - 20 && cy < st.bottom_right.1 - 20 {
                                    st.top_left = (cx, cy);
                                    need_repaint = true;
                                }
                                cursor_id = IDC_SIZENWSE;
                            }
                            DragMode::ResizeBR => {
                                if cx > st.top_left.0 + 20 && cy > st.top_left.1 + 20 {
                                    st.bottom_right = (cx, cy);
                                    need_repaint = true;
                                }
                                cursor_id = IDC_SIZENWSE;
                            }
                            DragMode::ResizeTR => {
                                if cx > st.top_left.0 + 20 && cy < st.bottom_right.1 - 20 {
                                    st.bottom_right.0 = cx;
                                    st.top_left.1 = cy;
                                    need_repaint = true;
                                }
                                cursor_id = IDC_SIZENESW;
                            }
                            DragMode::ResizeBL => {
                                if cx < st.bottom_right.0 - 20 && cy > st.top_left.1 + 20 {
                                    st.top_left.0 = cx;
                                    st.bottom_right.1 = cy;
                                    need_repaint = true;
                                }
                                cursor_id = IDC_SIZENESW;
                            }
                            DragMode::None => {
                                if st.drawn {
                                    cursor_id = match st.hit_test(cx, cy) {
                                        DragMode::Moving => IDC_HAND,
                                        DragMode::ResizeL | DragMode::ResizeR => IDC_SIZEWE,
                                        DragMode::ResizeT | DragMode::ResizeB => IDC_SIZENS,
                                        DragMode::ResizeTL | DragMode::ResizeBR => IDC_SIZENWSE,
                                        DragMode::ResizeTR | DragMode::ResizeBL => IDC_SIZENESW,
                                        _ => IDC_NO,
                                    };
                                }
                            }
                        }
                    }
                });
                if let Ok(cur) = LoadCursorW(None, cursor_id) {
                    SetCursor(cur);
                }
                if need_repaint {
                    let _ = InvalidateRect(hwnd, None, false);
                }
                LRESULT(0)
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let bg = CreateSolidBrush(COLORREF(0x00C0FFFF)); // warm cream tint RGB(255, 255, 192)
                FillRect(hdc, &ps.rcPaint, bg);
                let _ = DeleteObject(bg);

                STATE.with(|s| {
                    if let Some(st) = s.borrow().as_ref() {
                        let _ = SetBkMode(hdc, TRANSPARENT);
                        let hint: Vec<u16> =
                            "Drag to draw window area | Move or resize edges | Double-click inside to confirm | Esc to cancel"
                                .encode_utf16()
                                .collect();
                        let _ = TextOutW(hdc, 24, 24, &hint);

                        let w = st.bottom_right.0 - st.top_left.0;
                        let h = st.bottom_right.1 - st.top_left.1;
                        if w > 0 && h > 0 {
                            let rc = RECT {
                                left: st.top_left.0 - st.origin_x,
                                top: st.top_left.1 - st.origin_y,
                                right: st.bottom_right.0 - st.origin_x,
                                bottom: st.bottom_right.1 - st.origin_y,
                            };
                            let fill = CreateSolidBrush(COLORREF(0x00FFFFFF));
                            FillRect(hdc, &rc, fill);
                            let _ = DeleteObject(fill);

                            let border = CreateSolidBrush(COLORREF(0x00000000));
                            FrameRect(hdc, &rc, border);
                            let _ = DeleteObject(border);

                            let pen = CreatePen(PS_SOLID, 2, COLORREF(0x00CC6600));
                            let old = SelectObject(hdc, pen);
                            let dims: Vec<u16> = format!(
                                "{}, {} ({} x {})",
                                st.top_left.0, st.top_left.1, w, h
                            )
                            .encode_utf16()
                            .collect();
                            let _ = TextOutW(hdc, rc.left + 8, rc.top + 8, &dims);
                            SelectObject(hdc, old);
                            let _ = DeleteObject(pen);
                        }
                    }
                });

                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    let bounds = virtual_work_area_rect();
    STATE.with(|s| {
        *s.borrow_mut() = Some(SelectorState {
            origin_x: bounds.x,
            origin_y: bounds.y,
            drawn: false,
            top_left: (0, 0),
            bottom_right: (0, 0),
            click_pt: (0, 0),
            drag_orig_tl: (0, 0),
            drag_orig_br: (0, 0),
            mode: DragMode::None,
            confirmed: None,
        });
    });

    unsafe {
        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let class_name = w!("BorderlessRSDesktopAreaSelector");
        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let Ok(hwnd) = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name,
            w!("Draw Window Rectangle"),
            WS_POPUP | WS_VISIBLE,
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height,
            HWND::default(),
            None,
            hinstance,
            None,
        ) else {
            return None;
        };

        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 140, LWA_ALPHA);
        let _ = ShowWindow(hwnd, SW_SHOW);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    STATE.with(|s| s.borrow_mut().take().and_then(|st| st.confirmed))
}

#[cfg(not(windows))]
pub fn select_desktop_area() -> Option<Rect> {
    None
}
