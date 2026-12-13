# Accessibility Engineering — Skill Manual

| Attribute | Details |
| :--- | :--- |
| **Skill Name** | `accessibility-engineering` |
| **Bundle** | `addyosmani-agent-skills` |
| **Skill Path** | `.agents/skills/addyosmani-agent-skills/skills/accessibility-engineering/` |
| **Upstream Link** | [https://github.com/addyosmani/agent-skills](https://github.com/addyosmani/agent-skills) |
| **License** | MIT |

---

## What It Does

Audits existing interfaces for WCAG 2.2 AA conformance and remediates the violations found. Use when auditing a page or component for accessibility, running axe-core or pa11y, triaging a11y violations, or checking screen reader and contrast issues before shipping.

### Key Capabilities
- **Automated WCAG 2.2 AA Auditing**: Runs pinned `@axe-core/cli@4.13.0` and `pa11y@9.1.1` (individually or via `scripts/audit-a11y.sh` for combined JSON/text output) and triages violations by Critical, Serious, Moderate, and Minor impact.
- **Manual Keyboard & Screen Reader Verification**: Guides Tab/Enter/Space/Escape/Arrow-key testing and VoiceOver/NVDA navigation across headings, landmarks, links, forms, and dynamic `aria-live` updates.
- **Visual & Responsive Accessibility Checks**: Verifies color contrast (4.5:1 normal text, 3:1 large text and UI components), 200% zoom, Windows High Contrast/forced colors, `prefers-reduced-motion`, focus visibility, and SC 2.5.8 24×24 CSS px touch targets.
- **Root-Cause Remediation**: Fixes semantic HTML first (`<button>`, `<label>`, `alt`), uses ARIA only as a bridge when native HTML cannot express a pattern, and validates against `references/shared/accessibility-checklist.md`.

---

## Where to Use It

- Before shipping any user-facing page or UI component that needs a WCAG 2.2 AA audit.
- When accessibility defects are reported (e.g., broken keyboard navigation, unlabelled controls, or unreadable screen reader output).
- When triaging `axe-core` or `pa11y` findings and verifying real issues versus false positives in the browser.
- *Do NOT use* for building new components from scratch (`frontend-ui-engineering` covers construction) or for backend-only, CLI, or non-UI code.

---

## Bundled Files & Prerequisites

### Included Assets
- `references/shared/accessibility-checklist.md`
- `scripts/audit-a11y.sh`

### Runtime Prerequisites
- None — pure Markdown instructions (no extra packages or binaries required).

---

## Available Commands & Triggers

### Natural-Language Triggers
- `"Audit this page for WCAG 2.2 AA accessibility before shipping."`
- `"Run axe-core and pa11y against http://localhost:3000 and triage the violations."`
- `"Check why keyboard navigation or the screen reader breaks on this form or modal."`
- `"Verify color contrast, focus visibility, and 200% zoom behavior on this component."`

### Slash Commands / Directives
- `/accessibility-engineering` (or invoke naturally via the triggers above)

---

## Example Workflow

1. **Route construction vs. audit**: If building new components from scratch, apply `frontend-ui-engineering` first; return here once an interface exists to audit and remediate.
2. **Run automated checks**: Execute `bash "<absolute-skill-directory>/scripts/audit-a11y.sh" url http://localhost:3000 --json` (or run pinned `@axe-core/cli@4.13.0` and `pa11y@9.1.1`) and group findings by Critical, Serious, Moderate, and Minor severity.
3. **Perform manual testing**: Tab through all interactive elements (including Escape on modals), inspect heading/landmark/link rotors in VoiceOver or NVDA, and verify contrast, 200% zoom, forced colors, and `prefers-reduced-motion`.
4. **Remediate in order & re-verify**: Replace non-semantic elements (`<div>` → `<button>`), associate `<label>` and `alt` attributes, add ARIA only where native HTML falls short, and re-run automated + manual checks against `references/shared/accessibility-checklist.md`.

---

## Best Practices & Guardrails

- **Automated tools are only a smoke test**: Passing `axe-core` or Lighthouse does not prove keyboard or screen reader usability; manual testing is mandatory.
- **Semantic HTML before ARIA**: Never paper over clickable `<div>` elements with `aria-label` when native `<button>`, `<a>`, or `<label>` elements work.
- **Never misreport untested manual checks**: Record screen reader verification with the named browser + assistive technology pair tested, or explicitly mark it `manual` and untested.
- **Require valid reports from both engines**: `scripts/audit-a11y.sh` intentionally fails rather than reporting a clean total if either `@axe-core/cli` or `pa11y` fails to produce a valid report.

---

## Copying This Skill to a Target Project

This skill folder is self-contained (including this `MANUAL.md` and any referenced guides/scripts). Copy it one level deep into your project's `.agents/skills/` directory:

**Bash / Zsh (macOS / Linux):**
```bash
TARGET_PROJECT="/path/to/your-project"
mkdir -p "$TARGET_PROJECT/.agents/skills"
cp -r .agents/skills/addyosmani-agent-skills/skills/accessibility-engineering "$TARGET_PROJECT/.agents/skills/"
```

**PowerShell (Windows):**
```powershell
$targetProject = "C:\path\to\your-project"
New-Item -ItemType Directory -Force -Path "$targetProject\.agents\skills" | Out-Null
Copy-Item -Path ".agents\skills\addyosmani-agent-skills\skills\accessibility-engineering" -Destination "$targetProject\.agents\skills\" -Recurse -Force
```
