---
name: typescript-best-practices
description: Strict TypeScript type-system discipline, safe narrowing, boundary validation, discriminated unions, exhaustiveness checks, and zero-slop patterns. Load when reading, writing, or refactoring any .ts or .tsx file.
---

# TypeScript Best Practices

Use the type system to make illegal states unrepresentable rather than papering over loose types with casts and runtime guesswork.

## Core Rules

| Rule | Concrete Standard |
| :--- | :--- |
| **Discriminated unions** | Model state variants with a literal `kind`/`status` discriminant (`{ status: "ok"; data: T } \| { status: "error"; message: string }`) instead of bags of optional fields. |
| **Make illegal states unrepresentable** | Prefer structural shapes (`[T, ...T[]]` for non-empty, `start` + `duration` for ranges) over fragile comments or runtime-only checks. Keep plain `T[]` while operations stay total; strengthen only when the loose type would force `!` or a cast. |
| **Branded primitives at boundaries** | Brand distinct IDs (`string & { readonly __brand: "UserId" }`) via a validating constructor/guard — never via bare `as`. |
| **`unknown` over `any`** | All external inputs (JSON, HTTP, env, tool args, `catch (err)`) enter as `unknown` and are parsed once at the boundary into a named domain type. |
| **Schemas before hand-rolled guards** | If the repo already uses a schema library (Zod, Valibot, Effect Schema, TypeBox), parse with it and infer types (`z.infer<...>`) rather than hand-writing fragile guards. |
| **Ban unsafe `as` and `!`** | Every `as` cast and non-null `!` is a deferred runtime crash. Follow the narrowing hierarchy: **discriminant `switch` → `in` → `typeof`/`instanceof` → verifying `isX` guard → `satisfies`**. |
| **Honest type guards** | A custom guard (`x is Foo`) must actually verify every property it claims. Name guards `isX` / `hasX`. |
| **Exhaustiveness checks** | End union `switch` statements with `default: { const _exhaustive: never = x; throw new Error(...); }` so adding a new variant becomes a compile error. |
| **`satisfies` over `as`** | Use `satisfies` to validate object literals against a contract without widening literal keys/values. |
| **Derive, don't duplicate** | Prefer `Pick`, `Omit`, `ReturnType`, `Parameters`, `Awaited`, and `typeof` over copy-pasting parallel interfaces. |
| **Object parameters** | Use a named options object for functions taking >2 parameters (except hot tight loops/math helpers). |
| **Strict compiler hygiene** | Respect `strict`, `noUncheckedIndexedAccess`, and `exactOptionalPropertyTypes` — handle `undefined` from index/array access cleanly instead of silencing with `!`. |
| **No `console.log` slop** | Remove debug `console.log` before finishing; use the repo's structured logger where diagnostics belong. |
| **Verify with `tsc`** | Always run the project's typechecker (`tsc --noEmit` / `bun run typecheck`) and real tests after TypeScript edits. |

## Reference Examples
Read `references/patterns.md` (relative to this skill directory) when you need concrete Do/Don't code examples for branded types, discriminated unions, constructive modeling, exhaustiveness, `satisfies`, or schema-derived types.
