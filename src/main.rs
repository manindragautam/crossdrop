//! crossdrop — Memory-safe native Windows 11 tray app for iPhone <-> PC Wi-Fi file transfers.

#![windows_subsystem = "windows"]

mod qrcode;
mod security;
mod server;
mod ui;
mod win;

use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex, RwLock};
use std::thread;

use security::{generate_token, load_or_create_token, save_token, RateLimiter};
use server::{run_server, ServerState};
use ui::{show_main_window, update_main_window_url, MainWinCallbacks};
use win::*;

const DEFAULT_PORT: u16 = 8770;
const ID_TRAY_SHOW: usize = 1000;
const ID_TRAY_OPEN: usize = 1001;
const ID_TRAY_COPY_URL: usize = 1002;
const ID_TRAY_REGEN: usize = 1003;
const ID_TRAY_PUBLIC: usize = 1004;
const ID_TRAY_EXIT: usize = 1005;

struct AppGlobals {
    hostname: String,
    port: u16,
    drop_dir: PathBuf,
    allow_public: bool,
    last_received: Option<PathBuf>,
    hwnd: HWND,
    nid: NOTIFYICONDATAA,
    tray_ready: bool,
    server: Option<Arc<ServerState>>,
}

static mut APP: Option<AppGlobals> = None;

fn current_pairing_url() -> String {
    unsafe {
        let Some(app) = (*ptr::addr_of!(APP)).as_ref() else {
            return String::new();
        };
        let tok = app
            .server
            .as_ref()
            .map(|s| s.current_token())
            .unwrap_or_default();
        format!("http://{}.local:{}/?k={}", app.hostname, app.port, tok)
    }
}

fn show_notification(title: &str, message: &str) {
    unsafe {
        let Some(app) = (*ptr::addr_of_mut!(APP)).as_mut() else { return };
        if !app.tray_ready {
            return;
        }
        app.nid.uFlags = NIF_INFO;
        app.nid.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
        if app.nid.hBalloonIcon.is_null() {
            app.nid.hBalloonIcon = LoadImageA(
                GetModuleHandleA(ptr::null()),
                make_int_resource(1),
                IMAGE_ICON,
                48,
                48,
                LR_DEFAULTCOLOR,
            );
        }
        copy_c_bytes(&mut app.nid.szInfoTitle, title);
        copy_c_bytes(&mut app.nid.szInfo, message);
        Shell_NotifyIconA(NIM_MODIFY, &mut app.nid);
    }
}

fn on_file_received(path: &std::path::Path) {
    unsafe {
        if let Some(app) = (*ptr::addr_of_mut!(APP)).as_mut() {
            app.last_received = Some(path.to_path_buf());
        }
    }
}

fn is_media_file(path: &std::path::Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "heif" | "bmp" | "mp4" | "mov" | "m4v" | "mkv" | "webm"
    )
}

fn on_toast_clicked() {
    unsafe {
        let Some(app) = (*ptr::addr_of!(APP)).as_ref() else { return };
        if let Some(file) = &app.last_received {
            if file.is_file() && is_media_file(file) {
                open_path(file);
                return;
            }
        }
        open_folder(&app.drop_dir);
    }
}

fn on_open_cb() {
    unsafe {
        if let Some(app) = (*ptr::addr_of!(APP)).as_ref() {
            open_folder(&app.drop_dir);
        }
    }
}

fn on_copy_cb() {
    let url = current_pairing_url();
    unsafe {
        let hwnd = (*ptr::addr_of!(APP)).as_ref().map(|a| a.hwnd).unwrap_or(ptr::null_mut());
        copy_to_clipboard(hwnd, &url);
    }
    show_notification("crossdrop", "Pairing URL copied to clipboard");
}

fn on_regen_cb() {
    let new_tok = generate_token();
    save_token(&new_tok);
    unsafe {
        if let Some(app) = (*ptr::addr_of!(APP)).as_ref() {
            if let Some(srv) = &app.server {
                srv.set_token(new_tok);
            }
        }
    }
    let url = current_pairing_url();
    update_main_window_url(&url);
    show_notification("crossdrop", "Pairing key regenerated. Scan the new QR code.");
}

