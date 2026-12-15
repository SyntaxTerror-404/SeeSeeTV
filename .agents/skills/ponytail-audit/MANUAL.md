# Ponytail Audit — Skill Manual

| Attribute | Details |
| :--- | :--- |
| **Skill Name** | `ponytail-audit` |
| **Bundle** | `ponytail` |
| **Skill Path** | `.agents/skills/ponytail/skills/ponytail-audit/` |
| **Upstream Link** | [https://github.com/DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) |
| **License** | MIT |

---

## What It Does

Quality audit of a whole repo: bugs, security holes, what breaks under real load, risky code without tests, slow paths, and what to delete, merge or split. Ranked, each finding explained in plain English. One-shot report, changes nothing. Use for "audit this codebase", "review the whole repo", "find bloat", "what can I delete", /ponytail-audit.

### Key Capabilities
- Scans the repository for real bugs, security holes, high-load bottlenecks, untested risky code, and deletable dead code.
- Ranks findings by blast radius and deletion/merge impact.

---

## Where to Use It

- Pre-release repository hardening or periodic technical-debt cleanup sprints.
- Inheriting an unfamiliar or bloated codebase.

---

## Bundled Files & Prerequisites

### Included Assets
- Pure Markdown skill (`SKILL.md` + this `MANUAL.md`, no extra helper files).

### Runtime Prerequisites
- None — pure Markdown instructions (no extra packages or binaries required).

---

## Available Commands & Triggers

### Natural-Language Triggers
- `"ponytail audit"` / `"audit this repo for bloat and bugs"`
- `"what can I delete or simplify across the repo?"`

### Slash Commands / Directives
- `/ponytail-audit` (or invoke naturally via the triggers above)

---

## Example Workflow

1. User runs `/ponytail-audit` on a service repository.
2. Agent traces entry points, hot paths, trust boundaries, and unused abstractions.
3. Outputs a prioritized report listing security/correctness fixes first and safe deletions second.

---

## Best Practices & Guardrails

- Read-only audit by default unless edits are explicitly approved.
- Distinguish dead code from dynamically loaded or entry-point symbols before recommending deletion.

---

## Copying This Skill to a Target Project

This skill folder is self-contained (including this `MANUAL.md` and any referenced guides/scripts). Copy it one level deep into your project's `.agents/skills/` directory:

**Bash / Zsh (macOS / Linux):**
```bash
TARGET_PROJECT="/path/to/your-project"
mkdir -p "$TARGET_PROJECT/.agents/skills"
cp -r .agents/skills/ponytail/skills/ponytail-audit "$TARGET_PROJECT/.agents/skills/"
```

**PowerShell (Windows):**
```powershell
$targetProject = "C:\path\to\your-project"
New-Item -ItemType Directory -Force -Path "$targetProject\.agents\skills" | Out-Null
Copy-Item -Path ".agents\skills\ponytail\skills\ponytail-audit" -Destination "$targetProject\.agents\skills\" -Recurse -Force
```
