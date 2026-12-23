/*
 * crossdrop - Tiny standalone native Windows LAN file-drop server (iPhone <-> PC)
 * Pure Win32 + Winsock2, zero external dependencies.
 *
 * Endpoints:
 *   GET  /                 Mobile-friendly web UI for Safari on iPhone
 *   GET  /api/files        JSON list of files in the drop folder
 *   GET  /download/<name>  Download a file from the drop folder
 *   POST /api/upload       Upload via multipart/form-data OR raw body (?name=...)
 *   POST /upload           Alias for raw/multipart uploads (great for iOS Shortcuts)
 */

#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>
#include <shellapi.h>
#include <shlobj.h>
#include <objbase.h>

#include <ctype.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "ui.h"

#define DEFAULT_PORT 8770
#define MAX_HDR 16384
#define IO_BUF 65536
#define WM_TRAYICON (WM_APP + 1)
#define ID_TRAY_SHOW 1000
#define ID_TRAY_OPEN 1001
#define ID_TRAY_COPY_URL 1002
#define ID_TRAY_EXIT 1003

static char g_drop_dir[MAX_PATH];
static char g_lan_ip[64] = "127.0.0.1";
static char g_hostname[256] = "localhost";
static char g_mdns_url[320] = "http://localhost:8770";
static int g_port = DEFAULT_PORT;
static int g_auto_accept = 0;
static NOTIFYICONDATAA g_nid;
static int g_tray_ready = 0;
static HWND g_hwnd = NULL;
static SOCKET g_listen_sock = INVALID_SOCKET;

static const char *HTML_PAGE =
"<!doctype html><html lang='en'><head><meta charset='utf-8'>"
"<meta name='viewport' content='width=device-width,initial-scale=1'>"
"<title>crossdrop</title>"
"<style>"
":root{--bg:#0f1115;--card:#171a21;--text:#eef1f6;--muted:#9aa3b2;--accent:#3b82f6;--ok:#22c55e;--err:#ef4444;}"
"*{box-sizing:border-box}body{margin:0;padding:20px;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;background:var(--bg);color:var(--text)}"
".wrap{max-width:520px;margin:0 auto}"
"h1{margin:0 0 4px;font-size:24px;letter-spacing:-0.02em}"
".sub{color:var(--muted);font-size:13px;margin-bottom:20px}"
".card{background:var(--card);border:1px solid #262b36;border-radius:16px;padding:18px;margin-bottom:16px}"
".btn{display:flex;align-items:center;justify-content:center;width:100%;padding:14px 16px;border-radius:12px;background:var(--accent);color:#fff;font-weight:600;font-size:15px;border:none;cursor:pointer;text-decoration:none}"
".btn:active{opacity:.85}"
"input[type=file]{display:none}"
".bar{height:8px;background:#262b36;border-radius:99px;overflow:hidden;margin-top:12px;display:none}"
".fill{height:100%;width:0;background:var(--ok);transition:width .1s}"
"#status{margin-top:10px;font-size:13px;color:var(--muted);min-height:18px}"
".list{list-style:none;margin:0;padding:0}"
".item{display:flex;justify-content:space-between;align-items:center;padding:10px 0;border-bottom:1px solid #262b36;gap:12px}"
".item:last-child{border-bottom:none}"
".name{font-size:14px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;flex:1}"
".meta{font-size:12px;color:var(--muted);white-space:nowrap}"
".dl{color:var(--accent);font-size:13px;font-weight:600;text-decoration:none;white-space:nowrap}"
".empty{color:var(--muted);font-size:13px;padding:6px 0}"
"</style></head><body><div class='wrap'>"
"<h1>crossdrop</h1><div class='sub'>Direct Wi-Fi transfer &middot; iPhone &harr; Windows PC</div>"
"<div class='card'>"
"<label class='btn' for='picker'>Choose Photos or Files to Send</label>"
"<input id='picker' type='file' multiple>"
"<div class='bar' id='bar'><div class='fill' id='fill'></div></div>"
"<div id='status'>Ready</div></div>"
"<div class='card'><div style='font-weight:600;font-size:14px;margin-bottom:8px'>Files on PC</div>"
"<ul class='list' id='list'><li class='empty'>Loading...</li></ul></div>"
"<div class='card'><div style='font-weight:600;font-size:15px;margin-bottom:8px'>iPhone Share Sheet Shortcut</div>"
"<div class='meta' style='margin-bottom:10px;white-space:normal;line-height:1.5'>"
"1. Open <b>Shortcuts</b> app &rarr; tap <b>+</b> &rarr; rename to <b>CrossDrop</b>.<br>"
"2. Add action <b>Get Contents of URL</b> and paste this URL:</div>"
"<div id='scurl' style='background:#0f1115;border:1px solid #262b36;border-radius:10px;padding:10px 12px;font-family:ui-monospace,Menlo,monospace;font-size:13px;word-break:break-all;margin-bottom:10px;-webkit-user-select:all;user-select:all'></div>"
"<div class='meta' style='margin-bottom:12px;white-space:normal;line-height:1.5'>"
"3. Set <b>Method</b> to <b>POST</b>, Header <b>X-Filename</b> &rarr; <i>Shortcut Input (Name)</i>, Body <b>File</b> &rarr; <i>Shortcut Input</i>.<br>"
"4. Tap <b>Nowhere</b> at the top &rarr; enable <b>Share Sheet</b>.</div>"
"<button class='btn' style='background:#262b36' onclick='copyShortcut()' id='scbtn'>Copy Shortcut URL</button></div>"
"</div><script>"
"const scUrl=location.origin+'/upload';document.getElementById('scurl').textContent=scUrl;"
"function copyShortcut(){const b=document.getElementById('scbtn');"
"const done=()=>{b.textContent='Copied!';setTimeout(()=>b.textContent='Copy Shortcut URL',2000);};"
"const fallback=()=>{const t=document.createElement('textarea');t.value=scUrl;"
"t.style.position='fixed';t.style.opacity='0';document.body.appendChild(t);t.focus();t.select();"
"try{document.execCommand('copy');done();}catch(e){b.textContent='Hold URL above to copy';}document.body.removeChild(t);};"
"if(navigator.clipboard&&window.isSecureContext){navigator.clipboard.writeText(scUrl).then(done).catch(fallback);}else{fallback();}}"
"const picker=document.getElementById('picker'),bar=document.getElementById('bar'),"
"fill=document.getElementById('fill'),status=document.getElementById('status'),"
"list=document.getElementById('list');"
"function fmt(b){if(b<1024)return b+' B';if(b<1048576)return(b/1024).toFixed(1)+' KB';return(b/1048576).toFixed(1)+' MB';}"
"async function refresh(){"
"const r=await fetch('/api/files');const files=await r.json();"
"if(!files.length){list.innerHTML='<li class=\"empty\">No files yet</li>';return;}"
"list.innerHTML=files.map(f=>`<li class='item'><span class='name' title='${f.name}'>${f.name}</span>"
"<span class='meta'>${fmt(f.size)}</span><a class='dl' href='/download/${encodeURIComponent(f.name)}'>Save</a></li>`).join('');}"
"function uploadOne(file,idx,total){return new Promise((res,rej)=>{"
"const xhr=new XMLHttpRequest();xhr.open('POST','/api/upload?name='+encodeURIComponent(file.name));"
"xhr.upload.onprogress=e=>{if(e.lengthComputable){const p=Math.round((e.loaded/e.total)*100);"
"fill.style.width=p+'%';status.textContent=`Uploading ${idx+1}/${total}: ${file.name} (${p}%)`;}};"
"xhr.onload=()=>xhr.status===200?res():rej(xhr.status);"
"xhr.onerror=()=>rej('network');"
"xhr.send(file);});}"
"picker.onchange=async()=>{const files=[...picker.files];if(!files.length)return;"
"bar.style.display='block';fill.style.width='0%';"
"try{for(let i=0;i<files.length;i++)await uploadOne(files[i],i,files.length);"
"status.style.color='#22c55e';status.textContent=`Sent ${files.length} file(s)!`;"
"picker.value='';refresh();}catch(e){status.style.color='#ef4444';status.textContent='Upload failed: '+e;}};"
"refresh();setInterval(refresh,5000);"
"</script></body></html>";

