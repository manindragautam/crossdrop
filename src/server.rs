//! Secure, multithreaded HTTP/HTTPS (Windows SChannel) server for crossdrop.
//!
//! Security hardening for private & public Wi-Fi:
//! - Optional TLS/HTTPS using a local Root CA + Windows SChannel (`native-tls`)
//! - CSPRNG pairing key (`?k=<token>`, `X-CrossDrop-Key` header, or `HttpOnly; SameSite=Strict` cookie)
//! - Constant-time token comparison (`ct_eq`)
//! - Per-IP rate limiting (5 failures/min -> 5 min lockout)
//! - Strict security headers (no wildcard CORS, nosniff, DENY framing, CSP, no-referrer)
//! - Max concurrent connection cap (32 threads) & max upload cap (4 GB)
//! - Atomic `.part` temp file streaming (64 KB buffer, zero OOM risk)
//! - Canonical path containment on downloads (blocks traversal, symlinks, reserved names)

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::Duration;

use native_tls::TlsAcceptor;

use crate::security::{ct_eq, resolve_contained_file, sanitize_filename, RateLimiter};
use crate::tls::read_ca_cer;
use crate::ui::prompt_accept_card;

const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_UPLOAD_BYTES: u64 = 4 * 1024 * 1024 * 1024; // 4 GB
const MAX_CONCURRENT_CLIENTS: usize = 32;
const IO_BUF_SIZE: usize = 64 * 1024;

pub struct ServerState {
    pub drop_dir: PathBuf,
    pub auto_accept: bool,
    pub token: RwLock<String>,
    pub limiter: RateLimiter,
    pub active_clients: AtomicUsize,
    pub tls: Option<TlsAcceptor>,
    pub notify_fn: fn(&str, &str),
}

impl ServerState {
    pub fn current_token(&self) -> String {
        self.token.read().map(|t| t.clone()).unwrap_or_default()
    }

    pub fn set_token(&self, new_tok: String) {
        if let Ok(mut t) = self.token.write() {
            *t = new_tok;
        }
    }

    pub fn is_https(&self) -> bool {
        self.tls.is_some()
    }
}

pub fn run_server(listener: TcpListener, state: Arc<ServerState>) {
    for incoming in listener.incoming() {
        let Ok(stream) = incoming else { continue };
        let cur = state.active_clients.load(Ordering::Relaxed);
        if cur >= MAX_CONCURRENT_CLIENTS {
            drop(stream);
            continue;
        }
        state.active_clients.fetch_add(1, Ordering::Relaxed);
        let st = Arc::clone(&state);
        thread::spawn(move || {
            let _guard = ClientGuard(&st);
            let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(60)));
            let peer_ip = stream
                .peer_addr()
                .map(|a| a.ip())
                .unwrap_or(IpAddr::from([127, 0, 0, 1]));

            if let Some(acceptor) = &st.tls {
                match acceptor.accept(stream) {
                    Ok(tls_stream) => handle_conn(tls_stream, peer_ip, &st),
                    Err(_) => {
                        // Client rejected untrusted cert or closed TLS handshake
                    }
                }
            } else {
                handle_conn(stream, peer_ip, &st);
            }
        });
    }
}

struct ClientGuard<'a>(&'a ServerState);
impl Drop for ClientGuard<'_> {
    fn drop(&mut self) {
        self.0.active_clients.fetch_sub(1, Ordering::Relaxed);
    }
}

