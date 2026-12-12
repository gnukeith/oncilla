---
name: unslop-review
description: Ruthless post-implementation diff audit to eliminate AI slop, over-abstraction, type cheats, dead code, unnecessary comments, and hidden blast-radius bugs before finalizing work. Load before completing any non-trivial code change.
---

# Unslop & Pre-Ship Diff Review

Assume your first working draft has at least 2 pieces of unnecessary complexity or subtle bugs. Audit `git diff` ruthlessly before reporting done.

## 1. Inspect the Full Diff
Run `git status` and `git diff` (via `shell`) and read every changed hunk line by line.

## 2. Hunt & Delete AI Slop
Remove or simplify every instance of:
- **Subtract before adding**: Single-use helper wrappers, speculative interfaces/factories with 1 implementation, or unused config flags.
- **Type-system cheats**: `any`, `as unknown as X`, `@ts-ignore`, `@ts-expect-error`, non-null `!` without a proven invariant.
- **Noisy comments**: Comments that restate what the code literally does (`// increment counter`, `// return result`). Keep comments ONLY for non-obvious *why*, invariants, or security boundaries.
- **Defensive bloat**: Redundant null checks for impossible states, swallowed `catch {}` blocks that hide real bugs, or duplicate validation of already-typed internal data.
- **Unrequested drive-by edits**: Reformatting untouched code, renaming unrelated symbols, or changing files outside task scope.

## 3. Check Correctness & Blast Radius
For every modified function/signature/export:
- `grep` all callers across the repo to confirm no broken assumptions or missed call sites.
- Verify resource cleanup (file handles, timers, abort listeners, DB transactions, subprocesses).
- Verify error messages are actionable and leak zero secrets or raw stack traces.
- Verify performance basics (no accidental N+1 queries, O(n²) loops on large inputs, or unbounded memory maps).

## 4. Re-Verify After Cleanup
After deleting slop, re-run the project's typechecker, linter, and test suite. Never deliver an unverified cleanup edit.
