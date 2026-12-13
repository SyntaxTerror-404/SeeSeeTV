---
version: 1
slug: "src-app-svelte"
primary_target: "src/App.svelte"
related_targets: []
---

# Surface: SeeSeeTV Main Workspace (`src/App.svelte`)

- **Mode:** Operate
- **Audience & Job:** Home and personal desk users monitoring 1–4 LAN IP/ONVIF cameras alongside daily work.
- **Primary Action:** Launch into uncluttered `1×1` live video focus, switch cameras or grids (`1×1`, `1×2`, `2×2`, `3×3`, `Focus + Strip`), control PTZ/Imaging/Talkback/Capture, and scrub Profile G SD-card recordings.
- **Pinned Refinements:** Left sidebar hides completely (`0px`, no slim icon rail); clean upper-left titlebar (aperture mark + `SeeSeeTV` only, no active camera status pill); cleanest live stage on launch (sidebar and inspector closed until toggled); `1×2` grid option for 2-camera setups; double-click grid tile expands to `1×1` Mainstream (`Esc` or double-click returns).

## Direction contract

- **THESIS:** An achromatic darkroom aperture where live video is the only chromatic subject, refusing multi-pane surveillance clutter, helper copy, and decorative brand accents.
- **OWN-WORLD:** Monochromatic Noir (`#000000` stage, `#080808` shell, `#111111` surface, `#FFFFFF` inverted active states in Dark; `#F4F4F5`/`#FAFAFA`/`#FFFFFF`/`#09090B` in Light), `Geist` + `Geist Mono` (`tabular-nums`), `0px`/`2px`/`3px`/`4px` radii, flat `1px` hairlines, semantic-only hardware state colors.
- **STORY:** Opens directly onto the live primary stream; users toggle collapsible sidebars/drawers or keyboard shortcuts on demand without ever parsing explanatory prose.
- **FIRST VIEWPORT:** Custom `42px` frameless titlebar (`SeeSeeTV` left, `Live | Playback` center, `PiP`, sidebar toggle, inspector toggle, Windows controls right) over a `100%` edge-to-edge `1×1` live canvas with top-left OSD chip and translucent hover bottom HUD.
- **FORM:** Three-pane collapsible desktop shell refined from `.impeccable/mocks/design-options.html` (`seed:10c661005d26e6ab`), honoring user-pinned exclusions over the degraded surface roll.
- **FINISH:** unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
