---
name: context-hygiene
description: Keep long research and engineering sessions accurate on smaller context windows without forgetting goals or hallucinating. Load when working on large repos, multi-part tasks, or sessions approaching compaction.
---

# Context Hygiene for Smaller Context Windows

Smaller and local models degrade sharply when context fills with raw logs, full HTML pages, or repetitive tool output. Apply these rules proactively.

## 1. Externalize State Early
- Track active steps and open sub-questions in `todo` immediately—do NOT rely on scrolling back 20 turns in chat history.
- Summarize key findings (with exact URLs or `path:line` citations) before moving to the next sub-question.

## 2. Cap Every Read and Command Output
- `read`: Always pass `offset` and `limit` (e.g., 100–150 lines) for files larger than 200 lines.
- `grep`: Narrow with `path`, `include`, and `limit` so matches stay scannable.
- `shell`: Pipe noisy commands through `head -n 80`, `tail -n 80`, or quiet/filter flags so logs do not flood context.

## 3. Offload Noisy Exploration to Read-Only Subagents
When a task requires searching many sources or tracing 10+ files:
- Delegate bounded exploration to the `researcher` or `explore` subagent with a crisp prompt specifying:
  1. Exact question to answer
  2. Output format (bullet summary + exact URLs or `path:line` citations, max 30 lines)
- Keep the primary session clean for synthesis, planning, and verified edits.

## 4. Checkpoint & Recover After Compaction
If the session compacts or feels cluttered:
1. Check remaining `todo` items.
2. Re-read only the exact file lines you are about to edit—never guess from a compacted summary.
