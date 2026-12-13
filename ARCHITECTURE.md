# SeeSeeTV — System Architecture

> **Status:** Planned (Greenfield Design)  
> **Target Platform:** Windows 10/11 x64 (OS-agnostic Rust core for future macOS/Linux)  
> **Stack:** Tauri v2 · Rust (`tokio`, `retina`, WebRTC) · Svelte 5 · TypeScript · Tailwind CSS · SQLite + Windows Credential Manager

---

## 1. Architectural Vision & Non-Goals

SeeSeeTV is a lightweight, native-feeling desktop CCTV viewer and ONVIF controller designed around single-camera clarity with seamless expansion to multi-camera layouts. Its primary architectural goals are:

1. **Ultra-Low Overhead:** Sub-15 MB NSIS installer, <100 MB RAM idle/single-stream footprint, zero-copy H.264 video passthrough from RTSP to WebRTC, and <300 ms glass-to-glass latency for responsive PTZ control.
2. **Genuine Native Desktop Integration (Not a Lazy Webview Wrapper):**
   - **OS-Owned Lifecycle & State:** All RTSP sockets, ONVIF SOAP clients, recording buffers, PTZ safety timers, and SQLite/Keyring state live in the Rust core. The Svelte UI is a thin, reactive presentation layer.
   - **Native Windows Chrome:** Custom frameless titlebar (`decorations: false`) integrated with Win32 `WM_NCHITTEST` for authentic Windows 11 Snap Layouts, smooth native resize borders, and persisted window geometry.
   - **Locked-Down WebView2 Shell:** Browser defaults (right-click inspect/context menu, accidental text selection on UI chrome, Ctrl+P/Ctrl+R browser shortcuts, DevTools in release builds) are disabled.
   - **Background & Tray Discipline:** Minimizes cleanly to the Windows System Tray, exposes an Always-on-Top Mini-Player (PiP) window, and intercepts shutdown events to flush active MP4 recordings and send ONVIF PTZ `Stop` commands before exit.
3. **Pure-Rust Media & ONVIF Engine:** No bundled Chromium (~120 MB+), no bundled FFmpeg (~50 MB+), and no external Go/Node sidecar processes.
4. **Security by Default:** ONVIF/RTSP credentials never touch plaintext config files; they are stored in the OS Credential Manager (`keyring`) and resolved inside Rust only when opening camera connections.

### Explicit Non-Goals (v1)
- **No 24/7 Local NVR Ring-Buffer Recording:** Continuous local recording and retention pruning are out of scope for v1 (manual clip recording + camera SD card playback via ONVIF Profile G are included).
- **No ONVIF Motion/Event Subscriptions (PullPoint):** Event-driven alert timelines and desktop motion notifications are deferred to v2.
- **No Software Video Transcoding:** SeeSeeTV avoids CPU-heavy decoding/re-encoding in Rust; H.264 is passed through directly, while H.265/HEVC relies on host WebView2 hardware/OS codec support with guided fallback to an H.264 camera profile.

---

## 2. High-Level System Diagram

```mermaid
flowchart TD
    subgraph UI["Svelte 5 + TypeScript UI (WebView2)"]
        Titlebar["Custom Frameless Titlebar & Shell"]
        Stage["Video Stage (1x1 Focus / Multi-Cam Grid / PiP)"]
        Controls["PTZ, Audio Talkback, Imaging & Profile G Scrubber"]
    end

    subgraph IPC["Tauri v2 Bridge"]
        Commands["Tauri Commands & Events (JSON / Binary Channels)"]
        MediaBridge["Loopback WebRTC Peer (127.0.0.1) & Localhost WS (fMP4)"]
    end

    subgraph Core["Rust Backend Core (OS-Agnostic + Thin Windows Glue)"]
        Supervisor["Per-Camera Supervisor Actors"]
        RTSP["Pure-Rust RTSP Engine (retina)"]
        Bus["Broadcast Fan-Out Bus (NALU / Audio Frames)"]
        Recorder["Zero-CPU MP4 Clip Muxer & Snapshot Extractor"]
        ONVIF["Async ONVIF SOAP + WS-Security + WS-Discovery"]
        Storage["SQLite Store & Windows Credential Manager"]
        Desktop["Native Frame, Snap Layouts, System Tray & PiP"]
    end

    subgraph External["LAN & Operating System"]
        Camera["ONVIF IP Camera (RTSP / SOAP / UDP 3702 / SD Card)"]
        OS["Windows 11 OS (Credential Manager, Tray, File System)"]
    end

    Titlebar <--> Commands
    Controls <--> Commands
    Stage <--> MediaBridge
    Commands <--> Desktop
    Commands <--> ONVIF
    Commands <--> Supervisor
    Commands <--> Storage
    MediaBridge <--> Bus

    Supervisor --> RTSP
    RTSP --> Bus
    Bus --> Recorder
    ONVIF <--> Camera
    RTSP <--> Camera
    Recorder --> OS
    Storage <--> OS
    Desktop <--> OS
```