/* ---------- Utility helpers ---------- */

static void ensure_firewall_rule(int port) {
    /* Remove any stale Windows-generated Block rules and ensure Allow rule exists */
    char check_cmd[256];
    snprintf(check_cmd, sizeof(check_cmd),
             "netsh advfirewall firewall show rule name=\"crossdrop.exe\" >nul 2>&1");
    int has_block = (system(check_cmd) == 0);

    snprintf(check_cmd, sizeof(check_cmd),
             "netsh advfirewall firewall show rule name=\"crossdrop\" >nul 2>&1");
    int has_allow = (system(check_cmd) == 0);

    if (!has_block && has_allow) {
        return;
    }

    /* One-time elevated fix: delete any Block rules for crossdrop.exe and allow port */
    char params[768];
    snprintf(params, sizeof(params),
             "/c netsh advfirewall firewall delete rule name=\"crossdrop.exe\" & "
             "netsh advfirewall firewall delete rule name=\"crossdrop\" & "
             "netsh advfirewall firewall add rule name=\"crossdrop\" dir=in action=allow "
             "protocol=TCP localport=%d profile=private",
             port);

    SHELLEXECUTEINFOA sei;
    memset(&sei, 0, sizeof(sei));
    sei.cbSize = sizeof(sei);
    sei.fMask = SEE_MASK_NOCLOSEPROCESS;
    sei.lpVerb = "runas";
    sei.lpFile = "cmd.exe";
    sei.lpParameters = params;
    sei.nShow = SW_HIDE;

    printf("[setup] Configuring Windows Firewall for port %d (approve UAC prompt)...\n", port);
    fflush(stdout);
    if (ShellExecuteExA(&sei) && sei.hProcess) {
        WaitForSingleObject(sei.hProcess, 15000);
        CloseHandle(sei.hProcess);
    } else {
        fprintf(stderr, "[setup] Firewall rule was not updated (you can retry anytime).\n");
    }
}

