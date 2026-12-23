//! Security primitives for crossdrop:
//! - CSPRNG pairing tokens via Windows BCryptGenRandom
//! - Constant-time token comparison
//! - Per-IP brute-force rate limiting (public Wi-Fi hardening)
//! - Strict Windows filename sanitization & canonical path containment

use std::collections::HashMap;
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;
const MAX_FAILS: u32 = 5;
const FAIL_WINDOW: Duration = Duration::from_secs(60);
const LOCKOUT_DURATION: Duration = Duration::from_secs(300);

#[link(name = "bcrypt")]
extern "system" {
    fn BCryptGenRandom(
        h_algorithm: *mut core::ffi::c_void,
        pb_buffer: *mut u8,
        cb_buffer: u32,
        dw_flags: u32,
    ) -> i32;
}

/// Generates a cryptographically secure 16-character lowercase hex pairing token (64 bits).
pub fn generate_token() -> String {
    let mut bytes = [0u8; 8];
    let status = unsafe {
        BCryptGenRandom(
            core::ptr::null_mut(),
            bytes.as_mut_ptr(),
            bytes.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status != 0 {
        // Fallback entropy only if BCryptGenRandom fails unexpectedly
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let pid = std::process::id() as u128;
        let mixed = nanos ^ (pid << 32) ^ 0x9e37_79b9_7f4a_7c15;
        bytes = (mixed as u64).to_le_bytes();
    }
    let mut out = String::with_capacity(16);
    for b in bytes {
        out.push(nibble_hex(b >> 4));
        out.push(nibble_hex(b & 0x0F));
    }
    out
}

fn nibble_hex(n: u8) -> char {
    match n {
        0..=9 => (b'0' + n) as char,
        _ => (b'a' + (n - 10)) as char,
    }
}

/// Constant-time string comparison to avoid timing side-channels on token checks.
pub fn ct_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Per-IP rate limiter to block token brute-forcing on public Wi-Fi.
struct FailRecord {
    count: u32,
    window_start: Instant,
    locked_until: Option<Instant>,
}

pub struct RateLimiter {
    inner: Mutex<HashMap<IpAddr, FailRecord>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
        }
    }

    pub fn is_locked(&self, ip: IpAddr) -> bool {
        let mut map = match self.inner.lock() {
            Ok(m) => m,
            Err(_) => return false,
        };
        if let Some(rec) = map.get(&ip) {
            if let Some(until) = rec.locked_until {
                if Instant::now() < until {
                    return true;
                }
                map.remove(&ip);
            }
        }
        false
    }

    pub fn record_failure(&self, ip: IpAddr) {
        let mut map = match self.inner.lock() {
            Ok(m) => m,
            Err(_) => return,
        };
        let now = Instant::now();
        // Bound memory usage against spoofed/many-client floods
        if map.len() > 1024 {
            map.retain(|_, r| {
                r.locked_until.is_some_and(|u| u > now)
                    || now.duration_since(r.window_start) < FAIL_WINDOW
            });
        }
        let rec = map.entry(ip).or_insert(FailRecord {
            count: 0,
            window_start: now,
            locked_until: None,
        });
        if now.duration_since(rec.window_start) > FAIL_WINDOW {
            rec.count = 0;
            rec.window_start = now;
        }
        rec.count += 1;
        if rec.count >= MAX_FAILS {
            rec.locked_until = Some(now + LOCKOUT_DURATION);
        }
    }

    pub fn record_success(&self, ip: IpAddr) {
        if let Ok(mut map) = self.inner.lock() {
            map.remove(&ip);
        }
    }
}

/// Persists the pairing token in `%APPDATA%\crossdrop\token.txt` so iOS Shortcuts keep working.
fn token_file_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("crossdrop").join("token.txt")
}

pub fn load_or_create_token() -> String {
    let path = token_file_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        let tok = raw.trim();
        if tok.len() == 16 && tok.bytes().all(|b| b.is_ascii_hexdigit()) {
            return tok.to_ascii_lowercase();
        }
    }
    let tok = generate_token();
    save_token(&tok);
    tok
}

pub fn save_token(tok: &str) {
    let path = token_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, tok);
}

/// Sanitizes an untrusted filename to a safe Windows single-segment basename.
pub fn sanitize_filename(input: &str) -> String {
    let base = input.rsplit(['/', '\\']).next().unwrap_or("");
    let mut out = String::with_capacity(base.len());
    for ch in base.chars() {
        if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*') {
            out.push('_');
        } else {
            out.push(ch);
        }
    }
    while out.ends_with([' ', '.']) {
        out.pop();
    }
    if out.is_empty() || out == "." || out == ".." {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        return format!("drop_{ts}.bin");
    }
    // Guard against reserved Windows device names (CON, PRN, AUX, NUL, COM1-9, LPT1-9)
    let stem = out.split('.').next().unwrap_or("").to_ascii_uppercase();
    let is_reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0');
    if is_reserved {
        format!("file_{out}")
    } else {
        out
    }
}

/// Verifies that `drop_dir/safe_name` resolves strictly inside `drop_dir`.
pub fn resolve_contained_file(drop_dir: &Path, safe_name: &str) -> Option<PathBuf> {
    let canon_dir = fs::canonicalize(drop_dir).ok()?;
    let candidate = drop_dir.join(safe_name);
    let meta = fs::symlink_metadata(&candidate).ok()?;
    if !meta.file_type().is_file() {
        return None;
    }
    let canon_file = fs::canonicalize(&candidate).ok()?;
    if canon_file.starts_with(&canon_dir) {
        Some(canon_file)
    } else {
        None
    }
}
