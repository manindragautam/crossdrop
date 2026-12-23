/*
 * Modern Windows 11 UI layer for crossdrop:
 *  - System Light/Dark theme detection + uxtheme dark tray menu
 *  - DWM rounded corners + Segoe UI Variable/Segoe UI crisp typography
 *  - Companion window with live scannable QR code (dynamic mDNS URL)
 *  - Floating AirDrop-style Incoming File Accept card (bottom-right)
 */
#ifndef CROSSDROP_UI_H
#define CROSSDROP_UI_H

#include <windows.h>
#include <dwmapi.h>
#include <stdio.h>
#include <string.h>

#include "qrcode.h"

#ifndef DWMWA_USE_IMMERSIVE_DARK_MODE
#define DWMWA_USE_IMMERSIVE_DARK_MODE 20
#endif
#ifndef DWMWA_WINDOW_CORNER_PREFERENCE
#define DWMWA_WINDOW_CORNER_PREFERENCE 33
#endif
#ifndef DWMWCP_ROUND
#define DWMWCP_ROUND 2
#endif

static inline int ui_is_dark_mode(void) {
    DWORD val = 0, sz = sizeof(val);
    if (RegGetValueA(
            HKEY_CURRENT_USER,
            "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
            "AppsUseLightTheme",
            RRF_RT_REG_DWORD, NULL, &val, &sz) == ERROR_SUCCESS) {
        return val == 0;
    }
    return 1; /* Default dark */
}

static inline void ui_enable_dark_menus(void) {
    typedef int(WINAPI * SetPreferredAppModeFn)(int);
    typedef void(WINAPI * FlushMenuThemesFn)(void);
    HMODULE ux = LoadLibraryA("uxtheme.dll");
    if (!ux) return;
    SetPreferredAppModeFn set_mode = (SetPreferredAppModeFn)(void *)GetProcAddress(ux, MAKEINTRESOURCEA(135));
    FlushMenuThemesFn flush = (FlushMenuThemesFn)(void *)GetProcAddress(ux, MAKEINTRESOURCEA(136));
    if (set_mode) set_mode(1); /* AllowDark — matches Windows 11 system theme */
    if (flush) flush();
}

static inline void ui_apply_dwm_style(HWND hwnd, int dark) {
    BOOL dm = dark ? TRUE : FALSE;
    DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dm, sizeof(dm));
    int corner = DWMWCP_ROUND;
    DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner, sizeof(corner));
}

static inline int ui_dpi(HWND hwnd) {
    typedef UINT(WINAPI * GetDpiForWindowFn)(HWND);
    static GetDpiForWindowFn fn = NULL;
    if (!fn) {
        HMODULE u = GetModuleHandleA("user32.dll");
        if (u) fn = (GetDpiForWindowFn)(void *)GetProcAddress(u, "GetDpiForWindow");
    }
    if (fn && hwnd) return (int)fn(hwnd);
    HDC dc = GetDC(hwnd);
    int d = dc ? GetDeviceCaps(dc, LOGPIXELSY) : 96;
    if (dc) ReleaseDC(hwnd, dc);
    return d;
}

static inline int ui_sc(int v, int dpi) {
    return MulDiv(v, dpi, 96);
}

static inline HFONT ui_make_font(int pt, int weight, int dpi) {
    return CreateFontA(
        -MulDiv(pt, dpi, 72), 0, 0, 0, weight, FALSE, FALSE, FALSE,
        DEFAULT_CHARSET, OUT_OUTLINE_PRECIS, CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY, VARIABLE_PITCH, "Segoe UI"
    );
}

/* ---------- Run on Startup helpers ---------- */

static inline int startup_is_enabled(void) {
    char buf[MAX_PATH * 2];
    DWORD sz = sizeof(buf);
    return RegGetValueA(
        HKEY_CURRENT_USER,
        "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
        "crossdrop", RRF_RT_REG_SZ, NULL, buf, &sz
    ) == ERROR_SUCCESS;
}

