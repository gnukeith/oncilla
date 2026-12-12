---
name: codebase-investigation
description: Systematically map and trace an unfamiliar codebase without blowing context or guessing symbol names. Load when explaining architecture, locating where a behavior is implemented, or investigating bugs before editing.
---

# Codebase Investigation Protocol

Never guess file paths, function names, or control flow from filenames alone. Trace from verified code on disk.

## Step 1: Map the Surface Area (1–2 calls)
1. Call `glob(pattern="*", limit=50)` or `glob(pattern="**/*", limit=80)` to see top-level directories, manifests (`package.json`, `pyproject.toml`, `Cargo.toml`, `go.mod`), and entrypoints.
2. Read the main project manifest first to identify language, build/test commands, and module layout.

## Step 2: Locate Targets via `grep`
1. Search for concrete identifiers, error messages, route paths, CLI flags, or config keys using `grep(pattern=..., literal=true)` before opening files.
2. Narrow `grep` with `path` or `include` (e.g., `include="*.ts"`) if results exceed 30 lines.

## Step 3: Bounded Reading
1. For files over 200 lines, NEVER read the whole file unless strictly required.
2. Use `read(path=..., offset=<line>, limit=120)` centered around the `grep` match.
3. Follow imports and callers step-by-step (Entrypoint -> Router/Handler -> Core Logic -> Storage/External I/O).

## Step 4: Keep Findings Grounded
- For large investigations (>6 files), keep a concise running list of verified `path:line` facts in your notes so you do not re-read the same files repeatedly.
- Distinguish **observed behavior** (directly read in code) from **inferred behavior** (label inferences explicitly).

## Step 5: Verify Citations Before Reporting
- Cite exact verified `relative/path.ext:line` references for every claim about the codebase.
- Never cite a line number or file path you did not directly observe with `read` or `grep`.