static void detect_lan_ip(void) {
    if (gethostname(g_hostname, sizeof(g_hostname)) == 0) {
        g_hostname[sizeof(g_hostname) - 1] = '\0';
        for (char *p = g_hostname; *p; p++) {
            *p = (char)tolower((unsigned char)*p);
        }
    }
    SOCKET s = socket(AF_INET, SOCK_DGRAM, 0);
    if (s == INVALID_SOCKET) return;
    struct sockaddr_in dst;
    memset(&dst, 0, sizeof(dst));
    dst.sin_family = AF_INET;
    dst.sin_port = htons(53);
    inet_pton(AF_INET, "8.8.8.8", &dst.sin_addr);
    if (connect(s, (struct sockaddr *)&dst, sizeof(dst)) == 0) {
        struct sockaddr_in local;
        int len = sizeof(local);
        if (getsockname(s, (struct sockaddr *)&local, &len) == 0) {
            inet_ntop(AF_INET, &local.sin_addr, g_lan_ip, sizeof(g_lan_ip));
        }
    }
    closesocket(s);
}

static void init_default_drop_dir(void) {
    const char *profile = getenv("USERPROFILE");
    if (profile && *profile) {
        snprintf(g_drop_dir, sizeof(g_drop_dir), "%s\\Downloads\\CrossDrop", profile);
    } else {
        snprintf(g_drop_dir, sizeof(g_drop_dir), ".\\CrossDrop");
    }
}

static void ensure_dir_exists(const char *dir) {
    char tmp[MAX_PATH];
    size_t len = strlen(dir);
    if (len >= sizeof(tmp)) return;
    strcpy(tmp, dir);
    for (char *p = tmp + 1; *p; p++) {
        if (*p == '\\' || *p == '/') {
            char c = *p;
            *p = '\0';
            CreateDirectoryA(tmp, NULL);
            *p = c;
        }
    }
    CreateDirectoryA(tmp, NULL);
}

static int hex_val(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return 10 + (c - 'a');
    if (c >= 'A' && c <= 'F') return 10 + (c - 'A');
    return -1;
}

static void url_decode(const char *src, char *dst, size_t dst_size) {
    size_t i = 0;
    while (*src && i + 1 < dst_size) {
        if (*src == '%' && isxdigit((unsigned char)src[1]) && isxdigit((unsigned char)src[2])) {
            dst[i++] = (char)((hex_val(src[1]) << 4) | hex_val(src[2]));
            src += 3;
        } else if (*src == '+') {
            dst[i++] = ' ';
            src++;
        } else {
            dst[i++] = *src++;
        }
    }
    dst[i] = '\0';
}

static void sanitize_filename(const char *in, char *out, size_t out_size) {
    /* Keep only basename and strip characters invalid on Windows */
    const char *base = in;
    for (const char *p = in; *p; p++) {
        if (*p == '/' || *p == '\\') base = p + 1;
    }
    size_t i = 0;
    for (const char *p = base; *p && i + 1 < out_size; p++) {
        unsigned char c = (unsigned char)*p;
        if (c < 32 || c == '<' || c == '>' || c == ':' || c == '"' || c == '|' || c == '?' || c == '*') {
            out[i++] = '_';
        } else {
            out[i++] = (char)c;
        }
    }
    while (i > 0 && (out[i - 1] == ' ' || out[i - 1] == '.')) i--;
    out[i] = '\0';
    if (i == 0 || strcmp(out, ".") == 0 || strcmp(out, "..") == 0) {
        snprintf(out, out_size, "drop_%llu.bin", (unsigned long long)time(NULL));
    }
}

static void unique_dest_path(const char *safe_name, char *out_path, size_t out_size) {
    snprintf(out_path, out_size, "%s\\%s", g_drop_dir, safe_name);
    if (GetFileAttributesA(out_path) == INVALID_FILE_ATTRIBUTES) return;

    char stem[MAX_PATH], ext[MAX_PATH];
    const char *dot = strrchr(safe_name, '.');
    if (dot && dot != safe_name) {
        size_t slen = (size_t)(dot - safe_name);
        if (slen >= sizeof(stem)) slen = sizeof(stem) - 1;
        memcpy(stem, safe_name, slen);
        stem[slen] = '\0';
        snprintf(ext, sizeof(ext), "%s", dot);
    } else {
        snprintf(stem, sizeof(stem), "%s", safe_name);
        ext[0] = '\0';
    }

    for (int idx = 1; idx < 10000; idx++) {
        snprintf(out_path, out_size, "%s\\%s (%d)%s", g_drop_dir, stem, idx, ext);
        if (GetFileAttributesA(out_path) == INVALID_FILE_ATTRIBUTES) return;
    }
}

static int send_all(SOCKET s, const char *buf, size_t len) {
    size_t sent = 0;
    while (sent < len) {
        int n = send(s, buf + sent, (int)(len - sent), 0);
        if (n <= 0) return -1;
        sent += (size_t)n;
    }
    return 0;
}

static void send_response(SOCKET s, int status, const char *status_text,
                          const char *ctype, const char *body, size_t body_len) {
    char hdr[512];
    int hlen = snprintf(
        hdr, sizeof(hdr),
        "HTTP/1.1 %d %s\r\n"
        "Content-Type: %s\r\n"
        "Content-Length: %llu\r\n"
        "Access-Control-Allow-Origin: *\r\n"
        "Connection: close\r\n\r\n",
        status, status_text, ctype, (unsigned long long)body_len
    );
    if (hlen > 0) send_all(s, hdr, (size_t)hlen);
    if (body && body_len > 0) send_all(s, body, body_len);
}

