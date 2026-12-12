---
name: backend-engineering
description: High-craft backend engineering standards for APIs, databases, concurrency, error handling, boundary validation, and observability. Load when building or refactoring server routes, services, queues, or storage layers.
---

# Backend Engineering Standards

Build backend code that stays correct under retries, concurrent callers, bad inputs, and partial failures.

## 1. Validate Strictly at Every Boundary
- Validate and parse all external input (HTTP body/query/params, headers, webhooks, env vars, DB rows from untrusted sources) at the edge into narrow, typed domain objects.
- Reject unknown/malformed inputs early with accurate HTTP status codes (`400`/`422` validation, `401` unauthenticated, `403` unauthorized, `404` missing, `409` conflict, `429` rate limit).
- Never trust client-supplied user IDs, roles, prices, or state transitions—derive identity from verified auth context and enforce authorization on every single handler.

## 2. Data Integrity & Concurrency
- Wrap multi-step state mutations in atomic DB transactions (or compare-and-swap / unique constraints) — never check-then-act across separate queries without locking/constraints.
- Make write endpoints and background jobs **idempotent** where retries can happen (idempotency keys, upserts, unique constraints).
- Avoid N+1 queries: batch/join queries, paginate list endpoints with hard upper limits, and verify indexes exist for filter/sort columns.
- Use parameterized queries exclusively — never interpolate variables into SQL.

## 3. Resilience & Resource Bounds
- Put explicit **timeouts**, **byte limits**, and **cancellation signals** on every outbound HTTP call, DB query, file read, and subprocess.
- Bound every in-memory cache/map (LRU/max entries + TTL) so long-running servers cannot leak memory.
- Handle external failure cleanly without leaking internal stack traces, SQL errors, or credentials to clients.

## 4. Clean Architecture & Verification
- Separate transport/HTTP parsing from pure domain logic and persistence so domain rules are unit-testable without booting the entire stack.
- Prove behavior with tests covering: happy path, validation rejection, authz denial, not-found, and concurrent/duplicate calls.