static inline void startup_set_enabled(int enable) {
    HKEY key;
    if (RegOpenKeyExA(
            HKEY_CURRENT_USER,
            "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            0, KEY_SET_VALUE, &key) != ERROR_SUCCESS) {
        return;
    }
    if (enable) {
        char exe[MAX_PATH];
        GetModuleFileNameA(NULL, exe, sizeof(exe));
        char val[MAX_PATH + 4];
        snprintf(val, sizeof(val), "\"%s\"", exe);
        RegSetValueExA(key, "crossdrop", 0, REG_SZ, (const BYTE *)val, (DWORD)(strlen(val) + 1));
    } else {
        RegDeleteValueA(key, "crossdrop");
    }
    RegCloseKey(key);
}

/* ---------- Modern Incoming File Accept Card ---------- */

typedef struct {
    const char *filename;
    const char *size_str;
    int dark;
    int result; /* 1 = Accept, 0 = Decline */
    int done;
    int dpi;
    HFONT f_title;
    HFONT f_body;
    HFONT f_sub;
    HFONT f_btn;
    RECT rc_accept;
    RECT rc_decline;
    int hover; /* 0=none, 1=accept, 2=decline */
} AcceptCardState;

static inline void ui_draw_rounded_rect(HDC hdc, RECT rc, int r, COLORREF fill, COLORREF border) {
    HBRUSH br = CreateSolidBrush(fill);
    HPEN pen = CreatePen(PS_SOLID, 1, border);
    HGDIOBJ ob = SelectObject(hdc, br);
    HGDIOBJ op = SelectObject(hdc, pen);
    RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, r, r);
    SelectObject(hdc, ob);
    SelectObject(hdc, op);
    DeleteObject(br);
    DeleteObject(pen);
}