---

## 3. Technology Stack & Crate / Package Selection

| Layer | Choice | Role & Rationale |
| :--- | :--- | :--- |
| **Desktop Shell** | **Tauri v2** | Uses Windows WebView2 instead of bundling Chromium; native Win32/tray/updater hooks; ~10–15 MB installer. |
| **Frontend Framework** | **Svelte 5 + TypeScript + Vite** | Fine-grained runes reactivity, zero virtual DOM overhead, minimal JS bundle size, fast cold start. |
| **Styling** | **Tailwind CSS v4** | Utility-first dark/light theme tokens matching Discord/Spotify-style desktop density. |
| **Async Runtime** | `tokio` (full) | Drives concurrent RTSP sessions, ONVIF HTTP/SOAP calls, UDP multicast discovery, and timers. |
| **RTSP Ingest & Backchannel** | `retina` | Pure-Rust async RTSP/RTP/RTCP client (TCP interleaved default + UDP option, backchannel audio support). |
| **Live WebRTC Transport** | `str0m` (or `webrtc-rs`) | Sans-I/O / async pure-Rust WebRTC peer sending zero-copy H.264 RTP packets over loopback `127.0.0.1`. |
| **Playback Fallback** | Localhost WebSocket + fMP4 (`MSE`) | Feeds fragmented MP4 segments for Profile G SD card replay (variable speed, seek) or WebRTC fallback. |
| **ONVIF / SOAP / XML** | `reqwest`, `quick-xml`, `roxmltree`, `sha1`, `base64`, `socket2` | Async SOAP 1.2 client, WS-Security `UsernameToken` Digest auth, and UDP `239.255.255.250:3702` WS-Discovery. |
| **MP4 Muxing** | `mp4` (or custom ISO BMFF writer) | Remuxes raw H.264 NALUs + AAC/G.711 audio directly to `.mp4` with near-zero CPU usage. |
| **Persistence & Secrets** | `rusqlite` (bundled) + `keyring` | Local SQLite DB for cameras/layouts/presets; Windows Credential Manager for passwords. |
| **Windows Native Glue** | `windows` crate + `tauri-plugin-window-state` + `tauri-plugin-updater` | `WM_NCHITTEST` Snap Layouts, crisp custom frame borders, window geometry restore, and GitHub Releases updater. |

---

## 4. Proposed Repository & Module Structure

