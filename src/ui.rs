//! Modern Windows 11 UI layer for crossdrop (Rust + Win32 + DWM):
//! - System Light/Dark theme detection + rounded corners + crisp Segoe UI
//! - Floating bottom-right AirDrop-style Accept / Decline card
//! - Companion QR window with pairing key protection, Regenerate Key button,
//!   Public Wi-Fi warning badge, and crisp vector startup checkbox

use std::ptr;
use std::sync::Mutex;

use crate::qrcode::QrCode;
use crate::win::*;

unsafe fn draw_rounded_rect(hdc: HDC, rc: RECT, r: i32, fill: COLORREF, border: COLORREF) {
    let br = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, 1, border);
    let ob = SelectObject(hdc, br);
    let op = SelectObject(hdc, pen);
    RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, r, r);
    SelectObject(hdc, ob);
    SelectObject(hdc, op);
    DeleteObject(br);
    DeleteObject(pen);
}

unsafe fn draw_text(hdc: HDC, text: &str, mut rc: RECT, flags: UINT) {
    let wide: Vec<u16> = text.encode_utf16().collect();
    DrawTextW(hdc, wide.as_ptr(), wide.len() as i32, &mut rc, flags);
}

/* ---------- Modern Incoming File Accept Card ---------- */

struct AcceptCardState {
    filename: String,
    size_str: String,
    sender_ip: String,
    dark: bool,
    result: bool,
    done: bool,
    dpi: i32,
    f_title: HFONT,
    f_body: HFONT,
    f_sub: HFONT,
    f_btn: HFONT,
    rc_accept: RECT,
    rc_decline: RECT,
    hover: i32,
}