static const char *find_header_value(const char *headers, const char *name) {
    size_t nlen = strlen(name);
    const char *p = headers;
    while (*p) {
        if (_strnicmp(p, name, nlen) == 0 && p[nlen] == ':') {
            p += nlen + 1;
            while (*p == ' ' || *p == '\t') p++;
            return p;
        }
        const char *nl = strstr(p, "\r\n");
        if (!nl) break;
        p = nl + 2;
    }
    return NULL;
}

static void extract_query_param(const char *query, const char *key, char *out, size_t out_size) {
    out[0] = '\0';
    if (!query) return;
    size_t klen = strlen(key);
    const char *p = query;
    while (*p) {
        if (strncmp(p, key, klen) == 0 && p[klen] == '=') {
            const char *val = p + klen + 1;
            const char *amp = strchr(val, '&');
            size_t vlen = amp ? (size_t)(amp - val) : strlen(val);
            char raw[MAX_PATH];
            if (vlen >= sizeof(raw)) vlen = sizeof(raw) - 1;
            memcpy(raw, val, vlen);
            raw[vlen] = '\0';
            url_decode(raw, out, out_size);
            return;
        }
        const char *amp = strchr(p, '&');
        if (!amp) break;
        p = amp + 1;
    }
}

static void json_escape(const char *src, char *dst, size_t dst_size) {
    size_t i = 0;
    while (*src && i + 2 < dst_size) {
        if (*src == '"' || *src == '\\') {
            dst[i++] = '\\';
            dst[i++] = *src++;
        } else if ((unsigned char)*src < 32) {
            src++;
        } else {
            dst[i++] = *src++;
        }
    }
    dst[i] = '\0';
}

/* ---------- Endpoint handlers ---------- */

static void handle_list_files(SOCKET s) {
    char pattern[MAX_PATH];
    snprintf(pattern, sizeof(pattern), "%s\\*", g_drop_dir);

    size_t cap = 4096, len = 0;
    char *json = (char *)malloc(cap);
    if (!json) { send_response(s, 500, "Internal Error", "text/plain", "oom", 3); return; }
    json[len++] = '[';

    WIN32_FIND_DATAA fd;
    HANDLE h = FindFirstFileA(pattern, &fd);
    int first = 1;
    if (h != INVALID_HANDLE_VALUE) {
        do {
            if (fd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) continue;
            uint64_t fsize = ((uint64_t)fd.nFileSizeHigh << 32) | fd.nFileSizeLow;
            char esc[MAX_PATH * 2];
            json_escape(fd.cFileName, esc, sizeof(esc));
            char entry[MAX_PATH * 2 + 64];
            int elen = snprintf(entry, sizeof(entry), "%s{\"name\":\"%s\",\"size\":%llu}",
                                first ? "" : ",", esc, (unsigned long long)fsize);
            first = 0;
            if (len + (size_t)elen + 2 >= cap) {
                cap *= 2;
                char *tmp = (char *)realloc(json, cap);
                if (!tmp) break;
                json = tmp;
            }
            memcpy(json + len, entry, (size_t)elen);
            len += (size_t)elen;
        } while (FindNextFileA(h, &fd));
        FindClose(h);
    }
    json[len++] = ']';
    send_response(s, 200, "OK", "application/json", json, len);
    free(json);
}

static void handle_download(SOCKET s, const char *encoded_name) {
    char decoded[MAX_PATH], safe[MAX_PATH], full[MAX_PATH];
    url_decode(encoded_name, decoded, sizeof(decoded));
    sanitize_filename(decoded, safe, sizeof(safe));
    snprintf(full, sizeof(full), "%s\\%s", g_drop_dir, safe);

    FILE *f = fopen(full, "rb");
    if (!f) {
        send_response(s, 404, "Not Found", "text/plain", "Not found", 9);
        return;
    }
    _fseeki64(f, 0, SEEK_END);
    int64_t fsize = _ftelli64(f);
    _fseeki64(f, 0, SEEK_SET);

    char hdr[1024];
    int hlen = snprintf(
        hdr, sizeof(hdr),
        "HTTP/1.1 200 OK\r\n"
        "Content-Type: application/octet-stream\r\n"
        "Content-Disposition: attachment; filename=\"%s\"\r\n"
        "Content-Length: %lld\r\n"
        "Connection: close\r\n\r\n",
        safe, (long long)fsize
    );
    send_all(s, hdr, (size_t)hlen);

    char buf[IO_BUF];
    size_t n;
    while ((n = fread(buf, 1, sizeof(buf), f)) > 0) {
        if (send_all(s, buf, n) != 0) break;
    }
    fclose(f);
}

static void copy_text_to_clipboard(const char *text) {
    if (!OpenClipboard(g_hwnd)) return;
    EmptyClipboard();
    size_t len = strlen(text) + 1;
    HGLOBAL mem = GlobalAlloc(GMEM_MOVEABLE, len);
    if (mem) {
        char *dst = (char *)GlobalLock(mem);
        if (dst) {
            memcpy(dst, text, len);
            GlobalUnlock(mem);
            SetClipboardData(CF_TEXT, mem);
        }
    }
    CloseClipboard();
}

