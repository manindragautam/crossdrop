//! Minimal Win32 / DWM / uxtheme / Registry / Shell / COM bindings for crossdrop.

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::{c_char, c_int, c_uint, c_void, CString};
use std::path::Path;
use std::ptr;

pub type BOOL = i32;
pub type BYTE = u8;
pub type WORD = u16;
pub type DWORD = u32;
pub type UINT = u32;
pub type LONG = i32;
pub type LRESULT = isize;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type HWND = *mut c_void;
pub type HINSTANCE = *mut c_void;
pub type HMODULE = *mut c_void;
pub type HDC = *mut c_void;
pub type HICON = *mut c_void;
pub type HCURSOR = *mut c_void;
pub type HBRUSH = *mut c_void;
pub type HPEN = *mut c_void;
pub type HFONT = *mut c_void;
pub type HMENU = *mut c_void;
pub type HGDIOBJ = *mut c_void;
pub type HANDLE = *mut c_void;
pub type HKEY = *mut c_void;
pub type HGLOBAL = *mut c_void;
pub type COLORREF = u32;
pub type HRESULT = i32;
pub type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct POINT {
    pub x: LONG,
    pub y: LONG,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RECT {
    pub left: LONG,
    pub top: LONG,
    pub right: LONG,
    pub bottom: LONG,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: UINT,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: DWORD,
    pub pt: POINT,
    pub lPrivate: DWORD,
}

#[repr(C)]
pub struct WNDCLASSA {
    pub style: UINT,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: c_int,
    pub cbWndExtra: c_int,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: *const c_char,
    pub lpszClassName: *const c_char,
}

#[repr(C)]
pub struct PAINTSTRUCT {
    pub hdc: HDC,
    pub fErase: BOOL,
    pub rcPaint: RECT,
    pub fRestore: BOOL,
    pub fIncUpdate: BOOL,
    pub rgbReserved: [BYTE; 32],
}

#[repr(C)]
pub struct CREATESTRUCTA {
    pub lpCreateParams: *mut c_void,
    pub hInstance: HINSTANCE,
    pub hMenu: HMENU,
    pub hwndParent: HWND,
    pub cy: c_int,
    pub cx: c_int,
    pub y: c_int,
    pub x: c_int,
    pub style: LONG,
    pub lpszName: *const c_char,
    pub lpszClass: *const c_char,
    pub dwExStyle: DWORD,
}

#[repr(C)]
pub struct GUID {
    pub Data1: u32,
    pub Data2: u16,
    pub Data3: u16,
    pub Data4: [u8; 8],
}

#[repr(C)]
pub struct NOTIFYICONDATAA {
    pub cbSize: DWORD,
    pub hWnd: HWND,
    pub uID: UINT,
    pub uFlags: UINT,
    pub uCallbackMessage: UINT,
    pub hIcon: HICON,
    pub szTip: [u8; 128],
    pub dwState: DWORD,
    pub dwStateMask: DWORD,
    pub szInfo: [u8; 256],
    pub uTimeoutOrVersion: UINT,
    pub szInfoTitle: [u8; 64],
    pub dwInfoFlags: DWORD,
    pub guidItem: GUID,
    pub hBalloonIcon: HICON,
}

impl Default for NOTIFYICONDATAA {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}

#[repr(C)]
pub struct SHELLEXECUTEINFOA {
    pub cbSize: DWORD,
    pub fMask: DWORD,
    pub hwnd: HWND,
    pub lpVerb: *const c_char,
    pub lpFile: *const c_char,
    pub lpParameters: *const c_char,
    pub lpDirectory: *const c_char,
    pub nShow: c_int,
    pub hInstApp: HINSTANCE,
    pub lpIDList: *mut c_void,
    pub lpClass: *const c_char,
    pub hkeyClass: HKEY,
    pub dwHotKey: DWORD,
    pub hIconOrMonitor: HANDLE,
    pub hProcess: HANDLE,
}

pub const WM_DESTROY: UINT = 0x0002;
pub const WM_CLOSE: UINT = 0x0010;
pub const WM_PAINT: UINT = 0x000F;
pub const WM_NCCREATE: UINT = 0x0081;
pub const WM_KEYDOWN: UINT = 0x0100;
pub const WM_MOUSEMOVE: UINT = 0x0200;
pub const WM_LBUTTONUP: UINT = 0x0202;
pub const WM_LBUTTONDBLCLK: UINT = 0x0203;
pub const WM_RBUTTONUP: UINT = 0x0205;
pub const WM_CONTEXTMENU: UINT = 0x007B;
pub const WM_APP: UINT = 0x8000;
pub const WM_TRAYICON: UINT = WM_APP + 1;
pub const WM_COPYDATA: UINT = 0x004A;
pub const WM_DROPFILES: UINT = 0x0233;
pub const NIN_BALLOONUSERCLICK: UINT = 0x0405;
pub const COPYDATA_SHARE_FILE: usize = 0x4344_5348; // "CDSH"

#[repr(C)]
pub struct COPYDATASTRUCT {
    pub dwData: usize,
    pub cbData: DWORD,
    pub lpData: *mut c_void,
}

pub const WS_OVERLAPPED: DWORD = 0x0000_0000;
pub const WS_CAPTION: DWORD = 0x00C0_0000;
pub const WS_SYSMENU: DWORD = 0x0008_0000;
pub const WS_POPUP: DWORD = 0x8000_0000;
pub const WS_EX_TOPMOST: DWORD = 0x0000_0008;
pub const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;

pub const SW_HIDE: c_int = 0;
pub const SW_SHOWNORMAL: c_int = 1;
pub const SW_SHOW: c_int = 5;

pub const MF_STRING: UINT = 0x0000;
pub const MF_CHECKED: UINT = 0x0008;
pub const MF_UNCHECKED: UINT = 0x0000;
pub const MF_SEPARATOR: UINT = 0x0800;
pub const TPM_RETURNCMD: UINT = 0x0100;
pub const TPM_NONOTIFY: UINT = 0x0080;

pub const NIM_ADD: DWORD = 0x0000_0000;
pub const NIM_MODIFY: DWORD = 0x0000_0001;
pub const NIM_DELETE: DWORD = 0x0000_0002;
pub const NIF_MESSAGE: UINT = 0x0001;
pub const NIF_ICON: UINT = 0x0002;
pub const NIF_TIP: UINT = 0x0004;
pub const NIF_INFO: UINT = 0x0010;
pub const NIIF_USER: DWORD = 0x0004;
pub const NIIF_LARGE_ICON: DWORD = 0x0020;

pub const IMAGE_ICON: UINT = 1;
pub const LR_DEFAULTCOLOR: UINT = 0x0000;
pub const DI_NORMAL: UINT = 0x0003;
pub const TRANSPARENT: c_int = 1;
pub const PS_SOLID: c_int = 0;
pub const PS_NULL: c_int = 5;
pub const NULL_BRUSH: c_int = 5;

pub const FW_NORMAL: c_int = 400;
pub const FW_SEMIBOLD: c_int = 600;
pub const DEFAULT_CHARSET: DWORD = 1;
pub const OUT_OUTLINE_PRECIS: DWORD = 8;
pub const CLIP_DEFAULT_PRECIS: DWORD = 0;
pub const CLEARTYPE_QUALITY: DWORD = 5;
pub const VARIABLE_PITCH: DWORD = 2;

pub const DT_LEFT: UINT = 0x0000;
pub const DT_CENTER: UINT = 0x0001;
pub const DT_VCENTER: UINT = 0x0004;
pub const DT_SINGLELINE: UINT = 0x0020;
pub const DT_NOPREFIX: UINT = 0x0800;
pub const DT_END_ELLIPSIS: UINT = 0x8000;

pub const SPI_GETWORKAREA: UINT = 0x0030;
pub const LOGPIXELSY: c_int = 90;
pub const GWLP_USERDATA: c_int = -21;
pub const VK_RETURN: WPARAM = 0x0D;
pub const VK_ESCAPE: WPARAM = 0x1B;

pub const IDC_ARROW: *const c_char = 32512usize as *const c_char;
pub const IDC_HAND: *const c_char = 32649usize as *const c_char;
pub const IDI_APPLICATION: *const c_char = 32512usize as *const c_char;

pub const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
pub const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
pub const DWMWCP_ROUND: c_int = 2;

pub const HKEY_CURRENT_USER: HKEY = 0x8000_0001usize as HKEY;
pub const RRF_RT_REG_DWORD: DWORD = 0x0000_0010;
pub const RRF_RT_REG_SZ: DWORD = 0x0000_0002;
pub const KEY_SET_VALUE: DWORD = 0x0002;
pub const REG_SZ: DWORD = 1;
pub const ERROR_SUCCESS: LONG = 0;
pub const ERROR_ALREADY_EXISTS: DWORD = 183;

pub const CF_TEXT: UINT = 1;
pub const GMEM_MOVEABLE: UINT = 0x0002;
pub const SEE_MASK_NOCLOSEPROCESS: DWORD = 0x0000_0040;
pub const MB_OK: UINT = 0;
pub const MB_YESNO: UINT = 0x04;
pub const MB_ICONERROR: UINT = 0x10;
pub const MB_ICONQUESTION: UINT = 0x20;
pub const IDYES: c_int = 6;
pub const CSIDL_PROGRAMS: c_int = 0x0002;
pub const CSIDL_SENDTO: c_int = 0x0009;
pub const COINIT_APARTMENTTHREADED: DWORD = 0x2;
pub const CLSCTX_INPROC_SERVER: DWORD = 0x1;

#[inline]
pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

#[inline]
pub const fn make_int_resource(id: u16) -> *const c_char {
    id as usize as *const c_char
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleA(lpModuleName: *const c_char) -> HMODULE;
    pub fn GetModuleFileNameA(hModule: HMODULE, lpFilename: *mut c_char, nSize: DWORD) -> DWORD;
    pub fn CreateMutexA(
        lpMutexAttributes: *mut c_void,
        bInitialOwner: BOOL,
        lpName: *const c_char,
    ) -> HANDLE;
    pub fn GetLastError() -> DWORD;
    pub fn CloseHandle(hObject: HANDLE) -> BOOL;
    pub fn WaitForSingleObject(hHandle: HANDLE, dwMilliseconds: DWORD) -> DWORD;
    pub fn MulDiv(nNumber: c_int, nNumerator: c_int, nDenominator: c_int) -> c_int;
    pub fn LoadLibraryA(lpLibFileName: *const c_char) -> HMODULE;
    pub fn GetProcAddress(hModule: HMODULE, lpProcName: *const c_char) -> *mut c_void;
    pub fn GlobalAlloc(uFlags: UINT, dwBytes: usize) -> HGLOBAL;
    pub fn GlobalLock(hMem: HGLOBAL) -> *mut c_void;
    pub fn GlobalUnlock(hMem: HGLOBAL) -> BOOL;
    pub fn MultiByteToWideChar(
        CodePage: UINT,
        dwFlags: DWORD,
        lpMultiByteStr: *const c_char,
        cbMultiByte: c_int,
        lpWideCharStr: *mut u16,
        cchWideChar: c_int,
    ) -> c_int;
}

#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassA(lpWndClass: *const WNDCLASSA) -> u16;
    pub fn CreateWindowExA(
        dwExStyle: DWORD,
        lpClassName: *const c_char,
        lpWindowName: *const c_char,
        dwStyle: DWORD,
        X: c_int,
        Y: c_int,
        nWidth: c_int,
        nHeight: c_int,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *mut c_void,
    ) -> HWND;
    pub fn DestroyWindow(hWnd: HWND) -> BOOL;
    pub fn FindWindowA(lpClassName: *const c_char, lpWindowName: *const c_char) -> HWND;
    pub fn SendMessageA(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub fn IsWindow(hWnd: HWND) -> BOOL;
    pub fn ShowWindow(hWnd: HWND, nCmdShow: c_int) -> BOOL;
    pub fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    pub fn DefWindowProcA(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub fn GetMessageA(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    pub fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    pub fn DispatchMessageA(lpMsg: *const MSG) -> LRESULT;
    pub fn PostQuitMessage(nExitCode: c_int);
    pub fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    pub fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    pub fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    pub fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    pub fn FillRect(hDC: HDC, lprc: *const RECT, hbr: HBRUSH) -> c_int;
    pub fn DrawTextA(hDC: HDC, lpchText: *const c_char, cchText: c_int, lprc: *mut RECT, format: UINT) -> c_int;
    pub fn DrawTextW(hDC: HDC, lpchText: *const u16, cchText: c_int, lprc: *mut RECT, format: UINT) -> c_int;
    pub fn LoadIconA(hInstance: HINSTANCE, lpIconName: *const c_char) -> HICON;
    pub fn LoadImageA(
        hInst: HINSTANCE,
        name: *const c_char,
        img_type: UINT,
        cx: c_int,
        cy: c_int,
        fuLoad: UINT,
    ) -> HANDLE;
    pub fn DestroyIcon(hIcon: HICON) -> BOOL;
    pub fn DrawIconEx(
        hdc: HDC,
        xLeft: c_int,
        yTop: c_int,
        hIcon: HICON,
        cxWidth: c_int,
        cyWidth: c_int,
        istepIfAniCur: UINT,
        hbrFlickerFreeDraw: HBRUSH,
        diFlags: UINT,
    ) -> BOOL;
    pub fn LoadCursorA(hInstance: HINSTANCE, lpCursorName: *const c_char) -> HCURSOR;
    pub fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    pub fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    pub fn PtInRect(lprc: *const RECT, pt: POINT) -> BOOL;
    pub fn GetDC(hWnd: HWND) -> HDC;
    pub fn ReleaseDC(hWnd: HWND, hDC: HDC) -> c_int;
    pub fn SystemParametersInfoA(uiAction: UINT, uiParam: UINT, pvParam: *mut c_void, fWinIni: UINT) -> BOOL;
    pub fn GetWindowLongPtrA(hWnd: HWND, nIndex: c_int) -> isize;
    pub fn SetWindowLongPtrA(hWnd: HWND, nIndex: c_int, dwNewLong: isize) -> isize;
    pub fn CreatePopupMenu() -> HMENU;
    pub fn AppendMenuA(hMenu: HMENU, uFlags: UINT, uIDNewItem: usize, lpNewItem: *const c_char) -> BOOL;
    pub fn TrackPopupMenu(
        hMenu: HMENU,
        uFlags: UINT,
        x: c_int,
        y: c_int,
        nReserved: c_int,
        hWnd: HWND,
        prcRect: *const RECT,
    ) -> BOOL;
    pub fn DestroyMenu(hMenu: HMENU) -> BOOL;
    pub fn OpenClipboard(hWndNewOwner: HWND) -> BOOL;
    pub fn EmptyClipboard() -> BOOL;
    pub fn SetClipboardData(uFormat: UINT, hMem: HGLOBAL) -> HANDLE;
    pub fn CloseClipboard() -> BOOL;
    pub fn MessageBoxA(hWnd: HWND, lpText: *const c_char, lpCaption: *const c_char, uType: UINT) -> c_int;
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    pub fn CreatePen(iStyle: c_int, cWidth: c_int, color: COLORREF) -> HPEN;
    pub fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    pub fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    pub fn GetStockObject(i: c_int) -> HGDIOBJ;
    pub fn SetBkMode(hdc: HDC, mode: c_int) -> c_int;
    pub fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    pub fn RoundRect(
        hdc: HDC,
        left: c_int,
        top: c_int,
        right: c_int,
        bottom: c_int,
        width: c_int,
        height: c_int,
    ) -> BOOL;
    pub fn Rectangle(hdc: HDC, left: c_int, top: c_int, right: c_int, bottom: c_int) -> BOOL;
    pub fn Ellipse(hdc: HDC, left: c_int, top: c_int, right: c_int, bottom: c_int) -> BOOL;
    pub fn MoveToEx(hdc: HDC, x: c_int, y: c_int, lppt: *mut POINT) -> BOOL;
    pub fn LineTo(hdc: HDC, x: c_int, y: c_int) -> BOOL;
    pub fn GetDeviceCaps(hdc: HDC, index: c_int) -> c_int;
    pub fn CreateFontA(
        cHeight: c_int,
        cWidth: c_int,
        cEscapement: c_int,
        cOrientation: c_int,
        cWeight: c_int,
        bItalic: DWORD,
        bUnderline: DWORD,
        bStrikeOut: DWORD,
        iCharSet: DWORD,
        iOutPrecision: DWORD,
        iClipPrecision: DWORD,
        iQuality: DWORD,
        iPitchAndFamily: DWORD,
        pszFaceName: *const c_char,
    ) -> HFONT;
}

#[link(name = "shell32")]
extern "system" {
    pub fn Shell_NotifyIconA(dwMessage: DWORD, lpData: *mut NOTIFYICONDATAA) -> BOOL;
    pub fn ShellExecuteA(
        hwnd: HWND,
        lpOperation: *const c_char,
        lpFile: *const c_char,
        lpParameters: *const c_char,
        lpDirectory: *const c_char,
        nShowCmd: c_int,
    ) -> HINSTANCE;
    pub fn ShellExecuteExA(pExecInfo: *mut SHELLEXECUTEINFOA) -> BOOL;
    pub fn SHGetFolderPathA(
        hwnd: HWND,
        csidl: c_int,
        hToken: HANDLE,
        dwFlags: DWORD,
        pszPath: *mut c_char,
    ) -> HRESULT;
    pub fn DragAcceptFiles(hWnd: HWND, fAccept: BOOL);
    pub fn DragQueryFileW(hDrop: HANDLE, iFile: UINT, lpszFile: *mut u16, cch: UINT) -> UINT;
    pub fn DragFinish(hDrop: HANDLE);
}

#[link(name = "dwmapi")]
extern "system" {
    pub fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: *const c_void,
        cbAttribute: DWORD,
    ) -> HRESULT;
}

#[link(name = "advapi32")]
extern "system" {
    pub fn RegGetValueA(
        hkey: HKEY,
        lpSubKey: *const c_char,
        lpValue: *const c_char,
        dwFlags: DWORD,
        pdwType: *mut DWORD,
        pvData: *mut c_void,
        pcbData: *mut DWORD,
    ) -> LONG;
    pub fn RegOpenKeyExA(
        hKey: HKEY,
        lpSubKey: *const c_char,
        ulOptions: DWORD,
        samDesired: DWORD,
        phkResult: *mut HKEY,
    ) -> LONG;
    pub fn RegSetValueExA(
        hKey: HKEY,
        lpValueName: *const c_char,
        Reserved: DWORD,
        dwType: DWORD,
        lpData: *const BYTE,
        cbData: DWORD,
    ) -> LONG;
    pub fn RegDeleteValueA(hKey: HKEY, lpValueName: *const c_char) -> LONG;
    pub fn RegCloseKey(hKey: HKEY) -> LONG;
}

#[link(name = "ole32")]
extern "system" {
    pub fn CoInitializeEx(pvReserved: *mut c_void, dwCoInit: DWORD) -> HRESULT;
    pub fn CoUninitialize();
    pub fn CoCreateInstance(
        rclsid: *const GUID,
        pUnkOuter: *mut c_void,
        dwClsContext: DWORD,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> HRESULT;
}

pub fn copy_c_bytes(dst: &mut [u8], s: &str) {
    let bytes = s.as_bytes();
    let n = bytes.len().min(dst.len().saturating_sub(1));
    dst[..n].copy_from_slice(&bytes[..n]);
    dst[n] = 0;
}

pub fn current_exe_path() -> String {
    let mut buf = [0u8; 520];
    let len = unsafe { GetModuleFileNameA(ptr::null_mut(), buf.as_mut_ptr() as *mut c_char, buf.len() as DWORD) };
    String::from_utf8_lossy(&buf[..len as usize]).into_owned()
}

pub fn is_dark_mode() -> bool {
    let mut val: DWORD = 0;
    let mut sz: DWORD = core::mem::size_of::<DWORD>() as DWORD;
    let sub = c"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
    let key = c"AppsUseLightTheme";
    let res = unsafe {
        RegGetValueA(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            key.as_ptr(),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            (&mut val as *mut DWORD).cast(),
            &mut sz,
        )
    };
    if res == ERROR_SUCCESS {
        val == 0
    } else {
        true
    }
}

pub fn enable_dark_menus() {
    unsafe {
        let ux = LoadLibraryA(c"uxtheme.dll".as_ptr());
        if ux.is_null() {
            return;
        }
        let set_mode = GetProcAddress(ux, make_int_resource(135));
        let flush = GetProcAddress(ux, make_int_resource(136));
        if !set_mode.is_null() {
            let f: extern "system" fn(c_int) -> c_int = core::mem::transmute(set_mode);
            f(1); // AllowDark
        }
        if !flush.is_null() {
            let f: extern "system" fn() = core::mem::transmute(flush);
            f();
        }
    }
}

pub fn apply_dwm_style(hwnd: HWND, dark: bool) {
    let dm: BOOL = if dark { 1 } else { 0 };
    let corner: c_int = DWMWCP_ROUND;
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dm as *const BOOL).cast(),
            core::mem::size_of::<BOOL>() as DWORD,
        );
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner as *const c_int).cast(),
            core::mem::size_of::<c_int>() as DWORD,
        );
    }
}

