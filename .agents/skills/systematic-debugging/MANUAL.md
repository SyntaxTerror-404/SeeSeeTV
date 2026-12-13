# Systematic Debugging — Skill Manual

## Metadata Block
- **Bundle**: `superpowers`
- **Skill Path**: `.agents/skills/superpowers/skills/systematic-debugging`
- **Upstream Source**: `https://github.com/obra/superpowers`

---

## What It Does
The **Systematic Debugging** skill is an uncompromising, four-phase scientific debugging framework designed to eliminate guesswork, speculative patches, and symptom-masking fixes. 

When encountering test failures, production crashes, or unexpected behaviors, LLMs habitually jump to proposing immediate code modifications based on surface impressions. This skill enforces an unyielding protocol: **No code modification is permitted until the underlying root cause has been isolated with empirical evidence.**

### The 4 Phases
1. **Phase 1: Root Cause Investigation**:
   - Carefully read all error output and stack traces.
   - Establish reliable, deterministic reproduction steps.
   - Inspect recent changes (`git diff`, recent commits, dependency bumps).
   - In multi-component systems, inject diagnostic boundary logging to observe data entering and leaving each layer.
   - Trace data flow backward from the point of failure to the original origin of corrupted state.
2. **Phase 2: Pattern Analysis**:
   - Locate similar working code in the same repository.
   - Thoroughly read reference implementations (every single line, not skimming).
   - Enumerate all differences between the working and broken paths.
3. **Phase 3: Hypothesis & Minimal Testing**:
   - Formulate a single, explicit hypothesis: *"I hypothesize X is the root cause because Y."*
   - Make the smallest possible isolated test or change to validate or falsify the hypothesis.
4. **Phase 4: Implementation & Verification**:
   - Write a minimal failing automated test that reproduces the bug (Red).
   - Implement the single fix addressing the root cause (Green).
   - Verify that the test passes and the full suite remains green.
   - **The 3-Fix Circuit Breaker**: If 3 successive fix attempts fail, STOP. Do NOT attempt a 4th fix. Question whether the underlying architecture or design pattern is fundamentally flawed.

---

## Where to Use It
Trigger this skill whenever you encounter:
- Any unit, integration, or end-to-end test failure.
- Unexpected runtime errors, exceptions, or crashes.
- Flaky tests or race conditions.
- Build, compilation, or dependency resolution failures.
- Performance regressions or memory leaks.

**Use this ESPECIALLY when:**
- Under intense time pressure (where the urge to guess is strongest).
- A "quick one-line fix" feels immediately obvious.
- A previous fix attempt failed to resolve the problem.

---

## Available Commands & Triggers
- **Triggers**:
  - Direct user requests: "Fix this bug", "Why is this test failing?", "Debug this error".
  - Automatic invocation by `superpowers:using-superpowers` upon detecting errors.
  - Invoked during plan execution when a step's output does not match expected output.
- **Supporting Techniques & Scripts**:
  - `root-cause-tracing.md`: Backward call stack and data-flow tracing technique.
  - `defense-in-depth.md`: Multi-layer validation patterns to prevent recurrence.
  - `condition-based-waiting.md`: Eliminating race conditions and flaky timeouts.
  - `find-polluter.sh`: Script for identifying state-polluting tests in test suites.

---

## Example Workflow

### 1. User Prompt
> "Our CI build is failing on `tests/api/orders.test.ts` with `TypeError: Cannot read properties of undefined (reading 'taxRate')`."

### 2. Agent Process
1. **Phase 1: Root Cause Investigation**:
   - Reads stack trace: error originates in `calculateTotal()` at `src/services/billing.ts:84`.
   - Checks recent commits: commit `f89b1c` updated the region lookup schema.
   - Traces data flow: `orders.test.ts` passes `country: "US"`, which calls `getRegionSettings("US")`. The updated lookup expects `{ countryCode: "US" }`, so it returned `undefined`.
   - Root cause: Interface mismatch between `OrderService` and `RegionService`.
2. **Phase 2: Pattern Analysis**:
   - Inspects `tests/api/invoices.test.ts` where tax calculation succeeds.
   - Notes that `invoices.test.ts` calls `getRegionSettings({ countryCode })`.
3. **Phase 3: Hypothesis**:
   - Hypothesis: Passing `{ countryCode: "US" }` in `OrderService` will provide the required region settings and resolve the `taxRate` undefined error.
4. **Phase 4: Implementation (via TDD)**:
   - Verifies the test fails specifically with the `taxRate` error.
   - Updates `OrderService` to pass the correct object shape.
   - Verifies `orders.test.ts` now passes.
   - Runs full project test suite to verify no regressions.

### 3. Outcome
The bug is eliminated at its root cause without introducing arbitrary null-coalescing workarounds (`region?.taxRate ?? 0`) that mask underlying contract bugs.

---

## Iron Laws, Red Flags & Best Practices

### Hard Gates & Iron Laws
- **THE IRON LAW**: `NO FIXES WITHOUT ROOT CAUSE INVESTIGATION FIRST`. Proposing a fix before completing Phase 1 is strictly forbidden.
- **No Masking Symptoms**: Never wrap broken code in `try/catch` or add fallback defaults (e.g., `|| {}`, `?? 0`) just to silence an error without understanding why the value was bad.
- **The 3-Fix Breaker**: If 3 fixes have failed, do NOT try a 4th fix. Stop and discuss the fundamental architecture with the human partner.
- **Reproduce Before Fixing**: If you cannot trigger the bug deterministically, gather more telemetry rather than guessing.

### Red Flags & Rationalizations to Avoid
| Rationalization | Reality |
| :--- | :--- |
| *"The bug is simple, I don't need a formal process."* | Simple bugs have root causes too. A systematic approach takes 60 seconds and prevents rework. |
| *"Emergency! We don't have time to investigate."* | Guess-and-check thrashing during emergencies wastes far more time than systematic isolation. |
| *"I'll add multiple logging and code fixes at once to save time."* | Changing multiple variables simultaneously prevents identifying what actually worked. |
| *"Just one more quick tweak should do it."* | If you are on attempt #3, the architecture is broken. Stop and question fundamentals. |

### Superpowers Skill Chaining
- **Invoked by**: `superpowers:executing-plans` and `superpowers:subagent-driven-development`.
- **Relies on**: `superpowers:test-driven-development` (for creating failing regression tests) and `superpowers:verification-before-completion`.


---

## Copying This Skill to a Target Project

**Bash / Zsh (macOS / Linux):**
```bash
TARGET_PROJECT="/path/to/your-project"
mkdir -p "$TARGET_PROJECT/.agents/skills"
cp -r .agents/skills/superpowers/skills/systematic-debugging "$TARGET_PROJECT/.agents/skills/"
```

**PowerShell (Windows):**
```powershell
$targetProject = "C:\path\to\your-project"
New-Item -ItemType Directory -Force -Path "$targetProject\.agents\skills" | Out-Null
Copy-Item -Path ".agents\skills\superpowers\skills\systematic-debugging" -Destination "$targetProject\.agents\skills\" -Recurse -Force
```
