# SeeSeeTV — Implementation Plan

> **Baseline (Completed):** Svelte 5 + TypeScript + Vite + Tailwind CSS v4 frontend shell (`src/`), locked **Monochromatic Noir** Dark/Light tokens (`src/app.css`, `DESIGN.md`), and interactive mock-driven main workspace (`1×1`, `1×2`, `2×2`, `3×3`, `Focus + Strip`, PTZ/Imaging drawer, Profile G drawer, Add Camera & Settings modals). Verified with `npm run check`, `npm run build`, and `impeccable detect`.
>
> **Phase Gate Rule:** Every phase must pass its automated checks and real-camera smoke criteria before starting the next phase.

---

## Phase 1 — Connect to a Real CCTV Camera

**Goal:** Replace mock canvas feeds with a real, sub-second live H.264 stream from a LAN ONVIF or RTSP camera inside a Tauri v2 Windows desktop window.

### 1.1 Tauri v2 Backend & Typed IPC Bridge
- Initialize `src-tauri/` (`Cargo.toml`, `tauri.conf.json` wired to Vite port `1420`, least-privilege `capabilities/default.json`, `tokio` full async runtime, unified serializable `AppError` enum).
- Create typed frontend IPC wrappers in `src/lib/ipc/` (`cameras.ts`, `discovery.ts`, `stream.ts`) and swap `src/lib/stores/app.svelte.ts` from hardcoded mocks to live Tauri `invoke()` / `listen()` calls (retaining a clean mock fallback only when running outside Tauri in browser `vite dev`).

### 1.2 Local Persistence & OS Credential Security
- Implement `src-tauri/src/storage/db.rs` using bundled `rusqlite` with numbered SQLite migrations (`cameras`, `camera_profiles`, `app_settings`).
- Implement `src-tauri/src/storage/credentials.rs` using `keyring` (Windows Credential Manager) keyed by `camera:<uuid>` so camera passwords never touch SQLite or plaintext files.

### 1.3 ONVIF Discovery, Auth & Capability Probe
- Implement `src-tauri/src/onvif/`:
  - `discovery.rs`: UDP multicast WS-Discovery (`239.255.255.250:3702`) across active IPv4 LAN interfaces.
  - `auth.rs` & `soap.rs`: SOAP 1.2 envelopes, WS-Security `UsernameToken` SHA-1 Digest auth, and automatic `GetSystemDateAndTime` clock-skew offset calculation.
  - `device.rs` & `media.rs`: `GetServices` / `GetCapabilities`, `GetProfiles` (Mainstream + Substream metadata), and `GetStreamUri`.
- Support direct manual RTSP URL onboarding for non-ONVIF cameras.
- Wire `AddCameraModal.svelte` to `discover_onvif_cameras`, `probe_camera_connection`, and `save_camera` / `delete_camera`.

### 1.4 Pure-Rust RTSP -> Loopback WebRTC Live Video
- Implement `src-tauri/src/media/`:
  - `supervisor.rs`: Per-camera actor (`Disconnected` → `Connecting` → `Streaming` → `Reconnecting` with 1s–30s exponential backoff → `AuthError`), emitting `camera:status` telemetry events.
  - `rtsp_client.rs`: Pure-Rust `retina` RTSP ingest (RTP-over-TCP interleaved default, UDP optional).
  - `bus.rs`: Per-camera `tokio::sync::broadcast` fan-out bus carrying raw H.264 NALUs + audio frames.
  - `webrtc_bridge.rs`: Loopback `127.0.0.1` WebRTC peer (`str0m` / `webrtc-rs`) sending zero-copy H.264 RTP packets over Tauri-signaled SDP (`stream_start`, `stream_stop`).
- Upgrade `VideoTile.svelte` to render live `<video>` WebRTC streams with real connection state transitions (`Streaming`, `Reconnecting`, `Offline` + `Reconnect`).

### 1.5 H.265 / HEVC Compatibility Guard
- Probe `MediaCapabilities.decodingInfo()` and `RTCRtpReceiver.getCapabilities('video')` at startup.
- Emit `camera:hevc_unsupported` when an H.265 stream hits a host without HEVC decoding, showing an inline one-click switch to the camera's H.264 profile.

### Phase 1 Exit Criteria
- Discover or manually add a real LAN ONVIF/RTSP camera and verify it persists across app restarts with credentials stored exclusively in Windows Credential Manager.
- Live 1080p H.264 stream starts in <1 s and maintains ~150–300 ms glass-to-glass latency.
- Disconnecting Wi-Fi or rebooting the camera transitions cleanly to `Reconnecting` and auto-recovers without app restart.
- `cargo test`, `npm run check`, and `npm run tauri dev` pass with zero errors.

---

## Phase 2 — Multi-Camera Layouts, PTZ Control & Imaging

