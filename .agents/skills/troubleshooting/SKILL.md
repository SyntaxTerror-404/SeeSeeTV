---
name: troubleshooting
description: Master error handling patterns across languages including exceptions, Result types, error propagation, and graceful degradation to build resilient applications. Use when implementing error handling, designing APIs, or improving application reliability.
---

# Error Handling Patterns

Build resilient applications with robust error handling strategies that gracefully handle failures and provide excellent debugging experiences.

## When to Use This Skill
- Implementing error handling in new features or services.
- Designing error-resilient APIs and domain contracts.
- Debugging production issues and troubleshooting system failures.
- Improving application reliability, fault tolerance, and observability.
- Creating clear, actionable error messages for both users and developers.
- Implementing retry, circuit breaker, timeout, and fallback patterns.
- Handling asynchronous, concurrent, or stream-based errors.
- Building fault-tolerant distributed systems and boundary integrations.

---

## Workflow

When adding error handling, reviewing code, or troubleshooting errors, follow this 6-step checklist:

- [ ] **Step 1: Categorize & Classify** — Identify whether each failure mode is *recoverable* (transient network, validation, rate limits) or *unrecoverable* (programming bugs, memory exhaustion).
- [ ] **Step 2: Choose Strategy** — Select the appropriate paradigm: Exceptions for exceptional/unexpected failures, Result/Either types for anticipated domain failures, or Fail-Fast Panics for programmer invariants.
- [ ] **Step 3: Define Error Taxonomy & Hierarchy** — Model domain-specific errors with strong typing, specific error codes, and rich metadata.
- [ ] **Step 4: Implement Resilient Flow** — Validate inputs early (fail fast), guarantee resource cleanup (`defer`, `using`, `try-finally`), and apply retries/circuit breakers where appropriate.
- [ ] **Step 5: Preserve Context & Log Accurately** — Wrap errors with contextual information and causal chains (`from e` or `%w`). Log once at the handling boundary; never log-and-rethrow.
- [ ] **Step 6: Verify Failure Scenarios** — Write unit and integration tests simulating failure modes, timeouts, transient faults, and async rejections.

---

## Core Concepts

### 1. Error Handling Philosophies

| Philosophy | Mechanism | Characteristics | Best Suited For |
| :--- | :--- | :--- | :--- |
| **Exceptions** | `try / catch / throw` | Disrupts normal control flow; bubbles up call stack automatically. | Unexpected faults, infrastructure outages, deep call-stack errors. |
| **Result Types** | `Result<T, E>` / Discriminated Union | Explicit in function signature; compiler forces caller to handle failures. | Expected domain errors, input validation, functional pipelines. |
| **Error Codes** | Return values (C-style, Go tuples) | Explicit return values; requires disciplined manual checking. | Low-level systems, performance-critical loops, Go idioms. |
| **Option / Maybe** | `Option<T>` / `T?` | Represents presence or absence without dedicated error payload. | Missing dictionary keys, lookup misses, nullable returns. |

#### When to Use Each
- **Exceptions**: Use for unexpected conditions, infrastructure failures (database down, disk full), or violations of preconditions that caller cannot reasonably prevent.
- **Result Types**: Use for expected alternative outcomes, validation errors, business rule rejections, and domain workflows where failure is part of normal operation.
- **Panics / Crashes**: Use exclusively for unrecoverable state corruption, violated programmer invariants, or fatal bootstrap errors.

---

### 2. Error Categories

#### Recoverable Errors
Failures that the application can anticipate, handle, or recover from:
- **Network timeouts & transient blips** (mitigate with exponential backoff retries).
- **Missing files or cache misses** (mitigate with fallbacks or default initialization).
- **Invalid user input or malformed payloads** (mitigate with clear validation feedback).
- **API rate limits** (mitigate with `Retry-After` throttling or client rate limiters).

#### Unrecoverable Errors
Catastrophic faults where safe execution cannot continue:
- **Out of Memory (OOM)** and stack overflows.
- **Corrupted state or memory invariants**.
- **Programming bugs** (null dereference, index out of bounds, type errors).

---

## Best Practices

1. **Fail Fast**: Validate preconditions, inputs, and environment configurations immediately. Reject invalid input before allocating resources or mutating state.
2. **Preserve Context & Causality**: Never discard the underlying cause. Always chain the original error with contextual metadata (request ID, entity ID, attempted operation).
3. **Meaningful Messages**: Deliver actionable messages. Explain *what failed*, *why it failed*, and *how to remediate* or who to contact.
4. **Log Appropriately (Handle OR Log, Never Both)**:
   - Log once at the handling boundary.
   - Do NOT log an error and re-throw it—this floods logs with redundant stack traces.
   - Expected operational failures (e.g., 404s, invalid passwords) should log at `WARN` or `INFO`, not `ERROR`.
