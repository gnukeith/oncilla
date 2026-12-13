# Oncilla reference

Oncilla is a native Linux chat and research workspace built with Rust and [GPUI Kit](https://github.com/longbridge/gpui-kit). Each bot has its own name, picture, system prompt, rules, model, memory and chat history.

## Run locally

Use a recent stable Rust toolchain, a C/C++ build toolchain, pkg-config, development headers for Cairo, Pango and PangoCairo, the Linux X11 and Wayland development libraries including xkbcommon and xkbcommon-x11, and a Vulkan-capable graphics driver. Picture selection uses the desktop file picker. Extensions require Bubblewrap at `/usr/bin/bwrap` and working unprivileged user namespaces.

1. Start an OpenAI-compatible local model server. Oncilla defaults to `http://127.0.0.1:11434/v1/chat/completions` and model ID `qwen3:8b`. With Ollama installed, run `ollama pull qwen3:8b` and make sure its service is running. Model weights are separate from the app.
2. Run `cargo run --locked` from the repository root.
3. Choose a bot and open **Settings → Model** at the bottom left. Set the local or hosted endpoint and model ID. Paste a base URL such as `http://127.0.0.1:8080/v1` or the full chat completions URL. Enter a bearer token only if the server requires one. Use **+** beside Bots to create another profile. Pictures can be JPEG, PNG or WebP up to 8 MiB and 24 megapixels. Oncilla saves a square 160 px thumbnail.

**Settings → General** previews and remembers Onyx, Tokyo Night, Mocha and Nord. **Bot profile**, **Model** and **Web search** share one Save changes action. General preferences apply immediately. Use **Esc** or the close button to dismiss Settings.

## Chat and research

Drag the window by the sidebar title, the space below the bots or the empty area in the chat header.

- Click the bot at the top of the chat to open **Activity**. Choose **Ask another bot** to share the next question with one other local bot or, for hosted inference, another hosted bot. The recipient uses its system prompt and rules to advise the sender.
- To send a direct message, type `DM Writer and say hello` or `DM Writer: hello`. Oncilla matches the display name without regard to case and sends just the message text to the matching bot. Both bots must be local or both hosted. Scheduled tasks cannot send DMs.
- Give bots tasks in order with `Ask Researcher to look up auroras, then have Writer write a story about them`. Oncilla uses the sending bot’s web settings for lookups. Each bot gets its own assignment and the previous bot’s task and reply. The last answer appears in the original chat. You can name up to three different recipients, all with the same local or hosted setting as the sender.
- The recipient's chat shows only the sender's avatar and a receipt. The message and reply are visible in both bots' Activity panels. Neither the receipt nor the exchange enters the recipient's normal model context.
- **Modes** offers Study for guided practice and Deep research for three web searches with a synthesis of the returned snippets and source links. Oncilla does not fetch the full articles. With web search enabled, Oncilla checks the wording of ordinary messages for lookup requests and topics like weather, nearby places and recent news. Start with `Search for` to request a lookup explicitly.
- Type `/` in the composer to list skills, then type part of a name to filter. Click a skill or use **↑** and **↓** followed by **Enter** or **Tab**. **Esc** closes the picker. You can also start a message with a full command such as `/tdd` followed by a space and your question.
- Click the book icon to browse **Skills** and their descriptions. The selected skill appears inside the message box. Click its name to remove it, or press **Backspace** or **Delete** at the start of the message with no text selected. It stays attached until you remove it, choose another skill or switch chats. Skills do not install or grant access to tools.
- **Scheduled tasks** run once in a new conversation. Oncilla must be open to run tasks. Overdue tasks start when it reopens. A task is skipped if its inference endpoint changed, it gained search access, it would use a different search provider, or it predates destination tracking. Its text remains in Activity for manual rescheduling.
- **Settings → General → Dev mode** is off by default. It shows time to first visible text and tokens per second when the streaming server provides timing or token counts.

## Rich replies and images

Use **Shift+Enter** for a new line and **Enter** to send. Right-click a sent message to copy it. Scroll wide tables with Shift+wheel. Older messages load in pages of 60. Oncilla keeps up to eight inactive drafts with attachments in memory until you quit. A draft returns only in the same chat with its original model endpoint and search provider. Clearing history discards all drafts for that bot.

Replies render in native GPUI. Use **Copy code** on a highlighted code block, copy a table as tab-separated cells, or select text and right-click to draft an explanation. Click an equation to enlarge it, copy its LaTeX or ask for an explanation. **Settings → General → Animate replies** controls the spell animation while waiting for the first visible text and the fade during streaming. Turn it off for a static thinking indicator.

Right-click a reply to view its source or save Markdown, LaTeX or PDF to a new file. Markdown preserves the reply text. LaTeX export supports a restricted set of math commands and escapes other content. The PDF layout simplifies formatting and renders supported display equations. Oncilla does not run a TeX engine or check whether the model's equations are true.

Paste an image with **Ctrl+V** in the composer or use the image button. Use a vision-capable model that accepts OpenAI-style `image_url` content. Oncilla accepts one PNG, JPEG or WebP up to 8 MiB and 24 megapixels, limits the long edge to 1600 pixels and sends a re-encoded PNG to the selected model for that turn. Hosted models receive the image when enabled. The text prompt can go to the configured search provider and a selected peer bot. The image stays out of those requests and subsequent turns. A small preview remains in local history.

Search links appear below the answer. Only Deep research asks the model to include numbered citations in the text. Copying or exporting the answer includes the model text only. When Brave supplies suitable metadata, results can include up to three thumbnails from Brave's image proxy and three place links to OpenStreetMap. Model-written image URLs never trigger downloads. **Modes → Share area with Brave once** requests neighborhood-level location from the desktop portal. If granted, Oncilla rounds coordinates to two decimals and sends them to Brave for the next question, including its research queries. Cancel with **×**. Scheduled tasks never receive the location. Place names and links can reveal the area to the model and remain in the conversation.

## Optional configuration

**Settings → Web search** offers Off, Brave, Tavily, Exa and Custom. For each lookup, including scheduled ones, the provider receives up to 32 words and 300 characters from the current question. Only Brave supports image and place cards and one-time area sharing.

To use **Custom**, enter a server address such as `http://127.0.0.1:8888` or a full endpoint such as `https://search.example.org/prefix/search`. Oncilla adds `/search` to a bare address. Use HTTPS outside the local machine. If your server requires a bearer token, enter it in the separate key field. Select **Save changes** and try “Search for lunar eclipses”.

- **SearXNG** needs `json` in `search.formats` in its settings. **Whoogle** needs a version that supports JSON search responses. HTML-only pages and interactive logins are unsupported.
- Other engines can implement the same interface. Oncilla sends a GET request with `q` and `format=json` and accepts a JSON array or a `results` array. Each result needs an HTTPS link in `url`, `href` or `link`. Snippets use the first nonempty field from `content`, `snippet`, `description`, `text` and `title`.
- Changing the custom URL detaches the previous token. Drafts remain tied to their original destination and scheduled tasks that would switch servers are skipped.

Oncilla stores keys entered in Settings in the desktop keyring. Unlock the Secret Service collection before saving a key. Each key is tied to its destination. Removing a saved key or changing its destination detaches it when you save. Oncilla uses the matching environment key when no saved key exists. Set any environment variables before launching. Keep API keys outside the repository.

| Variable | Purpose |
| --- | --- |
| `ONCILLA_LOCAL_URL` | Initial HTTP endpoint on `127.0.0.1` or `[::1]`. |
| `ONCILLA_HOSTED_URL`, `ONCILLA_API_KEY` | Default hosted HTTPS endpoint and optional token. The token applies only to that endpoint. Enable hosted inference per bot. The provider receives the prompt, the bot’s display name, names of eligible peers in interactive chat and applicable conversation, memory, skill and research context. |
| `BRAVE_SEARCH_API_KEY` | Brave search key. |
| `TAVILY_API_KEY`, `EXA_API_KEY` | Keys for Tavily and Exa respectively. |
| `ONCILLA_PROFILE_DIR` | Absolute path to an existing trusted folder synced by a service you control. Saving a profile exports its name and avatar. Startup imports these files. Chats, model preferences, rules and prompts stay out of the folder. Anyone who can write to it can change bot identities. |
| `ONCILLA_VM_HOST`, `ONCILLA_VM_NAME` | Optional SSH alias for the hypervisor and libvirt domain for **Check VM status**. |
| `ONCILLA_VM_GUEST`, `ONCILLA_GUEST_SSH_CONFIG` | SSH alias for the guest and optional absolute path to a trusted, private SSH config owned by your user (mode 0600, no links). |
| `ONCILLA_VM_DISPLAY` | Absolute path to a private Unix socket for the live QEMU display. |
| `ONCILLA_MCP_CONFIG` | Absolute path to a trusted JSON file for local stdio MCP servers. |
| `ONCILLA_PLUGIN` | Path to a compiled JavaScript suggestion expression. Use **Extensions** to reload it after editing. |

Oncilla stores an unencrypted SQLite database at `$XDG_DATA_HOME/oncilla/workspace.db` or `~/.local/share/oncilla/workspace.db`. It includes message previews and search cards. New tool approval records contain the target name only. Older records may still include command text or arguments. The directory is private to the user and the database uses mode 0600. One Oncilla process can open a workspace at a time. **Chat history** can clear messages, shared DM records, memory and tasks for the last 24 hours, 7 days, 30 days or all time. This retains the profile and cannot erase provider logs, backups or text already incorporated into another bot's answers.

Oncilla scopes messages and memories to each model endpoint. Earlier records without endpoint metadata remain visible and stay out of model requests. To use an older note again, save it under the intended endpoint. System prompts and rules follow the bot across endpoints.

## Computer

Use **Activity → Computer** on the primary bot with a local model. Oncilla connects to an existing VM. The display, guest shell and optional hypervisor status are independent. Verify that the socket and guest alias refer to the same VM. Oncilla cannot verify this mapping.

- **Live display** uses raw RFB 3.8 at up to 4096 × 2160. Start QEMU with a private VNC Unix socket such as `-vnc unix:/private/path/screen.sock` under a restrictive umask. The local socket must belong to your account with no group or other access. No VNC password negotiation is supported. Treat socket access as full console access.
- To view a remote display, leave an SSH tunnel running and set `ONCILLA_VM_DISPLAY` to the local socket path in the application's environment. Use a private directory on both machines. For example, in a separate terminal with a trusted SSH alias and pinned host key, run the following.

```sh
umask 077
mkdir -p "$XDG_RUNTIME_DIR/oncilla"
ssh -N -o StrictHostKeyChecking=yes -o ExitOnForwardFailure=yes \
  -L "$XDG_RUNTIME_DIR/oncilla/screen.sock:/private/path/screen.sock" vm-host
```

- **Guest terminal** requires a separate trusted SSH alias, pinned host key, noninteractive login, PTY support and an unprivileged Linux guest account with a POSIX shell. Use a disposable VM without sensitive host mounts. Set a dedicated `IdentityFile` for each SSH alias. Oncilla uses `IdentitiesOnly=yes` and disables automatic host key updates. The client needs Linux pidfds, OpenSSH and GNU timeout. Hypervisor status separately uses read-only `virsh domstate` over SSH.
- Describe a task, click **Prepare request** and review the full shell command before choosing **Run once** or **Decline**. The guest shell can change or destroy anything the account can access. The command runs over SSH with a 30-second timeout. The local model summarizes bounded text output. It does not see the framebuffer or operate the mouse.
- Use **Stop** in Computer or Connected apps to cancel a pending request or signal its local SSH or MCP process. A model call already in progress may finish before the panel is ready again.
- Click the preview, then **Take control** to send keyboard and pointer input. This discards pending proposals and interrupts the active guest SSH connection. A terminal hangup normally stops the foreground job. Detached jobs or processes ignoring hangup can continue. Takeover cannot undo earlier changes or stop a separate MCP service. **Release control** returns to viewing and never replays an approval.

## Connected apps

Use **Activity → Connected apps** on the local primary bot. MCP process control requires Linux pidfds. Choosing a server starts its executable to discover tools. Choose a tool, describe a task and review the exact JSON arguments before approving a single call. Each call starts a fresh stdio session. Tool output goes to the local model for a summary.

**Only configure trusted servers.** They run as your OS account outside the plugin sandbox, even during discovery. They receive HOME, a limited PATH and their configured environment. Keep the config outside the repository. Oncilla requires a regular file owned by your account without group or other access, symlinks or extra hard links. Use mode 0600. The server starts with / as its working directory. Prefer a test vault or board and narrowly scoped credentials.

One example using Bun in a separate directory you control follows. Review third-party packages before installation.

```sh
bun add --ignore-scripts obsidian-mcp@2.0.1 mcp-excalidraw-server@2.2.0 excalidash-mcp@1.1.1
# For ExcaliDash features requiring Chromium
bun node_modules/playwright/cli.js install chromium
```

Adapt these absolute paths and service addresses in your private configuration. Remove unused entries. The Obsidian server reads the vault directly. Excalidraw needs a running canvas with auto-start disabled here. ExcaliDash needs its own running instance and credentials.

```json
{
  "mcpServers": {
    "Obsidian": {
      "command": "/absolute/path/to/bun",
      "args": ["/apps/node_modules/obsidian-mcp/dist/main.js", "serve", "--vault", "notes=/private/vault"]
    },
    "Excalidraw": {
      "command": "/absolute/path/to/bun",
      "args": ["/apps/node_modules/mcp-excalidraw-server/dist/index.js"],
      "env": { "EXCALIDRAW_NO_AUTOSTART": "1" }
    },
    "ExcaliDash": {
      "command": "/absolute/path/to/bun",
      "args": ["/apps/node_modules/excalidash-mcp/src/cli.js"],
      "env": {
        "EXCALIDASH_URL": "http://127.0.0.1:6767",
        "EXCALIDASH_BACKEND_URL": "http://127.0.0.1:6767/api",
        "EXCALIDASH_API_KEY": "replace-in-private-config"
      }
    }
  }
}
```

To test discovery, set `ONCILLA_MCP_CONFIG` and run `cargo test --locked discover_configured -- --ignored --nocapture`. This starts every configured server.

## Extensions and checks

The bundled extension is built from `plugins/starter.ts` with Bun. A plugin returns up to 12 single-line draft suggestions. Rust validates them and renders the controls. Selecting a suggestion fills the composer for review. Plugins have no UI handles or direct send API. The QuickJS worker runs under Bubblewrap with resource limits. If isolation fails, suggestions are unavailable.

```sh
bun install --frozen-lockfile
bun run typecheck
bun run build
bun test
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo run --locked -- --check-plugin
```

## Verification

Run `bash verification/security.sh` on x86-64 Linux to check the application and the proofs. See [security notes](../SECURITY.md) for prerequisites, exact properties, known limitations and upgrade guidance. The workflow in [.github/workflows/security.yml](../.github/workflows/security.yml) runs these checks on pushes to main and on pull requests.
