### Must fix

1. **Releasing a PTZ key while holding Shift, Ctrl, or Alt leaves the camera moving forever** ([App.svelte](file:///d:/Development/SeeSeeTV/src/App.svelte#L169-L189), [keybindings.ts](file:///d:/Development/SeeSeeTV/src/lib/keybindings.ts#L121-L134))
   - **What this is:** Keyboard handlers that move a PTZ camera while a key is held and stop it on key release.
   - **Problem:** On `keyup`, `ptzKeyId` checks exact modifier keys. If you hold `W`, press `Shift`, and release `W`, `matchesBinding` returns `false`, `'up'` stays in `heldPtzKeys`, and the 1.2-second keepalive timer keeps resetting Rust's 2.5-second dead-man stop forever.
   - **Fix:** Match `keyup` by key code (`e.code`) or released modifier, the same way `talk` already does right above it ([App.svelte](file:///d:/Development/SeeSeeTV/src/App.svelte#L171-L181)).
   - **If we skip it:** The physical camera motor drives into its hard stop and stays stuck until you tap the key again or unfocus the window.

2. **Arrow keys in Playback scrub the timeline and move the physical camera at the same time** ([ProfileGDrawer.svelte](file:///d:/Development/SeeSeeTV/src/lib/components/playback/ProfileGDrawer.svelte#L39-L47), [App.svelte](file:///d:/Development/SeeSeeTV/src/App.svelte#L152-L165))
   - **What this is:** Keyboard navigation for the SD-card playback scrubber and global PTZ hotkeys.
   - **Problem:** `onScrubKeydown` does not call `e.stopPropagation()`, and global `handleKeydown` never checks `app.mode === 'live'` before running `1`–`9` presets or `W/A/S/D`/Arrow PTZ moves. Pressing Left/Right on the playback bar moves the live camera in the background.
   - **Fix:** Add `e.stopPropagation()` in `onScrubKeydown`, and guard PTZ and preset hotkeys in `App.svelte` behind `if (app.mode !== 'live') return;`.
   - **If we skip it:** Users reviewing old footage accidentally aim their security cameras away from what they are monitoring.

3. **Double-starting a recording desyncs the UI and can permanently lock out recording** ([recorder.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/recorder.rs#L105-L157), [captureTalkback.svelte.ts](file:///d:/Development/SeeSeeTV/src/lib/stores/captureTalkback.svelte.ts#L255-L290))
   - **What this is:** Starts an MP4 recording task per camera and tracks active recordings in a map.
   - **Problem:** `start_with_bus` drops the `active` lock before creating the file and spawning the task, and inserts into the map *after* `tokio::spawn`. Two quick `Ctrl+R` presses let both start (the first exits and sends `active: false`, turning the UI button off while the second writes to disk indefinitely), and a fast failure (like H.265) can run `remove` before `insert`, leaving a dead entry that blocks all future recordings.
   - **Fix:** Hold the map lock across check-and-insert (or reserve a slot before spawning) so the task cannot outrace insertion, and ignore repeat clicks in `toggleRecord()` while a start/stop call is in flight.
   - **If we skip it:** The UI can show recording as off while silently filling the disk, or refuse to record a camera until restart.

4. **Stopping a background recording leaves the RTSP stream running forever** ([capture.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/commands/capture.rs#L58-L63), [supervisor.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/supervisor.rs#L254-L281))
   - **What this is:** Keeps a camera's RTSP (Real-Time Streaming Protocol) feed alive if you close its video tile while recording.
   - **Problem:** `recording_start` can spawn an RTSP supervisor with no viewer (for example, pressing `Ctrl+R` in Playback mode, or closing to tray while recording). When `recording_stop` finishes (or the recorder stops on error), nothing stops that orphaned supervisor.
   - **Fix:** Add a `MediaManager::stop_if_unused(app, camera_id)` helper that stops the supervisor when no WebRTC peer is attached, and call it from `recording_stop` and on recorder exit.
   - **If we skip it:** Stopped cameras keep pulling full HD video over the network in the background until app exit.

5. **ONVIF probe trusts camera-supplied URLs without host checks (SSRF & credential leak)** ([onvif/mod.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/onvif/mod.rs#L643-L686), [device.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/onvif/device.rs#L235-L290))
   - **What this is:** Reads service endpoints (`media_xaddr`, `ptz_xaddr`, `imaging_xaddr`, `replay_xaddr`, `search_xaddr`) and RTSP stream URLs returned by a camera during setup.
   - **Problem:** Snapshot and replay code carefully check that camera-returned URLs point back to the camera's own host (`validate_camera_host_url`) to stop SSRF (Server-Side Request Forgery — tricking the app into calling other machines). `probe_camera` skips this check and immediately sends the user's ONVIF username and password digest to whatever host `GetServices` returns.
   - **Fix:** Validate every `XAddr` from `GetServices`/`GetCapabilities` and every `rtsp_uri` from `GetStreamUri` against the probed camera's host before calling or saving them.
   - **If we skip it:** A hostile or compromised LAN device can redirect SeeSeeTV's authenticated HTTP/RTSP requests to other local services or steal WS-Security digests.

6. **RTSP replay sends stale Digest auth and drops Digest when Basic appears second** ([fmp4_ws.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/fmp4_ws.rs#L684-L687), [fmp4_ws.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/fmp4_ws.rs#L737-L777), [snapshot.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/snapshot.rs#L135-L153))
   - **What this is:** HTTP/RTSP Digest authentication for SD-card playback and ONVIF snapshots.
   - **Problem:** `RtspTcpConn` caches one baked `Authorization` header from `DESCRIBE` and reuses it on `SETUP`, `PLAY`, `PAUSE`, and `TEARDOWN`, which fails 401 on strict cameras because the method and URI changed. Also, both `fmp4_ws.rs` (single-value `HashMap`) and `snapshot.rs` (`.get(WWW_AUTHENTICATE)`) keep only one `WWW-Authenticate` header, so a camera offering both `Digest` and `Basic` can fall back to sending plaintext Basic passwords over HTTP.
   - **Fix:** Store the parsed `DigestChallenge` (or Basic flag) on `RtspTcpConn` and build a fresh Digest header for each `(method, uri)`. Collect all `WWW-Authenticate` headers in both files and prefer `Digest` over `Basic`.
   - **If we skip it:** Playback fails with 401 on strict cameras, and snapshot requests send plaintext passwords on LAN cameras that advertise both Basic and Digest.

7. **RTSP replay ignores RTP padding bytes and corrupts padded H.264 frames** ([fmp4_ws.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/fmp4_ws.rs#L1164-L1180))
   - **What this is:** Parses RTP (Real-time Transport Protocol) packet headers carrying H.264 video during SD-card playback.
   - **Problem:** It strips CSRC and header-extension bytes but never checks the RTP padding flag (`payload[0] & 0x20`). When a camera sets that bit, trailing padding bytes and the padding-length byte are fed straight into the H.264 decoder.
   - **Fix:** When `(payload[0] & 0x20) != 0`, read the last byte as `pad_len`, check `pad_len > 0 && hdr_len + pad_len <= payload.len()`, and slice up to `payload.len() - pad_len`.
   - **If we skip it:** Cameras that pad RTP packets produce visual glitches or black-screen MSE (Media Source Extensions) decode failures in Playback.

8. **Editing a camera leaves stale ONVIF caches in memory** ([cameras.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/commands/cameras.rs#L125-L130), [onvif/mod.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/onvif/mod.rs#L93-L97))
   - **What this is:** Saves or updates a camera record and credentials in SQLite and Windows Credential Manager.
   - **Problem:** `delete_camera` clears `OnvifClientContext` caches (`clock_offsets`, `video_source_tokens`, `imaging_cache`), but `save_camera` does not. Updating a camera's IP, port, or device reuses the old device's cached clock offset, video source token, and imaging ranges.
   - **Fix:** Call `state.onvif.evict_camera_cache(&saved.id).await` inside `save_camera`.
   - **If we skip it:** ONVIF auth, PTZ, and imaging fail on updated cameras until the app is restarted.

9. **PTZ move vs. stop network race can leave the camera moving after release** ([ptz.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/onvif/ptz.rs#L365-L458))
   - **What this is:** Sends ONVIF `ContinuousMove` and `Stop` SOAP calls and arms a 2.5-second dead-man stop timer.
   - **Problem:** `move_continuous` awaits the HTTP call *before* recording its `move_generation`. If the user releases the button while `ContinuousMove` is still in flight, `stop()` runs first, and then `move_continuous` finishes, sets `moving = true`, and arms a 2.5-second timer while the camera keeps moving.
   - **Fix:** Increment and capture `move_generation` *before* awaiting `continuous_move`. When `continuous_move` returns, if `move_generation` has already changed, immediately call `self.transport.stop(camera_id).await` instead of setting `moving = true`.
   - **If we skip it:** Quick D-pad taps on slower Wi-Fi cameras overshoot for 2.5 seconds after you let go.

10. **Hiding to tray desyncs PTZ patrol UI and breaks active Playback on restore** ([tray.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/desktop/tray.rs#L35-L45), [ptz.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/onvif/ptz.rs#L594-L621), [app.svelte.ts](file:///d:/Development/SeeSeeTV/src/lib/stores/app.svelte.ts#L390-L396))
    - **What this is:** Cleans up background work and unmounts views when the window hides to the Windows system tray.
    - **Problem:** `tray.rs` calls `state.ptz.shutdown_all().await`, which aborts all patrol tours without emitting `ptz:tour_state` (`active: false`); on restore, the Inspector stays stuck on `"Running"` and clicking stop is a no-op. Also, unmounting `VideoGrid` closes the one-shot replay WebSocket server, but `app.playbackSession` still points to the dead port, so restoring from tray in Playback mode immediately errors out.
    - **Fix:** Clear `patrolStateByCamera` and call `this.stopPlaybackSession()` when `window:tray_state` reports `hidden: true` (and emit `active: false` in `stop_tour` even when no tour is running).
    - **If we skip it:** Users who use Close-to-Tray get a permanently stuck Patrol button and broken Playback screens after reopening the window.

11. **ONVIF Profile G search asks for `MinResults = 0` once, returning empty timelines on slower cameras** ([onvif/mod.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/onvif/mod.rs#L451-L478), [replay.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/onvif/replay.rs#L148-L159))
    - **What this is:** Queries an ONVIF Profile G camera for SD-card recordings on a selected day.
    - **Problem:** It calls `GetRecordingSearchResults` once with `MinResults = 0`, ignores `SearchState` (`Searching` vs `Completed`), and immediately ends the search. Per the ONVIF spec, `MinResults = 0` lets a camera reply right away with zero results while still scanning its SD card.
    - **Fix:** Pass `min_results = 1` (or poll up to 3 times while `SearchState` is `Searching`) before calling `EndSearch`.
    - **If we skip it:** Cameras with slower SD-card indexing show `"No recordings on selected date"` even when footage exists.

12. **Media2-only ONVIF cameras fail setup because Media1 SOAP calls are sent to Media2 URLs** ([device.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/onvif/device.rs#L42-L46), [onvif/mod.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/onvif/mod.rs#L647-L662))
    - **What this is:** Picks the ONVIF Media service URL from `GetServices` during camera probing.
    - **Problem:** `preferred_media_xaddr()` falls back to `media2_xaddr` (`ver20/media/wsdl`), but `probe_camera` only sends Media1 (`ver10/media/wsdl` / `trt:`) `GetProfiles` and `GetStreamUri` requests, which have a different schema and SOAP action in Media2 (`tr2:`).
    - **Fix:** Send `tr2:GetProfiles` and `tr2:GetStreamUri` (`<tr2:Protocol>RTSP</tr2:Protocol>`) when using `media2_xaddr`, or return a clear error instead of sending incompatible Media1 SOAP to it.
    - **If we skip it:** Newer Profile T / Media2-only cameras fail with a SOAP fault and cannot be added via ONVIF.

13. **Failed WebRTC connection stays cached in `activePeers` and causes black tiles on layout change** ([webrtc.ts](file:///d:/Development/SeeSeeTV/src/lib/media/webrtc.ts#L112-L148))
    - **What this is:** Shares one `RTCPeerConnection` per camera across layout switches and PiP (Picture-in-Picture).
    - **Problem:** When `connectSharedPeer` catches an error (for example, `streamStart` fails), it calls `onError` but leaves the failed `entry` in `activePeers` with `closed = false`. Switching layouts or entering PiP reuses that dead entry before the microtask teardown runs and never reconnects.
    - **Fix:** Call `closePeerEntry(cameraId, entry)` inside the `catch` block of `connectSharedPeer` after `onError(err)`.
    - **If we skip it:** After a failed connection, changing grid layouts or opening PiP shows a stuck black screen instead of retrying.

14. **Rapid date switches in Playback can overwrite the chosen date with an older response** ([playback.svelte.ts](file:///d:/Development/SeeSeeTV/src/lib/stores/playback.svelte.ts#L74-L107))
    - **What this is:** Fetches SD-card recording segments when the user picks a date.
    - **Problem:** `loadPlaybackSegments` only checks whether the active camera and mode still match after `await`, not whether the requested date is still the latest request. If an older request finishes second, it overwrites the newer date's segments and restarts playback on the wrong day.
    - **Fix:** Add an incrementing `loadNonce` counter on `PlaybackStore` and return early if `nonce !== this.loadNonce` after each `await`.
    - **If we skip it:** Clicking through dates quickly displays the wrong day's recordings under the new date picker value.

15. **Clicking HD/SD on a single-profile camera fakes "SD / 480p" in live mode** ([app.svelte.ts](file:///d:/Development/SeeSeeTV/src/lib/stores/app.svelte.ts#L672-L691))
    - **What this is:** Toggles between mainstream (`HD`) and substream (`SD`) profiles on a camera.
    - **Problem:** When a real camera has no `substreamProfileToken` (such as any direct RTSP camera), `toggleQuality` skips the Tauri `if` branch and falls through into the browser-mock code, flipping the label to `SD` and overwriting `cam.resolution` with `"480p"` even though the stream did not change.
    - **Fix:** Return early when `this.runningInTauri` is true and `!cam.substreamProfileToken` (and hide or disable the HD/SD toggle for single-profile cameras).
    - **If we skip it:** Direct-RTSP and single-stream cameras show fake `SD` / `480p` telemetry when clicked.

16. **AAC-to-PCMU live audio drops fractional samples every frame and drifts out of sync** ([audio_codec.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/audio_codec.rs#L76-L95), [webrtc_bridge.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/webrtc_bridge.rs#L320-L331))
    - **What this is:** Transcodes camera AAC audio (often 48 kHz or 44.1 kHz) into 8 kHz G.711 u-law for browser WebRTC playback.
    - **Problem:** `resample_mono_i16` computes `out_len = (input.len() * 8000) / from_rate` with integer division on each 1024-sample AAC frame (`170.67 -> 170` at 48 kHz, `185.76 -> 185` at 44.1 kHz), dropping ~0.4% of samples (~1.4 seconds of drift every 6 minutes) and emitting tiny 10-byte / 25-byte tail RTP packets on every frame.
    - **Fix:** Keep a fractional phase accumulator and a 160-byte output remainder buffer on `AacToPcmuTranscoder` so resampling is continuous across frames and emits exact 160-byte (20 ms) RTP packets.
    - **If we skip it:** Cameras with 44.1/48 kHz AAC audio click subtly and drift noticeably behind live video during long viewing sessions.

17. **Keyring write failure leaves an orphaned passwordless camera in SQLite** ([cameras.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/commands/cameras.rs#L104-L109))
    - **What this is:** Persists a camera record to SQLite and its password to Windows Credential Manager.
    - **Problem:** `save_camera_with_stores` commits the camera row to SQLite *before* calling `credentials.set_password`. If the credential store rejects the write (for example, Windows Credential Manager locked or password over its 2,560-byte limit), the command returns an error while leaving a broken camera saved in the database.
    - **Fix:** Write the password to `credentials` first (or delete the newly inserted DB row if `set_password` fails).
    - **If we skip it:** Retrying after a credential store error leaves duplicate broken cameras in the camera list.

18. **Imaging "Reset Defaults" resets to the camera's last saved values instead of defaults** ([onvif/mod.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/onvif/mod.rs#L251-L375))
    - **What this is:** Loads ONVIF imaging settings and handles the "Reset Defaults" button in the Inspector.
    - **Problem:** `ensure_imaging_cached` saves whatever settings the camera *currently* had when first read as `cached.defaults`. If you set brightness to 100, restart SeeSeeTV, and click "Reset Defaults", it resets brightness to 100 (whereas clicking Reset before reading resets to 50).
    - **Fix:** Reset to `ImagingSettingsDto::default()` (50 / Auto) consistently and read back the camera's actual settings afterward (like `set_imaging` does), removing the misleading `defaults` field from `CachedImaging`.
    - **If we skip it:** "Reset Defaults" does nothing after an app restart, leaving misadjusted brightness/contrast/IR settings stuck.

19. **Settings accepts `/path` storage paths that always fail on Windows** ([SettingsModal.svelte](file:///d:/Development/SeeSeeTV/src/lib/components/modals/SettingsModal.svelte#L26-L29), [paths.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/paths.rs#L88-L92))
    - **What this is:** Client-side validation for custom snapshot and recording folders.
    - **Problem:** `isValidAbsoluteOrEmpty` accepts strings starting with `/` (like `/captures`), saving them to SQLite, but Windows Rust treats `/captures` as relative (`Path::is_absolute() == false`) and rejects every snapshot and recording with a validation error.
    - **Fix:** On Windows, require a drive letter (`^[A-Za-z]:[\\/]`) or UNC share (`^\\\\[^\\]+\\[^\\]+`), and reject `..` segments in `SettingsModal.svelte` so the UI matches `paths.rs`.
    - **If we skip it:** Users can save an invalid folder in Settings with no warning, then see every snapshot and recording fail later.

20. **PTZ patrol tour silently retries forever when the camera is unreachable** ([ptz.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/onvif/ptz.rs#L514-L533))
    - **What this is:** Background loop that cycles a PTZ camera through saved presets.
    - **Problem:** Inside the tour loop, `if transport.goto_preset(...).await.is_ok()` ignores every error. If the camera is offline or rejects credentials, `start_tour` still returns `Ok(())`, no error or state event reaches the UI, and the task keeps hitting the camera forever.
    - **Fix:** Stop the tour and emit `active: false` on `AppError::Auth` or after consecutive failures (e.g., 3 in a row), and surface an error event or fail fast on the first step.
    - **If we skip it:** Clicking Patrol on an offline camera gives zero feedback while leaking a background polling loop.

21. **Unplugging a saved microphone breaks talkback instead of falling back to the default mic** ([microphone.ts](file:///d:/Development/SeeSeeTV/src/lib/media/microphone.ts#L66-L76), [microphone.ts](file:///d:/Development/SeeSeeTV/src/lib/media/microphone.ts#L191-L193))
    - **What this is:** Requests microphone access for two-way talkback and the Settings level meter.
    - **Problem:** Both `MicCapture.start` and `MicLevelMonitor.start` pass `deviceId: { exact: deviceId }`. If a previously chosen USB headset is unplugged before opening Settings, `getUserMedia` throws `OverconstrainedError` and talkback fails completely.
    - **Fix:** Use `deviceId: { ideal: deviceId }` so WebView2 prefers the saved mic and falls back to the system default if unplugged.
    - **If we skip it:** Users who unplug a headset cannot use talkback until they open Settings and re-pick a microphone.

22. **Backchannel talkback can leave a dead session stuck in the map** ([backchannel.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/backchannel.rs#L130-L156))
    - **What this is:** Spawns the RTSP audio backchannel sender task and tracks it in `BackchannelManager::sessions`.
    - **Problem:** `run_backchannel_loop` is spawned *before* `self.sessions.lock().await.insert(...)`. If the RTSP connection closes immediately, the task's cleanup `remove` runs before `insert`, leaving a dead entry in `sessions` until the first audio packet fails.
    - **Fix:** Hold the `sessions` lock across `spawn` and `insert` (same pattern as finding #3).
    - **If we skip it:** Talkback reports success and then abruptly errors on the first microphone chunk after an immediate camera disconnect.

23. **Failed PiP toggle still switches the UI into Mini-Player mode** ([app.svelte.ts](file:///d:/Development/SeeSeeTV/src/lib/stores/app.svelte.ts#L625-L645))
    - **What this is:** Toggles always-on-top Picture-in-Picture mode via Rust `window_toggle_pip`.
    - **Problem:** In `togglePip`, the `catch` block sets `this.pipOpen = next` even though the native window resize failed. The full-size window renders the minimal PiP overlay while Rust still thinks PiP is off.
    - **Fix:** Leave `this.pipOpen` unchanged in `catch` (and surface the error if needed).
    - **If we skip it:** A transient Win32 window error leaves the UI and native window state out of sync.

24. **Custom `Ctrl+`/`Alt+` PTZ shortcuts never fire, and Shift+`=` (`+`) cannot zoom in** ([App.svelte](file:///d:/Development/SeeSeeTV/src/App.svelte#L152-L165), [keybindings.ts](file:///d:/Development/SeeSeeTV/src/lib/keybindings.ts#L121-L134))
    - **What this is:** Matches user-configured keyboard shortcuts for PTZ and zoom.
    - **Problem:** Settings lets users bind PTZ/zoom to `Ctrl+` or `Alt+` combos, but `App.svelte:L152` exits early on `if (e.ctrlKey || e.metaKey || e.altKey) return;` before calling `ptzKeyId(e)`. Also, `matchesBinding` rejects `Shift` when matching `Equal`, so pressing `+` (`Shift + =`) on the main keyboard never triggers `zoomIn`.
    - **Fix:** Check `ptzKeyId(e)` *before* the `e.ctrlKey || e.metaKey || e.altKey` bailout, and allow `e.shiftKey` on the `Equal`/`+` and `Minus`/`_` fallback lines in `matchesBinding`.
    - **If we skip it:** Rebinding PTZ keys with modifiers silently breaks them, and pressing `+` does not zoom.

25. **Double-clicking an OSD button on a video tile toggles the entire grid layout** ([VideoTile.svelte](file:///d:/Development/SeeSeeTV/src/lib/components/stage/VideoTile.svelte#L354), [VideoTile.svelte](file:///d:/Development/SeeSeeTV/src/lib/components/stage/VideoTile.svelte#L380-L410))
    - **What this is:** Double-clicking a tile in `2×2`/`3×3` zooms it into `1×1` focus view.
    - **Problem:** Buttons inside the tile (HD/SD pill, zoom reset badge, Switch to H.264, Reconnect) stop `click` propagation, not `dblclick`. Rapidly clicking any button bubbles `dblclick` to the tile container and switches layouts.
    - **Fix:** Ignore `ondblclick` when `(e.target as HTMLElement | null)?.closest('button')` is non-null.
    - **If we skip it:** Clicking HD/SD or Reconnect twice abruptly jumps out of multi-camera grid view.

---

### Should fix

26. **High-risk ONVIF onboarding, RTSP ingest, and layout profile-selection logic have no tests** ([onvif/mod.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/onvif/mod.rs), [rtsp_client.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/rtsp_client.rs), [fmp4_ws.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/fmp4_ws.rs), [app.svelte.ts](file:///d:/Development/SeeSeeTV/src/lib/stores/app.svelte.ts))
    - **What this is:** Core camera connection, RTSP error classification, replay Digest retry/RTP parsing, and `HD`/`SD` profile selection.
    - **Problem:** None of these modules have unit tests for their failure branches (`build_xaddr_from_target`, `classify_retina_error`, RTSP 401 Digest retry, RTP padding stripping, `resolveTargetProfileToken`, or `visibleCameras`). That is why bugs #5, #6, #7, and #15 slipped through with 107 passing tests.
    - **Fix:** Add focused unit tests for `build_xaddr_from_target` + host validation, `RtspTcpConn` 401 retry + RTP padding, and `resolveTargetProfileToken`.
    - **If we skip it:** Regressions in camera onboarding, auth, and stream switching will only be caught manually on physical hardware.

27. **Dead HEVC probe plumbing runs on every launch and its result is ignored** ([hevcProbe.ts](file:///d:/Development/SeeSeeTV/src/lib/media/hevcProbe.ts), [stream.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/commands/stream.rs#L46-L52), [state.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/state.rs#L13), [supervisor.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/supervisor.rs#L345))
    - **What this is:** Probes WebView2 for H.265 decoding on startup and sends the boolean to Rust.
    - **Problem:** Because `evaluate_hevc_compatibility` intentionally warns on all H.265 streams (per its `shortcut:` comment), `_host_hevc_supported` is never read in Rust, and `app.hevcSupported` is never read in Svelte. Over 115 lines across 6 files do async work at startup for nothing.
    - **Fix:** Delete `hevcProbe.ts`, `setHostHevcSupport`, `set_host_hevc_support`, `AppState::host_hevc_supported`, and the unused parameter until H.265 WebRTC packetization actually exists.
    - **If we skip it:** Every app startup awaits an unused media probe and carries dead IPC and state plumbing.

28. **`AppStore` has ~125 lines of pass-through getter and method wrappers** ([app.svelte.ts](file:///d:/Development/SeeSeeTV/src/lib/stores/app.svelte.ts#L207-L335))
    - **What this is:** Forwards every property and method of `settingsStore`, `captureTalkbackStore`, `ptzImagingStore`, and `playbackStore` one by one.
    - **Problem:** Every time a field or action is added to a sub-store, it must be duplicated in `AppStore` too, adding ~125 lines of zero-logic forwarding.
    - **Fix:** Expose `app.settings`, `app.capture`, `app.ptz`, and `app.playback` directly and delete the pass-through wrappers.
    - **If we skip it:** Every UI feature change touches two files for no benefit.

29. **Production desktop binary bundles ~320 lines of browser-only mock cameras and fake canvas rooms** ([mockData.ts](file:///d:/Development/SeeSeeTV/src/lib/stores/mockData.ts), [VideoTile.svelte](file:///d:/Development/SeeSeeTV/src/lib/components/stage/VideoTile.svelte#L163-L294))
    - **What this is:** Fake camera records and a 130-line HTML Canvas renderer drawing a mock living room, porch, and garage for `npm run dev` outside Tauri.
    - **Problem:** `isTauri()` is a runtime check, so Vite cannot tree-shake `mockData.ts`, `drawScene()`, or the mock branches in all four stores out of the shipped Windows installer.
    - **Fix:** Guard mock branches with `import.meta.env.DEV && !isTauri()` (or remove the browser mock mode if no longer needed) so production builds drop all of it.
    - **If we skip it:** Every change to camera types, PTZ, or playback must also keep dead mock code compiling, and users ship dead code in the binary.

30. **`fmp4_ws.rs` (1,502 lines) mixes four unrelated jobs in one file** ([fmp4_ws.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/fmp4_ws.rs))
    - **What this is:** Handles ONVIF Profile G SD-card replay from camera RTSP to browser MSE.
    - **Problem:** One file contains the loopback WebSocket auth server, a custom RTSP-over-TCP client + SDP parser, an H.264 RTP depacketizer, and the seek/pause/speed state machine. It is hard to navigate or unit-test the RTSP client separately.
    - **Fix:** Split the RTSP client + H.264 RTP depacketizer into `media/rtsp_replay.rs`, leaving `fmp4_ws.rs` focused on the WebSocket server and session manager.
    - **If we skip it:** Fixing replay bugs (like #6 and #7) requires wading through 1,500 lines of mixed networking, protocol parsing, and muxing code.

31. **The same 5-service shutdown sequence is copy-pasted in three places** ([lib.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/lib.rs#L134-L176), [window.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/commands/window.rs#L205-L216))
    - **What this is:** Restores PiP and shuts down recorder, replay, backchannel, PTZ, and media before exit or auto-update install.
    - **Problem:** `ExitRequested`, `Exit`, and `updater_install` all duplicate the exact same 5-line async teardown and PiP restore. Adding a new background service means updating three places or leaking resources on exit.
    - **Fix:** Add one `AppState::shutdown_all(&self, app: &AppHandle)` method and call it from all three places.
    - **If we skip it:** Future cleanup fixes will drift between normal exit, forced exit, and updater restart.

32. **RTSP auth-error detection and H.264/H.265 codec detection are duplicated across three files** ([rtsp_client.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/rtsp_client.rs#L43-L65), [backchannel.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/backchannel.rs#L88-L96), [onvif/mod.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/onvif/mod.rs#L547-L590))
    - **What this is:** Checks Retina RTSP errors for 401/403 auth failures and maps RFC 6381 codec strings (`avc1`/`hvc1`) to codec names.
    - **Problem:** Three files repeat the same string checks with slight differences (`rtsp_client.rs` checks `"authentication"`, while `backchannel.rs` and `onvif/mod.rs` do not).
    - **Fix:** Share `is_rtsp_auth_error(msg: &str) -> bool` and `VideoCodec::from_rfc6381(rfc: &str)` in `media/bus.rs` and reuse them everywhere.
    - **If we skip it:** Auth failures from cameras using `"authentication failed"` messages are misclassified as generic errors during probe and talkback.

33. **WS-Discovery blocks sequentially for 120 ms per network interface** ([discovery.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/onvif/discovery.rs#L169-L189))
    - **What this is:** Sends UDP multicast probes on all IPv4 adapters and collects camera replies.
    - **Problem:** It loops over every socket with a blocking 120 ms `recv_from` timeout. On a Windows PC with 6–8 interfaces (Wi-Fi, Ethernet, WSL, Hyper-V, VPN), each loop spends ~800 ms stalled on silent virtual adapters instead of reading replies immediately.
    - **Fix:** Use `tokio::net::UdpSocket` (or non-blocking sockets with a single short poll loop) so replies on any interface are read immediately.
    - **If we skip it:** Camera discovery feels sluggish and can miss replies near the end of the 2.5-second scan window on machines with virtual NICs.

34. **Unused getters, fields, functions, and window permissions add dead surface area** ([captureTalkback.svelte.ts](file:///d:/Development/SeeSeeTV/src/lib/stores/captureTalkback.svelte.ts#L95-L110), [app.svelte.ts](file:///d:/Development/SeeSeeTV/src/lib/stores/app.svelte.ts#L249-L250), [models.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/models.rs#L112), [replay.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/onvif/replay.rs#L78-L80), [default.json](file:///d:/Development/SeeSeeTV/src-tauri/capabilities/default.json#L13))
    - **What this is:** Leftover getters (`recording`, `recordingSeconds`), an unread input field (`ProbeCameraInput.transport`), a test-only `pub fn parse_date_window_utc`, and an unused Tauri permission (`core:window:allow-set-fullscreen`).
    - **Problem:** None of these are used by production code (`fullscreen` goes through the Rust `window_set_fullscreen_state` command; `probe_camera` never reads `input.transport`).
    - **Fix:** Delete the unused getters, remove `transport` from `ProbeCameraInput` (or wire it into `probe_direct_rtsp`), mark `parse_date_window_utc` `#[cfg(test)]`, and remove `core:window:allow-set-fullscreen` from `default.json`.
    - **If we skip it:** Readers and future edits waste time maintaining dead contracts and extra permissions.

35. **Deleting a camera leaves orphaned `camera_audio:<id>` rows in SQLite** ([cameras.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/commands/cameras.rs#L111-L120), [captureTalkback.svelte.ts](file:///d:/Development/SeeSeeTV/src/lib/stores/captureTalkback.svelte.ts#L220))
    - **What this is:** Stores per-camera mute/volume JSON in `app_settings` under `camera_audio:<id>`.
    - **Problem:** `delete_camera` cascades profiles, presets, and tours, and removes the keyring password, but never deletes `app_settings` key `camera_audio:<id>`.
    - **Fix:** Delete `WHERE key = 'camera_audio:' || ?1` inside `Database::delete_camera`.
    - **If we skip it:** Deleted cameras accumulate orphan rows in `app_settings` forever.

36. **Failed snapshot disk write leaves a corrupt 0-byte or partial image file** ([snapshot.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/snapshot.rs#L230-L238))
    - **What this is:** Creates a unique snapshot file and writes PNG/JPEG bytes to disk.
    - **Problem:** `allocate_unique_file_with_template` creates the file first; if `write_all` or `flush` fails (e.g., disk full), the empty/partial file is left in the user's Pictures folder.
    - **Fix:** Close and `let _ = std::fs::remove_file(&path);` on write/flush error.
    - **If we skip it:** Disk-full errors leave broken zero-byte `.jpg`/`.png` files behind.

37. **Default `sort_order` for new cameras loads all profiles and can collide after deletions** ([cameras.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/commands/cameras.rs#L74-L80))
    - **What this is:** Assigns the next sidebar sort position when adding a camera.
    - **Problem:** It calls `db.list_cameras().len()` (which queries every camera and every profile). If you have orders `0, 1, 2` and delete `1`, the next camera gets `2`, colliding with the existing camera `2`.
    - **Fix:** Add a 3-line `SELECT COALESCE(MAX(sort_order), -1) + 1 FROM cameras` query in `db.rs` and use it instead.
    - **If we skip it:** Newly added cameras can land in the wrong order after earlier deletions.

---

### Nice to have

38. **AAC live audio transcoder allocates four heap buffers on every packet** ([audio_codec.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/media/audio_codec.rs#L193-L220))
    - **What this is:** Decodes each AAC frame and resamples it to 8 kHz u-law for WebRTC.
    - **Problem:** Every packet (~47/sec per camera) allocates a fresh `SampleBuffer`, a `mono` `Vec`, a `resampled` `Vec`, and a u-law `Vec` (~200 allocs/sec per camera).
    - **Fix:** Keep reusable scratch buffers on `AacToPcmuTranscoder` and clear/reuse them per frame.
    - **If we skip it:** Minor extra allocator churn when listening to multiple AAC cameras.

39. **`list_cameras` runs an N+1 query for camera profiles** ([db.rs](file:///d:/Development/SeeSeeTV/src-tauri/src/storage/db.rs#L143-L173))
    - **What this is:** Loads all saved cameras and their ONVIF stream profiles from SQLite.
    - **Problem:** It runs one `SELECT` on `cameras`, then one `SELECT` on `camera_profiles` per camera. Fast enough for ~10 cameras, but wasteful when one query does the job.
    - **Fix:** Fetch all `camera_profiles` in one query, group by `camera_id` in a `HashMap`, and attach them.
    - **If we skip it:** Negligible for <20 cameras, slightly slower if someone adds dozens.

40. **`tokio` enables `features = ["full"]` instead of only the features used** ([Cargo.toml](file:///d:/Development/SeeSeeTV/src-tauri/Cargo.toml#L22))
    - **What this is:** Rust async runtime dependency configuration.
    - **Problem:** `full` compiles unused Tokio modules (`fs`, `process`, `signal`, `io-std`).
    - **Fix:** Narrow to `features = ["rt-multi-thread", "macros", "net", "time", "sync", "io-util"]`.
    - **If we skip it:** Slightly slower clean Rust builds and a slightly larger binary.

41. **Google Fonts stylesheet in `index.html` makes external requests on LAN-only CCTV setups** ([index.html](file:///d:/Development/SeeSeeTV/index.html#L7-L12), [tauri.conf.json](file:///d:/Development/SeeSeeTV/src-tauri/tauri.conf.json#L28))
    - **What this is:** Loads `Geist` and `Geist Mono` from `fonts.googleapis.com` and widens CSP (Content Security Policy) for it.
    - **Problem:** Air-gapped or offline CCTV workstations stall trying to reach Google Fonts on launch and fall back to system fonts anyway, while online workstations ping Google on every open.
    - **Fix:** Self-host the two `.woff2` font files in `public/` (or rely on `Segoe UI Variable` / `Cascadia Mono`) and tighten CSP to `'self'`.
    - **If we skip it:** Offline machines wait on font requests and CSP remains broader than needed.

---

**Verdict:** Solid foundation with clean test coverage, but fix the safety and correctness issues first — especially #1–#4 (stuck PTZ motor, playback moving live PTZ, recording race/leak), #5–#7 (ONVIF SSRF, replay Digest auth & RTP padding), and #8–#12 (cache eviction, PTZ race, tray desync, Profile G/Media2 compatibility).

**Lean:** `-640 lines, -0 dependencies possible` (plus narrower `tokio` feature flags).

**Not checked:** Live end-to-end tests against physical ONVIF/RTSP cameras, real WebView2 rendering/Win32 `WM_NCHITTEST` Snap Layouts, NSIS installer packaging, Authenticode signing (`scripts/sign-windows.ps1`), and `.impeccable/` design mock files. All 11 frontend tests, `svelte-check`, and 96 Rust unit tests were run and passed. **Key risk to know:** Because all current tests are unit tests with mocks, protocol quirks on real cameras (Digest retries, RTP padding, Media2, Profile G search polling) have not been verified against hardware.