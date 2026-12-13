# Api And Interface Design — Skill Manual

| Attribute | Details |
| :--- | :--- |
| **Skill Name** | `api-and-interface-design` |
| **Bundle** | `addyosmani-agent-skills` |
| **Skill Path** | `.agents/skills/addyosmani-agent-skills/skills/api-and-interface-design/` |
| **Upstream Link** | [https://github.com/addyosmani/agent-skills](https://github.com/addyosmani/agent-skills) |
| **License** | MIT |

---

## What It Does

Guides stable API and interface design. Use when designing APIs, module boundaries, or any public interface. Use when creating REST or GraphQL endpoints, defining type contracts between modules, or establishing boundaries between frontend and backend.

### Key Capabilities
- **Contract-First Interface Design**: Defines explicit TypeScript contracts, discriminated unions, separate input/output types, and branded ID types before writing implementation code.
- **REST & Error Semantics Standardization**: Establishes consistent plural-noun resource URLs, pagination, filtering, `PATCH` partial updates, predictable naming conventions, and a single `APIError` response shape and status-code mapping.
- **Boundary-Only Validation**: Validates user inputs, form submissions, env configuration, and untrusted third-party API responses at system edges while trusting validated internal types.
- **Idempotency Key Enforcement**: Designs client/intent-derived `Idempotency-Key` handling using atomic unique-constraint claims, payload-hash mismatch rejection (`422`), explicit in-flight duplicate handling (`409`, bounded wait, or `202`), and retention outliving the longest retry/DLQ window.
- **Backward-Compatible Evolution**: Applies Hyrum's Law, the One-Version Rule, and additive-over-modifying schema changes (with `deprecation-and-migration` for removals).

---

## Where to Use It

- When designing new REST or GraphQL API endpoints, pagination, filtering, and error schemas.
- When defining module boundaries, frontend-backend type contracts, or component prop interfaces.
- When implementing retry-safe mutations that accept `Idempotency-Key` headers.
- When updating database-backed API shapes or evolving existing public interfaces without breaking consumers.

---

## Bundled Files & Prerequisites

### Included Assets
- Pure Markdown skill (`SKILL.md` + this `MANUAL.md`, no extra helper files).

### Runtime Prerequisites
- None — pure Markdown instructions (no extra packages or binaries required).

---

## Available Commands & Triggers

### Natural-Language Triggers
- `"Design the REST endpoints and TypeScript contracts for this feature."`
- `"Review this API design for consistent error handling, pagination, and naming."`
- `"How should we implement idempotency keys for our mutation or payment endpoint?"`
- `"Extend this public interface with new fields without breaking existing consumers."`

### Slash Commands / Directives
- `/api-and-interface-design` (or invoke naturally via the triggers above)

---

## Example Workflow

1. **Define the contract first**: Specify typed input/output interfaces (`CreateTaskInput` vs. `Task`, branded IDs, discriminated unions) and plural-noun REST endpoints (`GET/POST /api/tasks`, `PATCH /api/tasks/:id`) before implementing handlers.
2. **Standardize errors & boundary validation**: Validate incoming payloads and third-party API responses at the route/edge, returning a uniform `APIError` structure (`code`, `message`, `details`).
3. **Harden state-changing endpoints**: Claim `Idempotency-Key` atomically via a unique constraint, reject reused keys with differing payloads (`422`), choose a deliberate in-flight duplicate response (`409`, bounded wait, or `202`), and set key retention longer than the longest DLQ/retry chain.
4. **Verify compatibility**: Confirm list endpoints are paginated, schema extensions are additive and optional, naming is consistent, and no undocumented quirks leak into observable behavior.

---

## Best Practices & Guardrails

- **Assume Hyrum's Law**: Any observable behavior—error wording, ordering, timing—becomes a de facto contract; avoid leaking implementation details and follow the One-Version Rule.
- **Never mix error patterns**: Do not throw in one endpoint, return `null` in another, and return `{ error }` in a third.
- **Never use check-then-act for idempotency**: A `SELECT` followed by an `INSERT` is a race condition; enforce uniqueness atomically and reject payload mismatches loudly.
- **Treat third-party API data as untrusted**: Always validate external responses at the system boundary before using them in logic, rendering, or decisions.

---

## Copying This Skill to a Target Project

This skill folder is self-contained (including this `MANUAL.md` and any referenced guides/scripts). Copy it one level deep into your project's `.agents/skills/` directory:

**Bash / Zsh (macOS / Linux):**
```bash
TARGET_PROJECT="/path/to/your-project"
mkdir -p "$TARGET_PROJECT/.agents/skills"
cp -r .agents/skills/addyosmani-agent-skills/skills/api-and-interface-design "$TARGET_PROJECT/.agents/skills/"
```

**PowerShell (Windows):**
```powershell
$targetProject = "C:\path\to\your-project"
New-Item -ItemType Directory -Force -Path "$targetProject\.agents\skills" | Out-Null
Copy-Item -Path ".agents\skills\addyosmani-agent-skills\skills\api-and-interface-design" -Destination "$targetProject\.agents\skills\" -Recurse -Force
```