pub fn get_dpi(hwnd: HWND) -> c_int {
    unsafe {
        let user32 = GetModuleHandleA(c"user32.dll".as_ptr());
        if !user32.is_null() {
            let proc = GetProcAddress(user32, c"GetDpiForWindow".as_ptr());
            if !proc.is_null() && !hwnd.is_null() {
                let f: extern "system" fn(HWND) -> c_uint = core::mem::transmute(proc);
                return f(hwnd) as c_int;
            }
        }
        let dc = GetDC(hwnd);
        let d = if !dc.is_null() { GetDeviceCaps(dc, LOGPIXELSY) } else { 96 };
        if !dc.is_null() {
            ReleaseDC(hwnd, dc);
        }
        d
    }
}

#[inline]
pub fn scale_px(v: c_int, dpi: c_int) -> c_int {
    unsafe { MulDiv(v, dpi, 96) }
}

pub fn make_font(pt: c_int, weight: c_int, dpi: c_int) -> HFONT {
    unsafe {
        let h = -MulDiv(pt, dpi, 72);
        CreateFontA(
            h,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_OUTLINE_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            VARIABLE_PITCH,
            c"Segoe UI".as_ptr(),
        )
    }
}

pub fn startup_is_enabled() -> bool {
    let mut buf = [0u8; 520];
    let mut sz: DWORD = buf.len() as DWORD;
    unsafe {
        RegGetValueA(
            HKEY_CURRENT_USER,
            c"Software\\Microsoft\\Windows\\CurrentVersion\\Run".as_ptr(),
            c"crossdrop".as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut sz,
        ) == ERROR_SUCCESS
    }
}