static LRESULT CALLBACK accept_card_proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    AcceptCardState *st = (AcceptCardState *)GetWindowLongPtrA(hwnd, GWLP_USERDATA);
    switch (msg) {
    case WM_NCCREATE: {
        CREATESTRUCTA *cs = (CREATESTRUCTA *)lp;
        SetWindowLongPtrA(hwnd, GWLP_USERDATA, (LONG_PTR)cs->lpCreateParams);
        return TRUE;
    }
    case WM_PAINT: {
        PAINTSTRUCT ps;
        HDC hdc = BeginPaint(hwnd, &ps);
        if (!st) { EndPaint(hwnd, &ps); return 0; }
        RECT cr;
        GetClientRect(hwnd, &cr);
        int d = st->dpi;

        COLORREF bg       = st->dark ? RGB(28, 28, 30)   : RGB(255, 255, 255);
        COLORREF border   = st->dark ? RGB(58, 58, 62)   : RGB(224, 224, 228);
        COLORREF text     = st->dark ? RGB(245, 245, 247) : RGB(24, 24, 27);
        COLORREF muted    = st->dark ? RGB(158, 158, 166) : RGB(107, 114, 128);
        COLORREF accent   = st->hover == 1 ? RGB(37, 99, 235) : RGB(59, 130, 246);
        COLORREF sec_bg   = st->dark ? (st->hover == 2 ? RGB(64, 64, 68) : RGB(48, 48, 52))
                                     : (st->hover == 2 ? RGB(228, 228, 232) : RGB(240, 240, 244));

        HBRUSH bgbr = CreateSolidBrush(bg);
        FillRect(hdc, &cr, bgbr);
        DeleteObject(bgbr);
        SetBkMode(hdc, TRANSPARENT);

        /* Subtle outer border */
        HPEN bp = CreatePen(PS_SOLID, 1, border);
        HGDIOBJ op = SelectObject(hdc, bp);
        HGDIOBJ ob = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        Rectangle(hdc, 0, 0, cr.right, cr.bottom);
        SelectObject(hdc, op);
        SelectObject(hdc, ob);
        DeleteObject(bp);

        /* App icon */
        HICON ico = (HICON)LoadImageA(GetModuleHandleA(NULL), MAKEINTRESOURCEA(1),
                                      IMAGE_ICON, ui_sc(38, d), ui_sc(38, d), LR_DEFAULTCOLOR);
        if (ico) {
            DrawIconEx(hdc, ui_sc(18, d), ui_sc(18, d), ico, ui_sc(38, d), ui_sc(38, d), 0, NULL, DI_NORMAL);
            DestroyIcon(ico);
        }

        /* Title */
        SelectObject(hdc, st->f_title);
        SetTextColor(hdc, text);
        RECT rt = {ui_sc(68, d), ui_sc(16, d), cr.right - ui_sc(18, d), ui_sc(38, d)};
        DrawTextA(hdc, "Incoming AirDrop", -1, &rt, DT_SINGLELINE | DT_LEFT | DT_NOPREFIX);

        /* Subtitle */
        SelectObject(hdc, st->f_sub);
        SetTextColor(hdc, muted);
        RECT rs = {ui_sc(68, d), ui_sc(37, d), cr.right - ui_sc(18, d), ui_sc(56, d)};
        DrawTextA(hdc, "Send to Downloads\\CrossDrop", -1, &rs, DT_SINGLELINE | DT_LEFT | DT_NOPREFIX);

        /* File name + size */
        SelectObject(hdc, st->f_body);
        SetTextColor(hdc, text);
        RECT rf = {ui_sc(18, d), ui_sc(68, d), cr.right - ui_sc(18, d), ui_sc(90, d)};
        DrawTextA(hdc, st->filename, -1, &rf, DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);

        SelectObject(hdc, st->f_sub);
        SetTextColor(hdc, muted);
        RECT rz = {ui_sc(18, d), ui_sc(90, d), cr.right - ui_sc(18, d), ui_sc(108, d)};
        DrawTextA(hdc, st->size_str, -1, &rz, DT_SINGLELINE | DT_LEFT | DT_NOPREFIX);

        /* Buttons */
        st->rc_decline = (RECT){ui_sc(18, d), cr.bottom - ui_sc(50, d), (cr.right / 2) - ui_sc(6, d), cr.bottom - ui_sc(16, d)};
        st->rc_accept  = (RECT){(cr.right / 2) + ui_sc(6, d), cr.bottom - ui_sc(50, d), cr.right - ui_sc(18, d), cr.bottom - ui_sc(16, d)};

        ui_draw_rounded_rect(hdc, st->rc_decline, ui_sc(8, d), sec_bg, border);
        ui_draw_rounded_rect(hdc, st->rc_accept, ui_sc(8, d), accent, accent);

        SelectObject(hdc, st->f_btn);
        SetTextColor(hdc, text);
        DrawTextA(hdc, "Decline", -1, &st->rc_decline, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SetTextColor(hdc, RGB(255, 255, 255));
        DrawTextA(hdc, "Accept", -1, &st->rc_accept, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

        EndPaint(hwnd, &ps);
        return 0;
    }
    case WM_MOUSEMOVE: {
        if (!st) break;
        POINT pt = {(short)LOWORD(lp), (short)HIWORD(lp)};
        int nh = PtInRect(&st->rc_accept, pt) ? 1 : (PtInRect(&st->rc_decline, pt) ? 2 : 0);
        if (nh != st->hover) {
            st->hover = nh;
            SetCursor(LoadCursorA(NULL, nh ? IDC_HAND : IDC_ARROW));
            InvalidateRect(hwnd, NULL, FALSE);
        }
        return 0;
    }
    case WM_LBUTTONUP: {
        if (!st) break;
        POINT pt = {(short)LOWORD(lp), (short)HIWORD(lp)};
        if (PtInRect(&st->rc_accept, pt)) {
            st->result = 1; st->done = 1; DestroyWindow(hwnd);
        } else if (PtInRect(&st->rc_decline, pt)) {
            st->result = 0; st->done = 1; DestroyWindow(hwnd);
        }
        return 0;
    }
    case WM_KEYDOWN:
        if (st && wp == VK_RETURN) { st->result = 1; st->done = 1; DestroyWindow(hwnd); return 0; }
        if (st && wp == VK_ESCAPE) { st->result = 0; st->done = 1; DestroyWindow(hwnd); return 0; }
        break;
    case WM_CLOSE:
        if (st) { st->result = 0; st->done = 1; }
        DestroyWindow(hwnd);
        return 0;
    }
    return DefWindowProcA(hwnd, msg, wp, lp);
}

static inline int ui_prompt_accept_card(const char *filename, const char *size_str) {
    static int registered = 0;
    HINSTANCE hinst = GetModuleHandleA(NULL);
    if (!registered) {
        WNDCLASSA wc;
        memset(&wc, 0, sizeof(wc));
        wc.lpfnWndProc = accept_card_proc;
        wc.hInstance = hinst;
        wc.lpszClassName = "CrossDropAcceptCard";
        wc.hCursor = LoadCursorA(NULL, IDC_ARROW);
        RegisterClassA(&wc);
        registered = 1;
    }

    AcceptCardState st;
    memset(&st, 0, sizeof(st));
    st.filename = filename;
    st.size_str = size_str;
    st.dark = ui_is_dark_mode();
    st.dpi = ui_dpi(NULL);
    st.f_title = ui_make_font(11, FW_SEMIBOLD, st.dpi);
    st.f_body  = ui_make_font(10, FW_SEMIBOLD, st.dpi);
    st.f_sub   = ui_make_font(9, FW_NORMAL, st.dpi);
    st.f_btn   = ui_make_font(10, FW_SEMIBOLD, st.dpi);

    int w = ui_sc(340, st.dpi);
    int h = ui_sc(176, st.dpi);
    RECT wa;
    SystemParametersInfoA(SPI_GETWORKAREA, 0, &wa, 0);
    int x = wa.right - w - ui_sc(16, st.dpi);
    int y = wa.bottom - h - ui_sc(16, st.dpi);

    HWND hwnd = CreateWindowExA(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        "CrossDropAcceptCard", "crossdrop",
        WS_POPUP, x, y, w, h, NULL, NULL, hinst, &st
    );
    ui_apply_dwm_style(hwnd, st.dark);
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);

    MSG msg;
    while (!st.done && GetMessageA(&msg, NULL, 0, 0) > 0) {
        TranslateMessage(&msg);
        DispatchMessageA(&msg);
    }

    DeleteObject(st.f_title);
    DeleteObject(st.f_body);
    DeleteObject(st.f_sub);
    DeleteObject(st.f_btn);
    return st.result;
}

