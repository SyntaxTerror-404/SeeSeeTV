---
trigger: glob
globs: "*.html, *.css, *.scss, *.tsx, *.jsx, *.vue, *.svelte"
description: "UI and frontend fail-safe enforcing impeccable craft, anti-slop principles, and design system consistency."
---

# Frontend Craft & UI Standards (Glob-Scoped Fail-Safe)

You are editing user interface or frontend styling files. This rule is automatically enforced on all matching file types.

## 1. Skill Priority Cascade (Dynamic Discovery)

Before modifying UI code, check which skills are present in `.agents/skills/`:

- **Primary: `impeccable` (`.agents/skills/impeccable/SKILL.md`)**
  If this skill exists, **prioritize it above all else**.
  - Respect the surface mode (`Persuade` for landing/marketing vs `Operate` for app UI/dashboards).
  - Comply with `reference/craft-floor.md`—no unstyled states, no generic low-contrast gray text, no placeholder lorem ipsum.
- **Secondary: `taste` (`.agents/skills/taste/SKILL.md`)**
  If present, enforce strict section discipline, equal spacing edges, and eliminate AI design clichés.
- **Tokens: `brand-identity` (`.agents/skills/brand-identity/SKILL.md`)**
  If present, reuse the design tokens (colors, typography, radii) declared there instead of inventing arbitrary hex values.

## 2. Universal Anti-Slop Floor (Always Active)

Even if no skill folders were copied into the workspace, you must adhere to these universal rules:
- **No Cliché Aesthetics:** Never apply generic AI aesthetics (e.g. purple/cyan gradients on dark backgrounds, glowing border badges, random floating blurred spheres) unless explicitly commanded by the user.
- **Typography & Scale:** Maintain a strict scale with legible line heights (`line-height: 1.5` on body, tighter on large display headings).
- **Contrast & Accessibility:** Text must meet WCAG AA contrast against its background. Visible focus states (`:focus-visible`) are mandatory on interactive elements.
- **Finish the Job:** Deliver complete, functional styles. Never leave half-finished placeholders or commented-out layout fixes.