fn on_toggle_public_cb() {
    unsafe {
        let Some(app) = (*ptr::addr_of_mut!(APP)).as_mut() else { return };
        let next = !app.allow_public;
        let msg = if next {
            "Allow incoming crossdrop connections on Public Wi-Fi networks too?\n\nWindows will ask for Administrator approval to update the firewall rule.\n(Your pairing key and Accept/Decline prompt remain required.)"
        } else {
            "Restrict crossdrop to Private Wi-Fi networks only (recommended)?\n\nWindows will ask for Administrator approval to update the firewall rule."
        };
        if ask_yes_no("crossdrop - Network Access", msg) {
            app.allow_public = next;
            save_allow_public(next);
            ensure_firewall_rule(app.port, next, true);
            let url = current_pairing_url();
            update_main_window_url(&url);
            let notice = if next {
                "Firewall updated: Private + Public networks allowed."
            } else {
                "Firewall updated: Private networks only."
            };
            show_notification("crossdrop", notice);
        }
    }
}

fn share_files_cb(paths: Vec<PathBuf>) {
    let mut added = Vec::new();
    unsafe {
        if let Some(app) = (*ptr::addr_of!(APP)).as_ref() {
            if let Some(srv) = &app.server {
                for p in paths {
                    if p.is_file() {
                        if let Some(name) = p.file_name().map(|n| n.to_string_lossy().into_owned()) {
                            added.push(name);
                        }
                        srv.add_shared_file(p);
                    }
                }
            }
        }
    }
    if added.len() == 1 {
        let msg = format!("{} is now ready to save on your phone", added[0]);
        show_notification("crossdrop - Ready to Send", &msg);
    } else if added.len() > 1 {
        let msg = format!("{} files are now ready to save on your phone", added.len());
        show_notification("crossdrop - Ready to Send", &msg);
    }
}

fn open_qr_window() {
    let url = current_pairing_url();
    let allow_public = unsafe { (*ptr::addr_of!(APP)).as_ref().is_some_and(|a| a.allow_public) };
    show_main_window(
        &url,
        allow_public,
        MainWinCallbacks {
            on_open: on_open_cb,
            on_copy: on_copy_cb,
            on_regen: on_regen_cb,
            on_drop_files: share_files_cb,
        },
    );
}

unsafe extern "system" fn tray_wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_TRAYICON {
        let event = lp as UINT;
        if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            let allow_public = (*ptr::addr_of!(APP)).as_ref().is_some_and(|a| a.allow_public);
            let pub_flags = MF_STRING | if allow_public { MF_CHECKED } else { MF_UNCHECKED };
            let menu = CreatePopupMenu();
            AppendMenuA(menu, MF_STRING, ID_TRAY_SHOW, c"Open crossdrop (QR Code)".as_ptr());
            AppendMenuA(menu, MF_STRING, ID_TRAY_OPEN, c"Open Drop Folder".as_ptr());
            AppendMenuA(menu, MF_STRING, ID_TRAY_COPY_URL, c"Copy Pairing URL".as_ptr());
            AppendMenuA(menu, MF_STRING, ID_TRAY_REGEN, c"Regenerate Pairing Key".as_ptr());
            AppendMenuA(menu, MF_SEPARATOR, 0, ptr::null());
            AppendMenuA(menu, pub_flags, ID_TRAY_PUBLIC, c"Allow Public Wi-Fi Networks".as_ptr());
            AppendMenuA(menu, MF_SEPARATOR, 0, ptr::null());
            AppendMenuA(menu, MF_STRING, ID_TRAY_EXIT, c"Exit crossdrop".as_ptr());
            SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, pt.x, pt.y, 0, hwnd, ptr::null()) as usize;
            DestroyMenu(menu);
            match cmd {
                ID_TRAY_SHOW => open_qr_window(),
                ID_TRAY_OPEN => on_open_cb(),
                ID_TRAY_COPY_URL => on_copy_cb(),
                ID_TRAY_REGEN => on_regen_cb(),
                ID_TRAY_PUBLIC => on_toggle_public_cb(),
                ID_TRAY_EXIT => {
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
        } else if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
            open_qr_window();
        } else if event == NIN_BALLOONUSERCLICK {
            on_toast_clicked();
        }
        return 0;
    } else if msg == WM_COPYDATA {
        let cds = lp as *const COPYDATASTRUCT;
        if !cds.is_null() && (*cds).dwData == COPYDATA_SHARE_FILE && !(*cds).lpData.is_null() && (*cds).cbData > 0 {
            let slice = core::slice::from_raw_parts((*cds).lpData as *const u8, (*cds).cbData as usize);
            let s = String::from_utf8_lossy(slice);
            let p = PathBuf::from(s.as_ref());
            if p.is_file() {
                share_files_cb(vec![p]);
                open_qr_window();
            }
        }
        return 1;
    } else if msg == WM_DESTROY {
        if let Some(app) = (*ptr::addr_of_mut!(APP)).as_mut() {
            if app.tray_ready {
                Shell_NotifyIconA(NIM_DELETE, &mut app.nid);
                app.tray_ready = false;
            }
        }
        PostQuitMessage(0);
        return 0;
    }
    DefWindowProcA(hwnd, msg, wp, lp)
}

