# crossdrop

[![Latest Release](https://img.shields.io/github/v/release/manindragautam/crossdrop?style=flat-square&color=2563eb)](https://github.com/manindragautam/crossdrop/releases/latest)
[![Platform](https://img.shields.io/badge/platform-Windows%2011-0078D4?style=flat-square)](https://github.com/manindragautam/crossdrop/releases)
[![Binary Size](https://img.shields.io/badge/binary-~157%20KB%20standalone-22c55e?style=flat-square)](https://github.com/manindragautam/crossdrop/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg?style=flat-square)](LICENSE)

**A tiny (~157 KB), zero-dependency native Windows 11 tray app for instant, private iPhone ↔ Windows PC file transfers over local Wi-Fi.**

No cloud. No App Store app. No Python or .NET runtime. No changing `192.168.x.x` IPs — powered by your PC's dynamic **mDNS (`.local`)** hostname and an instant **QR code**.

---

## Why crossdrop?

- **Truly tiny & standalone:** Pure C / Win32 + Winsock2 single executable (`~157 KB`).
- **AirDrop-like experience on Windows 11:**
  - Click the **system tray icon** to open a modern **QR code window** matching your Windows Light/Dark theme.
  - Scan with your **iPhone Camera** to connect over Wi-Fi instantly.
  - Topmost floating **Accept / Decline card** (bottom-right) for every incoming file, followed by a native **toast notification**.
- **One-tap iPhone Share Sheet support:** Works with Apple **Shortcuts** so you can send photos, 4K videos, and files straight from any iOS Share Sheet.
- **Zero manual setup on Windows:**
  - Automatically configures Windows Firewall for port `8770` (`Private` networks) and clears stale `Block` rules.
  - Automatically adds a **Start Menu shortcut** so you can launch it from Windows Search.
  - Automatically enables **Run on Startup** (toggleable inside the QR window).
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
1. Scan the QR code shown in the `crossdrop` tray window with your iPhone Camera.
2. Tap **Choose Photos or Files to Send** (uploads with a live progress bar).
3. Tap **Save** next to any file under **Files on PC** to download to your iPhone.

### Option 2: One-Tap Share Sheet (Apple Shortcuts)
1. Open the Safari page above and tap **Copy Shortcut URL**.
2. Open **Shortcuts** → tap **+** → rename to **CrossDrop**.
3. Add **Get Contents of URL**:
   - **URL:** paste your copied `http://<your-pc>.local:8770/upload`
   - **Method:** `POST`
   - **Headers:** Key `X-Filename` → *Shortcut Input* (**Name**)
   - **Request Body:** `File` → *Shortcut Input*
4. Tap **Nowhere** at the top → enable **Share Sheet**.

---

## Privacy & Security

- **100% local network:** Files travel directly between your iPhone and PC over your Wi-Fi router — never through the cloud or any third-party server.
- **No telemetry, no accounts, no analytics.**
- **Path-traversal protection** & safe Windows filename sanitization built in.

---

## Build From Source (MinGW64 GCC)

```powershell
windres native\app.rc -o native\app.o
gcc "-specs=native/nomanifest.spec" -O2 -Wall -Wextra -Wno-format-truncation -D_CRT_SECURE_NO_WARNINGS -DWIN32_LEAN_AND_MEAN -mwindows native\main.c native\app.o -o crossdrop.exe -lws2_32 -lshell32 -lgdi32 -luser32 -ldwmapi -lole32 -luuid -s -static-libgcc
```

Or with CMake:
```powershell
cmake -B build && cmake --build build --config Release
```

---

## Project Layout

```text
crossdrop/
├── CMakeLists.txt
├── LICENSE
├── README.md
└── native/
    ├── main.c           # Winsock2 HTTP server, tray loop, firewall & shortcut auto-setup
    ├── ui.h             # Modern Win11 dark/light theme, QR window, Accept card
    ├── qrcode.h         # Pure-C QR code generator (Versions 1-4, zero deps)
    ├── app.rc           # Multi-res icon, Win11 manifest, VERSIONINFO metadata
    ├── app.manifest     # Common Controls v6 + PerMonitorV2 High-DPI
    ├── nomanifest.spec  # Overrides MinGW default manifest
    └── crossdrop.ico    # Bold high-contrast icon (16x16 to 256x256)
```

---

## Roadmap

- [x] Standalone native Windows 11 tray app (~157 KB, zero dependencies)
- [x] Dynamic mDNS `.local` URL + live QR code window
- [x] Modern Windows 11 Light/Dark system theme + floating Accept card
- [x] Auto firewall setup, Start Menu shortcut, and Run on Startup
- [x] Magic-byte file extension detection for iOS Shortcuts
- [ ] Optional drag-and-drop onto tray icon / companion window
- [ ] Android companion app (Wi-Fi Aware / LAN interoperability)

---

## License

MIT © [Manindra Gautam](https://github.com/manindragautam)
