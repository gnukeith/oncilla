---
name: split-to-prs
description: Split current work into small reviewable PRs with recoverable git snapshots and approval gates. Use when asked to split a set of changes, dirty working tree, branch, or large PR.
---

# Split to PRs

Turn one pile of work into a few small, reviewable PRs without risking uncommitted work.

## Hard Rules

- Do not create branches, commit, push, or open PRs until the user approves the split plan.
- Never discard user work. No destructive git commands (`reset --hard`, `clean -fdx`, branch deletion, force-push, history rewrite) without explicit approval.
- Always save a recoverable snapshot before moving work around. This often starts from dirty work on `main`, so never assume there is already a safe branch.
- Stage only named files or hunks — never `git add .` or `git add -A`.

## 1. Check the State

Compare the current work to the repo's default branch, including committed and uncommitted changes. Summarize the real slices you see, and use conversation history to recover intent.

Before proposing slices, check ownership signals for touched paths (`CODEOWNERS` or repo equivalents) to identify natural reviewer boundaries.

## 2. Propose the Split

- Keep it concise: PR titles (plus a one-line scope note only when unclear). Show a compact dependency diagram when stacking multiple slices.
- Optimize for reviewer-aligned PRs with minimal unrelated diff: separate independent concerns, keep tightly coupled changes together, and order foundations before consumers when stacking.
- Default to independent PRs off the default branch; stack PRs only when the dependency is real.
- Ask for approval before executing.

## 3. Execute the Split

- If there is uncommitted work, save a recoverable snapshot without altering the working tree:

  ```bash
  SHA=$(git stash create "pre-split")
  if [ -n "$SHA" ]; then
    git update-ref "refs/backup/pre-split-$(date +%s)" "$SHA"
  fi
  ```

- For each approved slice, create a branch from the right base, stage and commit only the planned files or hunks, verify tests/typecheck if applicable, then push and open the PR.

## 4. Report Back

Keep it short: PR titles and URLs, plus anything left on the starting branch or working tree. Do not delete the backup ref or original branch unless the user asks.