```text
SeeSeeTV/
├── ARCHITECTURE.md
├── FEATURES.md
├── package.json
├── vite.config.ts
├── tsconfig.json
├── src/                                  # Svelte 5 + TypeScript Frontend
│   ├── main.ts
│   ├── app.css                           # Tailwind v4 + theme tokens (dark/light)
│   ├── App.svelte                        # Root shell: titlebar, sidebar, stage, drawers
│   ├── lib/
│   │   ├── ipc/                          # Typed wrappers around Tauri invoke() & listen()
│   │   ├── media/                        # WebRTC peer manager, MSE fMP4 player, HEVC probe, mic capture
│   │   ├── stores/                       # Svelte 5 rune state (cameras, layout, ptz, playback, settings)
│   │   └── components/
│   │       ├── shell/                    # CustomTitlebar.svelte, Sidebar.svelte, StatusBar.svelte
│   │       ├── stage/                    # VideoTile.svelte, VideoGrid.svelte, MiniPlayer.svelte
│   │       ├── controls/                 # PtzPad.svelte, AudioTalkback.svelte, ImagingDrawer.svelte
│   │       ├── playback/                 # ProfileGTimeline.svelte, ReplayControls.svelte
│   │       └── modals/                   # DiscoveryWizard.svelte, CameraForm.svelte, SettingsModal.svelte
└── src-tauri/                            # Rust Backend
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── capabilities/                     # Tauri v2 least-privilege ACL permissions
    ├── migrations/                       # Numbered SQLite schema migrations
    └── src/
        ├── main.rs
        ├── lib.rs                        # App builder, state initialization, lifecycle hooks
        ├── error.rs                      # Unified serializable AppError enum
        ├── commands/                     # Tauri IPC handlers (thin delegation to core services)
        │   ├── discovery.rs
        │   ├── cameras.rs
        │   ├── stream.rs
        │   ├── ptz.rs
        │   ├── imaging.rs
        │   ├── playback.rs
        │   ├── capture.rs
        │   └── window.rs
        ├── onvif/                        # Pure-Rust ONVIF client
        │   ├── discovery.rs              # WS-Discovery UDP multicast probe
        │   ├── auth.rs                   # WS-Security UsernameToken Digest + clock skew cache
        │   ├── soap.rs                   # SOAP 1.2 envelope builder & fault parser
        │   ├── device.rs                 # GetCapabilities, GetServices, DeviceInfo, Reboot, Time
        │   ├── media.rs                  # GetProfiles, GetStreamUri, GetSnapshotUri
        │   ├── ptz.rs                    # Continuous/Absolute/RelativeMove, Stop, Presets, Tours
        │   ├── imaging.rs                # Get/SetImagingSettings (IR cut, brightness, etc.)
        │   └── replay.rs                 # Profile G FindRecordings, GetRecordingSummary, GetReplayUri
        ├── media/                        # Pure-Rust RTSP & Streaming Engine
        │   ├── supervisor.rs             # Per-camera actor & reconnect state machine
        │   ├── rtsp_client.rs            # retina session setup (TCP/UDP) + frame extraction
        │   ├── bus.rs                    # tokio::sync::broadcast NALU/audio packet fan-out
        │   ├── webrtc_bridge.rs          # Loopback WebRTC peer & RTP packetizer
        │   ├── fmp4_ws.rs                # Localhost authenticated WS server for MSE/Profile G replay
        │   ├── backchannel.rs            # ONVIF audio backchannel (G.711/AAC) transmitter
        │   ├── recorder.rs               # Zero-CPU MP4 clip writer tapping broadcast bus
        │   └── snapshot.rs               # ONVIF SnapshotUri fetch + IDR keyframe fallback
        ├── storage/                      # Persistence & Credentials
        │   ├── db.rs                     # SQLite pool, migrations, repositories
        │   └── credentials.rs            # keyring wrapper (Windows Credential Manager)
        └── desktop/                      # Native OS Shell Integration
            ├── tray.rs                   # System tray menu & click behaviors
            ├── pip.rs                    # Always-on-Top Mini-Player window state transitions
            └── windows_frame.rs          # #[cfg(target_os = "windows")] WM_NCHITTEST Snap Layouts
```

---

## 5. Core Subsystems Deep Dive

### 5.1 Pure-Rust Media Pipeline

#### Per-Camera Supervisor Actor
Each configured or active camera runs an independent `tokio` supervisor task with a clear state machine:
- `Disconnected` -> `Connecting` -> `Streaming` -> `Reconnecting (Exponential Backoff: 1s, 2s, 4s, ... 30s max)` -> `Failed / AuthError`.
- Single-camera setups run 1 active supervisor; multi-camera grids spawn 1 supervisor per visible tile. Inactive cameras consume zero network or decode resources.
- **Auto Substream Optimization:** When expanding beyond 1 camera into a multi-tile grid (`2x2`, `3x3`), tiles automatically request the camera's configured **Substream** (e.g., 640×360 / 720p) to keep WebView2 hardware decoder usage light, switching instantaneously to **Mainstream** when a tile is focused or maximized.

