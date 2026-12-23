# crossdrop

[![Latest Release](https://img.shields.io/github/v/release/manindragautam/crossdrop?style=flat-square&color=2563eb)](https://github.com/manindragautam/crossdrop/releases/latest)
[![Built with Rust](https://img.shields.io/badge/built%20with-Rust-f97316?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-Windows%2011-0078D4?style=flat-square)](https://github.com/manindragautam/crossdrop/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg?style=flat-square)](LICENSE)

**A memory-safe, standalone Rust + Win32 Windows 11 tray app for instant, key-protected iPhone ↔ Windows PC file transfers over Wi-Fi.**

No cloud. No App Store app. No Python or .NET runtime. No changing `192.168.x.x` IPs — powered by your PC's dynamic **mDNS (`.local`)** hostname, a persistent **CSPRNG pairing key**, optional **local CA HTTPS**, and a live **QR code**.

---

## Features

- **Memory-safe Rust + tiny native binary:** Built with Rust and Windows native APIs (`Win32` + `SChannel` TLS) — no Electron, WebView2, Python, or .NET runtime.
- **Opt-in HTTPS mode (recommended for public Wi-Fi):**
  - Generates a local Root CA (`CN=crossdrop Local CA`) and SAN leaf certificate for `<hostname>.local`.
  - Trusts the CA on Windows with one UAC approval and serves **`https://<hostname>.local:8770`**.
  - Provides a 1-tap **`/ca.cer`** download right on the pairing page for iPhone Safari & Shortcuts trust.
- **Persistent pairing key + rate limiting:**
  - 64-bit CSPRNG pairing key (`BCryptGenRandom`) persisted across PC restarts so your iOS Shortcut keeps working.
  - Only changes when you explicitly click **Regenerate Pairing Key** to revoke old devices.
  - Constant-time comparison (`ct_eq`), `HttpOnly; SameSite=Strict` cookie (with `Secure` flag in HTTPS mode), and per-IP rate limiting (5 fails/min → 5-minute lockout).
- **AirDrop-like UX on Windows 11:**
  - Click the **system tray icon** to open a modern **QR code window** matching your Windows Light/Dark theme.
  - Topmost floating **Accept / Decline card** (bottom-right) showing **filename, size, and sender IP** for every incoming file, followed by a native **toast notification**.
- **One-tap iPhone Share Sheet support:** Works with Apple **Shortcuts** — the Safari page's **Copy Shortcut URL** button automatically includes your pairing key and scheme (`http://` or `https://`).
- **Zero manual setup on Windows:**
  - Auto-configures Windows Firewall for port `8770` (`Private` networks) and clears stale `Block` rules.
  - Auto-creates a **Start Menu shortcut** for Windows Search.
  - Auto-enables **Run on Startup** (toggleable inside the QR window).
- **Smart file extension detection:** Automatically sniffs magic bytes (`.mp4`, `.mov`, `.heic`, `.jpg`, `.png`, `.gif`, `.webp`, `.pdf`, `.zip`, `.mp3`, `.wav`, `.gz`) when iOS Shortcuts omits extensions.
- **Two-way transfer:** Send from **iPhone → Windows** and download files from **Windows → iPhone** right inside Safari.

---

## Download & Install

1. Download **`crossdrop.exe`** from the [**Latest Release**](https://github.com/manindragautam/crossdrop/releases/latest).
2. Double-click `crossdrop.exe`:
   - Approve the one-time Windows Firewall prompt.
   - Choose whether to enable **HTTPS encryption** (opt-in; you can also toggle it anytime from the tray menu).
3. Click the **crossdrop** icon in your **Show hidden icons** tray to reveal your QR code.

All received files are saved to `%USERPROFILE%\Downloads\CrossDrop`.

---

## iPhone Setup

### Option 1: Safari (Instant)
1. Scan the QR code shown in the `crossdrop` tray window with your iPhone Camera.
2. *(If HTTPS is enabled — one-time only)* Tap **Show Details → visit this website**, tap **Download CA Certificate (iPhone)** → **Allow**, then:
   - Open **Settings → Profile Downloaded → Install**.
   - Open **Settings → General → About → Certificate Trust Settings** → enable **crossdrop Local CA**.
3. Tap **Choose Photos or Files to Send** (uploads with a live progress bar).
4. Tap **Save** next to any file under **Files on PC** (then check Safari's **↓** icon or **Files → Downloads**).

### Option 2: One-Tap Share Sheet (Apple Shortcuts)
1. Open the paired Safari page above and tap **Copy Shortcut URL**.
2. Open **Shortcuts** → tap **+** → rename to **CrossDrop**.
3. Add **Get Contents of URL** and paste your copied URL (`https://<pc>.local:8770/upload?k=<key>` or `http://...`).
4. Set **Method** to `POST`.
5. Under **Headers**, add key `X-Filename` → *Shortcut Input* (**Name**).
6. Set **Request Body** to `File` → *Shortcut Input*.
7. Tap **Nowhere** (or **(i)** at the bottom) → enable **Show in Share Sheet**.

---

## Privacy & Security

- **100% local network:** Files travel directly between your iPhone and PC — never through the cloud or any third-party server.
- **No telemetry, no accounts, no analytics.**
- **Hardened against unauthorized LAN access:** Pairing key auth, constant-time comparison, per-IP rate limiting, strict security headers (`nosniff`, `DENY`, `CSP`, `no-referrer`, no wildcard CORS), atomic `.part` streaming uploads, canonical path-traversal & Windows reserved-name protection, and an interactive Accept/Decline prompt showing sender IP on every upload.
- **Opt-in HTTPS:** Uses Windows native **SChannel** TLS with a local CA (`--enable-https` or tray menu).

---

## Build From Source (Rust GNU Toolchain)

Requires Rust (`x86_64-pc-windows-gnu`) and MinGW `windres` in `PATH`:

```powershell
cargo build --release
```

Output binary: `target\release\crossdrop.exe` (stripped, LTO-optimized standalone executable).

---

## Project Layout

```text
crossdrop/
├── Cargo.toml
├── build.rs             # Compiles res/app.rc via windres & links Win32 libs
├── LICENSE
├── README.md
├── res/
│   ├── app.rc           # Multi-res icon, Win11 manifest, VERSIONINFO
│   ├── app.manifest     # Common Controls v6 + PerMonitorV2 High-DPI
│   ├── nomanifest.spec  # Overrides MinGW default manifest
│   └── crossdrop.ico    # Bold high-contrast icon (16x16 to 256x256)
└── src/
    ├── main.rs          # Entry point, single-instance mutex, tray loop, auto-setup
    ├── tls.rs           # Opt-in local Root CA + Windows SChannel TLS loader
    ├── security.rs      # CSPRNG token (BCryptGenRandom), ct_eq, rate limiter, path safety
    ├── server.rs        # Hardened HTTP/HTTPS server, cookie/token auth, streaming uploads
    ├── qrcode.rs        # Pure-Rust QR code generator (Versions 1–6)
    ├── ui.rs            # Win11 Light/Dark QR window, Regenerate Key, Accept card
    └── win.rs           # Win32, DWM, uxtheme, Registry, COM, Firewall FFI layer
```

---

## Roadmap

- [x] Memory-safe Rust + Win32 standalone tray app
- [x] CSPRNG pairing key auth, rate limiting & strict HTTP security headers
- [x] Dynamic mDNS `.local` URL + live QR code window + Regenerate Key
- [x] Opt-in local CA HTTPS/TLS mode (Windows SChannel + 1-tap iPhone CA download)
- [x] Modern Windows 11 Light/Dark system theme + floating Accept card with sender IP
- [x] Auto firewall setup, Start Menu shortcut, and Run on Startup
- [x] Magic-byte file extension detection for iOS Shortcuts
- [ ] Drag-and-drop sending onto tray icon / companion window
- [ ] Android companion app (Wi-Fi Aware / LAN interoperability)

---

## License

MIT © [Manindra Gautam](https://github.com/manindragautam)
