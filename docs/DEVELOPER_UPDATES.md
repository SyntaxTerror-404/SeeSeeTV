# Developer Updates

Engineering notes summarizing recent architectural refactors, bug fixes, and tooling changes for contributors working on SeeSeeTV.

## Frontend Architecture & Testing

- **Domain Store Split (`243a6c2`):** `AppStore` has been split into focused Svelte 5 rune store modules under `src/lib/stores/`:
  - `app.svelte.ts`
  - `captureTalkback.svelte.ts`
  - `playback.svelte.ts`
  - `ptzImaging.svelte.ts`
  - `settings.svelte.ts`
  Add new state or actions to the matching domain store rather than expanding a monolith.
- **Native Node Unit Tests (`250be80`):** Added `npm test` (`node --test tests/*.test.ts`) covering keybindings (`tests/keybindings.test.ts`), microphone PCM handling (`tests/microphone.test.ts`), and playback timeline math (`tests/playbackTime.test.ts`) with no extra test-runner dependency.

## ONVIF & Profile G Hardening

- **Profile G Service Resolution (`65a49e4`):** Stopped falling back to `device_service` when resolving Profile G replay/search endpoints.
- **FindRecordings Scope (`bd42262`):** Sends an empty `<Scope/>` element in `FindRecordings` SOAP requests for camera compatibility.
- **SOAP Fault Reporting (`c7722a7`):** Includes SOAP fault codes when a camera omits fault reason text.
- **Security & Edge Cases (`1477ed1`):** Fixed WS-Security nonce reuse, midnight replay boundary panics, capability caching, and WS-Discovery deduplication.

## Media, Replay & Lifecycle Reliability

- **RTSP Replay & Depacketizer (`8b728d9`):** Added SSRF validation for replay URIs, fixed relative control URI resolution, `PLAY` status handling, pause/speed controls, and RTP depacketizer edge cases.
- **Backchannel Talkback (`6c5a796`):** Switched backchannel audio transport to raw binary IPC and ensured dead talkback sessions are surfaced to the UI.
- **Capture & Snapshots (`446d39a`):** Added HTTP Digest SHA-256 support, tightened snapshot bounds and client reuse, and improved MP4 recorder safety.
- **RTSP & Audio Pipeline (`323de92`):** Hardened RTSP timeouts, backoff reset logic, HEVC fallback alerts, AAC downmix, and broadcast bus cleanup.
- **Teardown & Updates (`3c691db`):** Camera deletion now cleans up all associated media/ONVIF subsystems, and auto-updates finish downloading before app shutdown.

## UI & Media Component Fixes

- **AudioWorklet & Media UI (`00beb1f`):** Updated CSP for AudioWorklet support, fixed `MicLevelMonitor` cleanup leaks, resolved fMP4 auto-unpause, and removed duplicate imaging CSS filters.
- **Interaction & Safety (`8821306`):** Fixed PTZ stop on blur/PTT release, RTSP credential persistence, `Escape` state reset, recording HUD accuracy, and capture error reporting.

## Build & Release Tooling

- **Release Packaging (`47d5be2`, `c97ab6e`):** Configured LTO/stripped release builds in `src-tauri/Cargo.toml`, NSIS packaging and strict CSP in `src-tauri/tauri.conf.json`, Authenticode hook (`scripts/sign-windows.ps1`), Ed25519 auto-updater configuration, and release instructions in `DevOps/BUILD_AND_INSTALLER.md`.

## Verification Commands

Run these checks before opening a PR or cutting a release:

```powershell
npm run check
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```
