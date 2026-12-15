# Changelog

All notable changes to SeeSeeTV are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.0] - 2026-12-15

### Added
- **UI & Craft:** Monochromatic Noir desktop shell with Dark and Light themes, WCAG 2.2 AA contrast hardening, modal focus traps, and accessible touch targets.
- **Tauri v2 Core & Storage:** Least-privilege Tauri v2 backend, typed IPC bridge, SQLite migrations (`rusqlite`), camera repository, and Windows Credential Manager (`keyring`) password storage.
- **ONVIF Onboarding:** WS-Discovery multicast LAN scan, WS-Security authentication, capability probe, and manual IP/RTSP setup.
- **Pure-Rust Live Media Pipeline:** RTSP ingest (`retina`), broadcast fan-out bus, per-camera supervisor actors, loopback WebRTC bridge (`str0m`), and HEVC capability probe with inline H.264 fallback banner.
- **Multi-Camera Viewing:** `1×1`, `2×2`, `3×3`, and `Focus + Strip` layouts, smart Mainstream/Substream profile switching, `1×–8×` digital zoom and pan, sidebar camera reordering, and stream resync.
- **PTZ & Patrols:** ONVIF PTZ controller (`ContinuousMove`) with 2.5s dead-man stop timer, presets (`SetPreset`/`GotoPreset`/`RemovePreset`), and patrol tours persisted in SQLite.
- **Imaging & Device Management:** ONVIF Imaging and Device Management SOAP services, debounced imaging sliders, IR night mode, device info display, UTC clock sync, and confirmed camera reboot.
- **Audio & Two-Way Talkback:** Live WebRTC audio playback, ONVIF backchannel talkback (push-to-talk and toggle), microphone selector, and per-camera volume/mute persistence.
- **Snapshots & Recording:** Instant ONVIF/frame PNG/JPG snapshots and zero-CPU `.mp4` clip recorder with `moov` atom finalization on `ExitRequested`.
- **Profile G SD-Card Playback:** ONVIF Profile G recording search/replay, authenticated loopback fMP4 WebSocket, MSE player, and date/timeline scrubber.
- **Windows Desktop Integration:** Custom frameless Windows 11 `WM_NCHITTEST` chrome with Snap Layouts, System Tray, Always-on-Top Mini-Player (PiP), and locked-down WebView2 shell.
- **Settings & Customization:** Persistent capture filename templates, close-to-tray behavior, auto-update toggle, and customizable keyboard shortcuts.
- **Release & Testing Tooling:** LTO/stripped NSIS installer configuration, Authenticode signing script (`scripts/sign-windows.ps1`), strict CSP, Ed25519 updater support, and native Node unit tests (`tests/*.test.ts`).

### Changed
- Split `AppStore` into focused domain store modules (`src/lib/stores/app.svelte.ts`, `captureTalkback.svelte.ts`, `playback.svelte.ts`, `ptzImaging.svelte.ts`, `settings.svelte.ts`).

### Fixed
- **ONVIF & Profile G:** Fixed WS-Security nonce reuse, midnight replay boundary panic, capability caching, and discovery deduplication; stopped falling back to `device_service` for Profile G playback; sent empty `<Scope/>` in `FindRecordings` SOAP requests; included SOAP fault codes when reason text is empty.
- **Media & Streams:** Fixed RTSP timeouts, exponential-backoff reset, HEVC alert handling, AAC downmix, and broadcast bus cleanup.
- **Capture & Snapshots:** Fixed HTTP Digest SHA-256 authentication, snapshot bounds and HTTP client reuse, and MP4 recorder safety.
- **Replay & Backchannel:** Added RTSP replay SSRF validation, fixed relative control URI resolution, `PLAY` status handling, pause/speed controls, and depacketizer edge cases; reported dead talkback sessions and switched backchannel audio to raw binary IPC.
- **Lifecycle & Shutdown:** Cleaned up all camera subsystems on camera deletion and completed update downloads before shutdown.
- **UI & Media Components:** Fixed AudioWorklet CSP, `MicLevelMonitor` resource leak, fMP4 auto-unpause, double imaging CSS filter, PTZ blur/PTT handling, RTSP credential saving, Escape reset, recording HUD state, and capture error surfacing.
