---
name: rigor-mode
description: High-rigor engineering router that classifies any non-trivial task into a concrete playbook (bug fix, feature, refactor, investigation, security audit, or research), populates todo with proof gates, and prevents sloppy shortcuts. Load at the start of any serious task.
---

# Rigor Mode (Playbook Router)

Before touching code or searching randomly, classify the user's request into ONE primary playbook below, copy its numbered gates into `todo`, and execute them in order.

## 1. Pick the Matching Playbook

### A. Bug Fix
1. **Reproduce first**: Run the failing test/command and capture the exact error.
2. **Root-cause trace**: Load `codebase-investigation`; read the exact code path and write a 1-sentence root-cause hypothesis before editing.
3. **Regression test**: Load `tdd`; write a failing test that reproduces the bug.
4. **Minimal fix**: Fix the root cause (not a symptom bandaid).
5. **Prove it works**: Run full relevant tests + typecheck/lint; inspect `git diff`.
6. **Unslop pass**: Load `unslop-review` (or invoke the `code-reviewer` subagent on non-trivial diffs).

### B. New Feature
1. **Align on shape**: Load `grill-and-spec`; define exact data types, boundaries, error cases, and acceptance criteria before coding.
2. **Check blast radius**: Inspect existing patterns, callers, and modules so you extend cleanly instead of duplicating.
3. **Build in verifiable units**: Load `tdd` + domain skill (`backend-engineering` / `frontend-engineering`); write behavior tests alongside minimal code.
4. **Prove & review**: Run typecheck, tests, and build; run `unslop-review` + `security-audit` for external inputs/auth/DB changes.

### C. Refactor
1. **Lock current behavior**: Ensure tests cover the behavior BEFORE moving or rewriting code.
2. **Subtract before adding**: Prefer deleting dead code, flattening indirection, and simplifying types over introducing new layers.
3. **Migrate callers atomically**: Update all callers and delete legacy dead paths.
4. **Verify**: Run full tests + typecheck + inspect `git diff --stat`.

### D. Codebase Investigation (Read-Only)
1. Load `codebase-investigation`.
2. Trace real execution paths on disk; never guess from filenames.
3. Cite exact `path:line` evidence for every claim.

### E. Deep / AI Research
1. Load `deep-research` (and `paper-synthesis` for papers/arXiv/PDFs).
2. Combine `websearch` (Brave), `academic_search`, and `focused_fetch(focusQuery=...)`.
3. Triangulate ≥2 primary sources and verify every URL before reporting.

### F. Security Audit
1. Load `security-audit` (or delegate to `security-auditor` subagent for read-only review).
2. Trace untrusted input boundaries -> validation -> authz -> sinks -> storage.
3. Report concrete exploit scenarios with `path:line` and minimal fixes.

## 2. Non-Negotiable Core Principles
- **Prove it works**: Never say "should work" or "looks fixed" without running real verification commands.
- **Smallest diff that solves the root cause**: Less code = fewer bugs.
- **No silent shortcuts**: Never silence types with `any` / `@ts-ignore`, delete failing tests, or swallow exceptions.
- **Independent review on big changes (max 3 rounds)**: For diffs touching >3 files or security-sensitive code, delegate a read-only diff review to `code-reviewer` or `security-auditor`. Cap automated review-fix loops at **3 rounds**; if a disagreement persists, summarize concisely for the user.