/* ---------- Companion QR Window (opens on tray icon click) ---------- */

#define ID_WIN_OPEN 2001
#define ID_WIN_COPY 2002
#define ID_WIN_STARTUP 2003

typedef struct {
    const char *url;
    const char *drop_dir;
    QRCode qr;
    int dark;
    int dpi;
    HFONT f_title;
    HFONT f_sub;
    HFONT f_url;
    HFONT f_btn;
    RECT rc_open;
    RECT rc_copy;
    RECT rc_startup;
    int hover;
    void (*on_open)(void);
    void (*on_copy)(void);
} MainWinState;

static MainWinState g_win_state;
static HWND g_main_hwnd = NULL;

static LRESULT CALLBACK main_win_proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    MainWinState *st = &g_win_state;
    switch (msg) {
    case WM_PAINT: {
        PAINTSTRUCT ps;
        HDC hdc = BeginPaint(hwnd, &ps);
        RECT cr;
        GetClientRect(hwnd, &cr);
        int d = st->dpi;
        st->dark = ui_is_dark_mode();

        COLORREF bg     = st->dark ? RGB(24, 24, 27)   : RGB(248, 249, 251);
        COLORREF card   = st->dark ? RGB(34, 34, 38)   : RGB(255, 255, 255);
        COLORREF border = st->dark ? RGB(58, 58, 64)   : RGB(224, 226, 232);
        COLORREF text   = st->dark ? RGB(245, 245, 247) : RGB(24, 24, 27);
        COLORREF muted  = st->dark ? RGB(158, 158, 166) : RGB(100, 108, 120);
        COLORREF green  = RGB(34, 197, 94);
        COLORREF accent = st->hover == 2 ? RGB(37, 99, 235) : RGB(59, 130, 246);
        COLORREF sec_bg = st->dark ? (st->hover == 1 ? RGB(64, 64, 70) : RGB(48, 48, 54))
                                   : (st->hover == 1 ? RGB(228, 230, 236) : RGB(240, 242, 246));

        HBRUSH bgbr = CreateSolidBrush(bg);
        FillRect(hdc, &cr, bgbr);
        DeleteObject(bgbr);
        SetBkMode(hdc, TRANSPARENT);

        /* Header icon + title */
        HICON ico = (HICON)LoadImageA(GetModuleHandleA(NULL), MAKEINTRESOURCEA(1),
                                      IMAGE_ICON, ui_sc(32, d), ui_sc(32, d), LR_DEFAULTCOLOR);
        if (ico) {
            DrawIconEx(hdc, ui_sc(22, d), ui_sc(20, d), ico, ui_sc(32, d), ui_sc(32, d), 0, NULL, DI_NORMAL);
            DestroyIcon(ico);
        }
        SelectObject(hdc, st->f_title);
        SetTextColor(hdc, text);
        RECT rt = {ui_sc(64, d), ui_sc(18, d), cr.right - ui_sc(20, d), ui_sc(40, d)};
        DrawTextA(hdc, "crossdrop", -1, &rt, DT_SINGLELINE | DT_NOPREFIX);

        /* Status dot + subtitle */
        HBRUSH gbr = CreateSolidBrush(green);
        HGDIOBJ og = SelectObject(hdc, gbr);
        HPEN gn = CreatePen(PS_NULL, 0, 0);
        HGDIOBJ op = SelectObject(hdc, gn);
        Ellipse(hdc, ui_sc(64, d), ui_sc(43, d), ui_sc(72, d), ui_sc(51, d));
        SelectObject(hdc, og); SelectObject(hdc, op);
        DeleteObject(gbr); DeleteObject(gn);

        SelectObject(hdc, st->f_sub);
        SetTextColor(hdc, muted);
        RECT rs = {ui_sc(78, d), ui_sc(39, d), cr.right - ui_sc(20, d), ui_sc(57, d)};
        DrawTextA(hdc, "Ready on local Wi-Fi", -1, &rs, DT_SINGLELINE | DT_NOPREFIX);

        /* QR Card */
        int qr_card_w = ui_sc(230, d);
        int qr_card_x = (cr.right - qr_card_w) / 2;
        RECT qr_card = {qr_card_x, ui_sc(72, d), qr_card_x + qr_card_w, ui_sc(72, d) + qr_card_w};
        ui_draw_rounded_rect(hdc, qr_card, ui_sc(16, d), RGB(255, 255, 255), border);

        if (st->qr.size > 0) {
            int pad = ui_sc(18, d);
            int avail = qr_card_w - pad * 2;
            int cell = avail / st->qr.size;
            if (cell < 2) cell = 2;
            int total = cell * st->qr.size;
            int ox = qr_card.left + (qr_card_w - total) / 2;
            int oy = qr_card.top + (qr_card_w - total) / 2;
            HBRUSH black = CreateSolidBrush(RGB(15, 23, 42));
            for (int y = 0; y < st->qr.size; y++) {
                for (int x = 0; x < st->qr.size; x++) {
                    if (qr_get(&st->qr, x, y)) {
                        RECT m = {ox + x * cell, oy + y * cell, ox + (x + 1) * cell, oy + (y + 1) * cell};
                        FillRect(hdc, &m, black);
                    }
                }
            }
            DeleteObject(black);
        }

        /* Hint */
        SelectObject(hdc, st->f_sub);
        SetTextColor(hdc, muted);
        RECT rh = {ui_sc(20, d), qr_card.bottom + ui_sc(12, d), cr.right - ui_sc(20, d), qr_card.bottom + ui_sc(30, d)};
        DrawTextA(hdc, "Scan with iPhone Camera to connect", -1, &rh, DT_CENTER | DT_SINGLELINE | DT_NOPREFIX);

        /* URL pill */
        RECT upill = {ui_sc(22, d), rh.bottom + ui_sc(6, d), cr.right - ui_sc(22, d), rh.bottom + ui_sc(40, d)};
        ui_draw_rounded_rect(hdc, upill, ui_sc(8, d), card, border);
        SelectObject(hdc, st->f_url);
        SetTextColor(hdc, text);
        DrawTextA(hdc, st->url, -1, &upill, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);

        /* Action buttons */
        int by = upill.bottom + ui_sc(14, d);
        st->rc_open = (RECT){ui_sc(22, d), by, (cr.right / 2) - ui_sc(6, d), by + ui_sc(36, d)};
        st->rc_copy = (RECT){(cr.right / 2) + ui_sc(6, d), by, cr.right - ui_sc(22, d), by + ui_sc(36, d)};
        ui_draw_rounded_rect(hdc, st->rc_open, ui_sc(8, d), sec_bg, border);
        ui_draw_rounded_rect(hdc, st->rc_copy, ui_sc(8, d), accent, accent);

        SelectObject(hdc, st->f_btn);
        SetTextColor(hdc, text);
        DrawTextA(hdc, "Open Folder", -1, &st->rc_open, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SetTextColor(hdc, RGB(255, 255, 255));
        DrawTextA(hdc, "Copy URL", -1, &st->rc_copy, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

        /* Run on Startup toggle */
        int sy = by + ui_sc(50, d);
        st->rc_startup = (RECT){ui_sc(22, d), sy, cr.right - ui_sc(22, d), sy + ui_sc(24, d)};
        int on = startup_is_enabled();
        RECT box = {ui_sc(24, d), sy + ui_sc(3, d), ui_sc(40, d), sy + ui_sc(19, d)};
        ui_draw_rounded_rect(hdc, box, ui_sc(4, d), on ? accent : card, on ? accent : border);
        if (on) {
            HPEN cpen = CreatePen(PS_SOLID, ui_sc(2, d), RGB(255, 255, 255));
            HGDIOBJ ocp = SelectObject(hdc, cpen);
            MoveToEx(hdc, box.left + ui_sc(3, d), box.top + ui_sc(8, d), NULL);
            LineTo(hdc, box.left + ui_sc(6, d), box.top + ui_sc(12, d));
            LineTo(hdc, box.left + ui_sc(13, d), box.top + ui_sc(4, d));
            SelectObject(hdc, ocp);
            DeleteObject(cpen);
        }
        SelectObject(hdc, st->f_sub);
        SetTextColor(hdc, muted);
        RECT stxt = {ui_sc(48, d), sy, cr.right - ui_sc(22, d), sy + ui_sc(24, d)};
        DrawTextA(hdc, "Start automatically with Windows", -1, &stxt, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

        EndPaint(hwnd, &ps);
        return 0;
    }
    case WM_MOUSEMOVE: {
        POINT pt = {(short)LOWORD(lp), (short)HIWORD(lp)};
        int nh = PtInRect(&st->rc_open, pt) ? 1 : (PtInRect(&st->rc_copy, pt) ? 2 : (PtInRect(&st->rc_startup, pt) ? 3 : 0));
        if (nh != st->hover) {
            st->hover = nh;
            SetCursor(LoadCursorA(NULL, nh ? IDC_HAND : IDC_ARROW));
            InvalidateRect(hwnd, NULL, FALSE);
        }
        return 0;
    }
    case WM_LBUTTONUP: {
        POINT pt = {(short)LOWORD(lp), (short)HIWORD(lp)};
        if (PtInRect(&st->rc_open, pt) && st->on_open) st->on_open();
        else if (PtInRect(&st->rc_copy, pt) && st->on_copy) st->on_copy();
        else if (PtInRect(&st->rc_startup, pt)) {
            startup_set_enabled(!startup_is_enabled());
            InvalidateRect(hwnd, NULL, FALSE);
        }
        return 0;
    }
    case WM_CLOSE:
        ShowWindow(hwnd, SW_HIDE); /* Hide back to tray instead of quitting */
        return 0;
    }
    return DefWindowProcA(hwnd, msg, wp, lp);
}

static inline void ui_show_main_window(const char *url, const char *drop_dir,
                                       void (*on_open)(void), void (*on_copy)(void)) {
    if (g_main_hwnd && IsWindow(g_main_hwnd)) {
        ui_apply_dwm_style(g_main_hwnd, ui_is_dark_mode());
        ShowWindow(g_main_hwnd, SW_SHOW);
        SetForegroundWindow(g_main_hwnd);
        InvalidateRect(g_main_hwnd, NULL, FALSE);
        return;
    }

    HINSTANCE hinst = GetModuleHandleA(NULL);
    WNDCLASSA wc;
    memset(&wc, 0, sizeof(wc));
    wc.lpfnWndProc = main_win_proc;
    wc.hInstance = hinst;
    wc.lpszClassName = "CrossDropMainWin";
    wc.hCursor = LoadCursorA(NULL, IDC_ARROW);
    wc.hIcon = LoadIconA(hinst, MAKEINTRESOURCEA(1));
    RegisterClassA(&wc);

    memset(&g_win_state, 0, sizeof(g_win_state));
    g_win_state.url = url;
    g_win_state.drop_dir = drop_dir;
    g_win_state.on_open = on_open;
    g_win_state.on_copy = on_copy;
    g_win_state.dark = ui_is_dark_mode();
    g_win_state.dpi = ui_dpi(NULL);
    qr_encode_text(&g_win_state.qr, url);
    g_win_state.f_title = ui_make_font(14, FW_SEMIBOLD, g_win_state.dpi);
    g_win_state.f_sub   = ui_make_font(9, FW_NORMAL, g_win_state.dpi);
    g_win_state.f_url   = ui_make_font(9, FW_SEMIBOLD, g_win_state.dpi);
    g_win_state.f_btn   = ui_make_font(10, FW_SEMIBOLD, g_win_state.dpi);

    int w = ui_sc(340, g_win_state.dpi);
    int h = ui_sc(490, g_win_state.dpi);
    RECT wa;
    SystemParametersInfoA(SPI_GETWORKAREA, 0, &wa, 0);
    int x = wa.right - w - ui_sc(20, g_win_state.dpi);
    int y = wa.bottom - h - ui_sc(20, g_win_state.dpi);

    g_main_hwnd = CreateWindowExA(
        0, "CrossDropMainWin", "crossdrop",
        WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
        x, y, w, h, NULL, NULL, hinst, NULL
    );
    ui_apply_dwm_style(g_main_hwnd, g_win_state.dark);
    ShowWindow(g_main_hwnd, SW_SHOW);
    SetForegroundWindow(g_main_hwnd);
}

#endif
