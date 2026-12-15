# SeeSeeTV

A lightweight desktop CCTV viewer and ONVIF controller for Windows 10/11 x64, built with **Tauri v2**, **Rust**, **Svelte 5**, **TypeScript**, and **Tailwind CSS v4**.

## Features

- **ONVIF Discovery & Setup:** One-click LAN WS-Discovery, manual IP/ONVIF or direct RTSP URL onboarding, capability probing, and credential storage in **Windows Credential Manager**.
- **Live Viewing & Layouts:** `1×1` single-camera focus default with `2×2`, `3×3`, and `Focus + Strip` multi-camera grids, automatic Mainstream/Substream switching (`HD`/`SD`), `1×–8×` digital zoom and pan, auto-reconnect, and HEVC fallback guidance.
- **PTZ & Patrols:** Interactive D-pad, velocity control, instant release stop backed by a 2.5s Rust dead-man timer, camera presets (`1`–`9`), and patrol tours.
- **Two-Way Audio:** Live WebRTC audio listening with per-camera mute/volume persistence and ONVIF backchannel talkback (push-to-talk or toggle) with microphone selection.
- **Imaging & Device Control:** IR night mode, brightness/contrast/saturation/sharpness sliders, device info, UTC clock sync, and confirmed reboot.
- **Snapshots & Recording:** Instant PNG/JPG snapshots and zero-CPU `.mp4` clip recording with automatic `moov` finalization on shutdown.
- **SD-Card Playback (ONVIF Profile G):** Date picker, recording timeline scrubber, variable-speed replay over an authenticated loopback fMP4 WebSocket + MSE player.
- **Native Windows Integration:** Frameless titlebar with Windows 11 Snap Layouts (`WM_NCHITTEST`), System Tray, Always-on-Top Mini-Player (PiP), Dark & Light Monochromatic Noir themes, customizable keybindings, and optional Ed25519-signed auto-updater.

## Tech Stack

- **Desktop & Backend:** Tauri v2, Rust (`tokio`, `retina`, `str0m`, `rusqlite`, `keyring`, `roxmltree`, `tokio-tungstenite`)
- **Frontend:** Svelte 5, TypeScript, Vite, Tailwind CSS v4

## Repository Structure

```text
├── src/            # Svelte 5 UI components, IPC bridge, and domain stores
├── src-tauri/      # Rust core (commands, desktop, media, onvif, storage)
├── tests/          # Native Node unit tests (node --test)
├── DevOps/         # Windows build, signing, and installer guides
├── docs/           # Changelog, developer updates, and release notes
├── ARCHITECTURE.md # System architecture and IPC contract
└── FEATURES.md     # Product and feature specification
```

## Getting Started

Prerequisites on Windows 10/11 x64: **Node.js + npm**, **Rust toolchain** (`x86_64-pc-windows-msvc`), and **WebView2 Runtime**.

```powershell
# Install frontend dependencies
npm install

# Run in development mode (Vite + Tauri)
npm run tauri dev
```

### Verification & Release Build

```powershell
# TypeScript & Svelte checks
npm run check

# Frontend unit tests
npm test

# Rust unit tests
cargo test --manifest-path src-tauri/Cargo.toml

# Production NSIS installer (see DevOps/BUILD_AND_INSTALLER.md)
npm run tauri build
```

## Documentation

- [Release Notes (v1.0.0)](docs/releases/v1.0.0.md)
- [Changelog](docs/CHANGELOG.md)
- [Developer Updates](docs/DEVELOPER_UPDATES.md)
- [Build & Installer Guide](DevOps/BUILD_AND_INSTALLER.md)
- [Architecture](ARCHITECTURE.md)
- [Features](FEATURES.md)
