# crossdrop

A **tiny, standalone native Windows executable (`crossdrop.exe`, ~33 KB)** for fast, private **iPhone ↔ Windows PC** file transfers over local Wi-Fi — **zero venv, zero Python runtime, zero external dependencies, zero App Store installs.**

Uses your Windows 11 **mDNS `.local` hostname** so the URL never changes when your `192.168.x.x` IP changes.

---

## Run It

```powershell
.\crossdrop.exe
```

Optional flags:
```powershell
.\crossdrop.exe --port 8770 --dir D:\Drops
```

On startup it prints:
- **mDNS URL (stable):** `http://<your-hostname>.local:8770` *(recommended — survives IP changes)*
- **IP URL (fallback):** `http://192.168.x.x:8770`
- **Drop folder:** `%USERPROFILE%\Downloads\CrossDrop`

---

## Use on Your iPhone

### Option 1: Safari (no setup)
1. Open **`http://laptop-phvrk8ch.local:8770`** in Safari on your iPhone (same Wi-Fi).
2. Tap **Choose Photos or Files to Send** to upload with live progress bar.
3. Under **Files on PC**, tap **Save** to pull files from your PC to your iPhone.

### Option 2: One-Tap Share Sheet (iOS Shortcut)
Create a 2-action Shortcut named **Send to PC**:
1. **Receive** *Any* input from **Share Sheet**.
2. **Get Contents of URL**:
   - URL: `http://laptop-phvrk8ch.local:8770/upload`
   - Method: `POST`
   - Headers: `X-Filename` → *Name* (Shortcut Input)
   - Request Body: `File` → *Shortcut Input*

---

## Windows Firewall (first time only)

If your iPhone can't reach the PC on your home Wi-Fi, allow port `8770` on **Private** networks (run in an elevated PowerShell):

```powershell
New-NetFirewallRule -DisplayName "crossdrop" -Direction Inbound -Protocol TCP -LocalPort 8770 -Action Allow -Profile Private
```

---

## Build From Source (MinGW64 GCC or CMake)

```powershell
# Direct GCC (produces ~33 KB stripped exe)
gcc -O2 -Wall -Wextra -Wno-format-truncation -D_CRT_SECURE_NO_WARNINGS -DWIN32_LEAN_AND_MEAN native\main.c -o crossdrop.exe -lws2_32 -lshell32 -s -static-libgcc

# Or CMake
cmake -B build && cmake --build build --config Release
```

## Notes
- The earlier Python AirDrop/NAN prototype files are still present in `crossdrop/` and can be removed if you want a pure C repository.
- Windows 11 does not expose public third-party Wi-Fi Aware / NAN APIs, so native Apple AirDrop sheet discovery is not possible on Windows 11 without separate Linux hardware (AWDL). This standalone LAN + mDNS server solves iPhone ↔ Windows transfer directly on Windows 11 with a single ~33 KB binary.
