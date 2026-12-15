---
name: SeeSeeTV
description: Monochromatic Noir design system for the SeeSeeTV desktop CCTV viewer and ONVIF controller.
colors:
  obsidian-stage: "#000000"
  pitch-carbon-shell: "#080808"
  carbon-surface: "#111111"
  hover-slate: "#1B1B1B"
  razor-hairline-dark: "rgba(255, 255, 255, 0.10)"
  strong-hairline-dark: "rgba(255, 255, 255, 0.22)"
  pure-white-ink: "#FFFFFF"
  silver-secondary-ink: "#9A9AA0"
  muted-steel: "#83838B"
  gallery-surround: "#F4F4F5"
  paper-shell: "#FAFAFA"
  pure-white-surface: "#FFFFFF"
  hover-mist: "#EFEFF2"
  crisp-hairline-light: "#E4E4E7"
  strong-hairline-light: "#C4C4CC"
  carbon-ink: "#09090B"
  graphite-secondary-ink: "#52525B"
  muted-ash: "#6D6D76"
  live-streaming-green: "#30D158"
  reconnecting-amber: "#FF9F0A"
  recording-tally-red: "#D92D20"
typography:
  title:
    fontFamily: "Geist, 'Segoe UI Variable', system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 600
    lineHeight: 1.3
    letterSpacing: "-0.01em"
  body:
    fontFamily: "Geist, 'Segoe UI Variable', system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 500
    lineHeight: 1.35
    letterSpacing: "0em"
  control:
    fontFamily: "Geist, 'Segoe UI Variable', system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 500
    lineHeight: 1.35
    letterSpacing: "0em"
  label:
    fontFamily: "Geist, 'Segoe UI Variable', system-ui, sans-serif"
    fontSize: "11px"
    fontWeight: 600
    lineHeight: 1.3
    letterSpacing: "0.04em"
  mono:
    fontFamily: "'Geist Mono', 'Cascadia Mono', ui-monospace, monospace"
    fontSize: "11px"
    fontWeight: 500
    lineHeight: 1.3
    letterSpacing: "0em"
rounded:
  stage: "0px"
  ctrl: "2px"
  panel: "3px"
  hud: "4px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "10px"
  lg: "16px"
components:
  button-primary:
    backgroundColor: "{colors.pure-white-ink}"
    textColor: "{colors.obsidian-stage}"
    typography: "{typography.body}"
    rounded: "{rounded.ctrl}"
    padding: "6px 12px"
  button-secondary:
    backgroundColor: "{colors.carbon-surface}"
    textColor: "{colors.silver-secondary-ink}"
    typography: "{typography.body}"
    rounded: "{rounded.ctrl}"
    padding: "6px 10px"
  button-secondary-hover:
    backgroundColor: "{colors.hover-slate}"
    textColor: "{colors.pure-white-ink}"
  input-field:
    backgroundColor: "{colors.carbon-surface}"
    textColor: "{colors.pure-white-ink}"
    typography: "{typography.body}"
    rounded: "{rounded.ctrl}"
    padding: "0 8px"
    height: "28px"
  tally-badge:
    backgroundColor: "{colors.recording-tally-red}"
    textColor: "{colors.pure-white-ink}"
    typography: "{typography.mono}"
    rounded: "{rounded.ctrl}"
    padding: "4px 10px"
  hud-bar:
    backgroundColor: "{colors.pitch-carbon-shell}"
    textColor: "{colors.silver-secondary-ink}"
    rounded: "{rounded.hud}"
    padding: "6px"
---

# Design System: SeeSeeTV

## Overview

**Creative North Star: "The Darkroom Aperture"**

SeeSeeTV treats the user's live camera stream as the sole photographic subject in the room. Inspired by optical rangefinders and the quiet restraint of Linear and Apple Notes, the entire application shell is strictly achromatic—free of brand tints, glowing accents, taglines, and explanatory helper copy. When the window is open on a desk next to everyday work, the interface disappears into pure luminance contrast and hairline structure so attention lands immediately on the video feed.

Both Dark Theme (default for evening and ambient desk monitoring) and Light Theme (gallery-clean paper contrast for bright daylight rooms, with OS follow mode) share the exact same geometric discipline, flat docked surfaces, and monochrome inversion rules.