#### Zero-Copy Broadcast Fan-Out Bus
Once `retina` connects to the camera's RTSP URI (defaulting to **RTP-over-TCP interleaved** for reliability across NAT/firewalls, with UDP selectable per camera), incoming video Access Units (H.264 SPS/PPS/IDR/P-frames) and audio frames are pushed into a per-camera `tokio::sync::broadcast` channel. Three independent consumers tap this single RTSP connection without re-decoding:
1. **Live View Consumer (`webrtc_bridge`):** Packetizes H.264 NALUs into RTP and sends them to WebView2 over a `127.0.0.1` WebRTC `RTCPeerConnection`. Because signaling occurs synchronously over Tauri IPC (`invoke("stream_webrtc_offer")`) and ICE binds strictly to loopback, connection setup takes <50 ms without STUN or TURN servers.
2. **Manual Clip Recorder (`recorder`):** Buffers until the next IDR keyframe (plus SPS/PPS headers) so every recorded `.mp4` starts cleanly, then writes packets directly to disk with zero transcoding CPU cost.
3. **Snapshot Extractor (`snapshot`):** Prefers ONVIF `GetSnapshotUri` (authenticated HTTP GET for full-sensor JPEG) and falls back to extracting the latest cached IDR frame or WebRTC canvas frame capture if a camera lacks a snapshot URI.

#### Two-Way Audio Backchannel
1. **Camera -> Speaker:** Camera audio (`AAC` or `G.711 µ-law/A-law`) is forwarded over the WebRTC audio track (transcoding lightweight PCM G.711 <-> Opus in pure Rust via `audiopus`/`g711` if WebView2 requires Opus for WebRTC).
2. **Mic -> Camera (Talkback):** When the user holds Push-to-Talk or toggles Talkback, Svelte captures microphone audio via `navigator.mediaDevices.getUserMedia({ audio: true })`, streams PCM/Opus frames via WebRTC data/audio track or binary Tauri Channel to Rust, and Rust opens/uses an RTSP session negotiated with `Require: www.onvif.org/ver20/backchannel` to send RTP `PCMU`/`PCMA`/`AAC` back to the camera speaker.

#### H.265 / HEVC Compatibility Strategy
Because Tauri v2 relies on Windows WebView2 (Edge/Chromium) and avoids bundling FFmpeg:
- At startup, the frontend probes `MediaCapabilities.decodingInfo()` and `RTCRtpReceiver.getCapabilities('video')` for HEVC (`hvc1` / `hev1`) hardware support.
- If the camera's active profile outputs H.265 and the user's Windows system lacks the Microsoft HEVC Video Extension / GPU decode path, SeeSeeTV displays a clear inline banner offering a **one-click switch** to the camera's H.264 stream profile or substream (via ONVIF Media service or secondary profile).

---

### 5.2 ONVIF Control & Discovery Engine

All ONVIF communication is implemented in pure Rust using async `reqwest` + SOAP 1.2 XML envelopes, avoiding brittle external bindings:

1. **WS-Discovery (`239.255.255.250:3702`):**
   - Sends a `Probe` multicast packet targeting `dn:NetworkVideoTransmitter` and `tds:Device` across active IPv4 LAN interfaces (`socket2`).
   - Parses `ProbeMatch` responses to extract XAddrs (`http://<ip>:<port>/onvif/device_service`), scopes (name, hardware model, location), and MAC/UUID identifiers.
2. **WS-Security Digest Auth & Clock-Skew Compensation:**
   - CCTV cameras frequently drift from PC system time, causing `PasswordDigest` rejections.
   - Before authenticating protected endpoints, the client calls unauthenticated `GetSystemDateAndTime`, computes `camera_offset = camera_utc - local_utc`, and applies that offset to all subsequent `Created` timestamps in `UsernameToken` SHA-1 digests.