static void show_notification(const char *title, const char *message) {
    if (!g_tray_ready) return;
    g_nid.uFlags = NIF_INFO;
    g_nid.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
    if (!g_nid.hBalloonIcon) {
        g_nid.hBalloonIcon = (HICON)LoadImageA(
            GetModuleHandleA(NULL), MAKEINTRESOURCEA(1),
            IMAGE_ICON, 48, 48, LR_DEFAULTCOLOR
        );
    }
    snprintf(g_nid.szInfoTitle, sizeof(g_nid.szInfoTitle), "%s", title);
    snprintf(g_nid.szInfo, sizeof(g_nid.szInfo), "%s", message);
    Shell_NotifyIconA(NIM_MODIFY, &g_nid);
}

static void ensure_start_menu_shortcut(void) {
    char programs_dir[MAX_PATH];
    if (FAILED(SHGetFolderPathA(NULL, CSIDL_PROGRAMS, NULL, 0, programs_dir))) {
        return;
    }
    char lnk_path[MAX_PATH];
    snprintf(lnk_path, sizeof(lnk_path), "%s\\crossdrop.lnk", programs_dir);

    char exe_path[MAX_PATH];
    GetModuleFileNameA(NULL, exe_path, sizeof(exe_path));

    char work_dir[MAX_PATH];
    snprintf(work_dir, sizeof(work_dir), "%s", exe_path);
    char *slash = strrchr(work_dir, '\\');
    if (slash) *slash = '\0';

    if (SUCCEEDED(CoInitializeEx(NULL, COINIT_APARTMENTTHREADED))) {
        IShellLinkA *sl = NULL;
        if (SUCCEEDED(CoCreateInstance(&CLSID_ShellLink, NULL, CLSCTX_INPROC_SERVER,
                                       &IID_IShellLinkA, (void **)&sl)) && sl) {
            sl->lpVtbl->SetPath(sl, exe_path);
            sl->lpVtbl->SetWorkingDirectory(sl, work_dir);
            sl->lpVtbl->SetIconLocation(sl, exe_path, 0);
            sl->lpVtbl->SetDescription(sl, "crossdrop - LAN File Drop Server");

            IPersistFile *pf = NULL;
            if (SUCCEEDED(sl->lpVtbl->QueryInterface(sl, &IID_IPersistFile, (void **)&pf)) && pf) {
                WCHAR wpath[MAX_PATH];
                MultiByteToWideChar(CP_ACP, 0, lnk_path, -1, wpath, MAX_PATH);
                pf->lpVtbl->Save(pf, wpath, TRUE);
                pf->lpVtbl->Release(pf);
            }
            sl->lpVtbl->Release(sl);
        }
        CoUninitialize();
    }
}

static void open_drop_folder_cb(void) {
    ShellExecuteA(NULL, "open", g_drop_dir, NULL, NULL, SW_SHOWNORMAL);
}

static void copy_url_cb(void) {
    copy_text_to_clipboard(g_mdns_url);
    show_notification("crossdrop", "mDNS URL copied to clipboard");
}

static LRESULT CALLBACK tray_wnd_proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    if (msg == WM_TRAYICON) {
        if (lp == WM_RBUTTONUP || lp == WM_CONTEXTMENU) {
            POINT pt;
            GetCursorPos(&pt);
            HMENU menu = CreatePopupMenu();
            AppendMenuA(menu, MF_STRING, ID_TRAY_SHOW, "Open crossdrop (QR Code)");
            AppendMenuA(menu, MF_STRING, ID_TRAY_OPEN, "Open Drop Folder");
            AppendMenuA(menu, MF_STRING, ID_TRAY_COPY_URL, "Copy URL");
            AppendMenuA(menu, MF_SEPARATOR, 0, NULL);
            AppendMenuA(menu, MF_STRING, ID_TRAY_EXIT, "Exit crossdrop");
            SetForegroundWindow(hwnd);
            int cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, pt.x, pt.y, 0, hwnd, NULL);
            DestroyMenu(menu);
            if (cmd == ID_TRAY_SHOW) {
                ui_show_main_window(g_mdns_url, g_drop_dir, open_drop_folder_cb, copy_url_cb);
            } else if (cmd == ID_TRAY_OPEN) {
                open_drop_folder_cb();
            } else if (cmd == ID_TRAY_COPY_URL) {
                copy_url_cb();
            } else if (cmd == ID_TRAY_EXIT) {
                DestroyWindow(hwnd);
            }
        } else if (lp == WM_LBUTTONUP || lp == WM_LBUTTONDBLCLK) {
            ui_show_main_window(g_mdns_url, g_drop_dir, open_drop_folder_cb, copy_url_cb);
        }
        return 0;
    } else if (msg == WM_DESTROY) {
        if (g_tray_ready) {
            Shell_NotifyIconA(NIM_DELETE, &g_nid);
            g_tray_ready = 0;
        }
        if (g_listen_sock != INVALID_SOCKET) {
            closesocket(g_listen_sock);
            g_listen_sock = INVALID_SOCKET;
        }
        PostQuitMessage(0);
        return 0;
    }
    return DefWindowProcA(hwnd, msg, wp, lp);
}

