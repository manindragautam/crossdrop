# crossdrop

A **tiny (~78 KB), standalone native Windows 11 tray app** for fast, private **iPhone ↔ Windows PC** file transfers over local Wi-Fi — **zero venv, zero Python runtime, zero external dependencies, zero App Store installs.**

Uses your Windows 11 **mDNS `.local` hostname** dynamically (never hardcoded), so the URL stays the same even when your `192.168.x.x` IP changes.

---

## Features
- **One-file standalone binary (`crossdrop.exe`)** — download from [Releases](https://github.com/manindragautam/crossdrop/releases) and run.
- **Auto-setup on first launch:**
  - Configures Windows Firewall for port `8770` (`Private` networks) and cleans up stale `Block` rules.
  - Registers a **Start Menu shortcut** so you can find it by pressing the Windows key and typing `crossdrop`.
  - Enables **Start automatically with Windows** (toggleable from the QR window).
- **Modern Windows 11 System Theme (Light/Dark):**
  - Native dark/light **tray context menu**.
  - Floating AirDrop-style **Incoming File Accept card** (bottom-right above taskbar).
  - Companion **QR Code window** on tray icon click (scan with iPhone Camera to connect immediately).
- **Smart file extension detection** — automatically sniffs magic bytes (`.mp4`, `.mov`, `.heic`, `.jpg`, `.png`, `.gif`, `.webp`, `.pdf`, `.zip`, `.mp3`, `.wav`, `.gz`) even when iOS Shortcuts omits the extension (including timestamped filenames like `Screenshot 2026-12-22 at 23.11.51`).
- **Two-way transfer** — upload from iPhone Safari (or one-tap **iOS Share Sheet Shortcut**) and download files from PC to iPhone.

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

## Project Layout
```text
crossdrop/
├── CMakeLists.txt
├── README.md
└── native/
    ├── main.c           # Winsock2 HTTP server, tray loop, firewall & shortcut auto-setup
    ├── ui.h             # Modern Win11 dark/light theme, QR window, Accept card
    ├── qrcode.h         # Pure-C QR code generator (Versions 1-4, zero deps)
    ├── app.rc           # Icon, Win11 manifest, VERSIONINFO publisher metadata
    ├── app.manifest     # Common Controls v6 + PerMonitorV2 High-DPI
    ├── nomanifest.spec  # Overrides MinGW default manifest
    └── crossdrop.ico    # Multi-resolution app icon (16x16 to 256x256)
```