unsafe extern "system" fn accept_card_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = lp as *const CREATESTRUCTA;
        SetWindowLongPtrA(hwnd, GWLP_USERDATA, (*cs).lpCreateParams as isize);
        return 1;
    }
    let ptr_st = GetWindowLongPtrA(hwnd, GWLP_USERDATA) as *mut AcceptCardState;
    if ptr_st.is_null() {
        return DefWindowProcA(hwnd, msg, wp, lp);
    }
    let st = &mut *ptr_st;

    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = core::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut cr = RECT::default();
            GetClientRect(hwnd, &mut cr);
            let d = st.dpi;
            let sc = |v| scale_px(v, d);

            let bg = if st.dark { rgb(28, 28, 30) } else { rgb(255, 255, 255) };
            let border = if st.dark { rgb(58, 58, 62) } else { rgb(224, 224, 228) };
            let text = if st.dark { rgb(245, 245, 247) } else { rgb(24, 24, 27) };
            let muted = if st.dark { rgb(158, 158, 166) } else { rgb(107, 114, 128) };
            let accent = if st.hover == 1 { rgb(37, 99, 235) } else { rgb(59, 130, 246) };
            let sec_bg = if st.dark {
                if st.hover == 2 { rgb(64, 64, 68) } else { rgb(48, 48, 52) }
            } else if st.hover == 2 {
                rgb(228, 228, 232)
            } else {
                rgb(240, 240, 244)
            };

            let bgbr = CreateSolidBrush(bg);
            FillRect(hdc, &cr, bgbr);
            DeleteObject(bgbr);
            SetBkMode(hdc, TRANSPARENT);

            let bp = CreatePen(PS_SOLID, 1, border);
            let op = SelectObject(hdc, bp);
            let ob = SelectObject(hdc, GetStockObject(NULL_BRUSH));
            Rectangle(hdc, 0, 0, cr.right, cr.bottom);
            SelectObject(hdc, op);
            SelectObject(hdc, ob);
            DeleteObject(bp);

            let ico = LoadImageA(GetModuleHandleA(ptr::null()), make_int_resource(1), IMAGE_ICON, sc(38), sc(38), LR_DEFAULTCOLOR);
            if !ico.is_null() {
                DrawIconEx(hdc, sc(18), sc(18), ico, sc(38), sc(38), 0, ptr::null_mut(), DI_NORMAL);
                DestroyIcon(ico);
            }

            SelectObject(hdc, st.f_title);
            SetTextColor(hdc, text);
            draw_text(hdc, "Incoming File", RECT { left: sc(68), top: sc(16), right: cr.right - sc(18), bottom: sc(38) }, DT_SINGLELINE | DT_LEFT | DT_NOPREFIX);

            SelectObject(hdc, st.f_sub);
            SetTextColor(hdc, muted);
            let sub = format!("From {} -> Downloads\\CrossDrop", st.sender_ip);
            draw_text(hdc, &sub, RECT { left: sc(68), top: sc(37), right: cr.right - sc(18), bottom: sc(56) }, DT_SINGLELINE | DT_LEFT | DT_END_ELLIPSIS | DT_NOPREFIX);

            SelectObject(hdc, st.f_body);
            SetTextColor(hdc, text);
            draw_text(hdc, &st.filename, RECT { left: sc(18), top: sc(70), right: cr.right - sc(18), bottom: sc(92) }, DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);

            SelectObject(hdc, st.f_sub);
            SetTextColor(hdc, muted);
            draw_text(hdc, &st.size_str, RECT { left: sc(18), top: sc(92), right: cr.right - sc(18), bottom: sc(110) }, DT_SINGLELINE | DT_LEFT | DT_NOPREFIX);

            st.rc_decline = RECT { left: sc(18), top: cr.bottom - sc(50), right: (cr.right / 2) - sc(6), bottom: cr.bottom - sc(16) };
            st.rc_accept = RECT { left: (cr.right / 2) + sc(6), top: cr.bottom - sc(50), right: cr.right - sc(18), bottom: cr.bottom - sc(16) };

            draw_rounded_rect(hdc, st.rc_decline, sc(8), sec_bg, border);
            draw_rounded_rect(hdc, st.rc_accept, sc(8), accent, accent);

            SelectObject(hdc, st.f_btn);
            SetTextColor(hdc, text);
            draw_text(hdc, "Decline", st.rc_decline, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            SetTextColor(hdc, rgb(255, 255, 255));
            draw_text(hdc, "Accept", st.rc_accept, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE => {
            let pt = POINT {
                x: (lp & 0xFFFF) as i16 as i32,
                y: ((lp >> 16) & 0xFFFF) as i16 as i32,
            };
            let nh = if PtInRect(&st.rc_accept, pt) != 0 {
                1
            } else if PtInRect(&st.rc_decline, pt) != 0 {
                2
            } else {
                0
            };
            if nh != st.hover {
                st.hover = nh;
                SetCursor(LoadCursorA(ptr::null_mut(), if nh != 0 { IDC_HAND } else { IDC_ARROW }));
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            let pt = POINT {
                x: (lp & 0xFFFF) as i16 as i32,
                y: ((lp >> 16) & 0xFFFF) as i16 as i32,
            };
            if PtInRect(&st.rc_accept, pt) != 0 {
                st.result = true;
                st.done = true;
                DestroyWindow(hwnd);
            } else if PtInRect(&st.rc_decline, pt) != 0 {
                st.result = false;
                st.done = true;
                DestroyWindow(hwnd);
            }
            0
        }
        WM_KEYDOWN => {
            if wp == VK_RETURN {
                st.result = true;
                st.done = true;
                DestroyWindow(hwnd);
                return 0;
            }
            if wp == VK_ESCAPE {
                st.result = false;
                st.done = true;
                DestroyWindow(hwnd);
                return 0;
            }
            DefWindowProcA(hwnd, msg, wp, lp)
        }
        WM_CLOSE => {
            st.result = false;
            st.done = true;
            DestroyWindow(hwnd);
            0
        }
        _ => DefWindowProcA(hwnd, msg, wp, lp),
    }
}

pub fn prompt_accept_card(filename: &str, size_str: &str, sender_ip: &str) -> bool {
    static CLASS_READY: Mutex<bool> = Mutex::new(false);
    unsafe {
        let hinst = GetModuleHandleA(ptr::null());
        if let Ok(mut ready) = CLASS_READY.lock() {
            if !*ready {
                let wc = WNDCLASSA {
                    style: 0,
                    lpfnWndProc: Some(accept_card_proc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: hinst,
                    hIcon: ptr::null_mut(),
                    hCursor: LoadCursorA(ptr::null_mut(), IDC_ARROW),
                    hbrBackground: ptr::null_mut(),
                    lpszMenuName: ptr::null(),
                    lpszClassName: c"CrossDropAcceptCard".as_ptr(),
                };
                RegisterClassA(&wc);
                *ready = true;
            }
        }

        let dpi = get_dpi(ptr::null_mut());
        let mut st = AcceptCardState {
            filename: filename.to_string(),
            size_str: size_str.to_string(),
            sender_ip: sender_ip.to_string(),
            dark: is_dark_mode(),
            result: false,
            done: false,
            dpi,
            f_title: make_font(11, FW_SEMIBOLD, dpi),
            f_body: make_font(10, FW_SEMIBOLD, dpi),
            f_sub: make_font(9, FW_NORMAL, dpi),
            f_btn: make_font(10, FW_SEMIBOLD, dpi),
            rc_accept: RECT::default(),
            rc_decline: RECT::default(),
            hover: 0,
        };

        let w = scale_px(350, dpi);
        let h = scale_px(180, dpi);
        let mut wa = RECT::default();
        SystemParametersInfoA(SPI_GETWORKAREA, 0, (&mut wa as *mut RECT).cast(), 0);
        let x = wa.right - w - scale_px(16, dpi);
        let y = wa.bottom - h - scale_px(16, dpi);

        let hwnd = CreateWindowExA(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            c"CrossDropAcceptCard".as_ptr(),
            c"crossdrop".as_ptr(),
            WS_POPUP,
            x,
            y,
            w,
            h,
            ptr::null_mut(),
            ptr::null_mut(),
            hinst,
            (&mut st as *mut AcceptCardState).cast(),
        );
        apply_dwm_style(hwnd, st.dark);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);

        let mut msg: MSG = core::mem::zeroed();
        while !st.done && GetMessageA(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageA(&msg);
        }

        DeleteObject(st.f_title);
        DeleteObject(st.f_body);
        DeleteObject(st.f_sub);
        DeleteObject(st.f_btn);
        st.result
    }
}

/* ---------- Companion QR Window (opens on tray icon click) ---------- */

pub struct MainWinCallbacks {
    pub on_open: fn(),
    pub on_copy: fn(),
    pub on_regen: fn(),
    pub on_drop_files: fn(Vec<std::path::PathBuf>),
}

struct MainWinState {
    url: String,
    is_public: bool,
    allow_public: bool,
    qr: Option<QrCode>,
    dark: bool,
    dpi: i32,
    f_title: HFONT,
    f_sub: HFONT,
    f_url: HFONT,
    f_btn: HFONT,
    rc_open: RECT,
    rc_copy: RECT,
    rc_regen: RECT,
    rc_startup: RECT,
    hover: i32,
    cb: Option<MainWinCallbacks>,
}

static mut MAIN_WIN_STATE: Option<MainWinState> = None;
static mut MAIN_HWND: HWND = ptr::null_mut();

unsafe extern "system" fn main_win_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(st) = (*ptr::addr_of_mut!(MAIN_WIN_STATE)).as_mut() else {
        return DefWindowProcA(hwnd, msg, wp, lp);
    };

    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = core::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut cr = RECT::default();
            GetClientRect(hwnd, &mut cr);
            let d = st.dpi;
            let sc = |v| scale_px(v, d);
            st.dark = is_dark_mode();

            let bg = if st.dark { rgb(24, 24, 27) } else { rgb(248, 249, 251) };
            let card = if st.dark { rgb(34, 34, 38) } else { rgb(255, 255, 255) };
            let border = if st.dark { rgb(58, 58, 64) } else { rgb(224, 226, 232) };
            let text = if st.dark { rgb(245, 245, 247) } else { rgb(24, 24, 27) };
            let muted = if st.dark { rgb(158, 158, 166) } else { rgb(100, 108, 120) };
            let status_color = if st.is_public && !st.allow_public {
                rgb(245, 158, 11)
            } else {
                rgb(34, 197, 94)
            };
            let accent = if st.hover == 2 { rgb(37, 99, 235) } else { rgb(59, 130, 246) };
            let sec_bg = if st.dark {
                if st.hover == 1 { rgb(64, 64, 70) } else { rgb(48, 48, 54) }
            } else if st.hover == 1 {
                rgb(228, 230, 236)
            } else {
                rgb(240, 242, 246)
            };
            let regen_bg = if st.dark {
                if st.hover == 4 { rgb(64, 64, 70) } else { rgb(42, 42, 48) }
            } else if st.hover == 4 {
                rgb(228, 230, 236)
            } else {
                rgb(240, 242, 246)
            };

            let bgbr = CreateSolidBrush(bg);
            FillRect(hdc, &cr, bgbr);
            DeleteObject(bgbr);
            SetBkMode(hdc, TRANSPARENT);

            // Header icon + title
            let ico = LoadImageA(GetModuleHandleA(ptr::null()), make_int_resource(1), IMAGE_ICON, sc(32), sc(32), LR_DEFAULTCOLOR);
            if !ico.is_null() {
                DrawIconEx(hdc, sc(22), sc(18), ico, sc(32), sc(32), 0, ptr::null_mut(), DI_NORMAL);
                DestroyIcon(ico);
            }
            SelectObject(hdc, st.f_title);
            SetTextColor(hdc, text);
            draw_text(hdc, "crossdrop", RECT { left: sc(64), top: sc(16), right: cr.right - sc(20), bottom: sc(38) }, DT_SINGLELINE | DT_NOPREFIX);

            // Status dot + security subtitle
            let gbr = CreateSolidBrush(status_color);
            let og = SelectObject(hdc, gbr);
            let gn = CreatePen(PS_NULL, 0, 0);
            let op = SelectObject(hdc, gn);
            Ellipse(hdc, sc(64), sc(42), sc(72), sc(50));
            SelectObject(hdc, og);
            SelectObject(hdc, op);
            DeleteObject(gbr);
            DeleteObject(gn);

            SelectObject(hdc, st.f_sub);
            SetTextColor(hdc, if st.is_public && !st.allow_public { status_color } else { muted });
            let subtitle = match (st.is_public, st.allow_public) {
                (true, true) => "Public Wi-Fi · Allowed · Key Protected",
                (true, false) => "Public Wi-Fi · Blocked by Firewall",
                (false, true) => "Private Wi-Fi · Public Allowed",
                (false, false) => "Private Wi-Fi · Key Protected",
            };
            draw_text(hdc, subtitle, RECT { left: sc(78), top: sc(37), right: cr.right - sc(20), bottom: sc(55) }, DT_SINGLELINE | DT_NOPREFIX);

            // QR Card
            let qr_card_w = sc(236);
            let qr_card_x = (cr.right - qr_card_w) / 2;
            let qr_card = RECT {
                left: qr_card_x,
                top: sc(68),
                right: qr_card_x + qr_card_w,
                bottom: sc(68) + qr_card_w,
            };
            draw_rounded_rect(hdc, qr_card, sc(16), rgb(255, 255, 255), border);

            if let Some(qr) = &st.qr {
                let pad = sc(16);
                let avail = qr_card_w - pad * 2;
                let cell = (avail / qr.size as i32).max(2);
                let total = cell * qr.size as i32;
                let ox = qr_card.left + (qr_card_w - total) / 2;
                let oy = qr_card.top + (qr_card_w - total) / 2;
                let black = CreateSolidBrush(rgb(15, 23, 42));
                for y in 0..qr.size {
                    for x in 0..qr.size {
                        if qr.get(x, y) {
                            let m = RECT {
                                left: ox + x as i32 * cell,
                                top: oy + y as i32 * cell,
                                right: ox + (x as i32 + 1) * cell,
                                bottom: oy + (y as i32 + 1) * cell,
                            };
                            FillRect(hdc, &m, black);
                        }
                    }
                }
                DeleteObject(black);
            }

            // Hint
            SelectObject(hdc, st.f_sub);
            SetTextColor(hdc, muted);
            let rh = RECT { left: sc(16), top: qr_card.bottom + sc(10), right: cr.right - sc(16), bottom: qr_card.bottom + sc(28) };
            draw_text(hdc, "Scan QR to connect · Drop files here to send", rh, DT_CENTER | DT_SINGLELINE | DT_NOPREFIX);

            // URL pill
            let upill = RECT { left: sc(22), top: rh.bottom + sc(6), right: cr.right - sc(22), bottom: rh.bottom + sc(40) };
            draw_rounded_rect(hdc, upill, sc(8), card, border);
            SelectObject(hdc, st.f_url);
            SetTextColor(hdc, text);
            draw_text(hdc, &st.url, RECT { left: upill.left + sc(8), top: upill.top, right: upill.right - sc(8), bottom: upill.bottom }, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);

            // Open Folder / Copy URL buttons
            let by = upill.bottom + sc(12);
            st.rc_open = RECT { left: sc(22), top: by, right: (cr.right / 2) - sc(6), bottom: by + sc(36) };
            st.rc_copy = RECT { left: (cr.right / 2) + sc(6), top: by, right: cr.right - sc(22), bottom: by + sc(36) };
            draw_rounded_rect(hdc, st.rc_open, sc(8), sec_bg, border);
            draw_rounded_rect(hdc, st.rc_copy, sc(8), accent, accent);

            SelectObject(hdc, st.f_btn);
            SetTextColor(hdc, text);
            draw_text(hdc, "Open Folder", st.rc_open, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            SetTextColor(hdc, rgb(255, 255, 255));
            draw_text(hdc, "Copy URL", st.rc_copy, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

            // Regenerate Key button (full width secondary)
            let ry = by + sc(44);
            st.rc_regen = RECT { left: sc(22), top: ry, right: cr.right - sc(22), bottom: ry + sc(32) };
            draw_rounded_rect(hdc, st.rc_regen, sc(8), regen_bg, border);
            SelectObject(hdc, st.f_sub);
            SetTextColor(hdc, muted);
            draw_text(hdc, "Regenerate Pairing Key (Revoke Old Devices)", st.rc_regen, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

            // Startup checkbox with crisp vector checkmark
            let sy = ry + sc(44);
            st.rc_startup = RECT { left: sc(22), top: sy, right: cr.right - sc(22), bottom: sy + sc(24) };
            let on = startup_is_enabled();
            let box_rc = RECT { left: sc(24), top: sy + sc(3), right: sc(40), bottom: sy + sc(19) };
            draw_rounded_rect(hdc, box_rc, sc(4), if on { accent } else { card }, if on { accent } else { border });
            if on {
                let cpen = CreatePen(PS_SOLID, sc(2), rgb(255, 255, 255));
                let ocp = SelectObject(hdc, cpen);
                MoveToEx(hdc, box_rc.left + sc(3), box_rc.top + sc(8), ptr::null_mut());
                LineTo(hdc, box_rc.left + sc(6), box_rc.top + sc(12));
                LineTo(hdc, box_rc.left + sc(13), box_rc.top + sc(4));
                SelectObject(hdc, ocp);
                DeleteObject(cpen);
            }
            SelectObject(hdc, st.f_sub);
            SetTextColor(hdc, muted);
            draw_text(hdc, "Start automatically with Windows", RECT { left: sc(48), top: sy, right: cr.right - sc(22), bottom: sy + sc(24) }, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE => {
            let pt = POINT {
                x: (lp & 0xFFFF) as i16 as i32,
                y: ((lp >> 16) & 0xFFFF) as i16 as i32,
            };
            let nh = if PtInRect(&st.rc_open, pt) != 0 {
                1
            } else if PtInRect(&st.rc_copy, pt) != 0 {
                2
            } else if PtInRect(&st.rc_startup, pt) != 0 {
                3
            } else if PtInRect(&st.rc_regen, pt) != 0 {
                4
            } else {
                0
            };
            if nh != st.hover {
                st.hover = nh;
                SetCursor(LoadCursorA(ptr::null_mut(), if nh != 0 { IDC_HAND } else { IDC_ARROW }));
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            let pt = POINT {
                x: (lp & 0xFFFF) as i16 as i32,
                y: ((lp >> 16) & 0xFFFF) as i16 as i32,
            };
            if PtInRect(&st.rc_open, pt) != 0 {
                if let Some(cb) = &st.cb {
                    (cb.on_open)();
                }
            } else if PtInRect(&st.rc_copy, pt) != 0 {
                if let Some(cb) = &st.cb {
                    (cb.on_copy)();
                }
            } else if PtInRect(&st.rc_regen, pt) != 0 {
                if let Some(cb) = &st.cb {
                    (cb.on_regen)();
                }
            } else if PtInRect(&st.rc_startup, pt) != 0 {
                startup_set_enabled(!startup_is_enabled());
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_DROPFILES => {
            let hdrop = wp as HANDLE;
            let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, ptr::null_mut(), 0);
            let mut paths = Vec::new();
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, ptr::null_mut(), 0);
                if len == 0 {
                    continue;
                }
                let mut buf = vec![0u16; len as usize + 1];
                DragQueryFileW(hdrop, i, buf.as_mut_ptr(), len + 1);
                let s = String::from_utf16_lossy(&buf[..len as usize]);
                let p = std::path::PathBuf::from(s);
                if p.is_file() {
                    paths.push(p);
                }
            }
            DragFinish(hdrop);
            if !paths.is_empty() {
                if let Some(cb) = &st.cb {
                    (cb.on_drop_files)(paths);
                }
            }
            0
        }
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        _ => DefWindowProcA(hwnd, msg, wp, lp),
    }
}

pub fn update_main_window_url(url: &str) {
    unsafe {
        if let Some(st) = (*ptr::addr_of_mut!(MAIN_WIN_STATE)).as_mut() {
            st.url = url.to_string();
            st.qr = QrCode::encode(url);
            st.is_public = is_public_network();
        }
        let hwnd = *ptr::addr_of!(MAIN_HWND);
        if !hwnd.is_null() && IsWindow(hwnd) != 0 {
            InvalidateRect(hwnd, ptr::null(), 0);
        }
    }
}

pub fn show_main_window(url: &str, allow_public: bool, cb: MainWinCallbacks) {
    unsafe {
        let hwnd = *ptr::addr_of!(MAIN_HWND);
        if !hwnd.is_null() && IsWindow(hwnd) != 0 {
            if let Some(st) = (*ptr::addr_of_mut!(MAIN_WIN_STATE)).as_mut() {
                st.allow_public = allow_public;
            }
            update_main_window_url(url);
            apply_dwm_style(hwnd, is_dark_mode());
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            return;
        }

        let hinst = GetModuleHandleA(ptr::null());
        let wc = WNDCLASSA {
            style: 0,
            lpfnWndProc: Some(main_win_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: LoadIconA(hinst, make_int_resource(1)),
            hCursor: LoadCursorA(ptr::null_mut(), IDC_ARROW),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: c"CrossDropMainWin".as_ptr(),
        };
        RegisterClassA(&wc);

        let dpi = get_dpi(ptr::null_mut());
        let dark = is_dark_mode();
        *ptr::addr_of_mut!(MAIN_WIN_STATE) = Some(MainWinState {
            url: url.to_string(),
            is_public: is_public_network(),
            allow_public,
            qr: QrCode::encode(url),
            dark,
            dpi,
            f_title: make_font(14, FW_SEMIBOLD, dpi),
            f_sub: make_font(9, FW_NORMAL, dpi),
            f_url: make_font(9, FW_SEMIBOLD, dpi),
            f_btn: make_font(10, FW_SEMIBOLD, dpi),
            rc_open: RECT::default(),
            rc_copy: RECT::default(),
            rc_regen: RECT::default(),
            rc_startup: RECT::default(),
            hover: 0,
            cb: Some(cb),
        });

        let w = scale_px(350, dpi);
        let h = scale_px(538, dpi);
        let mut wa = RECT::default();
        SystemParametersInfoA(SPI_GETWORKAREA, 0, (&mut wa as *mut RECT).cast(), 0);
        let x = wa.right - w - scale_px(20, dpi);
        let y = wa.bottom - h - scale_px(20, dpi);

        let new_hwnd = CreateWindowExA(
            0,
            c"CrossDropMainWin".as_ptr(),
            c"crossdrop".as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
            x,
            y,
            w,
            h,
            ptr::null_mut(),
            ptr::null_mut(),
            hinst,
            ptr::null_mut(),
        );
        *ptr::addr_of_mut!(MAIN_HWND) = new_hwnd;
        DragAcceptFiles(new_hwnd, 1);
        apply_dwm_style(new_hwnd, dark);
        ShowWindow(new_hwnd, SW_SHOW);
        SetForegroundWindow(new_hwnd);
    }
}
