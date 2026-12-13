# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

Tauri v2, Rust (`tokio`, `retina`, loopback WebRTC, `rusqlite`, `keyring`), Svelte 5, TypeScript, Tailwind CSS v4 — Windows 10/11 x64 NSIS installer target (OS-agnostic Rust core for future macOS/Linux).

## Users

Home and personal desk users monitoring 1–4 local LAN IP/ONVIF cameras (e.g., living room, front porch, garage, backyard) alongside daily desktop work, across both dim evening rooms and bright daylight environments.

## Product Purpose

Deliver instant single-camera clarity with seamless expansion to multi-camera grids (`1×1`, `2×2`, `3×3`, `Focus + Strip`), responsive ONVIF PTZ control, two-way audio talkback, IR/imaging controls, instant snapshots, zero-CPU `.mp4` clip recording, and ONVIF Profile G SD-card timeline playback — without cloud lock-in or bloated browser/FFmpeg runtimes.

## Positioning

A pure-Rust RTSP-to-loopback-WebRTC pipeline and native ONVIF client inside a sub-15 MB Tauri v2 desktop app (<110 MB active RAM, <300 ms glass-to-glass latency, Windows Credential Manager secrets) paired with Linear and Apple Notes-grade visual restraint.

## Operating Context

Runs on Windows 10/11 as a distraction-free single-camera stage, expanded multi-camera grid, always-on-top 16:9 Mini-Player (PiP), or quietly in the Windows System Tray. Supports keyboard-first operation (`WASD`/Arrows for PTZ, `1`–`9` for presets, `Space` for push-to-talk, `Ctrl+S` for snapshots, `Ctrl+R` for recording) and native Windows 11 Snap Layouts.

## Capabilities and Constraints

- **Confirmed v1 Scope (Phases 1–3):** WS-Discovery LAN onboarding and manual IP/RTSP setup; Windows Credential Manager password storage; `1×1` focus default + multi-camera grids with Mainstream/Substream switching and 1×–8× digital zoom; ONVIF PTZ (`ContinuousMove`, dead-man `Stop`, presets, patrol tours); live audio + ONVIF backchannel talkback (PTT and toggle); IR cut filter & imaging sliders; device info, clock sync, and reboot; instant PNG/JPG snapshots and zero-CPU `.mp4` clip recording; ONVIF Profile G SD-card timeline scrubbing and replay; System Tray, Mini-Player (PiP), and NSIS installer with optional GitHub Releases auto-updater.
- **Explicit v1 Non-Goals:** No 24/7 local continuous NVR ring-buffer recording, no ONVIF `PullPoint` motion/event subscriptions, and no software video transcoding in Rust. H.265/HEVC relies on host WebView2/OS hardware decoding with a guided one-click fallback to an H.264 camera profile. Windows 10/11 x64 is the v1 shipping target.

## Brand Commitments

- **Name:** SeeSeeTV.
- **Craft Standard (`AGENTS.md`):** Simple purpose, simple architecture, simple design, simple implementation — cut taglines, helper text, and secondary labels; fix the layout whenever a screen needs prose to make sense.
- **Theme Scope:** Polished Dark Theme (default) and Light Theme (+ option to follow Windows OS dark/light mode) from day one.
- **Visual Direction:** Pinned to **Monochromatic Noir**.

## Evidence on Hand

- Product & feature specification: `FEATURES.md`
- System architecture & IPC contract: `ARCHITECTURE.md`
- Interactive visual selection prototype: `design-options.html`
- **Absences:** No production app code, live camera screenshots, user testimonials, or measured runtime benchmarks exist yet; future work must not invent commercial claims or customer proof.

## Product Principles

1. **Single-Camera Clarity First, Multi-Camera on Demand:** Launch straight into an uncluttered primary feed while scaling cleanly to `2×2`, `3×3`, or `Focus + Strip` layouts.
2. **Zero-Bloat Native Craft:** Every subsystem stays lean in pure Rust and native WebView2 so stream startup, PTZ response, and window ergonomics feel compiled and instantaneous.
3. **Layout Explains Itself — No Helper Copy:** Controls, hierarchy, and state indicators must be self-evident without instructional subtitles, taglines, or filler labels.
4. **Local Privacy & Hardware Safety by Default:** Credentials stay in the OS keyring, loopback media endpoints require per-session authentication, and PTZ movement is guarded by instant release `Stop` and a Rust dead-man timeout.

## Accessibility & Inclusion

Full keyboard-first navigation with customizable shortcut bindings, ≥4.5:1 text contrast across both Dark and Light themes, and explicit status labels/iconography alongside semantic status dots so connection and recording states never rely on color alone.