pub fn startup_set_enabled(enable: bool) {
    let mut key: HKEY = ptr::null_mut();
    unsafe {
        if RegOpenKeyExA(
            HKEY_CURRENT_USER,
            c"Software\\Microsoft\\Windows\\CurrentVersion\\Run".as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut key,
        ) != ERROR_SUCCESS
        {
            return;
        }
        if enable {
            let val = format!("\"{}\"\0", current_exe_path());
            RegSetValueExA(
                key,
                c"crossdrop".as_ptr(),
                0,
                REG_SZ,
                val.as_ptr(),
                val.len() as DWORD,
            );
        } else {
            RegDeleteValueA(key, c"crossdrop".as_ptr());
        }
        RegCloseKey(key);
    }
}

pub fn copy_to_clipboard(hwnd: HWND, text: &str) {
    let Ok(cstr) = CString::new(text) else { return };
    let bytes = cstr.as_bytes_with_nul();
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return;
        }
        EmptyClipboard();
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        if !mem.is_null() {
            let dst = GlobalLock(mem) as *mut u8;
            if !dst.is_null() {
                ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
                GlobalUnlock(mem);
                SetClipboardData(CF_TEXT, mem);
            }
        }
        CloseClipboard();
    }
}

pub fn open_path(path: &Path) {
    if let Ok(c) = CString::new(path.to_string_lossy().as_bytes()) {
        unsafe {
            ShellExecuteA(ptr::null_mut(), c"open".as_ptr(), c.as_ptr(), ptr::null(), ptr::null(), SW_SHOWNORMAL);
        }
    }
}

