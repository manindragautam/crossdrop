# crossdrop

[![Latest Release](https://img.shields.io/github/v/release/manindragautam/crossdrop?style=flat-square&color=2563eb)](https://github.com/manindragautam/crossdrop/releases/latest)
[![Built with Rust](https://img.shields.io/badge/built%20with-Rust-f97316?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-Windows%2011-0078D4?style=flat-square)](https://github.com/manindragautam/crossdrop/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg?style=flat-square)](LICENSE)

**A memory-safe, standalone Rust + Win32 Windows 11 tray app for instant, key-protected iPhone ↔ Windows PC file transfers over Wi-Fi.**

No cloud. No App Store app. No CA certificate setup. No Python or .NET runtime. No changing `192.168.x.x` IPs — powered by your PC's dynamic **mDNS (`.local`)** hostname, a persistent **CSPRNG pairing key**, and a live **QR code**.

---

## Features

- **Memory-safe Rust + zero external crates:** Pure Rust + native Win32 UI — no Electron, WebView2, Python, or .NET runtime.
- **Persistent pairing key + rate limiting:**
  - 64-bit CSPRNG pairing key (`BCryptGenRandom`) persisted across PC restarts so your iOS Shortcut stays valid.
  - Only changes when you explicitly click **Regenerate Pairing Key** to revoke old devices.
  - Constant-time comparison (`ct_eq`), `HttpOnly; SameSite=Strict` cookie, and per-IP rate limiting (5 fails/min → 5-minute lockout).
- **Private / Public Wi-Fi firewall toggle:**
  - Defaults to **Private networks only** (your home Wi-Fi).
  - Toggle **Allow Public Wi-Fi Networks** right from the tray menu whenever you need to transfer on a hotel/cafe network (or use `--allow-public` / `--private-only`).
- **AirDrop-like UX on Windows 11:**
  - Click the **system tray icon** to open a modern **QR code window** matching your Windows Light/Dark theme.
  - Topmost floating **Accept / Decline card** (bottom-right) showing **filename, size, and sender IP** for every incoming file, followed by a native **toast notification**.
- **One-tap iPhone Share Sheet support:** Works with Apple **Shortcuts** — the Safari page's **Copy Shortcut URL** button automatically includes your pairing key.
- **Zero manual setup on Windows:**
  - Auto-configures Windows Firewall for port `8770` and clears stale `Block` rules.
  - Auto-creates a **Start Menu shortcut** for Windows Search.
  - Auto-enables **Run on Startup** (toggleable inside the QR window).
- **Smart file extension detection:** Automatically sniffs magic bytes (`.mp4`, `.mov`, `.heic`, `.jpg`, `.png`, `.gif`, `.webp`, `.pdf`, `.zip`, `.mp3`, `.wav`, `.gz`) when iOS Shortcuts omits extensions.
- **Two-way transfer:**
  - **iPhone → Windows:** send photos, videos, or files from Safari or the one-tap iOS Share Sheet Shortcut.
  - **Windows → iPhone:** drag & drop files onto the QR window **or** right-click any file → **Send to → crossdrop** (zero-copy sharing directly under **Files on PC**).

---

## Download & Install

1. Download **`crossdrop.exe`** from the [**Latest Release**](https://github.com/manindragautam/crossdrop/releases/latest).
2. Double-click `crossdrop.exe` and approve the one-time Windows Firewall prompt.
3. Click the **crossdrop** icon in your **Show hidden icons** tray to reveal your QR code.

All received files are saved to `%USERPROFILE%\Downloads\CrossDrop`.

---

## iPhone Setup

### Option 1: Safari (Instant)
1. Scan the QR code shown in the `crossdrop` tray window with your iPhone Camera.
2. Tap **Choose Photos or Files to Send** (uploads with a live progress bar).
3. Tap **Save** next to any file under **Files on PC** (then check Safari's **↓** icon or **Files → Downloads**).

### Option 2: One-Tap Share Sheet (Apple Shortcuts)
1. Open the paired Safari page above and tap **Copy Shortcut URL**.
2. Open **Shortcuts** → tap **+** → rename to **CrossDrop**.
3. Add **Get Contents of URL** and paste your copied URL (`http://<pc>.local:8770/upload?k=<key>`).
4. Set **Method** to `POST`.
5. Under **Headers**, add key `X-Filename` → *Shortcut Input* (**Name**).
6. Set **Request Body** to `File` → *Shortcut Input*.
7. Tap **Nowhere** (or **(i)** at the bottom) → enable **Show in Share Sheet**.

---

## Privacy & Security

- **100% local network:** Files travel directly between your iPhone and PC — never through the cloud or any third-party server.
- **No telemetry, no accounts, no analytics.**
- **Private Wi-Fi by default:** Windows remembers each Wi-Fi network's profile type (**Settings → Network & internet → Wi-Fi → `<network>` → Network profile type → Private**).
- **Hardened against unauthorized LAN access:** Pairing key auth (blocks anyone from viewing or downloading files without your key), constant-time comparison, per-IP rate limiting, strict security headers (`nosniff`, `DENY`, `CSP`, `no-referrer`, no wildcard CORS), atomic `.part` streaming uploads, canonical path-traversal & Windows reserved-name protection, and an interactive Accept/Decline prompt showing sender IP on every upload.
- **Best safety on untrusted public Wi-Fi:** Keep **Allow Public Wi-Fi Networks** unchecked unless needed, or connect both devices over a VPN (e.g., Tailscale) for encrypted transport without certificate hassles.

---

## Build From Source (Rust GNU Toolchain)

Requires Rust (`x86_64-pc-windows-gnu`) and MinGW `windres` in `PATH`:

```powershell
cargo build --release
```

Output binary: `target\release\crossdrop.exe` (stripped, LTO-optimized standalone executable).

---

## Roadmap

- [x] Memory-safe Rust + Win32 standalone tray app
- [x] Persistent CSPRNG pairing key, rate limiting & strict HTTP security headers
- [x] Dynamic mDNS `.local` URL + live QR code window + Regenerate Key
- [x] Private / Public Wi-Fi firewall toggle from tray menu
- [x] Clickable received-file toast notifications (opens images/videos directly)
- [x] Magic-byte file extension detection for iOS Shortcuts
- [x] Drag-and-drop sending onto QR window & Windows Explorer **Send to → crossdrop**
- [ ] **Android support** (Android Quick Share / Nearby Share protocol exploration & LAN interoperability)
- [ ] Clipboard sync (text & links between phone and PC)
- [ ] Unified local Firewall / Port Manager panel
- [ ] Optional `winget` package / commercial code signing

---

## License

MIT © [Manindra Gautam](https://github.com/manindragautam)