5. **Handle at the Right Level**: Catch an error only if the current layer can meaningfully remediate it (retry, return fallback, translate to domain error). If you cannot handle it, propagate it.
6. **Guarantee Resource Cleanup**: Always release locks, database connections, and file handles using deterministic cleanup mechanisms (`try-finally`, Python `with`, Go `defer`, C# `using`, Rust RAII).
7. **Don't Swallow Errors**: Avoid empty catch blocks. If an error is truly benign, add a clear comment explaining why ignoring it is safe.
8. **Type-Safe Errors**: Define custom error hierarchies or typed error variants rather than throwing generic strings or catch-all base exceptions.

---

## Canonical Implementation Example

Here is a reference pattern demonstrating input validation, domain error taxonomy, causal chaining, resource safety, and clean boundary handling:

```python
from dataclasses import dataclass
from typing import Optional, Dict, Any
import logging

logger = logging.getLogger(__name__)

# Base domain exception
class ApplicationError(Exception):
    """Base exception for all domain and operational errors."""
    def __init__(self, message: str, code: str = "INTERNAL_ERROR", details: Optional[Dict[str, Any]] = None):
        super().__init__(message)
        self.code = code
        self.details = details or {}

class ValidationError(ApplicationError):
    def __init__(self, message: str, field: Optional[str] = None):
        super().__init__(message, code="VALIDATION_FAILED", details={"field": field} if field else {})

class NotFoundError(ApplicationError):
    def __init__(self, resource: str, resource_id: str):
        super().__init__(f"{resource} '{resource_id}' was not found.", code="NOT_FOUND", details={"resource": resource, "id": resource_id})

class ExternalServiceError(ApplicationError):
    def __init__(self, message: str, service: str, details: Optional[Dict[str, Any]] = None):
        super().__init__(message, code="EXTERNAL_SERVICE_ERROR", details={"service": service, **(details or {})})


def process_order(order_id: str) -> Order:
    """Process order with comprehensive, layered error handling."""
    # 1. Fail Fast: Validate input early
    if not order_id or not order_id.strip():
        raise ValidationError("Order ID is required", field="order_id")

    # 2. Domain lookup
    order = db.get_order(order_id)
    if not order:
        raise NotFoundError("Order", order_id)

    # 3. External integration with causal wrapping
    try:
        payment_result = payment_service.charge(order.total)
    except PaymentServiceError as e:
        # Wrap external error preserving cause and domain context
        raise ExternalServiceError(
            "Payment processing failed for order.",
            service="payment_service",
            details={"order_id": order_id, "amount": order.total}
        ) from e

    # 4. State update
    order.status = "completed"
    order.payment_id = payment_result.id
    db.save(order)

    return order
```

---

## Common Pitfalls & How to Avoid Them

| Anti-Pattern | Why It Is Harmful | Correct Pattern |
| :--- | :--- | :--- |
| **Catching Too Broadly**<br>`except Exception:` / `catch (e)` | Catches typos, syntax bugs, and unexpected system errors, masking root causes. | Catch specific, expected exception classes (`except (IOError, TimeoutError):`). |
| **Empty Catch Blocks**<br>`catch (err) {}` | Silently swallows failures, leading to phantom state corruption and impossible debugging. | Handle gracefully, record telemetry, or re-throw. Never silence without documentation. |
| **Logging and Re-throwing**<br>`logger.error(e); throw e;` | Duplicates logs at every stack frame, cluttering logs and inflating alerting metrics. | Either handle and log at the boundary, OR wrap and re-throw with context. |
| **Resource Leaks** | Leaving unclosed connections, file descriptors, or open transactions on error. | Use deterministic resource management: `with`, `defer`, `finally`, `using`. |
| **Vague Error Messages**<br>`"Error occurred"` | Provides zero diagnostic value to developers and confuses end users. | Describe *what* failed, *which entity* was involved, and *why* it failed. |
| **Returning Raw Error Codes**<br>`return -1;` | Easy to ignore, lacks type safety, drops stack traces and metadata. | Use typed `Result<T, E>` unions or domain exceptions. |
| **Ignoring Async Errors**<br>Floating promises without `.catch()` | Causes unhandled promise rejections, background crashes, or hanging requests. | Always `await`, chain `.catch()`, or wrap in `Promise.allSettled`. |

---

## Detailed Patterns & Deep Dives

Detailed pattern documentation lives in [references/details.md](references/details.md). Read that file when:
- Implementing Result types in **TypeScript / JavaScript, Rust, Go, or Python**.
- Implementing **Retry with Exponential Backoff and Full Jitter**.
- Configuring **Circuit Breaker** states (`Closed`, `Open`, `Half-Open`).
- Designing standardized **RFC 7807 (Problem Details)** REST API error responses.
- Handling asynchronous errors across concurrency boundaries (Worker threads, goroutines, async tasks).

---

## Resources
- [Pattern Details & Multi-Language Implementations](references/details.md) — Comprehensive guide covering TypeScript, Python, Go, Rust, and resilience patterns.
- [Error Troubleshooting & Audit Checklist](resources/troubleshooting-checklist.md) — Practical step-by-step audit for reviewing error handling in existing codebases.
- [Standard API Error Taxonomy & Schema](resources/error-taxonomy-template.md) — Standard RFC 7807 problem details specification and error codes template.