3. **Service Capability Routing:**
   - Calls `GetServices` (falling back to `GetCapabilities`) to dynamically discover exact endpoint URLs for **Device**, **Media/Media2**, **PTZ**, **Imaging**, and **Recording/Replay** services—handling vendor-specific port/path variations (Hikvision, Dahua, Reolink, TP-Link Tapo/Vigi, Amcrest, Axis, Uniview).
4. **PTZ Safety & Dead-Man Timeout:**
   - Joystick/D-pad movements issue `ContinuousMove` with velocity normalization `[-1.0, 1.0]`.
   - Mouse-up, key-up, window blur, or IPC disconnect immediately fires `Stop`.
   - As a failsafe, Rust attaches a **dead-man timer** (e.g., 2.5 seconds without a heartbeat/keepalive) that automatically sends `Stop` so a camera never stays stuck panning if the UI freezes or loses focus.
   - **Patrol/Tour Runner:** Rust orchestrates timed sequences across saved ONVIF presets (`GotoPreset` + configurable dwell time), cancellable at any moment by manual PTZ input.
5. **ONVIF Profile G SD Card Playback:**
   - Queries `FindRecordings` / `GetRecordingSummary` to populate recording segments on the timeline.
   - Resolves `GetReplayUri` and opens a dedicated RTSP Replay session supporting `Range: clock=...` seek offsets and `Scale` headers (`0.5`, `1.0`, `2.0`, `4.0`).
   - Streams replay frames as fragmented MP4 (`fMP4`) chunks over an authenticated localhost WebSocket to an HTML5 `<video>` MSE buffer for smooth timeline scrubbing and speed changes.

---

### 5.3 Native Desktop Shell (Beyond a Webview Wrapper)

| Capability | Implementation | User-Visible Result |
| :--- | :--- | :--- |
| **Custom Frameless Frame + Snap Layouts** | `decorations: false` in `tauri.conf.json`; custom drag region (`data-tauri-drag-region`) + Win32 subclassing (`WM_NCHITTEST`) returning `HTMAXBUTTON` on the custom maximize button and `HTLEFT`/`HTRIGHT`/etc. on thin resize edges. | Looks like Discord/Spotify while preserving native Windows 11 Snap Layouts on hover over Maximize, Aero Snap, and crisp shadow borders. |
| **System Tray** | `tauri::tray::TrayIconBuilder` with dynamic tooltip & context menu (*Show/Hide*, *Mute All*, *Quick Snapshot*, *Exit*). | Closing the main window can minimize to tray; background recording/PTZ cleanup runs deterministically on *Exit*. |
| **Always-on-Top Mini-Player (PiP)** | Toggles main window (or dedicated compact state) to `always_on_top: true`, compact 16:9 size (e.g., 420×236), hidden sidebar/drawers, and hover-only translucent overlay controls. | Float a live camera feed cleanly over other apps like Spotify Mini Player or Discord overlay. |
| **WebView2 Hardening** | Disable default browser context menu (`oncontextmenu`), disable DevTools in release builds, disable `user-select` on all non-input UI chrome, block browser reload/print shortcuts (`F5`, `Ctrl+R`, `Ctrl+P`), persist window bounds via `tauri-plugin-window-state`. | Feels 100% like a compiled native desktop application, never like a webpage. |

---

### 5.4 Data Persistence & Security Model

#### SQLite Schema (`rusqlite` + Versioned Migrations)
- `cameras`: `id` (UUID), `name`, `ip`, `onvif_port`, `xaddr`, `username`, `transport` (`tcp`/`udp`), `preferred_profile_token`, `substream_profile_token`, `capabilities_json`, `sort_order`, `created_at`.
- `camera_profiles`: cached ONVIF profile metadata (`token`, `name`, `codec`, `width`, `height`, `fps`, `rtsp_uri`).
- `ptz_presets`: `id`, `camera_id`, `onvif_token`, `name`, `hotkey` (`1`–`9`), `sort_order`.
- `ptz_tours`: `id`, `camera_id`, `name`, `steps_json` (`[{ preset_id, dwell_secs, speed }]`).
- `layouts`: `id`, `name`, `mode` (`single`, `grid_2x2`, `grid_3x3`, `focus_strip`), `slot_assignments_json`.
- `app_settings`: key-value store (`theme`, `snapshot_dir`, `recording_dir`, `close_to_tray`, `auto_update`, `default_talkback_mode`, `keybindings_json`).

