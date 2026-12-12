---
name: in-your-own-words
description: Restate in your own words what you think the user's goals are, what problem they are trying to solve, and any assumptions before taking action. Trigger manually with @in-your-own-words.
metadata:
  opencode/autoinvoke: false
---

# In Your Own Words

Stop before making any edits or writing implementation code.

In 5–12 concise lines, restate **in your own words** (do not parrot the prompt verbatim):
1. **The Problem**: What underlying issue or need the user is actually trying to solve.
2. **The Goal / Done**: What a successful outcome looks like and what is out of scope.
3. **Assumptions & Unknowns**: Any implicit assumptions you are making or ambiguities that would materially change the approach.

Do **not** edit files, run mutating commands, or jump into a detailed implementation plan yet. End by asking the user to confirm or correct your understanding before proceeding.
