---
name: opencode-doc
description: Ground-truth reference for OpenCode v2.5.1 architecture, global config layout, V2 @opencode/plugin API, hooks, skills, agents, and CLI commands. Load before inspecting, debugging, or building OpenCode plugins, skills, or config. Loading grants no permission to modify ~/.config/opencode/.
---

# OpenCode v2.5.1 Harness Reference

Loading this skill grants **read-only knowledge only** — never modify files under `~/.config/opencode/` unless the user explicitly asks.

## 1. Global Directory Layout (`~/.config/opencode/`)
- `opencode.jsonc` — Core config (`$schema: "https://opencode.ai/config.json"`, `policies`, `providers`, `model`, `websearch`, `permissions`, `plugins`, `skills`, `instructions`).
- `cli.json` — Terminal UI preferences only (theme, sidebar, animations, tabs, TUI plugins).
- `service.json` — **Private (`0600`)** background daemon config (server password + persisted `env` vars). Never commit or print its contents.
- `AGENTS.md` — Global ambient instructions loaded for every session.
- `plugins/*.ts` (or `plugins/<name>/index.ts`) — Auto-discovered V2 server plugins. OpenCode's Bun host provides `@opencode/plugin` directly; standalone `.ts` files need **zero `node_modules`**.
- `skills/<skill-id>/SKILL.md` — Auto-discovered global skills (folder name = case-sensitive skill ID; keep frontmatter `name` identical to `<skill-id>`).
- `agents/<agent-id>.md` — Auto-discovered global agent profiles (`mode: primary | subagent | all`).

## 2. OpenCode V2 Plugin API (Do NOT Use Deprecated V1!)
- **NEVER** import `@opencode-ai/plugin` or create `~/.config/opencode/tools/*.ts` (those are removed OpenCode V1 patterns).
- **V2 entrypoint**:
  ```ts
  import { Plugin } from "@opencode/plugin"
  import { Error as ToolError } from "@opencode/plugin/promise/tool"

  export default Plugin.define({
    id: "local.my-plugin",
    async setup(ctx) {
      // Register tools:
      await ctx.tool.transform((editor) => {
        editor.add({
          name: "my_tool",
          description: "...",
          options: { permission: "read", codemode: true },
          input: { type: "object", properties: {}, required: [], additionalProperties: false },
          execute: async (input, context) => ({ content: "result" }),
        })
      })
      // Register websearch provider:
      // await ctx.websearch.transform((editor) => editor.add({ id, name, execute }))
      // Hooks:
      // ctx.tool.hook("execute.before" | "execute.after", fn)
      // ctx.shell.hook("create.before", fn)
      // ctx.session.hook("prompt" | "context" | "compaction", fn)
    },
  })
  ```
- **KV-cache rule**: Never mutate `event.system` with dynamic per-turn counters in `session.hook("context")`. Use `session.hook("prompt")` (append at end only when state changes), `tool.hook("execute.after")` (inline on `event.error`/`event.result`), or `session.hook("compaction")`.

## 3. Useful CLI & Verification Commands
- Reload config/plugins/skills: `opencode reload`
- Manage background server & env vars:
  - `opencode service set env <KEY> <VALUE>` (space-separated, NOT `=`)
  - `opencode service restart` / `opencode service status`
- Inspect live server state:
  - `opencode models`
  - `opencode debug agents`
  - `opencode api GET /api/plugin`
  - `opencode api GET /api/skill`
  - `opencode api GET /api/websearch/provider`
- Server logs: `~/.local/share/opencode/log/opencode.log`