#### Credential & Transport Security
- **Zero Plaintext Passwords:** Passwords are stored exclusively via `keyring::Entry::new("SeeSeeTV", &format!("camera:{}", camera.id))` backed by the **Windows Credential Manager**.
- **Loopback Authentication:** Any localhost HTTP/WebSocket endpoint (e.g., `fmp4_ws` for Profile G replay) binds strictly to `127.0.0.1:<ephemeral_port>` and requires a per-session 256-bit cryptographic bearer token passed to the frontend exclusively via Tauri IPC.
- **Tauri v2 Capabilities:** Minimal ACL grants in `src-tauri/capabilities/default.json`—no unrestricted shell/fs access exposed to WebView2; file exports write only to user-configured/dialog-approved directories.

---

## 6. Tauri IPC & Event Contract

### Selected Tauri Commands (`invoke` — Frontend -> Rust)

| Domain | Command | Purpose |
| :--- | :--- | :--- |
| **Discovery & Cameras** | `discover_onvif_cameras(timeout_ms)` | Broadcast WS-Discovery probe and return discovered LAN devices. |
| | `probe_camera_connection(input)` | Validate IP/ONVIF/RTSP + credentials, fetch capabilities & profiles. |
| | `save_camera(camera, password?)` / `delete_camera(id)` | Persist camera in SQLite and password in Windows Credential Manager. |
| **Streaming & Audio** | `stream_start(camera_id, profile_token, sdp_offer)` | Start RTSP supervisor (if needed) and return loopback WebRTC SDP answer. |
| | `stream_stop(camera_id)` | Detach UI viewer; stop RTSP session if no recording/consumer remains. |
| | `stream_switch_profile(camera_id, profile_token)` | Switch between Mainstream and Substream cleanly. |
| | `talkback_start(camera_id)` / `talkback_stop(camera_id)` | Open/close ONVIF RTSP audio backchannel session. |
| **PTZ & Imaging** | `ptz_move(camera_id, pan, tilt, zoom)` | Issue `ContinuousMove` with dead-man auto-stop renewal. |
| | `ptz_stop(camera_id)` | Immediately send ONVIF `Stop`. |
| | `ptz_goto_preset(camera_id, token)` / `ptz_save_preset(...)` | Trigger or manage ONVIF PTZ presets. |
| | `ptz_tour_start(camera_id, tour_id)` / `ptz_tour_stop(camera_id)` | Run or cancel automated preset patrol in Rust. |
| | `imaging_get(camera_id)` / `imaging_set(camera_id, patch)` | Read/update IR cut filter (night mode) and image sliders. |
| | `device_reboot(camera_id)` / `device_sync_time(camera_id)` | Trigger camera reboot or NTP/UTC clock sync. |
| **Capture & Profile G** | `capture_snapshot(camera_id)` | Save PNG/JPG to snapshot folder and return file path. |
| | `recording_start(camera_id)` / `recording_stop(camera_id)` | Start/stop zero-CPU MP4 clip recording. |
| | `replay_list_segments(camera_id, start_iso, end_iso)` | Query ONVIF Profile G SD card recordings for timeline UI. |
| | `replay_start(camera_id, start_iso, speed)` / `replay_seek(...)` | Start or seek Profile G RTSP replay over authenticated fMP4 WS. |
| **Desktop Shell** | `window_toggle_pip(enabled)` | Switch between standard workspace and Always-on-Top Mini-Player. |
| | `window_set_theme(theme)` | Sync native titlebar/tray styling (`dark` / `light` / `system`). |

### Tauri Events (Rust -> Frontend)