static void init_tray_icon(void) {
    HINSTANCE hinst = GetModuleHandleA(NULL);
    WNDCLASSA wc;
    memset(&wc, 0, sizeof(wc));
    wc.lpfnWndProc = tray_wnd_proc;
    wc.hInstance = hinst;
    wc.lpszClassName = "CrossDropTrayClass";
    RegisterClassA(&wc);

    g_hwnd = CreateWindowExA(0, wc.lpszClassName, "crossdrop", 0, 0, 0, 0, 0, NULL, NULL, hinst, NULL);
    if (!g_hwnd) return;

    memset(&g_nid, 0, sizeof(g_nid));
    g_nid.cbSize = sizeof(NOTIFYICONDATAA);
    g_nid.hWnd = g_hwnd;
    g_nid.uID = 1;
    g_nid.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
    g_nid.uCallbackMessage = WM_TRAYICON;
    g_nid.hIcon = LoadIconA(hinst, MAKEINTRESOURCEA(1));
    if (!g_nid.hIcon) g_nid.hIcon = LoadIconA(NULL, IDI_APPLICATION);
    snprintf(g_nid.szTip, sizeof(g_nid.szTip), "crossdrop - http://%s.local:%d", g_hostname, g_port);
    if (Shell_NotifyIconA(NIM_ADD, &g_nid)) {
        g_tray_ready = 1;
    }
}

static void format_size(int64_t bytes, char *out, size_t out_size) {
    if (bytes < 1024) {
        snprintf(out, out_size, "%lld B", (long long)bytes);
    } else if (bytes < 1024 * 1024) {
        snprintf(out, out_size, "%.1f KB", (double)bytes / 1024.0);
    } else if (bytes < 1024LL * 1024 * 1024) {
        snprintf(out, out_size, "%.1f MB", (double)bytes / (1024.0 * 1024.0));
    } else {
        snprintf(out, out_size, "%.2f GB", (double)bytes / (1024.0 * 1024.0 * 1024.0));
    }
}

static const char *detect_ext_from_header_or_magic(const char *headers,
                                                    const unsigned char *buf,
                                                    size_t len) {
    /* 1. Sniff magic bytes (most reliable for iOS Shortcuts) */
    if (len >= 12 && memcmp(buf + 4, "ftyp", 4) == 0) {
        if (memcmp(buf + 8, "qt  ", 4) == 0) return ".mov";
        if (memcmp(buf + 8, "heic", 4) == 0 || memcmp(buf + 8, "heix", 4) == 0 ||
            memcmp(buf + 8, "mif1", 4) == 0 || memcmp(buf + 8, "hevc", 4) == 0) return ".heic";
        if (memcmp(buf + 8, "M4A ", 4) == 0) return ".m4a";
        return ".mp4";
    }
    if (len >= 3 && buf[0] == 0xFF && buf[1] == 0xD8 && buf[2] == 0xFF) return ".jpg";
    if (len >= 8 && memcmp(buf, "\x89PNG\r\n\x1a\n", 8) == 0) return ".png";
    if (len >= 4 && memcmp(buf, "GIF8", 4) == 0) return ".gif";
    if (len >= 12 && memcmp(buf, "RIFF", 4) == 0 && memcmp(buf + 8, "WEBP", 4) == 0) return ".webp";
    if (len >= 12 && memcmp(buf, "RIFF", 4) == 0 && memcmp(buf + 8, "WAVE", 4) == 0) return ".wav";
    if (len >= 4 && memcmp(buf, "%PDF", 4) == 0) return ".pdf";
    if (len >= 4 && memcmp(buf, "PK\x03\x04", 4) == 0) return ".zip";
    if (len >= 3 && memcmp(buf, "ID3", 3) == 0) return ".mp3";
    if (len >= 2 && buf[0] == 0xFF && (buf[1] & 0xE0) == 0xE0) return ".mp3";
    if (len >= 2 && buf[0] == 0x1F && buf[1] == 0x8B) return ".gz";

    /* 2. Fallback to Content-Type header */
    const char *ct = find_header_value(headers, "Content-Type");
    if (ct) {
        if (_strnicmp(ct, "video/mp4", 9) == 0) return ".mp4";
        if (_strnicmp(ct, "video/quicktime", 15) == 0) return ".mov";
        if (_strnicmp(ct, "image/jpeg", 10) == 0) return ".jpg";
        if (_strnicmp(ct, "image/heic", 10) == 0) return ".heic";
        if (_strnicmp(ct, "image/png", 9) == 0) return ".png";
        if (_strnicmp(ct, "image/gif", 9) == 0) return ".gif";
        if (_strnicmp(ct, "image/webp", 10) == 0) return ".webp";
        if (_strnicmp(ct, "application/pdf", 15) == 0) return ".pdf";
        if (_strnicmp(ct, "application/zip", 15) == 0) return ".zip";
        if (_strnicmp(ct, "audio/mpeg", 10) == 0) return ".mp3";
        if (_strnicmp(ct, "audio/mp4", 9) == 0) return ".m4a";
        if (_strnicmp(ct, "text/plain", 10) == 0) return ".txt";
        if (_strnicmp(ct, "application/json", 16) == 0) return ".json";
    }
    return "";
}

static int has_extension(const char *name) {
    const char *dot = strrchr(name, '.');
    if (!dot || dot == name || dot[1] == '\0') return 0;
    const char *ext = dot + 1;
    size_t len = strlen(ext);
    /* Avoid treating timestamp suffixes like ".51" in "23.11.51" as extensions */
    if (len < 1 || len > 8) return 0;
    int has_letter = 0;
    for (size_t i = 0; i < len; i++) {
        unsigned char c = (unsigned char)ext[i];
        if (!isalnum(c)) return 0;
        if (isalpha(c)) has_letter = 1;
    }
    return has_letter;
}

