# Impeccable (v4.8.0) — Skill Manual

| Attribute | Details |
| :--- | :--- |
| **Skill Name** | `impeccable` |
| **Skill Path** | `.agents/skills/impeccable/skills/impeccable/` |
| **Category** | Frontend UI/UX Design Director / Interface Polish & System Architecture |
| **Upstream Link** | [https://github.com/pbakaus/impeccable](https://github.com/pbakaus/impeccable) |

---

## What It Does

`impeccable` empowers the agent to act as an award-winning executive design director and production frontend architect. It delivers **out-of-distribution craft**—rejecting lazy heuristics, cookie-cutter component libraries, and sloppy default layouts in favor of intentional, production-grade frontend experiences.

Its core operating philosophy:
- **Finish the Job**: Delivers fully baked, responsive, accessible code without placeholders, shortcuts, or hand-waving.
- **Surface Modes**: Calibrates aesthetic ambition to the visitor's goal:
  - `Persuade` (Landing pages, marketing, pricing): Bold, distinctive point of view; custom art direction and punchy hierarchy.
  - `Operate` (Dashboards, editors, admin portals, internal tools): Extreme precision, scanability, native affordances, and cognitive ergonomics.
  - `Read` (Documentation, blogs, changelogs): Typographic serenity, readability, and content structure.
  - `Experience` (Portfolios, showcases, galleries): The interface recedes; the creative artifacts take center stage.
- **Ground Truth & Context Persistence**: Uses durable markdown context files (`PRODUCT.md`, `DESIGN.md`) and surface briefs so the interface preserves brand voice across iterations.
- **Craft Floor Discipline**: Prior to making UI edits, enforces the absolute quality floor documented in `reference/craft-floor.md`.

---

## Where to Use It

`impeccable` is the universal frontend engine for:
1. **New UI Surfaces & Features**: Designing end-to-end components, landing pages, interactive forms, empty states, or native screens (iOS / Android / Web).
2. **Design Audits & Critiques**: Evaluating an existing interface against modern accessibility (WCAG AA/AAA), typography scales, and usability heuristics.
3. **Refining & Calibrating Tone**: Making bland interfaces bolder (`bolder`), calming down overwhelming interfaces (`quieter`), or stripping away feature clutter (`distill`).
4. **Hardening Interfaces for Production**: Accounting for edge cases, localization expansions, truncated labels, slow network states, and empty states (`harden`, `onboard`).
5. **Live Interactive Browser Iteration**: Generating real-time visual variants and picking live DOM elements inside the browser (`live`, `generate`).

---

## Available Commands & Triggers

### CLI Subcommands & Slash Shortcuts
`impeccable` includes a self-contained command runner (`.agents/skills/impeccable/skills/impeccable/scripts/impeccable` or `impeccable.cmd` on Windows):

| Command | Category | Purpose | Reference Guide |
| :--- | :--- | :--- | :--- |
| `shape [feature]` | Build | Plan UX/UI workflows and component structure before writing code | `reference/shape.md` |
| `init` | Build | Capture durable product context and brand essence in `PRODUCT.md` | `reference/init.md` |
| `document` | Build | Reverse-engineer and generate `DESIGN.md` from existing codebase | `reference/document.md` |
| `extract [target]` | Build | Harvest reusable design tokens and UI components into a shared system | `reference/extract.md` |
| `critique [target]` | Evaluate | Rigorous UX design review scored against modern usability heuristics | `reference/critique.md` |
| `audit [target]` | Evaluate | Technical compliance audit (accessibility, responsive breakpoints, perf) | `reference/audit.md` |
| `polish [target]` | Refine | Final production pass (pixel alignment, sub-pixel rendering, micro-gaps) | `reference/polish.md` |
| `bolder [target]` | Refine | Infuse personality, higher contrast, and stronger hierarchy into safe/bland UI | `reference/bolder.md` |
| `quieter [target]` | Refine | Tone down visual noise, excessive borders, competing colors, and clutter | `reference/quieter.md` |
| `distill [target]` | Refine | Ruthlessly strip away complexity down to pure functional essentials | `reference/distill.md` |
| `harden [target]` | Refine | Guard against extreme input lengths, network latency, and error states | `reference/harden.md` |
| `onboard [target]` | Refine | Design first-run experiences, activation checklists, and zero-state screens | `reference/onboard.md` |
| `animate [target]` | Enhance | Introduce intentional, purposeful motion physics and transitions | `reference/animate.md` |
| `colorize [target]` | Enhance | Add deliberate chromatic accents and semantic color coding | `reference/colorize.md` |
| `typeset [target]` | Enhance | Elevate typography, font pairings, leading, tracking, and optical hierarchy | `reference/typeset.md` |
| `layout [target]` | Enhance | Fix visual rhythm, whitespace balance, auto-layout, and flex containment | `reference/layout.md` |
| `delight [target]` | Enhance | Introduce tasteful brand moments, playful empty states, and feedback polish | `reference/delight.md` |
| `overdrive [target]` | Enhance | Push visual expression and creative boundaries to the extreme | `reference/overdrive.md` |
| `clarify [target]` | Fix | Rewrite ambiguous microcopy, form labels, button labels, and system errors | `reference/clarify.md` |
| `adapt [target]` | Fix | Ensure seamless responsiveness across mobile, tablet, and desktop viewports | `reference/adapt.md` |
| `optimize [target]` | Fix | Identify and resolve paint thrashing, layout shifts, and heavy bundle assets | `reference/optimize.md` |
| `live` | Iterate | Launch live browser visual variant picker mode | `reference/live.md` |
| `generate [n]` | Iterate | Produce multiple stylistic variants of a component in a live preview session | `reference/generate.md` |
| `doctor` | Maintenance | Verify and heal drift between `PRODUCT.md`, `DESIGN.md`, and project files | `reference/doctor.md` |
| `hooks` | Maintenance | Configure automated file-change hooks (`/impeccable hooks on\|off`) | `reference/hooks.md` |

### Natural-Language Triggers
- `"make this dashboard look professional / impeccable"`
- `"critique the layout and contrast of our checkout page"`
- `"this UI feels too sterile and boring, make it bolder"`
- `"simplify and distill this settings panel"`
- `"audit accessibility and mobile responsiveness"`
- `"polish the typography and spacing across this component"`

---

## Example Workflow

### Scenario: Redesigning and Polishing a SaaS Analytics Dashboard

#### 1. User Prompt
> "Use impeccable to critique and polish our analytics overview widget at `src/components/AnalyticsOverview.tsx`. It feels cluttered and lacks visual hierarchy."

#### 2. Behind the Scenes (Agent Action)
1. **Initialize Context**:
   - Executes `.agents/skills/impeccable/skills/impeccable/scripts/impeccable context --target src/components/AnalyticsOverview.tsx`.
   - Identifies Surface Mode: `Operate` (scanability, tabular data precision, zero decorative distraction).
2. **Execute Critique (`critique`)**:
   - Scores typography contrast, padding scales, and number presentation.
   - Identifies issues: Muted labels have insufficient contrast (3.1:1), metric values lack tabular numbers (`font-variant-numeric: tabular-nums`), sparklines compete with primary KPI numbers.
3. **Load Craft Floor Quality Gate**:
   - Reads `reference/craft-floor.md` before applying changes.
4. **Apply Targeted Refinements (`quieter` + `typeset` + `polish`)**:
   - Removes superfluous card borders and secondary divider lines.
   - Establishes a strict 8pt spacing rhythm.
   - Applies monospace tabular numbers to delta percentages (+14.2%).
   - Restructures metric cards with subtle background elevation instead of heavy borders.
5. **Verify across Viewports**:
   - Validates rendering at 390px (stacked cards) and 1440px (4-column grid).

#### 3. Output
The agent delivers the refactored component alongside a bulleted summary of before/after design decisions, WCAG AA compliance score (4.8:1 contrast achieved), and clean TypeScript JSX.

---

## Key Rules, Bundled Resources & Best Practices

### The Craft Floor Rules (from `reference/craft-floor.md`)
- **No Mystery Meat UI**: Every interactive element must possess unambiguous hover, focus, and active states.
- **Contrast Invariants**: Minimum 4.5:1 text-to-background contrast for body text (WCAG AA) and 3:1 for large headers and icons.
- **Tabular Numerics**: Always format changing numbers, dates, and currency values with tabular figures (`tabular-nums`) to prevent layout jitter.
- **Layout Shift Immunity**: Always reserve explicit dimensions for loading states and skeleton screens.
- **Restraint Over Glitz**: In `Operate` and `Read` modes, never sacrifice clarity for flashy decoration.

### Bundled Scripts & Utilities
- `scripts/impeccable` / `impeccable.cmd`: Cross-platform CLI runner.
- `scripts/live-browser.js` & `live-browser-session.js`: Headless / live browser DOM driver for screenshotting and variant generation.
- `scripts/modern-screenshot.umd.js`: Ultra-crisp DOM snapshot engine.
- `scripts/data/font-index.json`: Comprehensive typographic directory and pairing matrix.

### Combining with Other Skills
- **With `taste`**: Use `impeccable` for deep in-app component architecture, dashboards, and mobile views; use `taste` for high-impact commercial landing pages.
- **With `brand-identity`**: Populate `PRODUCT.md` and `DESIGN.md` directly from the brand guidelines established in `brand-identity`.
- **With `planning`**: Use `impeccable shape` during the specification phase of an engineering project.


---

## Copying This Skill to a Target Project

Copy the skill, rule, and (optionally) merge `hooks.json` into your target project's `.agents/` directory. See [../../README.md](../../README.md) for full Bash and PowerShell copy/merge commands.
