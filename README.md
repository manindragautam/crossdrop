# crossdrop — AirDrop → Windows PC (and Android) Research & Build Guide

This folder is a **portable knowledge pack** created on macOS so you can move directly to your Windows PC without needing to reverse-engineer AirDrop from scratch on your MacBook.

---

## 1. Do You Need to Research Anything on This MacBook?

**No, not for learning or implementing the protocol.**

- The AirDrop protocol has already been reverse-engineered and documented in open-source repositories (primarily by **SEEMOO Lab**).
- You **do not** need to install anything on macOS or iPhone.
- The only time you will need your MacBook or iPhone later is as a **sender / test device** (set AirDrop to **"Everyone for 10 Minutes"** and watch whether your receiver gets discovered and accepts a file).

---

## 2. How AirDrop Works (The 4 Layers)

AirDrop is not just Bluetooth or normal Wi-Fi. It is a multi-layer stack:

1. **Discovery Trigger (Bluetooth Low Energy / BLE)**
   - The sender broadcasts a proprietary Apple Continuity / AirDrop BLE advertisement to wake up nearby Apple devices and prompt them to spin up peer-to-peer Wi-Fi.
2. **Peer-to-Peer Wi-Fi Link**
   - **Legacy / Classic (AWDL):** Apple Wireless Direct Link — a proprietary Apple Wi-Fi mesh/P2P protocol (uses custom 802.11 action frames and channel hopping, exposed as `awdl0` on macOS).
   - **Modern (Wi-Fi Aware / NAN — iOS 26 / 2025–2026):** Under EU DMA interoperability mandates, Apple added support for the open **Wi-Fi Aware** (Neighbor Awareness Networking) standard. This is what enabled Android's **Quick Share ↔ AirDrop** interoperability (requiring AirDrop set to **"Everyone for 10 Minutes"**).
3. **Service Discovery (mDNS / Bonjour)**
   - Over the P2P link, the receiver advertises `_airdrop._tcp.local.` (port `8770` by default) with TXT flags describing supported capabilities.
4. **File Transfer (HTTPS over IPv6 link-local)**
   - `POST /Discover` — exchanges basic device/contact info (binary plist).
   - `POST /Ask` — asks the receiver to accept the transfer (includes file metadata/thumbnails).
   - `POST /Upload` — streams the file(s) as a gzipped `cpio` archive (`application/x-cpio`).

---

## 3. Key GitHub Repositories to Study

Clone or read these on your Windows PC to understand every packet and endpoint:

- **OpenDrop (AirDrop application layer, Python)**
  https://github.com/seemoo-lab/opendrop
  Implements BLE trigger awareness, mDNS, TLS/HTTPS endpoints (`/Discover`, `/Ask`, `/Upload`), and `cpio` packaging.
- **OWL — Open Wireless Link (AWDL link layer, C)**
  https://github.com/seemoo-lab/owl
  Open-source reimplementation of Apple's AWDL protocol for Linux.
- **OpenNAN (Wi-Fi Aware / NAN stack, C)**
  https://github.com/seemoo-lab/opennan
  Open-source Neighbor Awareness Networking stack for Linux (useful for studying the newer NAN-based interoperability direction).
- **Espressif Wi-Fi Aware Apps (reference)**
  https://github.com/espressif/esp-wifi-apps
  Reference examples for Wi-Fi Aware service discovery and data paths on embedded hardware.

---

## 4. Windows PC Reality Check & Engineering Paths

### Hard Constraint: Windows Drivers & WSL2
- **Standard Windows Wi-Fi drivers do not expose AWDL** and cannot natively speak Apple's proprietary frames.
- **WSL2 is NOT supported by OWL** (`seemoo-lab/owl` explicitly advises against VMs and WSL2). WSL2 lacks native `mac80211`/`cfg80211` wireless stacks, and USB/IP passthrough breaks active monitor mode / low-level ACK timing.

### Your Realistic Options

| Option | True AirDrop from Mac/iPhone? | Needs Mac/iPhone Install? | Notes |
| --- | --- | --- | --- |
| **A. Bare-metal Linux + `owl` + `opendrop`** | Yes (AWDL) | No | Requires a compatible Wi-Fi adapter with active monitor mode & frame injection (e.g., Atheros AR9271 / AR9280) on native Linux (or a Raspberry Pi / mini-PC bridging files to Windows over LAN). |
| **B. Wi-Fi Aware (NAN) Receiver Research** | Emerging / OS- & chip-dependent | No | Mirrors how Quick Share ↔ AirDrop works on newer iOS (with **"Everyone for 10 Minutes"**). Check whether your Windows/Android Wi-Fi hardware and drivers expose Wi-Fi Aware APIs. |
| **C. Zero-Install Web Fallback (`PairDrop` / `Snapdrop`)** | No (uses browser over LAN) | No | Open in Safari on iPhone/Mac and a browser on Windows for immediate file sharing while working on the real protocol project. |

---

## 5. Recommended Next Steps on Your Windows PC

1. Move/copy this folder to your Windows PC (or keep it as notes in a new repo).
2. Read `seemoo-lab/opendrop` first to understand the HTTP/plist/`cpio` transfer layer (easiest part, pure Python).
3. Decide your target link layer:
   - For **working native AirDrop right away**: plan around a **bare-metal Linux** environment (live USB, dual-boot, or a cheap Raspberry Pi + AR9271 dongle that forwards received files to Windows).
   - For **modern cross-platform research**: investigate **Wi-Fi Aware / NAN** support on your Windows Wi-Fi chipset and on Android (`android.net.wifi.aware`).
4. Keep your MacBook/iPhone untouched and only use them as test senders with AirDrop set to **"Everyone for 10 Minutes"**.
