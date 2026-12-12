# TypeScript Patterns

Concrete Do/Don't code examples for each rule in `SKILL.md`.

## Branded types

Brand primitives so they can't be mixed up. Validate once at the boundary. Downstream code trusts the type.

```ts
type AgentId = string & { readonly __brand: "AgentId" };

function isAgentId(input: string): input is AgentId {
  return isUUID(input);
}

function parseAgentId(input: string): AgentId {
  if (!isAgentId(input)) throw new Error(`Invalid agent id: ${input}`);
  return input;
}

function focusAgent(id: AgentId): void {
  /* input is trusted */
}
```

Match the `readonly __brand: "X"` shape consistently.

## Discriminated unions

Model variants with a literal discriminant so impossible combinations can't be represented.

```ts
// Don't: boolean + optionals lets contradictory states exist.
type DiffState = { loading: boolean; diff?: GitDiff; error?: string };

// Do: only valid states exist.
type DiffState =
  | { kind: "loading" }
  | { kind: "ready"; diff: GitDiff }
  | { kind: "error"; error: string };
```

Pick one discriminant name (`kind`, `type`, or `status`) and stick to it.

## Constructive modeling

Build the type from parts that are all legal instead of restricting a loose type with repeated runtime checks.

Non-empty via a variadic tuple:

```ts
type NonEmpty<T> = [T, ...T[]];

// Don't: T[] plus a length check every caller must repeat
function pickWinner(entries: string[]): string {
  if (entries.length === 0) throw new Error("no entries");
  return entries[Math.floor(Math.random() * entries.length)]!;
}

// Do: an empty value can't exist
function pickWinner(entries: NonEmpty<string>): string {
  return entries[Math.floor(Math.random() * entries.length)]!;
}

const isNonEmpty = <T>(arr: T[]): arr is NonEmpty<T> => arr.length > 0;
```

Even length as pairs, time range as start + duration:

```ts
type Pairs<T> = [T, T][];

// Don't: a comment holds the invariant (start <= end)
type BadTimeRange = { start: Date; end: Date };

// Do: a negative range can't be written; derive end when needed
type TimeRange = { start: Date; durationMs: number };
```

## Simplest total type

Keep `T[]` when every operation on it is total:

```ts
const sum = (xs: number[]) => xs.reduce((a, b) => a + b, 0);
```

Strengthen only when the loose type forces a lie (`!`, `arr[0] as T`, or "should never happen" throw):

```ts
// Don't: partiality smuggled past the compiler
function newestSession(sessions: Session[]): Session {
  return sessions.at(0)!;
}

// Do: strengthen the input (or return Session | undefined)
function newestSession(sessions: NonEmpty<Session>): Session {
  return sessions[0];
}
```

## `unknown` over `any`

External data (`JSON.parse`, HTTP/RPC payloads, file contents, env vars, DB rows) enters as `unknown` and is narrowed once at the boundary:

```ts
// Don't
function handle(input: any) {
  return input.foo.bar;
}

// Do
function handle(input: unknown) {
  if (typeof input === "object" && input !== null && "foo" in input) {
    // narrowed; compiler verifies access
  }
}
```

## Schemas before hand-rolled guards

If the repo already uses a schema library (Zod, Valibot, Effect Schema, TypeBox), let one schema own validation and infer the TS type from it so they can never drift:

```ts
import { z } from "zod";

const UserSchema = z.object({
  id: z.string().uuid(),
  role: z.enum(["admin", "member"]),
});

type User = z.infer<typeof UserSchema>;

function parseUser(input: unknown): User {
  return UserSchema.parse(input);
}
```

When the type comes first, annotate the schema (`const userSchema: z.ZodType<User> = ...`) so the compiler rejects an incomplete validator. Do not add a new schema dependency just for one guard.

## Narrowing hierarchy (best to last-resort)

1. **Discriminated union `switch` / `if`**
2. **`in` operator** (`"radius" in shape`)
3. **`typeof` / `instanceof`**
4. **Honest user-defined type guard** (`x is Foo` — must actually verify every property it claims)
5. **`as` cast** — only after explicit validation

## Exhaustiveness

```ts
function area(s: Shape): number {
  switch (s.kind) {
    case "circle":
      return Math.PI * s.radius ** 2;
    case "rect":
      return s.width * s.height;
    default: {
      const _exhaustive: never = s;
      return _exhaustive;
    }
  }
}
```

## `satisfies` over `as`

```ts
// Don't: widens and loses literal types
const config = { theme: "dark", cols: 3 } as Config;

// Do: validates AND preserves literal types
const config = { theme: "dark", cols: 3 } satisfies Config;
```

## Schema-derived types

Reach for `Pick`, `Omit`, `Parameters`, `ReturnType`, `Awaited`, and `typeof` instead of duplicating shapes that drift:

```ts
function renderChecks(s: Pick<ChecksMessage, "totalCount" | "checks">) {
  /* ... */
}
```

## Object args

Prefer named object options for functions with >2 parameters so argument order can't be swapped silently (skip on hot tight loops/math parsers):

```ts
openFile({
  uri,
  selection: { startLineNumber: 10, startColumn: 1, endLineNumber: 10, endColumn: 1 },
});
```