**Goal:** Support low-overhead multi-camera monitoring alongside safe, responsive ONVIF PTZ, Imaging, and Device controls.

### 2.1 Multi-Camera Grid & Smart Stream Switching
- Bind `1×1`, `1×2`, `2×2`, `3×3`, and `Focus + Strip` layouts to active tile supervisors so inactive/hidden cameras consume zero network or decode resources.
- Automatically switch tiles to **Substream** in multi-camera grids and **Mainstream** in `1×1` focus (`stream_switch_profile`), preserving manual `HD` / `SD` per-tile override.
- Add mouse-wheel digital zoom (`1×`–`8×`) and click-drag pan inside `VideoTile.svelte`, plus drag-to-reorder cameras in `Sidebar.svelte` persisted via `sort_order`.

### 2.2 Hardware-Safe ONVIF PTZ, Presets & Patrols
- Implement `src-tauri/src/onvif/ptz.rs` (`ContinuousMove`, `Stop`, `SetPreset`, `GotoPreset`, `RemovePreset`) and `ptz_presets` / `ptz_tours` SQLite migrations.
- Enforce safety guarantees: immediate `ptz_stop` on pointer-up, key-up, mouse-leave, and window blur, backed by a mandatory **2.5 s Rust dead-man timeout** so camera motors never get stuck moving.
- Wire `InspectorDrawer.svelte` PTZ tab (D-pad, speed slider, numbered presets `1`–`9`, Patrol tour builder/runner) and `WASD` / Arrow / `+`/`−` / `1`–`9` shortcuts. Manual PTZ input immediately cancels any active patrol tour.

### 2.3 ONVIF Imaging & Device Management
- Implement `src-tauri/src/onvif/imaging.rs` (`GetImagingSettings`, `SetImagingSettings`) and `device.rs` (`GetDeviceInformation`, `SetSystemDateAndTime`, `SystemReboot`).
- Wire `InspectorDrawer.svelte` Imaging tab: IR Cut Filter (`Auto`, `Day`, `Night`), debounced Brightness / Contrast / Saturation / Sharpness sliders, Reset to Camera Defaults, Device Info readout, `Sync Clock` (UTC), and confirmed `Reboot`.

### Phase 2 Exit Criteria
- Expanding from `1×1` to `1×2` / `2×2` switches streams cleanly to Substream, and double-clicking any tile returns to `1×1` Mainstream (`Esc` returns to grid).
- PTZ motors stop deterministically on button release, window blur, and forced client disconnect (dead-man timeout verified).
- Presets persist on-camera, Patrol tours cycle cleanly and yield instantly to manual PTZ, and IR/image adjustments apply live.

---

## Phase 3 — Audio, Two-Way Talkback, Capture & Profile G Playback

**Goal:** Complete all media interactions: live audio listening, microphone talkback, local snapshot/clip export, and SD-card timeline replay.

### 3.1 Live Audio & ONVIF Two-Way Talkback
- Forward camera audio (`AAC` / G.711, lightweight PCM ↔ Opus bridge if required by WebView2) over the loopback WebRTC audio track with persistent per-camera mute and volume state.
- Implement `src-tauri/src/media/backchannel.rs` negotiating RTSP `Require: www.onvif.org/ver20/backchannel` to stream mic audio (`getUserMedia`) back to the camera speaker.
- Wire Push-to-Talk (`Space` hold) and Toggle talkback (`LIVE` Tally Red HUD state), plus Windows microphone device selection and live input level meter in `SettingsModal.svelte`.

### 3.2 Instant Snapshots & Zero-CPU `.mp4` Clip Recording
- Implement `src-tauri/src/media/snapshot.rs`: fetch full-sensor JPEG from ONVIF `GetSnapshotUri` with cached IDR keyframe / canvas fallback; wire `Ctrl+S` and HUD snapshot button to save to configured folder with non-intrusive toast (`Copy to Clipboard` / `Open Folder`).
- Implement `src-tauri/src/media/recorder.rs`: tap the broadcast bus starting from the next IDR keyframe (+ SPS/PPS) and remux raw H.264 + audio directly to `.mp4` with near-zero CPU usage.
- Emit `recording:tick` (`elapsed_secs`, `bytes_written`) for the live Tally Red `REC` badge, and intercept Tauri `ExitRequested` to finalize active MP4 `moov` atoms cleanly before shutdown.

### 3.3 ONVIF Profile G SD-Card Playback
- Implement `src-tauri/src/onvif/replay.rs` (`FindRecordings`, `GetRecordingSummary`, `GetReplayUri`) and `src-tauri/src/media/fmp4_ws.rs` (authenticated `127.0.0.1` ephemeral WebSocket with 256-bit per-session bearer token streaming RTSP replay `Range: clock=...` / `Scale` as fragmented MP4).
- Wire `ProfileGDrawer.svelte` to date selection, color-coded recording segments, click/drag timeline scrubbing, Play/Pause, `±10s` step, variable speed (`0.5×`, `1×`, `2×`, `4×`), and snapshot capture from historical footage.