**Key Characteristics:**
- 100% achromatic interface chrome with zero decorative accent hues.
- Semantic color reserved strictly for physical hardware and stream states (Live, Reconnecting, Recording / Live Mic).
- Monochrome inversion (Pure White Ink on Obsidian Stage in Dark; Carbon Ink on Pure White Surface in Light) for active selections and primary actions.
- Razor optical geometry (square video stage, crisp 2px controls, 3px panels, 4px floating HUD) and 1px hairline borders.
- Fast, utilitarian state transitions (150–160ms) respecting `prefers-reduced-motion` with zero ornamental motion.

## Colors

An achromatic neutral foundation paired with strictly semantic hardware status colors across Dark (default) and Light themes.

### Neutral

#### Dark Theme (Default)
- **Obsidian Stage** (`--bg-stage`): Full-bleed video canvas surround and darkroom backdrop so camera feeds sit at maximum perceptual contrast.
- **Pitch Carbon Shell** (`--bg-shell`): Custom frameless titlebar, collapsible camera sidebar, right inspector drawer, Profile G playback drawer, and modals.
- **Carbon Surface** (`--bg-surface`): Grouped containers (PTZ pad housing, segmented controls, preset buttons, input wells, keycaps).
- **Hover Slate** (`--bg-hover`): Interactive hover state on sidebar rows, icon buttons, and secondary actions.
- **Razor Hairline Dark** (`--border-subtle`): Structural dividers between docked regions and rest-state control borders.
- **Strong Hairline Dark** (`--border-strong`): Active container outlines, keycap borders, and floating HUD edges.
- **Pure White Ink** (`--ink-primary`, `--invert-bg`): Primary labels, active monochrome inversion background, focus rings, and timeline playhead.
- **Silver Secondary Ink** (`--ink-secondary`): Inactive navigation labels, secondary control text, and button copy.
- **Muted Steel** (`--ink-muted`, `--status-offline`): Section headers, placeholders, and offline status text (preserving >=4.5:1 contrast on shell and surface grounds).

#### Light Theme
- **Gallery Surround** (`--bg-stage` light): Outer stage surround framing live video tiles cleanly in daylight environments.
- **Paper Shell** (`--bg-shell` light): Custom frameless titlebar, sidebar, inspector, playback drawer, and modal grounds.
- **Pure White Surface** (`--bg-surface` light): Grouped containers, preset buttons, input fields, and segmented controls.
- **Hover Mist** (`--bg-hover` light): Interactive hover fill across list items and toolbar controls.
- **Crisp Hairline Light** (`--border-subtle` light): Structural region dividers and rest-state borders.
- **Strong Hairline Light** (`--border-strong` light): Active outlines, keycaps, and floating HUD borders.
- **Carbon Ink** (`--ink-primary`, `--invert-bg` light): Primary labels, active monochrome inversion background, focus rings, and playhead.
- **Graphite Secondary Ink** (`--ink-secondary` light): Inactive navigation items and secondary labels.
- **Muted Ash** (`--ink-muted` light): Section headers, placeholders, and offline metadata (preserving >=4.5:1 contrast on light grounds).

### Semantic Hardware States
- **Live Streaming Green** (`--status-live`, Dark `#30D158` / Light `#15803D`): Active RTSP/WebRTC stream health dot only.
- **Reconnecting Amber** (`--status-warn`, Dark `#FF9F0A` / Light `#B45309`): Stream backoff/reconnecting status dot and warning indicator only.
- **Recording & Live Mic Tally Red** (`--status-rec`, Dark `#D92D20` / Light `#DC2626`): Active `.mp4` clip recording badge/button and active two-way audio talkback indicator only, maintaining `>=4.5:1` contrast with white foreground text.

### Named Rules
**The Aperture Rule.** Chrome is 100% achromatic. Chromatic color enters the interface strictly to report physical stream or hardware state (Live, Reconnecting, Recording / Live Mic)—never as decorative accent, gradient, or brand tint.
**The Monochrome Inversion Rule.** Active selections, primary actions, and selected mode toggles invert foreground and background rather than introducing a colored accent fill.

## Typography

**Display Font:** Geist (with `'Segoe UI Variable', system-ui, sans-serif` fallback)
**Body Font:** Geist (with `'Segoe UI Variable', system-ui, sans-serif` fallback)
**Label/Mono Font:** Geist Mono (with `'Cascadia Mono', ui-monospace, monospace` fallback)

**Character:** Clean geometric neo-grotesque clarity paired with crisp tabular monospace figures for live timecodes, stream resolutions, bitrates, and keyboard shortcut caps.