fn handle_conn<S: Read + Write>(stream: S, peer_ip: IpAddr, state: &ServerState) {
    let mut reader = BufReader::with_capacity(IO_BUF_SIZE, stream);

    if state.limiter.is_locked(peer_ip) {
        send_response(
            reader.get_mut(),
            429,
            "Too Many Requests",
            "text/plain; charset=utf-8",
            b"Too many invalid attempts. Try again in 5 minutes.",
            &[],
        );
        return;
    }

    let mut request_line = String::new();
    match read_bounded_line(&mut reader, 2048, &mut request_line) {
        Ok(n) if n > 0 => {}
        _ => return,
    }
    let mut parts = request_line.split_whitespace();
    let Some(method) = parts.next() else { return };
    let Some(raw_target) = parts.next() else { return };
    let method = method.to_string();
    let raw_target = raw_target.to_string();

    let mut headers: Vec<(String, String)> = Vec::new();
    let mut total_hdr = request_line.len();
    loop {
        let mut line = String::new();
        match read_bounded_line(&mut reader, 4096, &mut line) {
            Ok(0) => return,
            Err(_) => {
                send_response(
                    reader.get_mut(),
                    431,
                    "Request Header Fields Too Large",
                    "text/plain",
                    b"Header too large",
                    &[],
                );
                return;
            }
            Ok(n) => {
                total_hdr += n;
                if total_hdr > MAX_HEADER_BYTES {
                    send_response(
                        reader.get_mut(),
                        431,
                        "Request Header Fields Too Large",
                        "text/plain",
                        b"Headers too large",
                        &[],
                    );
                    return;
                }
                let trimmed = line.trim_end_matches(['\r', '\n']);
                if trimmed.is_empty() {
                    break;
                }
                if let Some((k, v)) = trimmed.split_once(':') {
                    headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
                }
            }
        }
    }

    let (path, query) = match raw_target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (raw_target.as_str(), ""),
    };

    // Public CA certificate download is intentionally unauthenticated (contains no secret key)
    if method == "GET" && path == "/ca.cer" {
        if let Some(ca_bytes) = read_ca_cer() {
            send_response(
                reader.get_mut(),
                200,
                "OK",
                "application/x-x509-ca-cert",
                &ca_bytes,
                &[("Content-Disposition", "attachment; filename=\"crossdrop-CA.cer\"")],
            );
        } else {
            send_response(reader.get_mut(), 404, "Not Found", "text/plain", b"HTTPS not enabled", &[]);
        }
        return;
    }

    let expected_tok = state.current_token();
    let q_tok = query_param(query, "k");
    let h_tok = header_value(&headers, "x-crossdrop-key").map(|s| s.to_string());
    let c_tok = cookie_value(&headers, "cd_tok");
    let supplied_tok = q_tok.as_deref().or(h_tok.as_deref()).or(c_tok.as_deref());

    let authed = supplied_tok.is_some_and(|t| ct_eq(t, &expected_tok));
    if !authed {
        if path != "/favicon.ico" {
            state.limiter.record_failure(peer_ip);
        }
        send_response(
            reader.get_mut(),
            401,
            "Unauthorized",
            "text/html; charset=utf-8",
            UNAUTHORIZED_HTML.as_bytes(),
            &[],
        );
        return;
    }

    state.limiter.record_success(peer_ip);

    match (method.as_str(), path) {
        ("GET", "/") => {
            let secure_attr = if state.is_https() { "; Secure" } else { "" };
            let cookie_hdr = format!("cd_tok={expected_tok}; Path=/; HttpOnly; SameSite=Strict{secure_attr}");
            let mode_badge = if state.is_https() {
                "<span class=\"badge\">HTTPS · Paired</span>"
            } else {
                "<span class=\"badge\">Paired</span>"
            };
            let tls_card = if state.is_https() { TLS_CARD_HTML } else { "" };
            let html = HTML_PAGE
                .replace("__TOKEN__", &expected_tok)
                .replace("__MODE_BADGE__", mode_badge)
                .replace("__TLS_CARD__", tls_card);
            send_response(
                reader.get_mut(),
                200,
                "OK",
                "text/html; charset=utf-8",
                html.as_bytes(),
                &[("Set-Cookie", cookie_hdr.as_str())],
            );
        }
        ("GET", "/api/files") => handle_list_files(reader.get_mut(), &state.drop_dir),
        ("GET", p) if p.starts_with("/download/") => {
            let encoded = &p["/download/".len()..];
            handle_download(reader.get_mut(), &state.drop_dir, encoded);
        }
        ("POST", "/api/upload") | ("POST", "/upload") => {
            handle_upload(&mut reader, state, query, &headers, peer_ip);
        }
        _ => send_response(reader.get_mut(), 404, "Not Found", "text/plain", b"Not found", &[]),
    }
}

