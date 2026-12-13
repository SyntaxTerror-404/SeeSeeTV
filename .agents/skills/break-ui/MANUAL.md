# Break Ui — Skill Manual

| Attribute | Details |
| :--- | :--- |
| **Skill Name** | `break-ui` |
| **Bundle** | `emilkowalski-skills` |
| **Skill Path** | `.agents/skills/emilkowalski-skills/skills/break-ui/` |
| **Upstream Link** | [https://github.com/emilkowalski/skills](https://github.com/emilkowalski/skills) |
| **License** | MIT |

---

## What It Does

Try to break a piece of UI by feeding it worst-case data — long names, unbreakable emails, one-letter names, missing fields, huge counts, zero items, long labels, non-Latin text, emoji, extreme numbers — then render it behind a "Demo data / Worst case" toggle and report everything that broke, with the fix for each. Use when the user asks to stress-test, break, or find edge cases in a component or screen, or to "try the worst case". For visual design critique use emil-design-eng; for motion use review-animations.

### Key Capabilities
- Maps every rendered UI field (`name`, `email`, counts, timestamps, badges, tooltips, avatars, list lengths) to its data source and validation/schema limits (Zod, Yup, Valibot, DB columns, `maxLength`, or flags as unbounded).
- Builds realistic worst-case fixtures from `CATALOG.md` covering extreme names (long hyphenated, 1-letter, diacritics, CJK, RTL, emoji/ZWJ, missing), unbreakable emails/URLs/UUIDs/filenames, numbers (`0`, `1`, huge currency, float precision, `NaN`), collections (0, 1, 1,000+ rows), timezones, broken media, and partial/error states.
- Wires a dev-only segmented toggle (**Demo data / Worst case**, plus **Empty / One / 1,000 rows**) at the data boundary (`?data=worst` URL param, prototype route, or standalone HTML).
- Tests at real container width, `320px`, widest supported layout, `200%` browser zoom, dark mode, `dir="rtl"`, and touch viewports, categorizing findings as **Broken**, **Ugly**, or **Fragile** with `file:line` fixes.

---

## Where to Use It

- Stress-testing components, member tables, cards, lists, and forms that currently only look right with clean demo data.
- Catching layout overflow, flex/grid shrinking (`min-width: 0`, `flex-shrink: 0`), unbreakable string wrapping (`overflow-wrap: anywhere`), pluralization, locale formatting, and missing image/error fallbacks before shipping.
- Creating a persistent worst-case regression fixture next to demo data (`data only <component>`) or auditing and auto-applying unambiguous fixes (`<component> + fix`).

---

## Bundled Files & Prerequisites

### Included Assets
- `CATALOG.md`

### Runtime Prerequisites
- None — pure Markdown instructions (no extra packages or binaries required).

---

## Available Commands & Triggers

### Natural-Language Triggers
- `"Try to break this component"` / `"Stress-test this UI"`
- `"Find edge cases in this screen"` / `"Try the worst case"`
- `"Test with long names, unbreakable emails, empty states, and huge counts"`
- Variants: `data only <component>`, `<component> + fix`, or `fix all` / `fix 1, 3` after a report

### Slash Commands / Directives
- `/break-ui` (or invoke naturally via the triggers above)

---

## Example Workflow

1. **Map the surface**: Inventory every rendered value, its data source, type, optionality, and schema/form limit (or mark `"unbounded"`).
2. **Build worst-case fixtures**: Pull plausible breaking values from `CATALOG.md` and spread failures across early list rows, plus standalone Empty, One, and 1,000+ row cases.
3. **Wire the dev-only toggle**: Add a neutral bottom-center **Demo data / Worst case** segmented control that swaps fixtures at the data boundary and persists via URL state.
4. **Break & report**: Inspect across widths, `200%` zoom, dark mode, and RTL; output **What broke**, **Decisions for you**, and **What held up**, then stop until asked to fix (`fix all` or `fix 1, 3`).

---

## Best Practices & Guardrails

- **Plausible or schema-backed only**: Never use `"aaaaa..."` nonsense strings; every value must come from `CATALOG.md` patterns or real backend/schema limits.
- **Change the data, not the component**: Inject worst-case values through fixtures, mocks, props, or API stubs—never edit markup or CSS to simulate a break.
- **One dataset, many failures**: Mix different edge cases across rows in one fixture rather than stacking every failure into row 1.
- **Dev-only toggle**: Gate the fixture switch behind the dev environment or a prototype route so it never ships to production.
- **Report before fixing**: Wait for user confirmation on design trade-offs (truncate vs. wrap vs. middle-truncate) unless invoked with `+ fix`, and re-verify both Demo and Worst-case states after applying fixes.

---

## Copying This Skill to a Target Project

This skill folder is self-contained (including this `MANUAL.md` and any referenced guides/scripts). Copy it one level deep into your project's `.agents/skills/` directory:

**Bash / Zsh (macOS / Linux):**
```bash
TARGET_PROJECT="/path/to/your-project"
mkdir -p "$TARGET_PROJECT/.agents/skills"
cp -r .agents/skills/emilkowalski-skills/skills/break-ui "$TARGET_PROJECT/.agents/skills/"
```

**PowerShell (Windows):**
```powershell
$targetProject = "C:\path\to\your-project"
New-Item -ItemType Directory -Force -Path "$targetProject\.agents\skills" | Out-Null
Copy-Item -Path ".agents\skills\emilkowalski-skills\skills\break-ui" -Destination "$targetProject\.agents\skills\" -Recurse -Force
```
