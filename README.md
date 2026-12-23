# crossdrop

[![Latest Release](https://img.shields.io/github/v/release/manindragautam/crossdrop?style=flat-square&color=2563eb)](https://github.com/manindragautam/crossdrop/releases/latest)
[![Built with Rust](https://img.shields.io/badge/built%20with-Rust-f97316?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-Windows%2011-0078D4?style=flat-square)](https://github.com/manindragautam/crossdrop/releases)
[![Binary Size](https://img.shields.io/badge/binary-~467%20KB%20standalone-22c55e?style=flat-square)](https://github.com/manindragautam/crossdrop/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg?style=flat-square)](LICENSE)

**A memory-safe, tiny (~467 KB) standalone Rust + Win32 Windows 11 tray app for instant, key-protected iPhone ↔ Windows PC file transfers over Wi-Fi.**

No cloud. No App Store app. No Python or .NET runtime. No changing `192.168.x.x` IPs — powered by your PC's dynamic **mDNS (`.local`)** hostname, a **CSPRNG pairing key**, and a live **QR code**.

---

## What's New in v0.2.0 (Rust Rewrite + Security Hardening)

- **100% rewritten in Rust** (zero external crates!) — eliminates C buffer-overflow & memory-safety bugs while staying tiny (**~467 KB**).
- **Pairing key authentication:** Every request requires a CSPRNG 64-bit hex key (`BCryptGenRandom`) embedded in the QR code URL (`?k=<key>`), checked in **constant time**, and stored as an `HttpOnly; SameSite=Strict` cookie.
- **Public Wi-Fi protection:**
  - **Brute-force rate limiting** (5 failed attempts/min → 5-minute IP lockout, `429 Too Many Requests`).
  - **One-click Regenerate Pairing Key** in the QR window and tray menu to immediately revoke old devices.
  - **Public Wi-Fi indicator** right in the tray window header.
  - **Strict HTTP security headers** (`nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer`, `CSP`, no wildcard CORS).
  - **Atomic `.part` streaming uploads** (64 KB buffer, 4 GB cap, max 32 concurrent clients) and canonical path containment on downloads.

---

## Features

- **AirDrop-like UX on Windows 11:**
  - Click the **system tray icon** to open a modern **QR code window** matching your Windows Light/Dark theme.
  - Topmost floating **Accept / Decline card** (bottom-right) showing the **filename, size, and sender IP** for every incoming file, followed by a native **toast notification**.
- **One-tap iPhone Share Sheet support:** Works with Apple **Shortcuts** — the Safari page's **Copy Shortcut URL** button automatically includes your pairing key.
- **Zero manual setup on Windows:**
  - Auto-configures Windows Firewall for port `8770` (`Private` networks) and clears stale `Block` rules.
  - Auto-creates a **Start Menu shortcut** for Windows Search.
  - Auto-enables **Run on Startup** (toggleable inside the QR window).
- **Smart file extension detection:** Automatically sniffs magic bytes (`.mp4`, `.mov`, `.heic`, `.jpg`, `.png`, `.gif`, `.webp`, `.pdf`, `.zip`, `.mp3`, `.wav`, `.gz`) when iOS Shortcuts omits extensions — including timestamped screenshots like `Screenshot 2026-12-22 at 23.11.51`.
- **Two-way transfer:** Send from **iPhone → Windows** and download files from **Windows → iPhone** right inside Safari.

---

## Download & Install

1. Download **`crossdrop.exe`** from the [**Latest Release**](https://github.com/manindragautam/crossdrop/releases/latest).
2. Double-click `crossdrop.exe` and approve the one-time Windows Firewall prompt.
3. Click the **crossdrop** icon in your **Show hidden icons** tray to reveal your QR code.

All received files are saved to `%USERPROFILE%\Downloads\CrossDrop`.

---

## iPhone Setup

### Option 1: Safari (Instant)
1. Scan the QR code shown in the `crossdrop` tray window with your iPhone Camera (automatically pairs your device).
2. Tap **Choose Photos or Files to Send** (uploads with a live progress bar).
3. Tap **Save** next to any file under **Files on PC** to download to your iPhone.

### Option 2: One-Tap Share Sheet (Apple Shortcuts)
1. Open the paired Safari page above and tap **Copy Shortcut URL** (includes `?k=<your-pairing-key>`).
2. Open **Shortcuts** → tap **+** → rename to **CrossDrop**.
3. Add **Get Contents of URL**:
   - **URL:** paste your copied `http://<your-pc>.local:8770/upload?k=<your-pairing-key>`
   - **Method:** `POST`
   - **Headers:** Key `X-Filename` → *Shortcut Input* (**Name**)
   - **Request Body:** `File` → *Shortcut Input*
4. Tap **Nowhere** at the top → enable **Share Sheet**.

---

## Privacy & Security

- **100% local network:** Files travel directly between your iPhone and PC — never through the cloud or any third-party server.
- **No telemetry, no accounts, no analytics.**
- **Hardened against unauthorized LAN access:** Pairing key auth, constant-time comparison, per-IP rate limiting, strict path-traversal & Windows reserved-name protection, and an interactive Accept/Decline prompt showing sender IP on every upload.
- **Note on public Wi-Fi:** Plain HTTP is used so iPhone Safari and Shortcuts work immediately without installing a custom Root CA certificate. While the pairing key blocks unauthorized downloads/uploads, avoid sending sensitive secrets over untrusted open Wi-Fi without a VPN or TLS.

---

## Build From Source (Rust GNU Toolchain)

Requires Rust (`x86_64-pc-windows-gnu`) and MinGW `windres` in `PATH`:

```powershell
cargo build --release
```

Output binary: `target\release\crossdrop.exe` (~467 KB, stripped, LTO-optimized).

---

## Project Layout

```text
crossdrop/
├── Cargo.toml
├── build.rs             # Compiles res/app.rc via windres & links Win32 libs
├── LICENSE
├── README.md
├── res/
│   ├── app.rc           # Multi-res icon, Win11 manifest, VERSIONINFO (0.2.0.0)
│   ├── app.manifest     # Common Controls v6 + PerMonitorV2 High-DPI
│   ├── nomanifest.spec  # Overrides MinGW default manifest
│   └── crossdrop.ico    # Bold high-contrast icon (16x16 to 256x256)
└── src/
    ├── main.rs          # Entry point, single-instance mutex, tray loop, auto-setup
    ├── security.rs      # CSPRNG token (BCryptGenRandom), ct_eq, rate limiter, path safety
    ├── server.rs        # Hardened HTTP/1.1 server, cookie/token auth, streaming uploads
    ├── qrcode.rs        # Pure-Rust QR code generator (Versions 1–6, zero deps)
    ├── ui.rs            # Win11 Light/Dark QR window, Regenerate Key, Accept card
    └── win.rs           # Win32, DWM, uxtheme, Registry, COM, Firewall FFI layer
```

---

## Roadmap

- [x] Memory-safe Rust + Win32 standalone tray app (~467 KB, zero crates)
- [x] CSPRNG pairing key auth, rate limiting & strict HTTP security headers
- [x] Dynamic mDNS `.local` URL + live QR code window + Regenerate Key
- [x] Modern Windows 11 Light/Dark system theme + floating Accept card with sender IP
- [x] Auto firewall setup, Start Menu shortcut, and Run on Startup
- [x] Magic-byte file extension detection for iOS Shortcuts
- [ ] Optional TLS/HTTPS mode (for users willing to trust a local CA cert)
- [ ] Drag-and-drop sending onto tray icon / companion window
- [ ] Android companion app (Wi-Fi Aware / LAN interoperability)

---

## License

MIT © [Manindra Gautam](https://github.com/manindragautam)
