# Detailed Error Handling Patterns & Worked Examples

This reference document provides in-depth technical guides, architecture patterns, and production-tested code samples across modern programming languages.

---

## Table of Contents
1. [Language-Specific Error Patterns](#1-language-specific-error-patterns)
   - [TypeScript & Modern JavaScript](#typescript--modern-javascript)
   - [Python](#python)
   - [Go (Golang)](#go-golang)
   - [Rust](#rust)
2. [Resilience & Distributed Systems Patterns](#2-resilience--distributed-systems-patterns)
   - [Retry with Exponential Backoff and Jitter](#retry-with-exponential-backoff-and-jitter)
   - [Circuit Breaker Pattern](#circuit-breaker-pattern)
   - [Graceful Degradation & Fallbacks](#graceful-degradation--fallbacks)
3. [API Error Design: RFC 7807 (Problem Details)](#3-api-error-design-rfc-7807-problem-details)
4. [Security & Error Sanitization](#4-security--error-sanitization)

---

## 1. Language-Specific Error Patterns

### TypeScript & Modern JavaScript

#### Pattern A: Discriminated Union Result Type
When errors are expected business outcomes (e.g., validation failures, user not found), Result types make failure handling explicit and type-safe without throwing exceptions:

```typescript
// Core Result type definition
export type Result<T, E = Error> =
  | { ok: true; value: T }
  | { ok: false; error: E };

export const Ok = <T>(value: T): Result<T, never> => ({ ok: true, value });
export const Err = <E>(error: E): Result<never, E> => ({ ok: false, error });

// Domain error definitions
export type UserValidationError =
  | { code: 'INVALID_EMAIL'; message: string }
  | { code: 'PASSWORD_TOO_SHORT'; minLength: number };

// Function returning Result
export function validateRegistration(input: { email: string; pass: string }): Result<true, UserValidationError> {
  if (!input.email.includes('@')) {
    return Err({ code: 'INVALID_EMAIL', message: 'Email must contain @' });
  }
  if (input.pass.length < 8) {
    return Err({ code: 'PASSWORD_TOO_SHORT', minLength: 8 });
  }
  return Ok(true);
}

// Consuming the Result with exhaustive type checking
const validation = validateRegistration({ email: 'bad', pass: 'secret' });
if (!validation.ok) {
  switch (validation.error.code) {
    case 'INVALID_EMAIL':
      console.warn('Invalid email provided:', validation.error.message);
      break;
    case 'PASSWORD_TOO_SHORT':
      console.warn(`Password needs at least ${validation.error.minLength} chars`);
      break;
  }
}
```

#### Pattern B: Custom Error Hierarchy with `cause` Chaining
When using standard exceptions in TypeScript/Node.js, inherit from `Error` and make use of the standard `cause` option:

```typescript
export class AppBaseError extends Error {
  public readonly code: string;
  public readonly statusCode: number;
  public readonly details?: Record<string, unknown>;

  constructor(message: string, options: { code: string; statusCode?: number; details?: Record<string, unknown>; cause?: unknown }) {
    super(message, { cause: options.cause });
    this.name = this.constructor.name;
    this.code = options.code;
    this.statusCode = options.statusCode ?? 500;
    this.details = options.details;
    Error.captureStackTrace?.(this, this.constructor);
  }
}

export class DatabaseError extends AppBaseError {
  constructor(message: string, cause?: unknown) {
    super(message, { code: 'DATABASE_ERROR', statusCode: 500, cause });
  }
}

// Usage with error cause preservation
async function findUser(id: string) {
  try {
    return await db.query('SELECT * FROM users WHERE id = $1', [id]);
  } catch (err) {
    throw new DatabaseError(`Failed to fetch user with id ${id}`, err);
  }
}
```

#### Pattern C: Safe Async Parallel Execution (`Promise.allSettled`)
Never use `Promise.all` when partial failures should be handled independently:

```typescript
async function fetchUserDashboard(userId: string) {
  const [profileResult, statsResult, notificationsResult] = await Promise.allSettled([
    api.getProfile(userId),
    api.getStats(userId),
    api.getNotifications(userId),
  ]);

  return {
    profile: profileResult.status === 'fulfilled' ? profileResult.value : null,
    stats: statsResult.status === 'fulfilled' ? statsResult.value : { views: 0 }, // fallback
    notifications: notificationsResult.status === 'fulfilled' ? notificationsResult.value : [],
    errors: [
      profileResult.status === 'rejected' ? profileResult.reason : null,
      statsResult.status === 'rejected' ? statsResult.reason : null,
      notificationsResult.status === 'rejected' ? notificationsResult.reason : null,
    ].filter(Boolean),
  };
}
```

---

### Python

#### Pattern A: Explicit Exception Chaining (`from e` vs `from None`)
Python provides explicit exception context control using the `from` syntax:

```python
import logging
from typing import Optional, Dict, Any

logger = logging.getLogger(__name__)

class ServiceException(Exception):
    def __init__(self, message: str, code: str, context: Optional[Dict[str, Any]] = None):
        super().__init__(message)
        self.code = code
        self.context = context or {}

def fetch_exchange_rate(currency: str) -> float:
    try:
        response = http_client.get(f"/rates/{currency}", timeout=3.0)
        response.raise_for_status()
        return float(response.json()["rate"])
    except TimeoutError as exc:
        # 'from exc' sets __cause__ and preserves original traceback in logs
        raise ServiceException(
            f"Timed out fetching exchange rate for {currency}",
            code="RATE_SERVICE_TIMEOUT",
            context={"currency": currency, "timeout_sec": 3.0}
        ) from exc
    except KeyError as exc:
        # 'from None' explicitly suppresses internal traceback if exposing it leaks internal details
        raise ServiceException(
            f"Invalid rate response payload for {currency}",
            code="RATE_SERVICE_MALFORMED"
        ) from None
```

#### Pattern B: Clean Resource Management via Context Managers
Always manage lock releases, database connections, and temporary state with context managers:

```python
from contextlib import contextmanager

@contextmanager
def transaction_scope(db_session):
    """Provide a transactional boundary around a series of operations."""
    try:
        yield db_session
        db_session.commit()
    except Exception:
        db_session.rollback()
        logger.exception("Transaction rolled back due to unhandled error")
        raise
    finally:
        db_session.close()

# Usage
with transaction_scope(session_factory()) as session:
    session.add(new_account)
    session.add(audit_log)
```

---

### Go (Golang)

#### Pattern A: Sentinel Errors and Error Wrapping (`fmt.Errorf("%w")`)
In Go 1.13+, standard library `errors.Is` and `errors.As` support unwrapping error chains:

```go
package repository

import (
	"database/sql"
	"errors"
	"fmt"
)

// Sentinel errors representing domain states
var (
	ErrNotFound      = errors.New("record not found")
	ErrDuplicateKey  = errors.New("duplicate key violation")
)

type UserRepo struct {
	db *sql.DB
}

func (r *UserRepo) GetUser(id string) (*User, error) {
	row := r.db.QueryRow("SELECT id, name FROM users WHERE id = $1", id)
	var u User
	if err := row.Scan(&u.ID, &u.Name); err != nil {
		if errors.Is(err, sql.ErrNoRows) {
			// Wrap domain sentinel error with context
			return nil, fmt.Errorf("user %s: %w", id, ErrNotFound)
		}
		// Wrap unexpected database driver error
		return nil, fmt.Errorf("database query failed for user %s: %w", id, err)
	}
	return &u, nil
}

// Caller usage:
user, err := repo.GetUser("user_123")
if err != nil {
	if errors.Is(err, repository.ErrNotFound) {
		// Handle 404 response
		return
	}
	// Handle 500 internal error
	log.Printf("Internal error: %v", err)
}
```

#### Pattern B: Recovering Panics at Goroutine Boundaries
A panic inside a newly spawned goroutine that is not recovered will terminate the entire process:

```go
func SafeGo(fn func()) {
	go func() {
		defer func() {
			if r := recover(); r != nil {
				log.Printf("[PANIC RECOVERED] in background worker: %v\nStack: %s", r, debug.Stack())
			}
		}()
		fn()
	}()
}
```

---

### Rust

#### Pattern A: Idiomatic `Result` and the `?` Operator
Rust mandates explicit handling at compile time:

```rust
use std::fs::File;
use std::io::{self, Read};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ConfigError {
    #[error("Configuration file missing at path: {path}")]
    FileNotFound { path: String, #[source] source: io::Error },

    #[error("Configuration file contains invalid JSON: {0}")]
    InvalidFormat(#[from] serde_json::Error),

    #[error("Validation failed: {reason}")]
    InvalidValue { reason: String },
}

pub fn load_config(path: &str) -> Result<AppConfig, ConfigError> {
    let mut file = File::open(path).map_err(|e| ConfigError::FileNotFound {
        path: path.to_string(),
        source: e,
    })?;

    let mut contents = String::new();
    file.read_to_string(&mut contents)
        .map_err(|e| ConfigError::FileNotFound {
            path: path.to_string(),
            source: e,
        })?;

    let config: AppConfig = serde_json::from_str(&contents)?;
    
    if config.port == 0 {
        return Err(ConfigError::InvalidValue {
            reason: "Port must be greater than 0".into(),
        });
    }

    Ok(config)
}
```

---

## 2. Resilience & Distributed Systems Patterns

### Retry with Exponential Backoff and Jitter

Simple retries with constant delays can cause "thundering herd" problems that overwhelm recovering services. Always combine exponential backoff with full jitter:

$$t_{\text{sleep}} = \text{random}(0, \min(T_{\max}, T_{\text{base}} \times 2^{\text{attempt}}))$$

```python
import time
import random
import logging
from typing import Callable, TypeVar, Tuple, Type

T = TypeVar("T")
logger = logging.getLogger(__name__)

def retry_with_backoff(
    operation: Callable[[], T],
    max_retries: int = 3,
    base_delay: float = 0.5,
    max_delay: float = 8.0,
    retryable_exceptions: Tuple[Type[Exception], ...] = (TimeoutError, ConnectionError)
) -> T:
    """Executes operation with exponential backoff and full jitter."""
    for attempt in range(max_retries + 1):
        try:
            return operation()
        except retryable_exceptions as e:
            if attempt == max_retries:
                logger.error(f"Operation failed after {max_retries} retries: {e}")
                raise
            
            # Exponential backoff: base * 2^attempt
            backoff_cap = min(max_delay, base_delay * (2 ** attempt))
            # Full jitter: random sleep between 0 and backoff_cap
            sleep_duration = random.uniform(0, backoff_cap)
            
            logger.warning(
                f"Attempt {attempt + 1}/{max_retries} failed ({e.__class__.__name__}: {e}). "
                f"Retrying in {sleep_duration:.2f}s..."
            )
            time.sleep(sleep_duration)

    raise RuntimeError("Unreachable")
```

---

### Circuit Breaker Pattern

A Circuit Breaker prevents an application from repeatedly attempting an operation that is almost guaranteed to fail, allowing the downstream system time to recover:

```
           [ Normal Operation ]
           +------------------+
           |      CLOSED      |
           +------------------+
              |            ^
  Failure     |            |  Success threshold
  threshold   |            |  met
  exceeded    v            |
           +------------------+
           |       OPEN       |
           +------------------+
              |
  Timeout     |
  expires     v
           +------------------+
           |    HALF-OPEN     |
           +------------------+
              | (Probe fails)
              +------------------> Back to OPEN
```

```typescript
export enum CircuitState {
  CLOSED = 'CLOSED',
  OPEN = 'OPEN',
  HALF_OPEN = 'HALF_OPEN',
}

export class CircuitBreaker {
  private state: CircuitState = CircuitState.CLOSED;
  private failureCount = 0;
  private lastStateChanged: number = Date.now();

  constructor(
    private readonly failureThreshold: number = 5,
    private readonly resetTimeoutMs: number = 30000
  ) {}

  public async execute<T>(fn: () => Promise<T>): Promise<T> {
    if (this.state === CircuitState.OPEN) {
      if (Date.now() - this.lastStateChanged > this.resetTimeoutMs) {
        this.transitionTo(CircuitState.HALF_OPEN);
      } else {
        throw new Error('CircuitBreaker is OPEN: downstream service unavailable');
      }
    }

    try {
      const result = await fn();
      this.onSuccess();
      return result;
    } catch (error) {
      this.onFailure();
      throw error;
    }
  }

  private onSuccess(): void {
    this.failureCount = 0;
    if (this.state === CircuitState.HALF_OPEN) {
      this.transitionTo(CircuitState.CLOSED);
    }
  }

  private onFailure(): void {
    this.failureCount++;
    if (this.state === CircuitState.HALF_OPEN || this.failureCount >= this.failureThreshold) {
      this.transitionTo(CircuitState.OPEN);
    }
  }

  private transitionTo(newState: CircuitState): void {
    this.state = newState;
    this.lastStateChanged = Date.now();
  }

  public getState(): CircuitState {
    return this.state;
  }
}
```

---

### Graceful Degradation & Fallbacks

When a non-critical downstream component fails, degrade functionality gracefully rather than breaking the entire user journey:

```typescript
export async function getProductRecommendations(userId: string): Promise<Recommendation[]> {
  try {
    // Primary path: Real-time ML personalization service with tight 500ms timeout
    return await mlService.fetchPersonalizedRecommendations(userId, { timeoutMs: 500 });
  } catch (err) {
    logger.warn({ err, userId }, 'ML recommendation service unavailable; falling back to popular cache');
    
    try {
      // Secondary path: Precomputed popular cache
      return await cache.get('popular_recommendations');
    } catch (cacheErr) {
      logger.error({ cacheErr }, 'Cache lookup failed; returning static curated fallback');
      
      // Tertiary path: Hardcoded fallback
      return STATIC_CURATED_RECOMMENDATIONS;
    }
  }
}
```

---

## 3. API Error Design: RFC 7807 (Problem Details)

When returning error payloads from HTTP APIs, adhere to **RFC 7807** standard:

```json
{
  "type": "https://api.example.com/errors/insufficient-funds",
  "title": "Insufficient Funds",
  "status": 403,
  "detail": "Your account balance of $12.50 is lower than the transaction amount of $50.00.",
  "instance": "/accounts/acc_98231/transfers/txn_4412",
  "code": "INSUFFICIENT_FUNDS",
  "invalid_params": [
    {
      "name": "amount",
      "reason": "Requested amount exceeds current balance."
    }
  ],
  "trace_id": "c8f1e6b8-4c21-4f1e-9a1b-90a3eda13028"
}
```

### HTTP Status Code Guidelines
- `400 Bad Request` — Malformed syntax or request body cannot be parsed.
- `401 Unauthorized` — Authentication credentials missing or invalid.
- `403 Forbidden` — Authenticated caller does not have permission for this resource.
- `404 Not Found` — Resource identifier does not exist.
- `409 Conflict` — State conflict (e.g., optimistic lock failure, duplicate unique key).
- `422 Unprocessable Content` — Syntax is valid, but semantic validation rules failed.
- `429 Too Many Requests` — Rate limit exceeded; include `Retry-After` header.
- `500 Internal Server Error` — Uncaught unexpected error on the server side.
- `502 Bad Gateway` — Downstream service returned an invalid response.
- `503 Service Unavailable` — Service temporarily overloaded or in maintenance mode.
- `504 Gateway Timeout` — Downstream service failed to respond in time.

---

## 4. Security & Error Sanitization

1. **Never Leak Secrets in Errors**:
   - Strip authorization headers, API keys, JWTs, and database passwords from logs and stack traces.
2. **Prevent SQL & Internal Path Leakage**:
   - In production API responses, never return raw SQL queries, file system directory structures, or framework internals to client applications.
3. **Correlation / Trace IDs**:
   - Always associate an error with a unique `trace_id` / `correlation_id` returned to the client. The client can report the ID to customer support, while engineers use the ID to look up sanitized internal logs.
