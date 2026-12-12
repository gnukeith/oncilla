---
name: tdd
description: Strict Red-Green-Refactor test-driven development testing observable behavior rather than brittle implementation details. Load when fixing bugs, adding logic, or building verifiable backend/library code.
---

# Test-Driven Development (Behavior-First)

Write tests that prove **behavior**, not internal implementation details.

## 1. Red — Write a Failing Test First
1. Identify the exact test runner in the project (`bun test`, `vitest`, `jest`, `pytest`, `cargo test`, `go test`).
2. Write the smallest test asserting the **public observable contract** (return value, HTTP status/body, DOM state, DB state, or error message).
3. Run the test and **confirm it fails for the expected reason**. Never skip confirming the failure — a test that passes before the fix proves nothing.

## 2. Green — Minimal Implementation
1. Write the **minimum clean code** required to make the failing test pass.
2. Do not add speculative abstractions, extra options, or untested branches.
3. Re-run the targeted test and confirm it passes.

## 3. Edge Cases & Failure Modes
Add focused tests for:
- Invalid / empty / malformed inputs
- Boundary values (0, 1, max limits, Unicode)
- Error paths (timeouts, permission denied, missing records, partial failures)
- Concurrency / idempotency (if shared state is mutated)

## 4. Refactor — Subtract & Simplify
1. With tests green, remove duplication, simplify types, and delete dead code.
2. Re-run the full relevant test suite + typecheck/linter after refactoring.

## Anti-Patterns to Reject
- **Mocking everything**: Only mock external I/O boundaries (network, clock, third-party APIs). Never mock the module you are testing.
- **Testing private internals**: Assert outputs and side effects, not which internal helper was called N times.
- **Weak assertions**: Never assert only `toBeDefined()` or `not.toThrow()` when you can assert exact values/errors.
- **Deleting or loosening failing tests** to make CI green.
