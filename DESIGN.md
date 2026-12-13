---
name: SeeSeeTV
description: Monochromatic Noir design system for the SeeSeeTV desktop CCTV viewer and ONVIF controller.
---

<!-- SEED: established with the user before implementation; re-run /impeccable document once there's code to capture the actual tokens and components. -->

# Design System: SeeSeeTV

## Overview

**Creative North Star: "The Darkroom Aperture"**

SeeSeeTV treats the user's live camera stream as the sole photographic subject in the room. Inspired by optical rangefinders and the quiet restraint of Linear and Apple Notes, the entire application shell is strictly achromatic—free of brand tints, glowing accents, taglines, and explanatory helper copy. When the window is open on a desk next to everyday work, the interface disappears into pure luminance contrast and hairline structure so attention lands immediately on the video feed.

Both Dark Theme (default for evening and ambient desk monitoring) and Light Theme (gallery-clean paper contrast for bright daylight rooms, with OS follow mode) share the exact same geometric discipline, flat docked surfaces, and monochrome inversion rules.

**Key Characteristics:**
- 100% achromatic interface chrome with zero decorative accent hues.
- Semantic color reserved strictly for physical hardware and stream states (Live, Reconnecting, Recording / Live Mic).
- Monochrome inversion (`#FFFFFF` on `#000000` in Dark; `#09090B` on `#FFFFFF` in Light) for active selections and primary actions.
- Razor optical geometry (`0px` video stage, `2px` controls, `3px` panels, `4px` floating HUD) and 1px hairline borders.
- Fast, utilitarian state transitions (`150–180ms`) with zero ornamental motion.

## Colors

An achromatic neutral foundation paired with strictly semantic hardware status colors across Dark (default) and Light themes.

### Neutral — Dark Theme (Default)
- **True Obsidian Stage** (`#000000`): Full-bleed video canvas surround and darkroom backdrop so camera feeds sit at maximum perceptual contrast.
- **Pitch Carbon Shell** (`#080808`): Custom frameless titlebar, collapsible camera sidebar, right inspector drawer, and Profile G playback drawer.
- **Carbon Surface** (`#111111`): Grouped containers (PTZ pad housing, segmented controls, preset buttons, input wells).
- **Hover Slate** (`#1B1B1B`): Interactive hover state on sidebar rows, icon buttons, and secondary actions.
- **Razor Hairline** (`rgba(255, 255, 255, 0.10)`): Structural dividers between docked regions and rest-state control borders.
- **Strong Hairline** (`rgba(255, 255, 255, 0.22)`): Active container outlines, keycap borders, and floating HUD edges.
- **Pure White Ink & Selection** (`#FFFFFF`): Primary labels, active monochrome inversion background, focus rings, and timeline playhead.
- **Silver Secondary Ink** (`#9A9AA0`): Inactive navigation labels, secondary control text, and resolution badges.
- **Muted Steel** (`#83838B`): Section headers, keycap hints, and offline status text (preserving ≥4.5:1 contrast on `#080808` and `#111111`).

### Neutral — Light Theme
- **Gallery Surround** (`#F4F4F5`): Outer stage surround framing live video tiles cleanly in daylight environments.
- **Paper Shell** (`#FAFAFA`): Custom frameless titlebar, sidebar, inspector, and playback drawer grounds.
- **Pure White Surface** (`#FFFFFF`): Grouped containers, preset buttons, and segmented controls.
- **Hover Mist** (`#EFEFF2`): Interactive hover fill across list items and toolbar controls.
- **Crisp Hairline** (`#E4E4E7`): Structural region dividers and rest-state borders.
- **Strong Hairline** (`#C4C4CC`): Active outlines, keycaps, and floating HUD borders.
- **Carbon Ink & Selection** (`#09090B`): Primary labels, active monochrome inversion background, focus rings, and playhead.
- **Graphite Secondary Ink** (`#52525B`): Inactive navigation items and secondary labels.
- **Muted Ash** (`#6D6D76`): Section headers, keycaps, and offline metadata (preserving ≥4.5:1 contrast on `#FAFAFA` and `#FFFFFF`).

### Semantic-Only Hardware States
- **Live Streaming Green** (Dark `#30D158` / Light `#15803D`): Active RTSP/WebRTC stream health dot only.
- **Reconnecting Amber** (Dark `#FF9F0A` / Light `#B45309`): Stream backoff/reconnecting status dot and warning indicator only.
- **Recording & Live Mic Tally Red** (Dark `#FF3B30` / Light `#DC2626`): Active `.mp4` clip recording badge/button and active two-way audio talkback mic indicator only.

### Named Rules
- **The Aperture Rule.** Chrome is 100% achromatic. Chromatic color enters the interface strictly to report physical stream or hardware state (Live, Reconnecting, Recording / Live Mic)—never as decorative accent, gradient, or brand tint.
- **The Monochrome Inversion Rule.** Active selections, primary actions, and selected mode toggles invert foreground and background (`#FFFFFF` fill with `#000000` ink in Dark; `#09090B` fill with `#FFFFFF` ink in Light) rather than introducing a colored accent fill.

## Typography

**Primary UI Font:** `Geist` (with `'Segoe UI Variable', system-ui, sans-serif` fallback)
**Telemetry & Timecode Font:** `Geist Mono` (with `'Cascadia Mono', ui-monospace, monospace` fallback)

**Character:** Clean geometric neo-grotesque clarity paired with crisp tabular monospace figures for live timecodes, stream resolutions, bitrates, and keyboard shortcut caps.

