# Standard Error Taxonomy & Schema Template

Use this template to standardize error codes, HTTP statuses, and client-facing error schemas across backend services and APIs.

---

## 1. Error Code Convention

Standardize error codes using uppercase snake case: `[DOMAIN]_[REASON]`

| HTTP Status | Machine-Readable Code | Typical Description | Recoverable by Client? |
| :--- | :--- | :--- | :--- |
| `400` | `INVALID_PAYLOAD` | Request JSON is malformed or invalid syntax | Yes (fix request format) |
| `401` | `AUTH_TOKEN_EXPIRED` | Access token has expired | Yes (refresh token) |
| `401` | `AUTH_CREDENTIALS_INVALID` | Invalid username or password | Yes (re-enter credentials) |
| `403` | `PERMISSION_DENIED` | Caller lacks RBAC permissions for target | No (requires role escalation) |
| `404` | `RESOURCE_NOT_FOUND` | Specified entity ID does not exist | No (verify resource ID) |
| `409` | `RESOURCE_ALREADY_EXISTS` | Unique constraint conflict | Yes (use different identifier) |
| `409` | `CONCURRENCY_CONFLICT` | Version mismatch or optimistic lock failed | Yes (reload and retry) |
| `422` | `VALIDATION_FAILED` | Semantic validation failed on one or more fields | Yes (correct form fields) |
| `429` | `RATE_LIMIT_EXCEEDED` | Client surpassed rate quota | Yes (wait for `Retry-After`) |
| `500` | `INTERNAL_SERVER_ERROR` | Unexpected unhandled server exception | No (report to support) |
| `502` | `GATEWAY_ERROR` | Upstream provider responded with failure | Yes (retry with backoff) |
| `503` | `SERVICE_UNAVAILABLE` | Service is down for maintenance or degraded | Yes (retry with backoff) |
| `504` | `GATEWAY_TIMEOUT` | Upstream provider timed out | Yes (retry with backoff) |

---

## 2. Standard JSON Response Schema (RFC 7807)

```json
{
  "$schema": "http://json-schema.org/draft-07/schema#",
  "title": "ProblemDetails",
  "type": "object",
  "properties": {
    "type": {
      "type": "string",
      "format": "uri",
      "description": "URI reference that identifies the problem type"
    },
    "title": {
      "type": "string",
      "description": "Short, human-readable summary of the problem"
    },
    "status": {
      "type": "integer",
      "description": "HTTP status code"
    },
    "detail": {
      "type": "string",
      "description": "Human-readable explanation specific to this occurrence"
    },
    "instance": {
      "type": "string",
      "format": "uri-reference",
      "description": "URI reference identifying the specific occurrence"
    },
    "code": {
      "type": "string",
      "description": "Standardized machine-readable error code"
    },
    "trace_id": {
      "type": "string",
      "description": "Unique distributed tracing correlation ID"
    },
    "invalid_params": {
      "type": "array",
      "items": {
        "type": "object",
        "properties": {
          "field": { "type": "string" },
          "reason": { "type": "string" },
          "code": { "type": "string" }
        },
        "required": ["field", "reason"]
      }
    }
  },
  "required": ["type", "title", "status", "code", "trace_id"]
}
```
