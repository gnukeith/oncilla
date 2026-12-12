---
name: grill-and-spec
description: Pressure-test requirements, expose hidden edge cases, model exact data shapes and boundaries, and produce a crisp implementation spec before writing code. Load before building a non-trivial feature, API, or architecture change.
---

# Grill & Spec Protocol

Bad code almost always starts as an underspecified design. Resolve ambiguity *before* writing implementation files.

## 1. Inspect Reality First
- Read existing relevant modules, schemas, and conventions with `glob`/`grep`/`read` so your questions and design match the actual codebase (never ask the user what you can verify in 2 tool calls).

## 2. Interrogate the Design Space
Audit every one of these 6 dimensions before proposing code:
1. **Exact Data Shapes & Invariants**: What are the inputs, outputs, state transitions, and invalid states that the type system should make impossible?
2. **System Boundaries**: Where does untrusted input enter (HTTP, CLI, files, LLM/web output, env vars)? How is it validated at the edge?
3. **Failure & Edge Cases**: Empty inputs, partial failures, timeouts, concurrency/duplicate requests, large payloads, missing config/dependencies.
4. **Blast Radius**: Which existing callers, migrations, configs, or tests are affected?
5. **Non-Goals**: What is explicitly OUT of scope so you don't over-engineer?
6. **Verification Plan**: Exactly what automated tests or commands will prove this works?

## 3. Resolve Ambiguity Concisely
- If 1–3 product/design decisions genuinely depend on user preference (and materially change the result), ask short, direct, numbered questions with your recommended default for each.
- Do NOT ask trivial questions you can sensibly default.

## 4. Write a Tight Spec (Max 40 Lines)
Before editing code, state (or save to `todo`):
- **Goal & Non-Goals**
- **Data Types / Interfaces / API Contract**
- **Files to Create/Modify** (exact paths)
- **Test Cases to Prove Behavior** (happy path + key failure/edge cases)
- **Step-by-step sequence of small verifiable commits/units**
