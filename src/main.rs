//! crossdrop — Memory-safe native Windows 11 tray app for iPhone <-> PC Wi-Fi file transfers.

#![windows_subsystem = "windows"]

mod qrcode;
mod security;
mod server;
mod tls;
mod ui;
mod win;

use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, RwLock};
use std::thread;

use security::{generate_token, load_or_create_token, save_token, RateLimiter};
use server::{run_server, ServerState};
use tls::{
    disable_https, generate_and_trust_local_ca, https_opt_out_path, is_https_configured,
    load_tls_acceptor,
};
use ui::{show_main_window, update_main_window_url, MainWinCallbacks};
use win::*;

const DEFAULT_PORT: u16 = 8770;
const ID_TRAY_SHOW: usize = 1000;
const ID_TRAY_OPEN: usize = 1001;
const ID_TRAY_COPY_URL: usize = 1002;
const ID_TRAY_REGEN: usize = 1003;
const ID_TRAY_HTTPS: usize = 1004;
const ID_TRAY_EXIT: usize = 1005;

struct AppGlobals {
    hostname: String,
    port: u16,
    drop_dir: PathBuf,
    is_https: bool,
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
        let scheme = if app.is_https { "https" } else { "http" };
        let tok = app
            .server
            .as_ref()
            .map(|s| s.current_token())
            .unwrap_or_default();
        format!("{scheme}://{}.local:{}/?k={}", app.hostname, app.port, tok)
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

fn on_toggle_https_cb() {
    unsafe {
        let Some(app) = (*ptr::addr_of!(APP)).as_ref() else { return };
        if app.is_https {
            if ask_yes_no(
                "crossdrop - Disable HTTPS",
                "Switch back to plain HTTP on next restart?\n\nYou will need to update your iPhone Shortcut URL to http://.",
            ) {
                disable_https();
                show_notification("crossdrop", "HTTPS disabled. Restart crossdrop to apply.");
            }
        } else {
            let ok = ask_yes_no(
                "crossdrop - Enable HTTPS",
                "Generate and trust a local CA certificate for HTTPS encryption?\n\nWindows will ask once for Administrator approval.\nOn your iPhone, scan the QR code and tap 'Download CA Certificate'.",
            );
            if ok {
                match generate_and_trust_local_ca(&app.hostname) {
                    Ok(()) => {
                        show_notification(
                            "crossdrop",
                            "Local CA installed! Restart crossdrop to switch to HTTPS.",
                        );
                    }
                    Err(e) => show_error_box(&e),
                }
            }
        }
    }
}

fn open_qr_window() {
    let url = current_pairing_url();
    let is_https = unsafe { (*ptr::addr_of!(APP)).as_ref().is_some_and(|a| a.is_https) };
    show_main_window(
        &url,
        is_https,
        MainWinCallbacks {
            on_open: on_open_cb,
            on_copy: on_copy_cb,
            on_regen: on_regen_cb,
        },
    );
}

unsafe extern "system" fn tray_wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_TRAYICON {
        let event = lp as UINT;
        if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            let is_https = (*ptr::addr_of!(APP)).as_ref().is_some_and(|a| a.is_https);
            let menu = CreatePopupMenu();
            AppendMenuA(menu, MF_STRING, ID_TRAY_SHOW, c"Open crossdrop (QR Code)".as_ptr());
            AppendMenuA(menu, MF_STRING, ID_TRAY_OPEN, c"Open Drop Folder".as_ptr());
            AppendMenuA(menu, MF_STRING, ID_TRAY_COPY_URL, c"Copy Pairing URL".as_ptr());
            AppendMenuA(menu, MF_STRING, ID_TRAY_REGEN, c"Regenerate Pairing Key".as_ptr());
            AppendMenuA(
                menu,
                MF_STRING,
                ID_TRAY_HTTPS,
                if is_https {
                    c"Disable HTTPS (Restart Required)".as_ptr()
                } else {
                    c"Enable HTTPS (Local CA)".as_ptr()
                },
            );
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
                ID_TRAY_HTTPS => on_toggle_https_cb(),
                ID_TRAY_EXIT => {
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
        } else if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
            open_qr_window();
        }
        return 0;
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
    let Some(_mutex) = acquire_single_instance_mutex() else {
        return;
    };

    let mut port = DEFAULT_PORT;
    let mut drop_dir = default_drop_dir();
    let mut auto_accept = false;
    let mut force_enable_https = false;
    let mut no_https_prompt = false;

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
            "--enable-https" => force_enable_https = true,
            "--no-https-prompt" => no_https_prompt = true,
            _ => {}
        }
        i += 1;
    }

    let _ = fs::create_dir_all(&drop_dir);
    ensure_firewall_rule(port);
    ensure_start_menu_shortcut();
    if !startup_is_enabled() {
        startup_set_enabled(true);
    }

    let hostname = get_lowercase_hostname();
    let token = load_or_create_token();

    // Opt-in HTTPS setup (via --enable-https or one-time first-run prompt)
    if force_enable_https && !is_https_configured() {
        if let Err(e) = generate_and_trust_local_ca(&hostname) {
            show_error_box(&e);
        }
    } else if !no_https_prompt && !is_https_configured() && !https_opt_out_path().exists() {
        let want_https = ask_yes_no(
            "crossdrop - Enable HTTPS Encryption?",
            "Would you like to enable HTTPS encryption (recommended for public Wi-Fi)?\n\n\
             • Installs a local Root CA on this PC (one UAC approval).\n\
             • Gives you an encrypted https://<pc>.local:8770 URL.\n\
             • Requires a one-time CA profile trust on your iPhone.\n\n\
             Click No to keep zero-setup HTTP (you can enable HTTPS anytime from the tray menu).",
        );
        if want_https {
            if let Err(e) = generate_and_trust_local_ca(&hostname) {
                show_error_box(&e);
            }
        } else {
            let _ = fs::create_dir_all(tls::cert_dir());
            let _ = fs::write(https_opt_out_path(), "1");
        }
    }

    let tls = if is_https_configured() {
        load_tls_acceptor()
    } else {
        None
    };
    let is_https = tls.is_some();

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
        limiter: RateLimiter::new(),
        active_clients: AtomicUsize::new(0),
        tls,
        notify_fn: show_notification,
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
        let scheme = if is_https { "https" } else { "http" };
        let tip = format!("crossdrop - {scheme}://{hostname}.local:{port}");
        copy_c_bytes(&mut nid.szTip, &tip);
        let tray_ready = Shell_NotifyIconA(NIM_ADD, &mut nid) != 0;

        *ptr::addr_of_mut!(APP) = Some(AppGlobals {
            hostname: hostname.clone(),
            port,
            drop_dir,
            is_https,
            hwnd,
            nid,
            tray_ready,
            server: Some(Arc::clone(&server_state)),
        });
    }

    let scheme = if is_https { "https" } else { "http" };
    let ready_msg = format!("Ready at {scheme}://{hostname}.local:{port} (scan QR to pair)");
    show_notification("crossdrop is ready", &ready_msg);

    thread::spawn(move || run_server(listener, server_state));

    unsafe {
        let mut msg: MSG = core::mem::zeroed();
        while GetMessageA(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageA(&msg);
        }
    }
}