pub fn open_folder(path: &Path) {
    open_path(path);
}

pub fn show_error_box(msg: &str) {
    if let Ok(c) = CString::new(msg) {
        unsafe {
            MessageBoxA(ptr::null_mut(), c.as_ptr(), c"crossdrop".as_ptr(), MB_OK | MB_ICONERROR);
        }
    }
}

pub fn ask_yes_no(title: &str, msg: &str) -> bool {
    let (Ok(ct), Ok(cm)) = (CString::new(title), CString::new(msg)) else {
        return false;
    };
    unsafe { MessageBoxA(ptr::null_mut(), cm.as_ptr(), ct.as_ptr(), MB_YESNO | MB_ICONQUESTION) == IDYES }
}

fn allow_public_file_path() -> std::path::PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    base.join("crossdrop").join("allow_public.txt")
}

pub fn load_allow_public() -> bool {
    std::fs::read_to_string(allow_public_file_path())
        .map(|s| s.trim() == "1")
        .unwrap_or(false)
}

pub fn save_allow_public(allow: bool) {
    let path = allow_public_file_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, if allow { "1" } else { "0" });
}

pub fn ensure_firewall_rule(port: u16, allow_public: bool, force_update: bool) {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    if !force_update {
        let has_block = Command::new("netsh")
            .args(["advfirewall", "firewall", "show", "rule", "name=crossdrop.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        let has_allow = Command::new("netsh")
            .args(["advfirewall", "firewall", "show", "rule", "name=crossdrop"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());

        if !has_block && has_allow {
            return;
        }
    }

    let profile = if allow_public { "private,public" } else { "private" };
    let params = format!(
        "/c netsh advfirewall firewall delete rule name=\"crossdrop.exe\" & \
         netsh advfirewall firewall delete rule name=\"crossdrop\" & \
         netsh advfirewall firewall add rule name=\"crossdrop\" dir=in action=allow \
         protocol=TCP localport={port} profile={profile}"
    );
    let Ok(cparams) = CString::new(params) else { return };
    let mut sei = SHELLEXECUTEINFOA {
        cbSize: core::mem::size_of::<SHELLEXECUTEINFOA>() as DWORD,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        hwnd: ptr::null_mut(),
        lpVerb: c"runas".as_ptr(),
        lpFile: c"cmd.exe".as_ptr(),
        lpParameters: cparams.as_ptr(),
        lpDirectory: ptr::null(),
        nShow: SW_HIDE,
        hInstApp: ptr::null_mut(),
        lpIDList: ptr::null_mut(),
        lpClass: ptr::null(),
        hkeyClass: ptr::null_mut(),
        dwHotKey: 0,
        hIconOrMonitor: ptr::null_mut(),
        hProcess: ptr::null_mut(),
    };
    unsafe {
        if ShellExecuteExA(&mut sei) != 0 && !sei.hProcess.is_null() {
            WaitForSingleObject(sei.hProcess, 15_000);
            CloseHandle(sei.hProcess);
        }
    }
}

/// Returns true if the active network connection appears to be marked as Public.
pub fn is_public_network() -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let Ok(out) = std::process::Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "(Get-NetConnectionProfile | Where-Object {$_.IPv4Connectivity -eq 'Internet'} | Select-Object -First 1).NetworkCategory",
        ])
        .output()
    else {
        return false;
    };
    let s = String::from_utf8_lossy(&out.stdout);
    s.trim().eq_ignore_ascii_case("Public")
}