### Hierarchy
- **Title** (`600`, `13px–14px`, `line-height: 1.3`): Titlebar brand wordmark and modal headings (`Add Camera`, `Settings`).
- **Body** (`500`, `12px–13px`, `line-height: 1.35`): Camera list items, inspector tabs, segmented switches, buttons, inputs, and sliders.
- **Label** (`600`, `11px`, `letter-spacing: 0.04em`, uppercase): Compact sidebar/inspector/modal section headers (`CAMERAS`, `LAYOUT`, `PRESETS`, `IR CUT FILTER`, `DESKTOP`, `STORAGE`, `SHORTCUTS`).
- **Mono Telemetry** (`400–500`, `11px–12px`, `Geist Mono`, `tabular-nums`): OSD timestamps, `1080p` / `HD` / `SD` badges, recording timers, filename templates, and shortcut keycaps.

### Named Rules
**The Tabular Telemetry Rule.** Every live timestamp, recording elapsed duration, resolution/bitrate readout, and scrub timecode uses `font-variant-numeric: tabular-nums` in `Geist Mono` so ticking numbers never shift adjacent controls.
**The Fixed Operate Scale Rule.** Keep typography steps tight (`11px` strict floor to `14px` UI headers) without fluid `clamp()` scaling for predictable desktop DPI legibility.

## Layout

The window opens directly into a full-bleed `1×1` primary camera stage (`0px` outer stage padding) framed by a custom Windows 11 frameless titlebar (`42px` minimum height with Win32 `WM_NCHITTEST` `HTMAXBUTTON` Snap Layouts and 6px DPI-scaled resize borders). Peripheral tooling docks strictly to compact collapsible rails:
- **Left Sidebar (`212px` expanded / hidden):** Camera list with drag-to-reorder and hover delete (`24×24px` target), `+ Add Camera`, `1×1` / `1×2` / `2×2` / `3×3` / `Focus` layout switcher, and `Settings` trigger.
- **Main Video Stage (`flex: 1`):** Edge-to-edge video canvas (`0px` gap or `2px` tile gutter in multi-camera grids) with top OSD chip, translucent bottom hover HUD, and optional Always-on-Top 16:9 Mini-Player (`420×236` compact window with hover-only top/bottom controls).
- **Right Inspector Drawer (`248px` collapsible):** Two-tab drawer (`PTZ` and `Imaging`) housing the D-pad/zoom cluster, speed slider, numbered presets (`24×24px` action targets), patrol builder/runner, IR cut filter, image sliders, device info, clock sync, and reboot.
- **Bottom Profile G Playback Drawer (`54px` min-height):** Slides in along the bottom edge when `Playback` mode is active, holding replay transport controls, date input, multi-segment recording scrubber, and current timestamp.

Responsive resizing is structural (collapsing sidebars, wrapping settings shortcuts `1`→`2` columns, switching grid density, entering PiP) rather than scaling type, with `max-h-[calc(100vh-2rem)]` scroll containment on modals for 200% zoom safety.

### Named Rules
**The Zero-Clutter Layout Rule.** Cut all taglines, helper text, and secondary explanatory labels; if a control or panel needs prose to make sense, fix the spatial grouping or icon-plus-label clarity instead.

## Elevation & Depth

SeeSeeTV uses **flat tonal layering** separated by `1px` razor hairlines. Docked chrome (titlebar, sidebar, inspector, playback drawer) never casts drop shadows or uses glowing borders.

Elevation is reserved strictly for elements floating directly over live video—the auto-hiding Hover HUD, snapshot confirmation toast, HEVC alert banner, and Mini-Player controls—which pair translucent blurred backdrops (`backdrop-filter: blur(12px)`) with a single soft ambient shadow.

### Shadow Vocabulary
- **Floating HUD Ambient Shadow (Dark)** (`box-shadow: 0 10px 28px rgba(0, 0, 0, 0.65)`): Used on floating stage HUD bars, snapshot toasts, and Mini-Player overlay bars in Dark theme.
- **Floating HUD Ambient Shadow (Light)** (`box-shadow: 0 8px 24px rgba(0, 0, 0, 0.12)`): Used on floating stage overlays in Light theme.

### Named Rules
**The Flat-Chrome Rule.** Docked panels never cast shadows; depth appears only when an overlay floats above the video stage.