fn default_drop_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(|p| PathBuf::from(p).join("Downloads").join("CrossDrop"))
        .unwrap_or_else(|| PathBuf::from("CrossDrop"))
}

fn main() {
    let mut port = DEFAULT_PORT;
    let mut drop_dir = default_drop_dir();
    let mut auto_accept = false;
    let mut allow_public = load_allow_public();
    let mut force_firewall = false;
    let mut initial_share_files: Vec<String> = Vec::new();

    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--port" if i + 1 < args.len() => {
                if let Ok(p) = args[i + 1].parse::<u16>() {
                    port = p;
                }
                i += 1;
            }
            "--dir" if i + 1 < args.len() => {
                drop_dir = PathBuf::from(&args[i + 1]);
                i += 1;
            }
            "--auto-accept" => auto_accept = true,
            "--allow-public" => {
                allow_public = true;
                save_allow_public(true);
                force_firewall = true;
            }
            "--private-only" => {
                allow_public = false;
                save_allow_public(false);
                force_firewall = true;
            }
            other if !other.starts_with('-') => {
                initial_share_files.push(other.to_string());
            }
            _ => {}
        }
        i += 1;
    }

    // If another instance is already running, forward any "Send to" file paths and exit
    let Some(_mutex) = acquire_single_instance_mutex() else {
        if !initial_share_files.is_empty() {
            forward_files_to_running_instance(&initial_share_files);
        }
        return;
    };

    let _ = fs::create_dir_all(&drop_dir);
    ensure_firewall_rule(port, allow_public, force_firewall);
    ensure_start_menu_shortcut();
    ensure_sendto_shortcut();
    if !startup_is_enabled() {
        startup_set_enabled(true);
    }

    let hostname = get_lowercase_hostname();
    let token = load_or_create_token();
    enable_dark_menus();

    let listener = match TcpListener::bind(("0.0.0.0", port)) {
        Ok(l) => l,
        Err(_) => {
            show_error_box(&format!("Port {port} is already in use."));
            return;
        }
    };

    let server_state = Arc::new(ServerState {
        drop_dir: drop_dir.clone(),
        auto_accept,
        token: RwLock::new(token),
        shared_files: Mutex::new(Vec::new()),
        limiter: RateLimiter::new(),
        active_clients: AtomicUsize::new(0),
        notify_fn: show_notification,
        on_received_fn: on_file_received,
    });

    unsafe {
        let hinst = GetModuleHandleA(ptr::null());
        let wc = WNDCLASSA {
            style: 0,
            lpfnWndProc: Some(tray_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: ptr::null_mut(),
            hCursor: ptr::null_mut(),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: c"CrossDropTrayClass".as_ptr(),
        };
        RegisterClassA(&wc);

        let hwnd = CreateWindowExA(
            0,
            c"CrossDropTrayClass".as_ptr(),
            c"crossdrop".as_ptr(),
            0,
            0,
            0,
            0,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            hinst,
            ptr::null_mut(),
        );

        let mut nid = NOTIFYICONDATAA {
            cbSize: core::mem::size_of::<NOTIFYICONDATAA>() as DWORD,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            uCallbackMessage: WM_TRAYICON,
            hIcon: LoadIconA(hinst, make_int_resource(1)),
            ..Default::default()
        };
        if nid.hIcon.is_null() {
            nid.hIcon = LoadIconA(ptr::null_mut(), IDI_APPLICATION);
        }
        let tip = format!("crossdrop - http://{hostname}.local:{port}");
        copy_c_bytes(&mut nid.szTip, &tip);
        let tray_ready = Shell_NotifyIconA(NIM_ADD, &mut nid) != 0;

        *ptr::addr_of_mut!(APP) = Some(AppGlobals {
            hostname: hostname.clone(),
            port,
            drop_dir,
            allow_public,
            last_received: None,
            hwnd,
            nid,
            tray_ready,
            server: Some(Arc::clone(&server_state)),
        });
    }

    let scheme_msg = format!("Ready at http://{hostname}.local:{port} (scan QR to pair)");
    show_notification("crossdrop is ready", &scheme_msg);

    if !initial_share_files.is_empty() {
        let paths: Vec<PathBuf> = initial_share_files.into_iter().map(PathBuf::from).collect();
        share_files_cb(paths);
        open_qr_window();
    }

    thread::spawn(move || run_server(listener, server_state));

    unsafe {
        let mut msg: MSG = core::mem::zeroed();
        while GetMessageA(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageA(&msg);
        }
    }
}
