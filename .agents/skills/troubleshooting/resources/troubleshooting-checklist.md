# Error Handling & Troubleshooting Audit Checklist

Use this checklist when auditing existing codebases, conducting code reviews, or investigating production incidents.

---

## 1. Quick Incident Triage
When investigating a live bug or production error:
- [ ] **Find the Correlation ID / Trace ID**: Trace the request across distributed services using OpenTelemetry or server request logs.
- [ ] **Inspect the Root Cause**: Look at the deepest nested exception (`__cause__` in Python, `.cause` in JS/TS, `%w` unwrap in Go).
- [ ] **Check Error Rate & Blast Radius**: Is this isolated to a single tenant/user, or is downstream service saturation causing widespread cascading failures?
- [ ] **Identify the Error Category**:
  - [ ] Transient network/timeout $\rightarrow$ Check upstream health and retry configuration.
  - [ ] Throttling / 429 $\rightarrow$ Check rate limits and exponential backoff.
  - [ ] Data validation / 422 $\rightarrow$ Inspect recent client payloads or schema migrations.
  - [ ] Programming bug (500 / Panic / NullPointer) $\rightarrow$ Add regression test, fix null-check/type invariant.

---

## 2. Code Review & Architecture Checklist

### Catching & Propagation
- [ ] Are exceptions caught at the layer that can actually handle them?
- [ ] Are we catching specific exception types instead of generic `catch (e)` or `except Exception`?
- [ ] Are caught exceptions properly re-thrown with context (`from e` in Python, `{ cause }` in TS, `%w` in Go)?
- [ ] Are any catch blocks empty or silently discarding errors?

### Logging & Observability
- [ ] Is every error logged **only once** at the system boundary? (No log-and-rethrow anti-pattern).
- [ ] Are expected operational events (e.g., entity not found, validation error) logged at `WARN` or `INFO` rather than triggering alert-level `ERROR` logs?
- [ ] Are sensitive tokens, passwords, credit card numbers, or PII sanitized before logging?
- [ ] Does the error response returned to external clients avoid leaking internal stack traces or database schema names?

### Resource Management & Leaks
- [ ] Are database connections, transactions, sockets, and file handles protected with deterministic cleanup (`defer`, `using`, `with`, `try-finally`)?
- [ ] If an operation fails halfway through, is the transaction rolled back cleanly?

### Async & Concurrency
- [ ] Are all promises awaited or handled with `.catch()`?
- [ ] Are parallel operations using `Promise.allSettled()` instead of `Promise.all()` where partial success is acceptable?
- [ ] In Go, are all background goroutines protected against unhandled panics with `recover()`?

### Resilience & Boundary Integrations
- [ ] Do external HTTP/RPC calls have explicit, aggressive timeouts set?
- [ ] Are transient operations backed by exponential backoff with full jitter?
- [ ] Does repeated failure of a non-critical downstream integration trigger a circuit breaker and graceful degradation?
