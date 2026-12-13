# Codebase Design — Skill Manual

| Metadata | Details |
| :--- | :--- |
| **Bundle** | `mattpocock-skills` |
| **Skill Path** | `.agents/skills/mattpocock-skills/skills/codebase-design` |
| **Upstream Source** | [https://github.com/mattpocock/skills](https://github.com/mattpocock/skills) |
| **Disable Model Invocation** | `false` |

---

## What It Does

`codebase-design` provides the foundational architectural vocabulary and engineering mental models for designing **deep modules**: modules that encapsulate substantial behavior behind a compact, stable interface placed at a clean seam.

The skill establishes precise, unambiguous architectural terms:
- **Module**: Any unit with an interface and an implementation, scale-agnostic (a function, a class, a package, or an entire slice). Replaces ambiguous terms like "service", "component", or "unit".
- **Interface**: Everything a caller must understand to use the module correctly (type signatures, ordering constraints, invariants, error modes, configuration, and performance traits). Replaces the narrower concept of an API or type signature.
- **Implementation**: The internal code body of a module.
- **Depth**: The leverage of the interface—the quantity of behavior exercised per unit of interface complexity a caller must learn.
- **Seam** (Michael Feathers): A location where behavior can be altered without editing that location; the exact point where a module's interface lives.
- **Adapter**: A concrete entity satisfying an interface at a seam (e.g., a Postgres database adapter or an in-memory test fake).
- **Leverage**: The caller benefit of depth (high capability returned for minimal interface learning).
- **Locality**: The maintainer benefit of depth (fixes, changes, and invariants remain concentrated in one place instead of scattered across call sites).

---

## Where to Use It

- **Interface Design & Refactoring**: Designing a new subsystem, library, or core abstraction.
- **Restructuring Shallow Code**: Collapsing pass-through layers, anemic services, and boilerplates where interfaces mirror implementations 1:1.
- **Improving Testability**: Redesigning code where tests require complex mocking setups or violate encapsulation.
- **AI-Navigability Optimization**: Structuring codebase modules so autonomous agents can discover, reason about, and modify code without sprawling context loads.

---

## Available Commands & Triggers

- **Natural Language Triggers**:
  - "Design the interface for our new caching layer using deep modules."
  - "Evaluate the depth and seams of this module."
  - "Apply codebase-design principles to refactor this service."
  - Pulled in automatically by `/improve-codebase-architecture`, `/tdd`, and `/grill-with-docs`.

---

## Example Workflow

### Scenario: Redesigning a bloated, shallow payment handling module.

1. **User Prompt**:
   > `Our checkout service has 14 different payment helper functions that pass data back and forth to Stripe. How can we redesign this with deep modules?`

2. **Agent Behavior**:
   - Analyzes current shallow interface: Callers must orchestrate tokens, customer IDs, idempotency keys, and retry loops manually.
   - Applies **The Deletion Test**: If individual helpers are deleted, the complexity simply scatters into checkout handlers.
   - Proposes a deep interface: A single `PaymentProcessor` module with one primary method: `charge(order: Order, paymentMethod: PaymentMethod): Promise<PaymentResult>`.
   - Establishes a clean seam with two adapters: `StripePaymentAdapter` and `InMemoryPaymentFake`.
   - Ensures dependencies are injected and side effects are returned as domain results.

3. **Output**:
   ```markdown
   ### Proposed Deep Module: PaymentProcessor

   **Current State (Shallow Module)**:
   - Interface: 14 exposed methods, 6 data transfer objects.
   - Leakage: Callers manage webhook registration, idempotency hashing, and retry policies.

   **Deep Module Proposal**:
   - **Interface**:
     ```typescript
     interface PaymentProcessor {
       charge(intent: PaymentIntent): Promise<PaymentReceipt>;
     }
     ```
   - **Internal Depth**: Encapsulates currency conversion, idempotency caching, provider retries, and audit logging behind the interface.
   - **Seam**: Placed between checkout domain logic and third-party payment gateways.
   - **Adapters**:
     - `StripePaymentAdapter`: Production integration.
     - `FakePaymentAdapter`: Deterministic in-memory adapter for integration tests.
   - **Leverage**: Callers learn 1 method instead of 14; changes to Stripe API remain 100% local.
   ```

---

## Core Principles & Best Practices

- **Deep vs. Shallow**:
  - *Deep Module*: Small interface + deep implementation.
  - *Shallow Module*: Large interface + thin implementation (pass-throughs, anemic wrappers). Avoid shallow modules.
- **Depth is on the Interface, Not the Implementation**: A deep module may internally consist of multiple private functions or classes; callers and tests only interact with the unified interface.
- **The Deletion Test**: If deleting a module causes complexity to vanish entirely, it was pass-through fluff. If deleting it forces complexity to scatter across N callers, it was earning its keep.
- **The Interface is the Test Surface**: Callers and tests cross the exact same seam. If unit tests must bypass the interface to inspect private internals, the module shape is flawed.
- **Seam Discipline**: One adapter is a hypothetical seam; two adapters (e.g. real vs. in-memory test fake) validate a real seam.
- **Design for Testability**:
  1. Accept dependencies; do not construct them internally.
  2. Return pure results and state changes; do not produce uncontrolled side effects.
  3. Minimize interface surface area to keep test harnesses trivial.
- **Companion Skills**:
  - `/improve-codebase-architecture`: Scans codebases for deepening opportunities using this vocabulary.
  - `/tdd`: Drives the implementation of deep modules test-first.
  - `/domain-modeling`: Provides domain concepts that inform module names and seams.


---

## Copying This Skill to a Target Project

**Bash / Zsh (macOS / Linux):**
```bash
TARGET_PROJECT="/path/to/your-project"
mkdir -p "$TARGET_PROJECT/.agents/skills"
cp -r .agents/skills/mattpocock-skills/skills/codebase-design "$TARGET_PROJECT/.agents/skills/"
```

**PowerShell (Windows):**
```powershell
$targetProject = "C:\path\to\your-project"
New-Item -ItemType Directory -Force -Path "$targetProject\.agents\skills" | Out-Null
Copy-Item -Path ".agents\skills\mattpocock-skills\skills\codebase-design" -Destination "$targetProject\.agents\skills\" -Recurse -Force
```
