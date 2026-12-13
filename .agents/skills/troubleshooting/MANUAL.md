# Troubleshooting (Error Handling Patterns) — Skill Manual

| Attribute | Details |
| :--- | :--- |
| **Skill Name** | `troubleshooting` |
| **Skill Path** | `.agents/skills/troubleshooting/skills/troubleshooting/` |
| **Category** | Application Reliability & Systems Architecture / Error Resilience & Incident Diagnostics |
| **Upstream Link** | *Custom Generated via Gemini Skill Creator* |

---

## What It Does

`troubleshooting` equips the agent with industrial-grade error handling, fault tolerance, and incident diagnostic strategies across languages (TypeScript/Node.js, Python, Go, Rust, and C#).

It moves systems beyond brittle `try/catch` hacks toward robust resilience patterns:
- **Philosophical Stratification**: Differentiates when to use **Exceptions** (unexpected infrastructure failures), **Result Types / Discriminated Unions** (expected domain business outcomes), **Options/Maybes** (nullable absence), or **Panics** (unrecoverable programmer invariant violations).
- **Causal Context Chaining**: Preserves the complete causal tree (`from e` in Python, `{ cause }` in modern JavaScript/TypeScript, `%w` error wrapping in Go) so root causes are never severed.
- **Log Once at Boundary**: Outlaws the ubiquitous "log-and-rethrow" anti-pattern that spams telemetry pipelines with redundant stack traces.
- **Distributed Resilience Patterns**: Provides concrete templates for Exponential Backoff with Full Jitter, Circuit Breakers (`Closed`, `Open`, `Half-Open`), and Fallbacks.
- **RFC 7807 Compliant API Errors**: Enforces standardized Problem Details payloads for HTTP/REST services.

---

## Where to Use It

1. **Designing API Error Contracts**: Structuring consistent error payloads, error code hierarchies, and HTTP status codes for client-facing REST, tRPC, or GraphQL APIs.
2. **Debugging Production Incidents**: Triage workflows for tracing correlation IDs, evaluating blast radius, and distinguishing transient network drops from systemic failures.
3. **Hardening Distributed & Async Workflows**: Introducing circuit breakers around flaky third-party integrations (Stripe, Twilio, external AI APIs) and managing concurrent `Promise.allSettled()` flows.
4. **Code Quality Audits & Refactoring**: Auditing legacy code for resource leaks, unhandled promise rejections, swallowed exceptions, or catch-all masks.

---

## Available Commands & Triggers

### Natural-Language Triggers
- `"implement robust error handling for this service"`
- `"troubleshoot this production bug / stack trace"`
- `"design a custom error taxonomy for our API"`
- `"audit error propagation and resource cleanup in this module"`
- `"add retry with exponential backoff and circuit breaker"`
- `"refactor this code from exceptions to Result types"`

### Bundled Reference Resources
- `references/details.md`: Comprehensive language-specific reference implementations (TypeScript, Python, Go, Rust) and resilience algorithms.
- `resources/troubleshooting-checklist.md`: 2-part rapid incident triage checklist and code review audit.
- `resources/error-taxonomy-template.md`: Ready-to-use RFC 7807 JSON error schema and taxonomy dictionary.

---

## Example Workflow

### Scenario: Hardening an Unreliable External Payment Gateway Integration

#### 1. User Prompt
> "Our payment gateway occasionally times out or returns 502s during traffic spikes, crashing the checkout worker. Implement resilient error handling with retries and circuit breaker."

#### 2. Behind the Scenes (Agent Action)
1. **Classify Failure Modes**:
   - Recoverable: HTTP 502, 503, 504, connection reset, socket timeout $\rightarrow$ Eligible for retry with exponential backoff and full jitter.
   - Domain Rejection: HTTP 400, 402 (card declined), 422 $\rightarrow$ Return deterministic typed `Result.err(CardDeclined)`.
   - Critical Invariant: Missing API secret $\rightarrow$ Throw unrecoverable configuration error.
2. **Define Error Taxonomy**:
   - Scaffolds `PaymentError` hierarchy extending `ApplicationError`.
3. **Implement Resilient Flow**:
   - Integrates Exponential Backoff with Full Jitter:
     $$\text{sleep} = \text{random}(0, \min(M, B \times 2^{\text{attempt}}))$$
   - Wraps external HTTP call in a Circuit Breaker that transitions to `Open` state after 5 consecutive failures, avoiding thread starvation.
4. **Log at Boundary**:
   - Logs failure with request ID, order ID, and attempt number once at the route handler level; returns clean RFC 7807 payload to the frontend.
5. **Add Failure Tests**:
   - Simulates 3 consecutive gateway 504 timeouts to verify exponential backoff before successful 4th attempt.

---

## Key Rules, Bundled Resources & Best Practices

### Critical Invariants & Anti-Patterns Avoided
- **Never Log and Re-throw**: Either handle and log the error, OR wrap and propagate it up the stack. Doing both floods log aggregators with duplicate noise.
- **No Empty Catch Blocks**: Never swallow an exception silently. If an error is truly benign, document the justification with an explicit inline comment.
- **Fail Fast**: Validate parameters and preconditions immediately upon function entry. Do not perform expensive database queries or state changes before asserting input validity.
- **Deterministic Resource Cleanup**: Always wrap file handles, database transactions, and network locks in `defer`, `using`, `with`, or `try/finally` blocks to guarantee cleanup under failure.
- **Log Severity Calibration**: Reserve `ERROR` for unexpected failures requiring engineering intervention. Domain errors (invalid password, item out of stock, 404 not found) must log at `WARN` or `INFO`.

### Bundled Resources in `.agents/skills/troubleshooting/skills/troubleshooting/`
- `references/details.md`: Multi-language implementations of Result types, Circuit Breakers, and Backoff algorithms.
- `resources/troubleshooting-checklist.md`: Rapid incident triage rubric and thorough PR code review checklist.
- `resources/error-taxonomy-template.md`: RFC 7807 Problem Details template and error codes catalog.

### Combining with Other Skills
- **With `planning`**: Use `troubleshooting` to define the 5 Review Focus edge cases and error assertions during TDD planning.
- **With `impeccable`**: Feed structured RFC 7807 API error details into `impeccable harden` and `impeccable clarify` to render helpful, actionable frontend error states.


---

## Copying This Skill to a Target Project

**Bash / Zsh (macOS / Linux):**
```bash
TARGET_PROJECT="/path/to/your-project"
mkdir -p "$TARGET_PROJECT/.agents/skills"
cp -r .agents/skills/troubleshooting/skills/troubleshooting "$TARGET_PROJECT/.agents/skills/"
```

**PowerShell (Windows):**
```powershell
$targetProject = "C:\path\to\your-project"
New-Item -ItemType Directory -Force -Path "$targetProject\.agents\skills" | Out-Null
Copy-Item -Path ".agents\skills\troubleshooting\skills\troubleshooting" -Destination "$targetProject\.agents\skills\" -Recurse -Force
```