## Shapes

Sharp, architectural precision aligned with optical camera viewfinders:
- **Video Stage (`--r-stage`, `0px`):** Square corners for edge-to-edge framing.
- **Interactive Controls & Inputs (`--r-ctrl`, `2px`):** Buttons, camera rows, segmented options, PTZ directional pads, inputs, and keycap badges.
- **Panel & Group Containers (`--r-panel`, `3px`):** Modals, PTZ preset/tour builders, snapshot toasts, and HEVC alert banners.
- **Floating HUD (`--r-hud`, `4px`):** Translucent stage HUD bar and Mini-Player control strip.
- **Signature Optical Details:** Hairline tick marks along the Profile G timeline scrubber, circular optical-reticle center stop inside the PTZ pad, and uniform `1.5px`-stroke inline SVG icons with round caps and joins (`Icon.svelte`).

## Components

Utilitarian, high-density desktop primitives with crisp `2px`–`4px` corners, `1px` hairlines, `24×24px` minimum interactive targets, and explicit `:focus-visible` `2px` solid ink rings.

### Buttons
- **Shape:** Sharp `2px` radius (`--r-ctrl`).
- **Primary:** Monochrome inverted fill (`--invert-bg` with `--invert-ink`), `12px–13px` medium/semibold label, `6px 12px` padding (`90%` opacity on hover, `80%` on active).
- **Secondary / Surface:** `--bg-surface` fill with `1px solid var(--border-subtle)` border and `--ink-secondary` ink, transitioning to `--bg-hover` and `--ink-primary` on hover.
- **Tally Active (Talk / Rec):** `--status-rec` (`#D92D20` dark / `#DC2626` light) fill with `#FFFFFF` label and `7px` status indicator dot.

### Navigation & Segmented Switches
- **Titlebar Mode Switch:** Inline `1px` bordered `--bg-surface` housing holding `Live` and `Playback` toggles with monochrome inversion on the selected mode.
- **Sidebar Camera Row:** `2px` rounded flex row with `7px` status dot, `min-w-0 truncate` camera label, tabular `HD`/`SD`/`OFF` badge, and hover/focus-revealed `24×24px` delete button.

### Inputs & Keycaps
- **Fields & Selects:** `28px–30px` height (`2px` radius), `--bg-surface` ground, `1px solid var(--border-subtle)`, `--ink-primary` text, `min-w-0` containment for long paths/templates.
- **Interactive Shortcut Keycaps:** Tabular `Geist Mono` (`11px`) buttons bordered by `--border-strong`, inverting to `--invert-bg`/`--invert-ink` (`Key…`) during live rebinding.

### Floating Stage HUD & Mini-Player
- **Hover Stage HUD:** Centered `4px` rounded `--hud-bg` translucent bar with `backdrop-filter: blur(12px)`, `1px solid var(--border-strong)`, and `--hud-shadow`.
- **Mini-Player (PiP):** `420×236` compact 16:9 always-on-top frame with hidden OSD at rest and hover-revealed drag header + compact transport bar.

## Do's and Don'ts

### Do:
- **Do** keep every docked surface strictly achromatic (`#000000`–`#1B1B1B` in Dark, `#F4F4F5`–`#FFFFFF` in Light) and use monochrome inversion for active selections.
- **Do** pair semantic status dots (Live green, Reconnecting amber, Recording/Live Mic red) with clear concise labels or tooltips so states never depend on color alone.
- **Do** preserve `>=4.5:1` contrast for all text, timecodes, tally badges (`#D92D20` dark / `#DC2626` light), and interactive icons in both Dark and Light themes.
- **Do** theme native scrollbars, text selection, `prefers-reduced-motion`, modal focus traps, and `:focus-visible` outlines directly from the monochrome palette.
- **Do** keep functional UI text at `11px` or larger and interactive icon targets at `24×24px` (`h-6 w-6`) or larger.

### Don't:
- **Don't** introduce colored brand accents, gradient text, neon glows, or decorative `border-left` stripes anywhere in the shell.
- **Don't** add taglines, onboarding subtitles, helper text under sliders/forms, or eyebrow/kicker labels above headings.
- **Don't** use bubbly pill corners (`8px+` or `999px`) on buttons, sidebars, or video tiles, or wrap controls inside nested cards.
- **Don't** animate static status dots with decorative infinite pulse loops, or use emojis in place of `1.5px`-stroke SVG icons.
