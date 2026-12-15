# Ponytail — Skill Manual

| Attribute | Details |
| :--- | :--- |
| **Skill Name** | `ponytail` |
| **Bundle** | `ponytail` |
| **Skill Path** | `.agents/skills/ponytail/skills/ponytail/` |
| **Upstream Link** | [https://github.com/DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) |
| **License** | MIT |

---

## What It Does

Lazy senior dev mode: the smallest change that fully solves the task, and a reply a busy human understands in one read. Use on any coding task (writing, fixing, refactoring, reviewing, choosing dependencies) and when the user says "ponytail", "be lazy", "simplest solution", "yagni", or complains about over-engineering or bloat. Levels: lite, full (default), ultra.

### Key Capabilities
- Enforces minimum viable code: solves the task completely with the smallest readable diff.
- Reuses existing codebase helpers, standard library utilities, and existing dependencies before adding packages.
- Tracks any deliberate shortcut with standardized `shortcut: <limit>, <when to upgrade>` markers.

---

## Where to Use It

- Every coding task where simplicity, YAGNI, and low maintenance surface matter.
- Feature implementations, bug fixes, and refactors where over-engineering or helper sprawl is a risk.

---

## Bundled Files & Prerequisites

### Included Assets
- Pure Markdown skill (`SKILL.md` + this `MANUAL.md`, no extra helper files).

### Runtime Prerequisites
- None — pure Markdown instructions (no extra packages or binaries required).

---

## Available Commands & Triggers

### Natural-Language Triggers
- `"ponytail"` / `"be lazy"` / `"keep it dead simple"`
- `"yagni"` / `"simplest solution"`

### Slash Commands / Directives
- `/ponytail` (or invoke naturally via the triggers above)

---

## Example Workflow

1. User asks to add retry logic to an HTTP client.
2. `ponytail` checks if the project or stdlib already handles retries; writes a clean 12-line backoff loop instead of installing a heavy wrapper library.
3. Summarizes skipped abstractions and any `shortcut:` note in one concise line.

---

## Best Practices & Guardrails

- Never cut validation at trust boundaries, data-loss protection, error handling, accessibility, or security.
- Every non-trivial new branch, parser, or security check still gets a focused test.

---

## Copying This Skill to a Target Project

This skill folder is self-contained (including this `MANUAL.md` and any referenced guides/scripts). Copy it one level deep into your project's `.agents/skills/` directory:

**Bash / Zsh (macOS / Linux):**
```bash
TARGET_PROJECT="/path/to/your-project"
mkdir -p "$TARGET_PROJECT/.agents/skills"
cp -r .agents/skills/ponytail/skills/ponytail "$TARGET_PROJECT/.agents/skills/"
```

**PowerShell (Windows):**
```powershell
$targetProject = "C:\path\to\your-project"
New-Item -ItemType Directory -Force -Path "$targetProject\.agents\skills" | Out-Null
Copy-Item -Path ".agents\skills\ponytail\skills\ponytail" -Destination "$targetProject\.agents\skills\" -Recurse -Force
```
