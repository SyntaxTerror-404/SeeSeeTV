# Performance Optimization — Skill Manual

| Attribute | Details |
| :--- | :--- |
| **Skill Name** | `performance-optimization` |
| **Bundle** | `addyosmani-agent-skills` |
| **Skill Path** | `.agents/skills/addyosmani-agent-skills/skills/performance-optimization/` |
| **Upstream Link** | [https://github.com/addyosmani/agent-skills](https://github.com/addyosmani/agent-skills) |
| **License** | MIT |

---

## What It Does

Optimizes application performance across frontend, backend, queries, and databases. Use when performance requirements exist, when you suspect performance regressions, when Core Web Vitals or load times need improvement, when N+1 query patterns need fixing, or when profiling reveals bottlenecks.

### Key Capabilities
- **Measure-first 5-step workflow:** Guides `Measure → Identify → Fix → Verify → Guard` using synthetic tools (Lighthouse, DevTools) and RUM/backend profiling (`web-vitals`, CrUX, APM, `EXPLAIN ANALYZE`).
- **Symptom-to-bottleneck triage:** Maps slow first loads, sluggish interactions (>50ms long tasks), post-navigation waterfalls, and slow endpoints directly to likely root causes.
- **Frontend performance patterns:** Covers Core Web Vitals targets (LCP ≤ 2.5s, INP ≤ 200ms, CLS ≤ 0.1), responsive/prioritized images, route-level code splitting, React render discipline, and scheduling/font/rendering checks (`references/optimization-patterns.md`, `references/performance-checklist.md`).
- **Backend & database patterns:** Tackles N+1 queries, paginated list endpoints, `EXPLAIN ANALYZE`-verified composite/partial/expression indexes, connection pool sizing/proxying, and keyed/stampede-safe caching.
- **Keep-or-revert discipline & guards:** Re-measures under identical baseline conditions against run-to-run variance, reverts neutral or test-breaking changes, logs every attempt (including reverts), and adds CI/RUM regression guards.

---

## Where to Use It

- Explicit performance targets exist in a spec (Core Web Vitals, load budgets, API p95 SLAs) or users/monitoring report slowness.
- Diagnosing suspected regressions, N+1 queries, ignored SQL indexes, connection pool exhaustion, or oversized bundles.
- Building high-traffic or large-dataset features that require pagination, indexing, or caching design.
- **Not for:** Optimizing code before profiling or measurement demonstrates an actual bottleneck.

---

## Bundled Files & Prerequisites

### Included Assets
- `references/optimization-patterns.md`
- `references/performance-checklist.md`

### Runtime Prerequisites
- None — pure Markdown instructions (no extra packages or binaries required).

---

## Available Commands & Triggers

### Natural-Language Triggers
- `"Profile and optimize [slow page/endpoint/query]"`
- `"Improve Core Web Vitals (LCP, INP, or CLS) on this page"`
- `"Find and fix N+1 queries or slow database queries"`
- `"Set up bundle size and Lighthouse CI performance budgets"`

### Slash Commands / Directives
- `/performance-optimization` (or invoke naturally via the triggers above)

---

## Example Workflow

1. **Measure baseline:** Capture reproducible metrics under controlled conditions (e.g., Lighthouse/DevTools trace, `web-vitals`, APM timing, or `EXPLAIN ANALYZE`).
2. **Identify the bottleneck:** Use the symptom tree to isolate one concrete cause (such as an N+1 loop, missing composite index, or >50ms main-thread task).
3. **Apply a single targeted fix:** Implement the matching fix from `references/optimization-patterns.md` without mixing unrelated optimizations.
4. **Verify & guard:** Re-measure with the same command and conditions; keep the change only if tests stay green and improvement exceeds variance (otherwise revert), log the attempt, and add a CI budget or RUM alert.

---

## Best Practices & Guardrails

- **Measure before optimizing:** Never guess or optimize without profiling data; match baseline and post-fix conditions (e.g., cold vs. warm cache).
- **One change per measurement:** Never bundle multiple optimizations into one benchmark so you can attribute what actually moved the metric.
- **Revert neutral or broken changes:** Gains inside run-to-run variance, regressions, or changes that break/skip tests must be reverted and logged so failed ideas aren't retried.
- **Justify indexes and caches rigorously:** Require `EXPLAIN ANALYZE` before/after plus write-cost consideration for indexes, and explicit key inputs (tenant, locale, viewer), staleness windows, and invalidation/stampede protection for caches.
- **Correctness gates the metric:** Never trade away validation, required freshness, or load-bearing `await`s for speed.

---

## Copying This Skill to a Target Project

This skill folder is self-contained (including this `MANUAL.md` and any referenced guides/scripts). Copy it one level deep into your project's `.agents/skills/` directory:

**Bash / Zsh (macOS / Linux):**
```bash
TARGET_PROJECT="/path/to/your-project"
mkdir -p "$TARGET_PROJECT/.agents/skills"
cp -r .agents/skills/addyosmani-agent-skills/skills/performance-optimization "$TARGET_PROJECT/.agents/skills/"
```

**PowerShell (Windows):**
```powershell
$targetProject = "C:\path\to\your-project"
New-Item -ItemType Directory -Force -Path "$targetProject\.agents\skills" | Out-Null
Copy-Item -Path ".agents\skills\addyosmani-agent-skills\skills\performance-optimization" -Destination "$targetProject\.agents\skills\" -Recurse -Force
```
