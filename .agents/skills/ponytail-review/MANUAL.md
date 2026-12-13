# Ponytail Review — Skill Manual

| Attribute | Details |
| :--- | :--- |
| **Skill Name** | `ponytail-review` |
| **Bundle** | `ponytail` |
| **Skill Path** | `.agents/skills/ponytail/skills/ponytail-review/` |
| **Upstream Link** | [https://github.com/DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) |
| **License** | MIT |

---

## What It Does

Quality review of a change: is the logic right, is it safe, does it hold under real load, is risky code tested, is it fast enough, and is every line needed. Reads the connected code, not only the diff. Each finding is explained in plain English. Use for "review this", "code review", "review the last commit", "review my PR", "is this over-engineered", /ponytail-review.

### Key Capabilities
- Performs a senior-engineer code review of staged changes, diffs, or PRs.
- Evaluates correctness, trust-boundary safety, load resilience, test coverage, and unnecessary complexity.

---

## Where to Use It

- Before committing or merging pull requests.
- Reviewing AI-generated diffs that may contain speculative abstractions or subtle edge-case bugs.

---

## Bundled Files & Prerequisites

### Included Assets
- Pure Markdown skill (`SKILL.md` + this `MANUAL.md`, no extra helper files).

### Runtime Prerequisites
- None — pure Markdown instructions (no extra packages or binaries required).

---

## Available Commands & Triggers

### Natural-Language Triggers
- `"ponytail review"` / `"review this commit like a senior dev"`
- `"check this diff for over-engineering and bugs"`

### Slash Commands / Directives
- `/ponytail-review` (or invoke naturally via the triggers above)

---

## Example Workflow

1. User invokes `/ponytail-review` on current git changes.
2. Agent inspects `git diff`, checks callers and error paths, and flags missing tests or over-engineered wrappers.
3. Outputs actionable, read-only markdown review findings.

---

## Best Practices & Guardrails

- Stay read-only unless the user asks to apply fixes.
- Prioritize correctness and security defects over style nitpicks.

---

## Copying This Skill to a Target Project

This skill folder is self-contained (including this `MANUAL.md` and any referenced guides/scripts). Copy it one level deep into your project's `.agents/skills/` directory:

**Bash / Zsh (macOS / Linux):**
```bash
TARGET_PROJECT="/path/to/your-project"
mkdir -p "$TARGET_PROJECT/.agents/skills"
cp -r .agents/skills/ponytail/skills/ponytail-review "$TARGET_PROJECT/.agents/skills/"
```

**PowerShell (Windows):**
```powershell
$targetProject = "C:\path\to\your-project"
New-Item -ItemType Directory -Force -Path "$targetProject\.agents\skills" | Out-Null
Copy-Item -Path ".agents\skills\ponytail\skills\ponytail-review" -Destination "$targetProject\.agents\skills\" -Recurse -Force
```