fn read_bounded_line<R: Read>(reader: &mut BufReader<R>, max: usize, out: &mut String) -> std::io::Result<usize> {
    out.clear();
    let mut total = 0;
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            return Ok(total);
        }
        let pos = buf.iter().position(|&b| b == b'\n');
        let take = pos.map(|i| i + 1).unwrap_or(buf.len());
        if total + take > max {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "line too long"));
        }
        out.push_str(&String::from_utf8_lossy(&buf[..take]));
        reader.consume(take);
        total += take;
        if pos.is_some() {
            return Ok(total);
        }
    }
}

fn send_response<W: Write>(
    stream: &mut W,
    status: u16,
    reason: &str,
    ctype: &str,
    body: &[u8],
    extra_headers: &[(&str, &str)],
) {
    let mut hdr = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {ctype}\r\n\
         Content-Length: {}\r\n\
         X-Content-Type-Options: nosniff\r\n\
         X-Frame-Options: DENY\r\n\
         Referrer-Policy: no-referrer\r\n\
         Cache-Control: no-store\r\n\
         Content-Security-Policy: default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'\r\n\
         Connection: close\r\n",
        body.len()
    );
    for (k, v) in extra_headers {
        hdr.push_str(k);
        hdr.push_str(": ");
        hdr.push_str(v);
        hdr.push_str("\r\n");
    }
    hdr.push_str("\r\n");
    let _ = stream.write_all(hdr.as_bytes());
    if !body.is_empty() {
        let _ = stream.write_all(body);
    }
    let _ = stream.flush();
}

fn header_value<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

fn cookie_value(headers: &[(String, String)], key: &str) -> Option<String> {
    let raw = header_value(headers, "cookie")?;
    for part in raw.split(';') {
        if let Some((k, v)) = part.trim().split_once('=') {
            if k.trim() == key {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(url_decode(v));
            }
        }
    }
    None
}

fn url_decode(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(10 + b - b'a'),
        b'A'..=b'F' => Some(10 + b - b'A'),
        _ => None,
    }
}

fn json_escape(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    for ch in src.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

fn has_extension(name: &str) -> bool {
    let Some((_, ext)) = name.rsplit_once('.') else { return false };
    if ext.is_empty() || ext.len() > 8 || (name.starts_with('.') && name.matches('.').count() == 1) {
        return false;
    }
    ext.bytes().all(|b| b.is_ascii_alphanumeric()) && ext.bytes().any(|b| b.is_ascii_alphabetic())
}

fn detect_extension(headers: &[(String, String)], buf: &[u8]) -> &'static str {
    if buf.len() >= 12 && &buf[4..8] == b"ftyp" {
        return match &buf[8..12] {
            b"qt  " => ".mov",
            b"heic" | b"heix" | b"mif1" | b"hevc" => ".heic",
            b"M4A " => ".m4a",
            _ => ".mp4",
        };
    }
    if buf.starts_with(&[0xFF, 0xD8, 0xFF]) { return ".jpg"; }
    if buf.starts_with(b"\x89PNG\r\n\x1a\n") { return ".png"; }
    if buf.starts_with(b"GIF8") { return ".gif"; }
    if buf.len() >= 12 && &buf[0..4] == b"RIFF" && &buf[8..12] == b"WEBP" { return ".webp"; }
    if buf.len() >= 12 && &buf[0..4] == b"RIFF" && &buf[8..12] == b"WAVE" { return ".wav"; }
    if buf.starts_with(b"%PDF") { return ".pdf"; }
    if buf.starts_with(&[b'P', b'K', 0x03, 0x04]) { return ".zip"; }
    if buf.starts_with(b"ID3") || (buf.len() >= 2 && buf[0] == 0xFF && (buf[1] & 0xE0) == 0xE0) {
        return ".mp3";
    }
    if buf.starts_with(&[0x1F, 0x8B]) { return ".gz"; }

    if let Some(ct) = header_value(headers, "content-type") {
        let lower = ct.to_ascii_lowercase();
        for (prefix, ext) in [
            ("video/mp4", ".mp4"),
            ("video/quicktime", ".mov"),
            ("image/jpeg", ".jpg"),
            ("image/heic", ".heic"),
            ("image/png", ".png"),
            ("image/gif", ".gif"),
            ("image/webp", ".webp"),
            ("application/pdf", ".pdf"),
            ("application/zip", ".zip"),
            ("audio/mpeg", ".mp3"),
            ("audio/mp4", ".m4a"),
            ("text/plain", ".txt"),
            ("application/json", ".json"),
        ] {
            if lower.starts_with(prefix) {
                return ext;
            }
        }
    }
    ""
}