### Phase 3 Exit Criteria
- Live audio plays smoothly with persistent mute/volume; Push-to-Talk and Toggle talkback transmit clear audio without leaving the mic stuck open.
- Snapshots save crisply and `.mp4` recordings play cleanly in Windows Media Player / VLC—even if the app is closed mid-recording.
- Profile G date search, segment display, timeline seek, and speed changes work end-to-end against a Profile G camera.

---

## Phase 4 — Native Windows 11 Craft, Polish & Release

**Goal:** Deliver native Windows 11 desktop integration, verify performance and visual craft budgets, and ship a clean NSIS installer.

### 4.1 Native Windows 11 Frame, Tray & Mini-Player (PiP)
- Implement `src-tauri/src/desktop/`:
  - `windows_frame.rs` (`#[cfg(target_os = "windows")]`): `decorations: false` + `WM_NCHITTEST` subclassing for native Windows 11 Snap Layouts on Maximize hover and crisp resize edges, plus `tauri-plugin-window-state` geometry restore.
  - `tray.rs`: System Tray icon & menu (*Show/Hide*, *Toggle Mini-Player*, *Mute All*, *Snapshot Active Camera*, *Quit*) with configurable close-to-tray behavior.
  - `pip.rs`: Always-on-Top compact 16:9 Mini-Player window state (`always_on_top: true`) with hover-only controls.
- Harden WebView2 shell for release: disable browser right-click context menu, disable `F5` / `Ctrl+R` / `Ctrl+P` browser shortcuts, and disable DevTools in release builds.

### 4.2 Settings Persistence, Craft Audit & Design System Finalization
- Persist all preferences in `app_settings`: Dark / Light / Follow-OS theme, snapshot & clip output directories, filename templates (`{camera}_{YYYY-MM-DD}_{HH-mm-ss}`), close-to-tray, auto-update toggle, and customizable keyboard shortcuts.
- Audit every screen against `AGENTS.md` (zero taglines/helper text) and `DESIGN.md` (`≥4.5:1` contrast across Dark and Light themes, `11px` floor, consistent `1.5px` SVG icons).
- Run `/impeccable document` to extract final live CSS tokens and components into `DESIGN.md` + `.impeccable/design.json`.

### 4.3 Packaging, Auto-Updater & Performance Audit
- Configure release build (`lto = true`, `strip = true`) and NSIS bundler to produce `SeeSeeTV_<version>_x64-setup.exe` (~10–15 MB) with WebView2 bootstrapper and Authenticode signing hook.
- Integrate optional Ed25519-signed GitHub Releases auto-updater (`tauri-plugin-updater`) with manual "Check Now" and offline respect.
- Benchmark and verify budgets on Windows 11 x64:
  - Installer size: **~10–15 MB**
  - Idle memory (tray): **<45 MB**
  - Active 1080p H.264 stream memory: **<110 MB**
  - Active 1080p30 CPU usage: **<3%**

### Phase 4 Exit Criteria
- Clean NSIS install, launch, Snap Layouts, Tray minimize/restore, PiP, and clean uninstall verified on Windows 11.
- All performance budgets met and verified on real hardware.
- `cargo test`, `npm run check`, `npm run tauri build`, and `impeccable detect` pass cleanly.

---

## Verification & Post-v1 Scope

| Layer | Automated Verification | Manual / Hardware Smoke |
| :--- | :--- | :--- |
| **Rust Core** | `cargo test` (mocked ONVIF SOAP XML vendor quirks, Digest auth clock-skew math, PTZ dead-man timer, MP4 muxer header finalization) | Test against ≥2 camera vendors (e.g., Reolink / Tapo / Hikvision / Dahua) + direct RTSP URL |
| **Frontend** | `npm run check` (`svelte-check`), `npm run build` (`vite build`) | Keyboard-only pass (`WASD`, `1`–`9`, `Space`, `Ctrl+S`, `Ctrl+R`, `Esc`), Dark + Light parity |
| **UI Craft** | `.agents/skills/impeccable/scripts/impeccable.cmd detect --json` | Verify zero helper copy, `≥4.5:1` contrast, and Windows 11 Snap Layouts |

### Deferred Post-v1 (Explicitly Out of Scope)
- ONVIF `PullPoint` motion & event subscriptions / desktop motion toast alerts.
- 24/7 local continuous NVR ring-buffer recording and disk-retention pruning.
- Multi-window independent camera popouts across multiple monitors.
- macOS (`.dmg`) and Linux (`.AppImage` / `.deb`) release pipelines.


MOVE TO NATIVE RUST UI FRAMEWORK