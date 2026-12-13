# SeeSeeTV — Features & Product Specification

> **Product Summary:** A lightweight, modern desktop CCTV viewer and ONVIF controller built for instant single-camera clarity and flexible multi-camera growth, combining a Rust/Tauri v2 core with a Discord/Spotify-grade custom desktop UI.

---

## 1. Product Overview & Design Philosophy

- **Focused Yet Flexible:** Opens directly into a clean, distraction-free full-bleed view for your primary camera, while supporting instant switching or multi-tile layouts (`1×1`, `2×2`, `3×3`, `Focus + Strip`) as you add more cameras.
- **Desktop-First Craftsmanship:** Styled like Discord and Spotify—crisp dark-first surfaces (with light theme support), custom frameless Windows titlebar with Windows 11 Snap Layouts, smooth hover HUD overlays, and keyboard-first ergonomics.
- **Instant & Lightweight:** Pure-Rust RTSP streaming and ONVIF control mean sub-second stream startup, <300 ms PTZ responsiveness, minimal RAM/CPU usage, and no bloated Chromium or FFmpeg dependencies.

---

## 2. UI / UX Layout & Visual Design

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│ [App] SeeSeeTV   [Living Room Cam ● 1080p]      [Live|Playback] [PiP] ─ □ ×  │  <- Custom Titlebar
├──────────────┬───────────────────────────────────────────────┬───────────────┤
│ CAMERAS      │                                               │ INSPECTOR     │
│ ● Living Rm  │                                               │               │
│ ○ Garage     │            FULL-BLEED VIDEO STAGE             │ [PTZ]         │
│              │      (1x1 default, or 2x2 / 3x3 / Focus)      │  Presets 1..9 │
│ [+ Add Cam]  │                                               │  Patrol Tours │
│              │   ┌───────────────────────────────────────┐   │               │
│ LAYOUTS      │   │ ◄ ▲ ▼ ►  [Talk] [🔊] [📷] [⏺] [HD/SD] │   │ [Imaging]     │
│ [1x1] [2x2]  │   └───────────────────────────────────────┘   │  IR / Night   │
│              │          (Auto-hiding Hover HUD)              │  Bright/Contr │
│ [⚙ Settings] │                                               │  Device Info  │
├──────────────┴───────────────────────────────────────────────┴───────────────┤
│ ◀ ❚❚ ▶  [1x ▾]  |■■■■■■■□□□■■■■■■■■■■■■| 14:22:08  (Profile G Timeline)      │  <- Playback Drawer
└──────────────────────────────────────────────────────────────────────────────┘
```

1. **Custom Frameless Titlebar:**
   - App icon & title, active camera pill with live status dot & resolution badge, quick `Live` / `Playback` mode toggle, Always-on-Top **Mini-Player (PiP)** button, and native-feeling Minimize / Maximize (with Windows 11 Snap Layouts) / Close buttons.
2. **Collapsible Left Sidebar:**
   - Camera list with live connection dots (Green = Streaming, Amber = Reconnecting, Gray = Offline), drag-to-reorder, `+ Discover / Add Camera` button, layout switcher, and Settings modal trigger.
   - Collapses cleanly to a slim icon rail or hides completely for distraction-free viewing.
3. **Main Video Stage:**
   - Edge-to-edge hardware-accelerated video canvas.
   - Auto-hiding translucent bottom HUD bar (PTZ mini-pad toggle, Mic Talkback button, Volume/Mute slider, Snapshot button, Record Clip button, Stream Quality `Main / Sub` switch, Digital Zoom indicator, Fullscreen toggle).
4. **Collapsible Right Inspector Drawer:**
   - Tabbed drawer for **PTZ** (D-pad/joystick, speed slider, saved presets, patrol tours) and **Imaging & Device** (IR Night Mode, brightness/contrast/saturation/sharpness sliders, camera info, clock sync, reboot).
5. **Bottom Playback Drawer (Profile G Mode):**
   - Slides up smoothly when switching to `Playback`, showing date selector, color-coded recording timeline segments, scrubbing handle, playback speed selector, and clip/snapshot export.

---

## 3. Core Feature Specifications

### 3.1 Camera Onboarding & ONVIF Discovery
- **LAN Auto-Discovery (WS-Discovery):** One-click multicast scan finds ONVIF cameras on the local network and displays device name, IP address, model, and hardware ID.
- **Manual Add / Hybrid Setup:** Add cameras manually via IP + ONVIF port (default `80`/`8000`/`8080`) or direct RTSP URL for non-ONVIF streams.
- **Connection Test & Capability Probe:** Validates credentials immediately, shows available ONVIF video profiles (Mainstream vs Substream codec/resolution/FPS), and auto-detects PTZ, Audio, Backchannel, Imaging, and Profile G playback support.
- **Zero-Friction Credential Security:** Passwords are saved directly in the **Windows Credential Manager**—never in plaintext config files—with no separate app login screen required.

### 3.2 Live Viewing & Multi-Camera Flexibility
- **1-Camera Focus by Default:** Launches straight into your primary camera feed with zero clutter.
- **Multi-Camera Grid Expansion:** Seamlessly switch to `2×2`, `3×3`, or `Focus + Strip` layouts as additional cameras are added.
- **Smart Stream Profile Switching:**
  - Automatically uses **Mainstream** in single-camera focus and **Substream** in multi-camera grids to save CPU/GPU.
  - Manual override (`HD` / `SD` pill) per tile.
- **Digital Zoom & Pan:** Mouse wheel zoom (1×–8×) and click-drag pan on any video tile, even on fixed-lens cameras.
- **Connection Health & Auto-Reconnect:** Optional subtle telemetry pill (FPS, kbps, codec, latency); automatic exponential-backoff reconnect if Wi-Fi drops or the camera reboots.
- **H.265/HEVC Compatibility Guidance:** Detects if Windows lacks the HEVC decoder for an H.265 stream and offers a one-click switch to the camera's H.264 profile.

### 3.3 PTZ Controls (Pan / Tilt / Zoom)
- **Interactive Controls:**
  - On-screen responsive D-Pad / virtual joystick with variable drag velocity.
  - Click-and-drag directly on the video stage (optional PTZ drag mode) + scroll-wheel optical zoom for zoom-capable cameras.
  - Dedicated Speed Slider (Slow / Fine-Tune to Fast).
- **Safety Guarantees:** Instant `Stop` on button release, mouse leave, or window blur, backed by a Rust dead-man timeout so motors never get stuck moving.
- **Presets:** Save current camera position with a custom name, jump to presets with one click, reorder, or delete presets stored directly on the camera (`SetPreset` / `GotoPreset` / `RemovePreset`).
- **Patrols / Tours:** Build custom multi-preset tour sequences with configurable dwell time per stop and start/stop from the Inspector or HUD.
- **Keyboard Shortcuts:** `WASD` or Arrow keys to pan/tilt, `+`/`-` to zoom, `1`–`9` to jump to numbered presets.

### 3.4 Audio & Two-Way Talkback
- **Live Audio Listening:** Per-camera mute/unmute toggle and volume slider with persistent mute state.
- **Two-Way Talkback (ONVIF Audio Backchannel):**
  - **Push-to-Talk (PTT):** Hold `Space` (or configured hotkey / on-screen mic button) to speak through the camera's built-in speaker.
  - **Toggle Mode:** Click to lock mic open for hands-free conversation, with a clear pulsing "LIVE MIC" indicator so you never leave talkback on accidentally.
  - **Audio Settings:** Select Windows microphone input device and view real-time input level meter.

### 3.5 Device & Imaging Controls
- **Night Vision / IR Cut Filter:** Quick toggle between `Auto`, `On (Day/Color)`, and `Off (Night/IR)` where supported by the camera's ONVIF Imaging service.
- **Picture Adjustments:** Real-time sliders for Brightness, Contrast, Saturation, and Sharpness, plus a "Reset to Camera Defaults" action.
- **Device Management:** View Manufacturer, Model, Firmware version, Serial number, and MAC/IP; one-click **Sync Camera Time** to PC UTC clock; **Reboot Camera** with confirmation prompt.

### 3.6 Snapshots & Manual Clip Recording
- **Instant Snapshots:**
  - Capture crisp PNG/JPG snapshots via `Ctrl+S` or the camera HUD button (uses camera's full-res ONVIF snapshot endpoint when available, or instant frame capture).
  - Non-intrusive toast notification with thumbnail preview and *"Open Folder"* / *"Copy to Clipboard"* buttons.
- **Manual Clip Recording:**
  - Start/Stop local recording on demand (`Ctrl+R` or HUD record button).
  - **Zero-CPU Remuxing:** Writes the camera's raw H.264 + audio stream directly to `.mp4` without re-encoding.
  - Live red recording badge showing elapsed duration and file size.
- **Output Preferences:** Configurable destination folders for Snapshots and Clips, plus customizable filename templates (e.g., `{camera}_{YYYY-MM-DD}_{HH-mm-ss}`).

### 3.7 Camera SD Card Playback (ONVIF Profile G)
- **Recording Browser:** Query recordings stored on the camera's microSD card by date.
- **Interactive Timeline Scrubber:** Visual timeline bar highlighting recorded segments; hover for timestamp tooltip, click or drag to jump instantly.
- **Replay Controls:** Play/Pause, step frame/skip ±10s, variable playback speed (`0.5×`, `1×`, `2×`, `4×`), and snapshot capture directly from historical footage.

### 3.8 Native Desktop Experience
- **Windows 11 Snap Layouts & Custom Frame:** Frameless Discord/Spotify-style window with full Windows Snap Layout hover support on the maximize button and native resize edges.
- **Themes:** Polished **Dark Theme** (default) and **Light Theme** + option to follow Windows OS dark/light mode.
- **System Tray Integration:**
  - Configurable "Minimize to Tray on Close" behavior.
  - Tray context menu: *Show/Hide Window*, *Toggle Mini-Player*, *Mute All Audio*, *Snapshot Active Camera*, *Quit*.
- **Always-on-Top Mini-Player (PiP):**
  - Detachable/toggleable compact floating window (`always-on-top`) showing your active camera with minimal hover-only controls (mute, PTZ quick-nudge, expand back to full app).
- **Keyboard-First Navigation:** Fully documented, customizable shortcut bindings for PTZ, presets, talkback, mute, snapshot, record, PiP, and fullscreen.
- **Installer & Updates:** Clean Windows x64 NSIS `.exe` installer with optional GitHub Releases auto-update checks.

---

## 4. Phased Delivery Roadmap

### Phase 1 — MVP: Core Live View & PTZ
- Tauri v2 + Svelte 5 + Tailwind custom frameless Windows shell (Snap Layouts, Dark/Light theme, persisted window state).
- SQLite database + Windows Credential Manager (`keyring`) integration.
- ONVIF WS-Discovery LAN scanner + manual IP/RTSP setup wizard.
- Pure-Rust RTSP (`retina`) -> loopback WebRTC live video pipeline (1×1 focus default + flexible multi-camera grid + Mainstream/Substream switching + digital zoom).
- ONVIF PTZ controls (`ContinuousMove`, `Stop` with dead-man timeout, variable speed, presets CRUD, keyboard shortcuts).

### Phase 2 — Audio, Device Controls & Local Capture
- Live audio playback + ONVIF Two-Way Audio Talkback (Push-to-Talk & Toggle mode + mic picker).
- Instant Snapshots (PNG/JPG) & zero-CPU manual `.mp4` clip recording.
- ONVIF Imaging controls (IR Night Mode, picture sliders) & Device management (info, clock sync, reboot).
- System Tray integration & Always-on-Top Mini-Player (PiP) mode.

### Phase 3 — SD Card Playback, Automation & Distribution
- ONVIF Profile G SD card recording search, interactive timeline scrubber, and variable-speed RTSP/fMP4 playback.
- Rust-driven PTZ Patrol / Tour builder and runner.
- Customizable keyboard shortcuts & UX polish pass.
- Windows x64 NSIS `.exe` installer build pipeline + optional GitHub Releases auto-updater (`tauri-plugin-updater`).

### Deferred / Future (Post-v1)
- **ONVIF Motion & Event Alerts:** `PullPoint` event subscriptions, timeline event markers, and native Windows toast notifications.
- **Local Continuous NVR Recording:** Optional local ring-buffer recording with retention rules (disk quota / days).
- **Multi-Window Camera Popout:** Detach multiple independent camera feeds into separate native OS windows across monitors.
- **macOS & Linux Releases:** `.dmg` and `.AppImage`/`.deb` builds reusing the OS-agnostic Rust core.