static void handle_upload_raw(SOCKET s, const char *query, const char *headers,
                              const char *initial_body, size_t initial_len) {
    const char *cl_val = find_header_value(headers, "Content-Length");
    int64_t content_len = cl_val ? _atoi64(cl_val) : -1;
    if (content_len <= 0) {
        send_response(s, 400, "Bad Request", "text/plain", "Empty upload", 12);
        return;
    }

    char qname[MAX_PATH], safe[MAX_PATH], dest[MAX_PATH];
    extract_query_param(query, "name", qname, sizeof(qname));
    if (!qname[0]) {
        /* Fallback: check X-Filename header (handy for iOS Shortcuts) */
        const char *xf = find_header_value(headers, "X-Filename");
        if (xf) {
            const char *eol = strstr(xf, "\r\n");
            size_t flen = eol ? (size_t)(eol - xf) : strlen(xf);
            if (flen >= sizeof(qname)) flen = sizeof(qname) - 1;
            memcpy(qname, xf, flen);
            qname[flen] = '\0';
        }
    }
    sanitize_filename(qname, safe, sizeof(safe));

    /* Read initial sniff buffer (up to 64 bytes) so we can auto-detect missing extensions */
    unsigned char sniff[64];
    size_t sniff_len = 0;
    if (initial_len > 0) {
        size_t take = (initial_len > (size_t)content_len) ? (size_t)content_len : initial_len;
        if (take > sizeof(sniff)) take = sizeof(sniff);
        memcpy(sniff, initial_body, take);
        sniff_len = take;
    } else if (content_len > 0) {
        int want = (int)((content_len > (int64_t)sizeof(sniff)) ? (int64_t)sizeof(sniff) : content_len);
        int n = recv(s, (char *)sniff, want, 0);
        if (n > 0) sniff_len = (size_t)n;
    }

    if (!has_extension(safe)) {
        const char *ext = detect_ext_from_header_or_magic(headers, sniff, sniff_len);
        if (ext[0]) {
            size_t cur = strlen(safe);
            if (cur + strlen(ext) < sizeof(safe)) {
                strcat(safe, ext);
            }
        }
    }

    char size_str[64];
    format_size(content_len, size_str, sizeof(size_str));

    /* Modern AirDrop-style bottom-right Accept card (unless --auto-accept is set) */
    if (!g_auto_accept) {
        if (!ui_prompt_accept_card(safe, size_str)) {
            printf("[declined] %s (%s)\n", safe, size_str);
            fflush(stdout);
            send_response(s, 403, "Forbidden", "text/plain", "Declined by user", 16);
            return;
        }
    }

    unique_dest_path(safe, dest, sizeof(dest));

    FILE *f = fopen(dest, "wb");
    if (!f) {
        send_response(s, 500, "Internal Error", "text/plain", "Cannot write file", 17);
        return;
    }

    int64_t written = 0;
    if (initial_len > 0) {
        size_t take = (initial_len > (size_t)content_len) ? (size_t)content_len : initial_len;
        fwrite(initial_body, 1, take, f);
        written += (int64_t)take;
    } else if (sniff_len > 0) {
        fwrite(sniff, 1, sniff_len, f);
        written += (int64_t)sniff_len;
    }

    char buf[IO_BUF];
    while (written < content_len) {
        int want = (int)((content_len - written > IO_BUF) ? IO_BUF : (content_len - written));
        int n = recv(s, buf, want, 0);
        if (n <= 0) break;
        fwrite(buf, 1, (size_t)n, f);
        written += n;
    }
    fclose(f);

    if (written != content_len) {
        DeleteFileA(dest);
        send_response(s, 400, "Bad Request", "text/plain", "Incomplete upload", 17);
        return;
    }

    printf("[received] %s (%s)\n", dest, size_str);
    fflush(stdout);

    /* Non-blocking Windows notification after success */
    char notif[MAX_PATH + 80];
    snprintf(notif, sizeof(notif), "%s (%s) saved to CrossDrop", safe, size_str);
    show_notification("crossdrop - File Received", notif);

    char resp[MAX_PATH + 96];
    int rlen = snprintf(resp, sizeof(resp), "{\"ok\":true,\"file\":\"%s\",\"bytes\":%lld}",
                        safe, (long long)written);
    send_response(s, 200, "OK", "application/json", resp, (size_t)rlen);
}

/* ---------- Client thread ---------- */