fn unique_dest_path(drop_dir: &Path, safe_name: &str) -> PathBuf {
    let first = drop_dir.join(safe_name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match safe_name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (safe_name, String::new()),
    };
    for idx in 1..10_000 {
        let candidate = drop_dir.join(format!("{stem} ({idx}){ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    first
}

fn handle_list_files<W: Write>(out: &mut W, drop_dir: &Path) {
    let mut entries = Vec::new();
    if let Ok(rd) = fs::read_dir(drop_dir) {
        for item in rd.flatten() {
            let Ok(meta) = item.metadata() else { continue };
            if !meta.is_file() {
                continue;
            }
            let name = item.file_name().to_string_lossy().into_owned();
            if name.ends_with(".crossdrop.part") {
                continue;
            }
            entries.push(format!(
                "{{\"name\":\"{}\",\"size\":{}}}",
                json_escape(&name),
                meta.len()
            ));
        }
    }
    let json = format!("[{}]", entries.join(","));
    send_response(out, 200, "OK", "application/json", json.as_bytes(), &[]);
}

fn handle_download<W: Write>(out: &mut W, drop_dir: &Path, encoded_name: &str) {
    let safe = sanitize_filename(&url_decode(encoded_name));
    let Some(full) = resolve_contained_file(drop_dir, &safe) else {
        send_response(out, 404, "Not Found", "text/plain", b"Not found", &[]);
        return;
    };
    let Ok(mut file) = File::open(&full) else {
        send_response(out, 404, "Not Found", "text/plain", b"Not found", &[]);
        return;
    };
    let fsize = file.metadata().map(|m| m.len()).unwrap_or(0);
    let hdr = format!(
        "HTTP/1.1 200 OK\r\n\
         Content-Type: application/octet-stream\r\n\
         Content-Disposition: attachment; filename=\"{safe}\"\r\n\
         Content-Length: {fsize}\r\n\
         X-Content-Type-Options: nosniff\r\n\
         Cache-Control: no-store\r\n\
         Connection: close\r\n\r\n"
    );
    if out.write_all(hdr.as_bytes()).is_err() {
        return;
    }
    let mut buf = vec![0u8; IO_BUF_SIZE];
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if out.write_all(&buf[..n]).is_err() {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let _ = out.flush();
}

fn handle_upload<S: Read + Write>(
    reader: &mut BufReader<S>,
    state: &ServerState,
    query: &str,
    headers: &[(String, String)],
    peer_ip: IpAddr,
) {
    let content_len: u64 = match header_value(headers, "content-length").and_then(|v| v.parse().ok()) {
        Some(n) if n > 0 && n <= MAX_UPLOAD_BYTES => n,
        Some(0) => {
            send_response(reader.get_mut(), 400, "Bad Request", "text/plain", b"Empty upload", &[]);
            return;
        }
        Some(_) => {
            send_response(reader.get_mut(), 413, "Payload Too Large", "text/plain", b"File exceeds 4 GB limit", &[]);
            return;
        }
        None => {
            send_response(reader.get_mut(), 411, "Length Required", "text/plain", b"Content-Length required", &[]);
            return;
        }
    };

    let raw_name = query_param(query, "name")
        .filter(|s| !s.is_empty())
        .or_else(|| header_value(headers, "x-filename").map(|s| s.to_string()))
        .unwrap_or_default();
    let mut safe = sanitize_filename(&raw_name);

    let sniff_want = (content_len as usize).min(64);
    let mut sniff = vec![0u8; sniff_want];
    let sniff_read = read_exact_up_to(reader, &mut sniff);
    sniff.truncate(sniff_read);

    if !has_extension(&safe) {
        let ext = detect_extension(headers, &sniff);
        if !ext.is_empty() {
            safe.push_str(ext);
        }
    }

    let size_str = format_size(content_len);
    if !state.auto_accept && !prompt_accept_card(&safe, &size_str, &peer_ip.to_string()) {
        send_response(reader.get_mut(), 403, "Forbidden", "text/plain", b"Declined by user", &[]);
        return;
    }

    let dest = unique_dest_path(&state.drop_dir, &safe);
    let tmp = dest.with_extension("crossdrop.part");
    let Ok(mut file) = File::create(&tmp) else {
        send_response(reader.get_mut(), 500, "Internal Error", "text/plain", b"Cannot write file", &[]);
        return;
    };

    let mut written = 0u64;
    if !sniff.is_empty() {
        if file.write_all(&sniff).is_err() {
            let _ = fs::remove_file(&tmp);
            send_response(reader.get_mut(), 500, "Internal Error", "text/plain", b"Write error", &[]);
            return;
        }
        written += sniff.len() as u64;
    }

    let mut buf = vec![0u8; IO_BUF_SIZE];
    while written < content_len {
        let want = ((content_len - written) as usize).min(IO_BUF_SIZE);
        match reader.read(&mut buf[..want]) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if file.write_all(&buf[..n]).is_err() {
                    let _ = fs::remove_file(&tmp);
                    send_response(reader.get_mut(), 500, "Internal Error", "text/plain", b"Write error", &[]);
                    return;
                }
                written += n as u64;
            }
        }
    }
    drop(file);

    if written != content_len {
        let _ = fs::remove_file(&tmp);
        send_response(reader.get_mut(), 400, "Bad Request", "text/plain", b"Incomplete upload", &[]);
        return;
    }

    if fs::rename(&tmp, &dest).is_err() {
        let _ = fs::remove_file(&tmp);
        send_response(reader.get_mut(), 500, "Internal Error", "text/plain", b"Finalize error", &[]);
        return;
    }

    let msg = format!("{safe} ({size_str}) saved to CrossDrop");
    (state.notify_fn)("crossdrop - File Received", &msg);

    let resp = format!("{{\"ok\":true,\"file\":\"{}\",\"bytes\":{written}}}", json_escape(&safe));
    send_response(reader.get_mut(), 200, "OK", "application/json", resp.as_bytes(), &[]);
}

fn read_exact_up_to<R: Read>(reader: &mut BufReader<R>, buf: &mut [u8]) -> usize {
    let mut got = 0;
    while got < buf.len() {
        match reader.read(&mut buf[got..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => got += n,
        }
    }
    got
}

const UNAUTHORIZED_HTML: &str = r##"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>crossdrop - Pairing Required</title>
<style>body{margin:0;padding:32px 20px;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;background:#0f1115;color:#eef1f6;text-align:center}
.card{max-width:420px;margin:60px auto;background:#171a21;border:1px solid #262b36;border-radius:16px;padding:24px}
h1{margin:0 0 8px;font-size:20px}p{margin:0;color:#9aa3b2;font-size:14px;line-height:1.5}</style></head>
<body><div class="card"><h1>Pairing Key Required</h1>
<p>Scan the QR code in the <b>crossdrop</b> tray window on your Windows PC to connect securely.</p></div></body></html>"##;

const TLS_CARD_HTML: &str = r##"<div class="card"><div class="ctitle">One-Time iPhone HTTPS Trust</div>
<div class="steps">
<b>1.</b> Tap <b>Download CA Certificate</b> below &rarr; tap <b>Allow</b>.<br>
<b>2.</b> Open iPhone <b>Settings</b> &rarr; <b>Profile Downloaded</b> &rarr; tap <b>Install</b>.<br>
<b>3.</b> Go to <b>Settings &rarr; General &rarr; About &rarr; Certificate Trust Settings</b> &rarr; turn ON <b>crossdrop Local CA</b>.
</div>
<a class="btn btn-sec" href="/ca.cer" style="margin-top:12px">Download CA Certificate (iPhone)</a></div>"##;

const HTML_PAGE: &str = r##"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>crossdrop</title>
<style>
:root{--bg:#0f1115;--card:#171a21;--text:#eef1f6;--muted:#9aa3b2;--accent:#3b82f6;--ok:#22c55e;--err:#ef4444;}
*{box-sizing:border-box}body{margin:0;padding:20px;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;background:var(--bg);color:var(--text)}
.wrap{max-width:520px;margin:0 auto}
h1{margin:0 0 4px;font-size:24px;letter-spacing:-0.02em}
.sub{color:var(--muted);font-size:13px;margin-bottom:20px}
.card{background:var(--card);border:1px solid #262b36;border-radius:16px;padding:18px;margin-bottom:16px}
.ctitle{font-weight:600;font-size:15px;margin-bottom:8px}
.steps{font-size:13px;color:var(--muted);line-height:1.65}
.btn{display:flex;align-items:center;justify-content:center;width:100%;padding:14px 16px;border-radius:12px;background:var(--accent);color:#fff;font-weight:600;font-size:15px;border:none;cursor:pointer;text-decoration:none}
.btn-sec{background:#262b36}
.btn:active{opacity:.85}
input[type=file]{display:none}
.bar{height:8px;background:#262b36;border-radius:99px;overflow:hidden;margin-top:12px;display:none}
.fill{height:100%;width:0;background:var(--ok);transition:width .1s}
#status{margin-top:10px;font-size:13px;color:var(--muted);min-height:18px}
.list{list-style:none;margin:0;padding:0}
.item{display:flex;justify-content:space-between;align-items:center;padding:10px 0;border-bottom:1px solid #262b36;gap:12px}
.item:last-child{border-bottom:none}
.name{font-size:14px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;flex:1}
.meta{font-size:12px;color:var(--muted);white-space:nowrap}
.dl{color:var(--accent);font-size:13px;font-weight:600;text-decoration:none;white-space:nowrap}
.empty{color:var(--muted);font-size:13px;padding:6px 0}
.badge{display:inline-block;margin-left:8px;padding:2px 8px;border-radius:99px;font-size:11px;font-weight:600;background:#163022;color:#4ade80;vertical-align:middle}
.urlbox{background:#0f1115;border:1px solid #262b36;border-radius:10px;padding:10px 12px;font-family:ui-monospace,Menlo,monospace;font-size:12px;word-break:break-all;margin:10px 0;-webkit-user-select:all;user-select:all}
</style></head><body><div class="wrap">
<h1>crossdrop __MODE_BADGE__</h1>
<div class="sub">Direct Wi-Fi transfer &middot; iPhone &harr; Windows PC</div>
<div class="card">
<label class="btn" for="picker">Choose Photos or Files to Send</label>
<input id="picker" type="file" multiple>
<div class="bar" id="bar"><div class="fill" id="fill"></div></div>
<div id="status">Ready</div></div>
<div class="card"><div class="ctitle">Files on PC</div>
<ul class="list" id="list"><li class="empty">Loading...</li></ul>
<div class="steps" style="margin-top:8px;font-size:12px">Tap <b>Save</b> next to any file, then check the <b>&darr;</b> icon in Safari or the <b>Files</b> app &rarr; <b>Downloads</b>.</div></div>
__TLS_CARD__
<div class="card"><div class="ctitle">One-Tap iPhone Share Sheet Shortcut</div>
<div class="steps">
<b>1.</b> Open <b>Shortcuts</b> &rarr; tap <b>+</b> &rarr; rename it to <b>CrossDrop</b>.<br>
<b>2.</b> Add action <b>Get Contents of URL</b> and paste this URL:</div>
<div id="scurl" class="urlbox"></div>
<div class="steps" style="margin-bottom:12px">
<b>3.</b> Tap the arrow on the action &rarr; set <b>Method</b> to <b>POST</b>.<br>
<b>4.</b> Under <b>Headers</b>, add key <b>X-Filename</b> &rarr; tap value &rarr; choose <i>Shortcut Input</i> &rarr; tap it and pick <b>Name</b>.<br>
<b>5.</b> Set <b>Request Body</b> to <b>File</b> &rarr; choose <i>Shortcut Input</i>.<br>
<b>6.</b> Tap <b>Nowhere</b> (or <b>(i)</b> at the bottom) &rarr; enable <b>Show in Share Sheet</b>.
</div>
<button class="btn btn-sec" onclick="copyShortcut()" id="scbtn">Copy Shortcut URL</button></div>
</div><script>
const tok="__TOKEN__";
const scUrl=location.origin+"/upload?k="+encodeURIComponent(tok);
document.getElementById("scurl").textContent=scUrl;
function copyShortcut(){const b=document.getElementById("scbtn");
const done=()=>{b.textContent="Copied!";setTimeout(()=>b.textContent="Copy Shortcut URL",2000);};
const fallback=()=>{const t=document.createElement("textarea");t.value=scUrl;
t.style.position="fixed";t.style.opacity="0";document.body.appendChild(t);t.focus();t.select();
try{document.execCommand("copy");done();}catch(e){b.textContent="Hold URL above to copy";}document.body.removeChild(t);};
if(navigator.clipboard&&window.isSecureContext){navigator.clipboard.writeText(scUrl).then(done).catch(fallback);}else{fallback();}}
const picker=document.getElementById("picker"),bar=document.getElementById("bar"),
fill=document.getElementById("fill"),status=document.getElementById("status"),
list=document.getElementById("list");
function esc(s){return s.replace(/[&<>"']/g,c=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));}
function fmt(b){if(b<1024)return b+" B";if(b<1048576)return(b/1024).toFixed(1)+" KB";return(b/1048576).toFixed(1)+" MB";}
async function refresh(){
const r=await fetch("/api/files");if(!r.ok)return;const files=await r.json();
if(!files.length){list.innerHTML='<li class="empty">No files yet</li>';return;}
list.innerHTML=files.map(f=>`<li class="item"><span class="name" title="${esc(f.name)}">${esc(f.name)}</span>`+
`<span class="meta">${fmt(f.size)}</span><a class="dl" href="/download/${encodeURIComponent(f.name)}">Save</a></li>`).join("");}
function uploadOne(file,idx,total){return new Promise((res,rej)=>{
const xhr=new XMLHttpRequest();xhr.open("POST","/api/upload?name="+encodeURIComponent(file.name));
xhr.upload.onprogress=e=>{if(e.lengthComputable){const p=Math.round((e.loaded/e.total)*100);
fill.style.width=p+"%";status.textContent=`Uploading ${idx+1}/${total}: ${file.name} (${p}%)`;}};
xhr.onload=()=>xhr.status===200?res():rej(xhr.status);
xhr.onerror=()=>rej("network");
xhr.send(file);});}
picker.onchange=async()=>{const files=[...picker.files];if(!files.length)return;
bar.style.display="block";fill.style.width="0%";
try{for(let i=0;i<files.length;i++)await uploadOne(files[i],i,files.length);
status.style.color="#22c55e";status.textContent=`Sent ${files.length} file(s)!`;
picker.value="";refresh();}catch(e){status.style.color="#ef4444";status.textContent="Upload failed: "+e;}};
refresh();setInterval(refresh,5000);
</script></body></html>"##;