| Event Name | Payload Summary |
| :--- | :--- |
| `camera:status` | `{ camera_id, state, bitrate_kbps, fps, codec, resolution, error? }` |
| `camera:hevc_unsupported` | `{ camera_id, active_profile, suggested_h264_profile }` |
| `recording:tick` | `{ camera_id, active, elapsed_secs, bytes_written, file_path }` |
| `ptz:tour_state` | `{ camera_id, tour_id, active, current_preset_id }` |
| `tray:action` | `{ action: "mute_all" \| "snapshot_active" \| "toggle_pip" }` |

---

## 7. Build, Packaging & Distribution Pipeline

### Windows-First Installer (`x86_64-pc-windows-msvc`)
- **Build Command:** `npm run tauri build` compiles the Vite/Svelte 5 bundle, compiles the Rust binary in release mode (`lto = true`, `opt-level = "s"` or `3`, `strip = true`), and invokes Tauri's **NSIS bundler** to produce `SeeSeeTV_<version>_x64-setup.exe`.
- **WebView2 Bootstrapper:** Configured with `webviewInstallMode: { type: "downloadBootstrapper" }` (or evergreen offline installer option if an offline package is desired later) so Windows 10 systems without WebView2 install it seamlessly; Windows 11 includes WebView2 out of the box.
- **Code Signing:** Ready for Authenticode signing (`signCommand` in `tauri.conf.json`) to avoid Windows SmartScreen warnings on public releases.

### Optional GitHub Releases Auto-Updater
- Integrates `tauri-plugin-updater` with Ed25519 signature verification (`pubkey` embedded in `tauri.conf.json`).
- CI (GitHub Actions on `windows-latest`) builds the NSIS installer, signs the update bundle, and publishes `latest.json` alongside release artifacts.
- Users can toggle **Check for updates automatically** in Settings (with manual "Check Now" button), keeping offline/air-gapped deployments fully respected.

### Future Cross-Platform Readiness
- All Win32-specific APIs (`WM_NCHITTEST` Snap Layouts, Credential Manager backend details if customized) are isolated behind `#[cfg(target_os = "windows")]` inside `src-tauri/src/desktop/`.
- `onvif/`, `media/`, `storage/`, and `commands/` use portable crates (`tokio`, `retina`, `rusqlite`, `keyring`), enabling future macOS (`.dmg`) and Linux (`.AppImage`/`.deb`) targets with minimal shell glue.

---

## 8. Performance Targets & Technical Risks / Mitigations

### Performance Budgets (Single-Camera Reference)
- **Installer Size:** ~10–15 MB (NSIS `.exe`).
- **Idle Memory (Minimized to Tray):** <45 MB.
- **Active 1080p H.264 Stream Memory:** <110 MB total (Rust + WebView2 GPU process).
- **CPU Usage (1080p30 H.264 Live View):** <3% on modern x64 CPUs (hardware decode in WebView2, zero transcoding in Rust).
- **Glass-to-Glass Live Latency:** ~150–300 ms over LAN.

### Key Risks & Mitigations

| Risk | Mitigation |
| :--- | :--- |
| **Non-standard vendor ONVIF XML quirks** | Test against diverse SOAP profiles (Hikvision, Dahua, Reolink, Tapo, Axis); parse defensively with namespace-agnostic XML tag matching and clear diagnostic logs. |
| **WS-Security auth rejection from camera clock drift** | Query `GetSystemDateAndTime` first and apply clock-offset correction automatically when generating `UsernameToken` digests. |
| **PTZ camera keeps spinning if UI crashes/blurs** | Issue `Stop` on pointer/key release AND window blur, backed by a mandatory Rust dead-man timer (`2.5s`) that stops movement automatically. |
| **H.265-only camera profile on PC without HEVC codec** | Detect WebView2 HEVC capability at runtime; warn clearly and provide one-click fallback to an H.264 profile/substream. |
| **Corrupted MP4 if app exits mid-recording** | Buffer `moov`/index writing and intercept Tauri `ExitRequested` to gracefully finalize active MP4 files before terminating. |