static DWORD WINAPI client_thread(LPVOID param) {
    SOCKET s = (SOCKET)(uintptr_t)param;
    DWORD timeout = 30000;
    setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, (const char *)&timeout, sizeof(timeout));

    char *hdr_buf = (char *)malloc(MAX_HDR + 1);
    if (!hdr_buf) { closesocket(s); return 0; }

    size_t got = 0;
    char *body_start = NULL;
    while (got < MAX_HDR) {
        int n = recv(s, hdr_buf + got, (int)(MAX_HDR - got), 0);
        if (n <= 0) break;
        got += (size_t)n;
        hdr_buf[got] = '\0';
        body_start = strstr(hdr_buf, "\r\n\r\n");
        if (body_start) break;
    }

    if (!body_start) {
        free(hdr_buf);
        closesocket(s);
        return 0;
    }

    *body_start = '\0';
    const char *initial_body = body_start + 4;
    size_t initial_len = got - (size_t)(initial_body - hdr_buf);

    /* Parse request line: METHOD TARGET HTTP/1.x */
    char method[16] = {0}, target[1024] = {0};
    if (sscanf(hdr_buf, "%15s %1023s", method, target) != 2) {
        send_response(s, 400, "Bad Request", "text/plain", "Malformed request", 17);
        free(hdr_buf);
        closesocket(s);
        return 0;
    }

    char *query = strchr(target, '?');
    if (query) { *query = '\0'; query++; }

    const char *headers = strstr(hdr_buf, "\r\n");
    headers = headers ? headers + 2 : "";

    if (strcmp(method, "GET") == 0 && strcmp(target, "/") == 0) {
        send_response(s, 200, "OK", "text/html; charset=utf-8", HTML_PAGE, strlen(HTML_PAGE));
    } else if (strcmp(method, "GET") == 0 && strcmp(target, "/api/files") == 0) {
        handle_list_files(s);
    } else if (strcmp(method, "GET") == 0 && strncmp(target, "/download/", 10) == 0) {
        handle_download(s, target + 10);
    } else if (strcmp(method, "POST") == 0 &&
               (strcmp(target, "/api/upload") == 0 || strcmp(target, "/upload") == 0)) {
        handle_upload_raw(s, query, headers, initial_body, initial_len);
    } else if (strcmp(method, "OPTIONS") == 0) {
        send_response(s, 204, "No Content", "text/plain", "", 0);
    } else {
        send_response(s, 404, "Not Found", "text/plain", "Not found", 9);
    }

    free(hdr_buf);
    closesocket(s);
    return 0;
}

static DWORD WINAPI accept_loop_thread(LPVOID param) {
    (void)param;
    while (g_listen_sock != INVALID_SOCKET) {
        SOCKET client = accept(g_listen_sock, NULL, NULL);
        if (client == INVALID_SOCKET) break;
        HANDLE th = CreateThread(NULL, 0, client_thread, (LPVOID)(uintptr_t)client, 0, NULL);
        if (th) CloseHandle(th);
        else closesocket(client);
    }
    return 0;
}

int main(int argc, char **argv) {
    /* Enforce single instance so duplicate tray icons never appear */
    HANDLE mutex = CreateMutexA(NULL, TRUE, "Local\\CrossDropSingleInstance");
    if (mutex && GetLastError() == ERROR_ALREADY_EXISTS) {
        CloseHandle(mutex);
        return 0;
    }

    init_default_drop_dir();
    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "--port") == 0 && i + 1 < argc) {
            g_port = atoi(argv[++i]);
        } else if (strcmp(argv[i], "--dir") == 0 && i + 1 < argc) {
            snprintf(g_drop_dir, sizeof(g_drop_dir), "%s", argv[++i]);
        } else if (strcmp(argv[i], "--auto-accept") == 0) {
            g_auto_accept = 1;
        } else if (strcmp(argv[i], "--help") == 0 || strcmp(argv[i], "-h") == 0) {
            printf("Usage: crossdrop.exe [--port 8770] [--dir <path>] [--auto-accept]\n");
            return 0;
        }
    }

    ensure_dir_exists(g_drop_dir);
    ensure_firewall_rule(g_port);
    ensure_start_menu_shortcut();
    if (!startup_is_enabled()) {
        startup_set_enabled(1);
    }

    WSADATA wsa;
    if (WSAStartup(MAKEWORD(2, 2), &wsa) != 0) {
        return 1;
    }

    detect_lan_ip();
    snprintf(g_mdns_url, sizeof(g_mdns_url), "http://%s.local:%d", g_hostname, g_port);
    ui_enable_dark_menus();

    g_listen_sock = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
    if (g_listen_sock == INVALID_SOCKET) {
        WSACleanup();
        return 1;
    }

    int opt = 1;
    setsockopt(g_listen_sock, SOL_SOCKET, SO_REUSEADDR, (const char *)&opt, sizeof(opt));

    struct sockaddr_in addr;
    memset(&addr, 0, sizeof(addr));
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = INADDR_ANY;
    addr.sin_port = htons((u_short)g_port);

    if (bind(g_listen_sock, (struct sockaddr *)&addr, sizeof(addr)) == SOCKET_ERROR) {
        char err[128];
        snprintf(err, sizeof(err), "Port %d is already in use.", g_port);
        MessageBoxA(NULL, err, "crossdrop", MB_OK | MB_ICONERROR);
        closesocket(g_listen_sock);
        WSACleanup();
        return 1;
    }

    if (listen(g_listen_sock, SOMAXCONN) == SOCKET_ERROR) {
        closesocket(g_listen_sock);
        WSACleanup();
        return 1;
    }

    init_tray_icon();

    char ready_msg[320];
    snprintf(ready_msg, sizeof(ready_msg), "Running at http://%s.local:%d", g_hostname, g_port);
    show_notification("crossdrop is ready", ready_msg);

    HANDLE srv = CreateThread(NULL, 0, accept_loop_thread, NULL, 0, NULL);
    if (srv) CloseHandle(srv);

    /* Main thread pumps Win32 tray messages so icon + right-click menu + notifications work */
    MSG msg;
    while (GetMessageA(&msg, NULL, 0, 0) > 0) {
        TranslateMessage(&msg);
        DispatchMessageA(&msg);
    }

    WSACleanup();
    return 0;
}