### Hierarchy
- **Panel / Titlebar Title** (`600`, `13px–14px`, `line-height: 1.3`): App title, modal headers, and drawer headings.
- **Control & Navigation Label** (`500`, `12px–13px`, `line-height: 1.35`): Camera list items, inspector tabs, segmented switches, buttons, and sliders.
- **Section Header** (`600`, `11px`, `letter-spacing: 0.04em`, uppercase): Compact sidebar/inspector group dividers (`CAMERAS`, `LAYOUT`, `PRESETS`, `IR CUT FILTER`).
- **Telemetry & Timecode** (`400–500`, `11px–12px`, `Geist Mono`): OSD timestamps, `1080p` / `HD` / `SD` badges, recording timers, and keycap hints (`1`–`4`).

### Named Rules
- **The Tabular Telemetry Rule.** Every live timestamp, recording elapsed duration, resolution/bitrate readout, and scrub timecode must use `font-variant-numeric: tabular-nums` in `Geist Mono` so ticking numbers never shift adjacent controls.
- **The Fixed Operate Scale Rule.** Never use fluid `clamp()` typography or display fonts in product controls; keep steps tight (`11px` floor to `14px` UI headers) for predictable desktop DPI legibility.

## Layout

The window opens directly into a full-bleed `1×1` primary camera stage (`0px` outer stage padding) framed by a custom Windows 11 frameless titlebar (`~40px–42px` height with native Snap Layouts support). Peripheral tooling docks strictly to compact collapsible rails:
- **Left Sidebar (`212px` expanded / `~52px` icon rail / hidden):** Camera list, `+ Add Camera`, `1×1` / `2×2` / `3×3` / `Focus + Strip` layout switcher, and Settings trigger.
- **Main Video Stage (`flex: 1`):** Edge-to-edge video canvas (`0px` gap or `2px` tile gutter in multi-camera grids) with top OSD chip, translucent bottom hover HUD, and optional Always-on-Top 16:9 Mini-Player (PiP) state.
- **Right Inspector Drawer (`248px` collapsible):** Two-tab drawer (`PTZ` and `Imaging`) housing the D-pad/zoom cluster, speed slider, numbered presets, patrol toggle, IR cut filter, image sliders, clock sync, and reboot.
- **Bottom Profile G Playback Drawer:** Slides in along the bottom edge only when `Playback` mode is active, holding replay transport controls, date chip, multi-segment recording scrubber, and current timestamp.

Responsive resizing is purely structural (collapsing sidebars, switching grid density, entering PiP) rather than scaling type.

### Named Rules
- **The Zero-Clutter Layout Rule.** Cut all taglines, helper text, and secondary explanatory labels; if a control or panel needs prose to make sense, fix the spatial grouping or icon-plus-label clarity instead.

## Elevation & Depth

SeeSeeTV uses **flat tonal layering** separated by `1px` razor hairlines (`rgba(255, 255, 255, 0.10)` dark / `#E4E4E7` light). Docked chrome (titlebar, sidebar, inspector, playback drawer) never casts drop shadows or uses glowing borders.

Elevation is reserved strictly for elements floating directly over live video—the auto-hiding Hover HUD, snapshot confirmation toast, and PiP overlay—which pair translucent blurred backdrops (`backdrop-filter: blur(12–14px)`) with a single soft ambient shadow (`0 10px 28px rgba(0, 0, 0, 0.65)` in Dark / `0 8px 24px rgba(0, 0, 0, 0.12)` in Light).

State transitions run fast (`150–180ms`, ease-out) and convey state changes only—no entrance choreography or decorative pulsing animations.

### Named Rules
- **The Flat-Chrome Rule.** Docked panels never cast shadows; depth appears only when an overlay floats above the video stage.

## Shapes

Sharp, architectural precision aligned with optical camera viewfinders:
- **Video Stage:** `0px` square corners for edge-to-edge framing.
- **Interactive Controls & Inputs:** `2px` radius on buttons, camera rows, segmented options, PTZ directional pads, and keycap badges.
- **Panel & Group Containers:** `3px` radius on PTZ pad housings, snapshot toasts, and PiP window frames.
- **Floating HUD:** `4px` radius on the translucent stage HUD bar.
- **Signature Optical Details:** Hairline tick marks along the Profile G timeline scrubber, circular optical-reticle center stop inside the PTZ pad, and uniform `1.5px`-stroke inline SVG icons with round caps/joins.

## Do's and Don'ts

### Do:
- **Do** keep every docked surface strictly achromatic (`#000000`–`#1B1B1B` in Dark, `#F4F4F5`–`#FFFFFF` in Light) and use monochrome inversion for active selections.
- **Do** pair semantic status dots (Live green, Reconnecting amber, Recording/Live Mic red) with clear concise labels or tooltips so states never depend on color alone.
- **Do** preserve `≥4.5:1` contrast for all text, timecodes, and interactive icons in both Dark and Light themes.
- **Do** theme native scrollbars, text selection, and `:focus-visible` outlines directly from the monochrome palette.
- **Do** keep functional UI text at `11px` or larger across all panels, OSD chips, and keycaps.

### Don't:
- **Don't** introduce colored brand accents, gradient text, neon glows, or decorative `border-left` stripes anywhere in the shell.
- **Don't** add taglines, onboarding subtitles, helper text under sliders/forms, or eyebrow/kicker labels above headings.
- **Don't** use bubbly pill corners (`8px+` or `999px`) on buttons, sidebars, or video tiles, or wrap controls inside nested cards.
- **Don't** animate static status dots with decorative infinite pulse loops, or use emojis in place of `1.5px`-stroke SVG icons.
