# Incremental Implementation — Skill Manual

| Attribute | Details |
| :--- | :--- |
| **Skill Name** | `incremental-implementation` |
| **Bundle** | `addyosmani-agent-skills` |
| **Skill Path** | `.agents/skills/addyosmani-agent-skills/skills/incremental-implementation/` |
| **Upstream Link** | [https://github.com/addyosmani/agent-skills](https://github.com/addyosmani/agent-skills) |
| **License** | MIT |

---

## What It Does

Delivers changes incrementally in thin, verifiable slices. Use when implementing any feature or change that touches more than one file, or when picking up the next task from a plan. Use when rolling a change out behind a feature flag, when you're about to write a large amount of code at once, or when a task feels too big to land in one step.

### Key Capabilities
- **Vertical, contract-first, and risk-first slicing:** Breaks multi-file work into thin end-to-end slices (DB + API + UI), contract-first parallel tracks, or risk-first spikes that validate the hardest unknown early.
- **Disciplined increment cycle:** Executes each slice through `Implement → Test → Verify → Commit → Next slice`, ensuring the project compiles and tests pass at every boundary.
- **Simplicity & scope enforcement:** Enforces Rule 0 (Simplicity First — defer abstractions until a third use case demands them) and Rule 0.5 (Scope Discipline — modify only what the task requires and log unrelated findings separately).
- **Safe rollout & reversibility:** Guides feature-flagging incomplete user-facing work, safe opt-in defaults, and additive, rollback-friendly commits.
- **Definition of Done gate:** Pairs per-increment verification (tests, build, typecheck, lint) with the standing project-wide Definition of Done (`references/definition-of-done.md`).

---

## Where to Use It

- Implementing any multi-file feature or executing tasks sequentially from a plan or task breakdown.
- Refactoring existing code or tackling changes likely to exceed ~100 lines before testing.
- Shipping incomplete features incrementally behind feature flags while keeping the main branch working.
- **Not for:** Trivial single-file, single-function edits where scope is already minimal.

---

## Bundled Files & Prerequisites

### Included Assets
- `references/definition-of-done.md`

### Runtime Prerequisites
- None — pure Markdown instructions (no extra packages or binaries required).

---

## Available Commands & Triggers

### Natural-Language Triggers
- `"Implement Task [N] incrementally in small verifiable slices"`
- `"Build this feature slice by slice behind a feature flag"`
- `"Start with the schema and API slice and verify before touching the UI"`
- `"Break this large change into small tested commits"`

### Slash Commands / Directives
- `/incremental-implementation` (or invoke naturally via the triggers above)

---

## Example Workflow

1. **Define the first thin slice:** Scope the increment to one logical path (e.g., task creation schema + API endpoint + tests), explicitly excluding UI and unrelated files.
2. **Implement simply:** Write the straightforward, minimal code needed for that slice without speculative abstractions.
3. **Test & verify:** Run the repository's test suite, build, typechecker, and linter to confirm nothing is broken and the slice works.
4. **Commit & continue:** Make an atomic, rollback-friendly commit, then proceed to the next slice (e.g., list, edit, delete) until the full feature clears `references/definition-of-done.md`.

---

## Best Practices & Guardrails

- **Never batch testing to the end:** Do not write more than ~100 lines of code without running tests; keep the codebase compilable after every increment.
- **Strict scope discipline:** Touch only what the current slice requires—never mix unrelated refactors, import cleanups, or unrequested features into a feature slice.
- **One logical change per commit:** Keep feature code, refactors, and deletions in separate commits so every increment is independently revertable.
- **Defer premature abstractions:** Prefer straightforward code over generic frameworks until a third concrete use case justifies extracting a shared pattern.
- **Skip redundant verification loops:** Re-run build/test commands after code changes that affect them, not twice in a row on unchanged code.

---

## Copying This Skill to a Target Project

This skill folder is self-contained (including this `MANUAL.md` and any referenced guides/scripts). Copy it one level deep into your project's `.agents/skills/` directory:

**Bash / Zsh (macOS / Linux):**
```bash
TARGET_PROJECT="/path/to/your-project"
mkdir -p "$TARGET_PROJECT/.agents/skills"
cp -r .agents/skills/addyosmani-agent-skills/skills/incremental-implementation "$TARGET_PROJECT/.agents/skills/"
```

**PowerShell (Windows):**
```powershell
$targetProject = "C:\path\to\your-project"
New-Item -ItemType Directory -Force -Path "$targetProject\.agents\skills" | Out-Null
Copy-Item -Path ".agents\skills\addyosmani-agent-skills\skills\incremental-implementation" -Destination "$targetProject\.agents\skills\" -Recurse -Force
```
