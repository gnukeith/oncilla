---
name: disciplined-coding
description: Guardrails for writing, debugging, and refactoring code accurately with minimal regressions. Load before modifying source files, fixing bugs, or implementing features.
---

# Disciplined Coding & Debugging Protocol

Follow this loop strictly so every edit is minimal, verified, and secure.

## 1. Read Before Edit (Non-Negotiable)
- NEVER edit a file you have not read in this session.
- Before editing, inspect surrounding imports, types, conventions, and related tests.
- Prefer `edit` for surgical changes; use `write` only for new files or full rewrites.

## 2. Hypothesis-First Debugging
When fixing a bug or test failure:
1. Reproduce the exact failure first (`shell` test/build command) and read the full error message.
2. State a **1-sentence root-cause hypothesis** pointing to a specific file and line.
3. Verify the hypothesis by reading that code before changing anything.
4. Apply the smallest fix that addresses the root cause (not a symptom workaround).
5. If 2 attempts fail to fix it: **STOP**. Re-read the error and trace upstream instead of trying random edits.

## 3. Security & Correctness Checklist (Before Calling Done)
Check every change you wrote against these rules:
- **Inputs validated**: Check types, bounds, empty strings, and unexpected `null`/`undefined`.
- **No injection**: Never build shell commands, SQL, or HTML with untrusted string interpolation—use argument arrays, parameterized queries, and escaping.
- **No path traversal / SSRF**: Confine file paths with realpath checks; block private/loopback IPs and non-HTTP(S) schemes on external URL fetches.
- **Bounded resources**: Set timeouts and size caps on network requests, file reads, subprocess outputs, and in-memory caches.
- **Clean errors**: Propagate or format clear errors; never silently swallow exceptions.

## 4. Mandatory Verification Gate
After making edits:
1. Run the project's typechecker / linter / compiler (if present).
2. Run targeted tests covering the modified code AND existing regression tests.
3. Inspect `git diff` (via `shell`) if changes touch multiple files to confirm no stray debug code or unintended edits.
4. Report exact commands run and their real outcomes—never claim tests passed if you did not run them.