fn create_shortcut_in_csidl(csidl: c_int, filename: &str, description: &str) {
    const CLSID_SHELL_LINK: GUID = GUID {
        Data1: 0x0002_1401,
        Data2: 0x0000,
        Data3: 0x0000,
        Data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const IID_ISHELL_LINK_A: GUID = GUID {
        Data1: 0x0002_14EE,
        Data2: 0x0000,
        Data3: 0x0000,
        Data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const IID_IPERSIST_FILE: GUID = GUID {
        Data1: 0x0000_010B,
        Data2: 0x0000,
        Data3: 0x0000,
        Data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };

    #[repr(C)]
    struct IShellLinkAVtbl {
        QueryInterface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        AddRef: unsafe extern "system" fn(*mut c_void) -> u32,
        Release: unsafe extern "system" fn(*mut c_void) -> u32,
        _pad: [usize; 4],
        SetDescription: unsafe extern "system" fn(*mut c_void, *const c_char) -> HRESULT,
        _pad2: [usize; 1],
        SetWorkingDirectory: unsafe extern "system" fn(*mut c_void, *const c_char) -> HRESULT,
        _pad3: [usize; 7],
        SetIconLocation: unsafe extern "system" fn(*mut c_void, *const c_char, c_int) -> HRESULT,
        _pad4: [usize; 2],
        SetPath: unsafe extern "system" fn(*mut c_void, *const c_char) -> HRESULT,
    }

    #[repr(C)]
    struct IPersistFileVtbl {
        QueryInterface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        AddRef: unsafe extern "system" fn(*mut c_void) -> u32,
        Release: unsafe extern "system" fn(*mut c_void) -> u32,
        _pad: [usize; 3],
        Save: unsafe extern "system" fn(*mut c_void, *const u16, BOOL) -> HRESULT,
    }

    let mut folder_buf = [0u8; 260];
    unsafe {
        if SHGetFolderPathA(ptr::null_mut(), csidl, ptr::null_mut(), 0, folder_buf.as_mut_ptr() as *mut c_char) < 0 {
            return;
        }
    }
    let nul = folder_buf.iter().position(|&b| b == 0).unwrap_or(0);
    let folder = String::from_utf8_lossy(&folder_buf[..nul]);
    let lnk_path = format!("{folder}\\{filename}");
    let exe_path = current_exe_path();
    let work_dir = Path::new(&exe_path)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| ".".to_string());

    let (Ok(cexe), Ok(cwork), Ok(cdesc)) = (
        CString::new(exe_path.as_str()),
        CString::new(work_dir.as_str()),
        CString::new(description),
    ) else {
        return;
    };
    let wlnk: Vec<u16> = lnk_path.encode_utf16().chain(core::iter::once(0)).collect();

    unsafe {
        if CoInitializeEx(ptr::null_mut(), COINIT_APARTMENTTHREADED) < 0 {
            return;
        }
        let mut sl: *mut c_void = ptr::null_mut();
        if CoCreateInstance(&CLSID_SHELL_LINK, ptr::null_mut(), CLSCTX_INPROC_SERVER, &IID_ISHELL_LINK_A, &mut sl) >= 0 && !sl.is_null() {
            let vtbl = &*(*(sl as *const *const IShellLinkAVtbl));
            (vtbl.SetPath)(sl, cexe.as_ptr());
            (vtbl.SetWorkingDirectory)(sl, cwork.as_ptr());
            (vtbl.SetIconLocation)(sl, cexe.as_ptr(), 0);
            (vtbl.SetDescription)(sl, cdesc.as_ptr());

            let mut pf: *mut c_void = ptr::null_mut();
            if (vtbl.QueryInterface)(sl, &IID_IPERSIST_FILE, &mut pf) >= 0 && !pf.is_null() {
                let pf_vtbl = &*(*(pf as *const *const IPersistFileVtbl));
                (pf_vtbl.Save)(pf, wlnk.as_ptr(), 1);
                (pf_vtbl.Release)(pf);
            }
            (vtbl.Release)(sl);
        }
        CoUninitialize();
    }
}

/// Creates a Start Menu shortcut `%APPDATA%\Microsoft\Windows\Start Menu\Programs\crossdrop.lnk` via COM.
pub fn ensure_start_menu_shortcut() {
    create_shortcut_in_csidl(CSIDL_PROGRAMS, "crossdrop.lnk", "crossdrop - Secure LAN File Drop");
}

/// Creates a Windows Explorer "Send to -> crossdrop" shortcut via COM.
pub fn ensure_sendto_shortcut() {
    create_shortcut_in_csidl(CSIDL_SENDTO, "crossdrop.lnk", "Send file to phone via crossdrop");
}

/// Sends file paths to an already-running crossdrop tray instance via WM_COPYDATA.
pub fn forward_files_to_running_instance(files: &[String]) -> bool {
    let hwnd = unsafe { FindWindowA(c"CrossDropTrayClass".as_ptr(), c"crossdrop".as_ptr()) };
    if hwnd.is_null() {
        return false;
    }
    for f in files {
        let bytes = f.as_bytes();
        if bytes.is_empty() {
            continue;
        }
        let cds = COPYDATASTRUCT {
            dwData: COPYDATA_SHARE_FILE,
            cbData: bytes.len() as DWORD,
            lpData: bytes.as_ptr() as *mut c_void,
        };
        unsafe {
            SendMessageA(hwnd, WM_COPYDATA, 0, (&cds as *const COPYDATASTRUCT) as LPARAM);
        }
    }
    true
}

pub fn acquire_single_instance_mutex() -> Option<HANDLE> {
    unsafe {
        let h = CreateMutexA(ptr::null_mut(), 1, c"Local\\CrossDropSingleInstance".as_ptr());
        if !h.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(h);
            return None;
        }
        Some(h)
    }
}

pub fn get_lowercase_hostname() -> String {
    if let Ok(h) = std::env::var("COMPUTERNAME") {
        let clean = h.trim().to_ascii_lowercase();
        if !clean.is_empty() {
            return clean;
        }
    }
    "localhost".to_string()
}
