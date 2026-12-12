# Oncilla

Oncilla is a native Linux chat and research workspace built with Rust and [GPUI Kit](https://github.com/longbridge/gpui-kit). Each bot has its own name, picture, system prompt, rules, model, memory and chat history.

## Run locally

Use a recent stable Rust toolchain, a C/C++ build toolchain, pkg-config, the Linux X11 and Wayland development libraries including xkbcommon and xkbcommon-x11, and a Vulkan-capable graphics driver. Picture selection uses the desktop file picker. Extensions require Bubblewrap at `/usr/bin/bwrap` and working unprivileged user namespaces.

1. Start an OpenAI-compatible local model server. Oncilla defaults to `http://127.0.0.1:11434/v1/chat/completions` and model ID `qwen3:8b`. With Ollama installed, run `ollama pull qwen3:8b` and make sure its service is running. Model weights are separate from the app.
2. Run `cargo run --locked` from the repository root.
3. Choose a bot and open **Settings → Bot settings** to match the model ID to your server. Use **+** beside Bots to create another profile. Pictures can be JPEG, PNG or WebP up to 8 MiB and 24 megapixels. Oncilla saves a square 160 px thumbnail.

## Chat and research

- Click the bot at the top of the chat to open **Activity**. Choose **Ask another bot** to share the next question with one other local bot or, for hosted inference, another hosted bot. The recipient uses its system prompt and rules to advise the sender.
- The recipient's chat shows only the sender's avatar and a receipt. The instruction and reply are visible in both bots' Activity panels. Neither the receipt nor the exchange enters the recipient's normal model context. The sender uses the advice to answer your question.
- **Modes** offers Study for guided practice and Deep research for three Brave searches with a synthesis of the returned snippets and source links. Oncilla does not fetch the full articles. When search is enabled, ordinary questions also trigger a search.
- Select a bundled skill to add its instructions to the conversation. Skills do not install or grant access to tools.
- **Scheduled tasks** run once in a new conversation. Oncilla must be open to run tasks. Overdue tasks start when it reopens.
- **Settings → Appearance → Dev mode** is off by default. It shows time to first visible text and tokens per second when the streaming server provides timing or token counts.

## Optional configuration

Set these environment variables before launching. Keep API keys outside the repository.

| Variable | Purpose |
| --- | --- |
| `ONCILLA_LOCAL_URL` | Full HTTP chat completions URL on `127.0.0.1` or `[::1]`. |
| `ONCILLA_HOSTED_URL`, `ONCILLA_API_KEY` | Trusted HTTPS chat completions URL and bearer token. Enable hosted inference per bot. The provider receives the prompt and applicable conversation, memory, skill and research context. |
| `BRAVE_SEARCH_API_KEY` | Enable Brave Search per bot. Search sends up to 32 words and 300 characters of the current question to Brave, including for local models. |
| `ONCILLA_PROFILE_DIR` | Absolute path to an existing trusted folder synced by a service you control. Saving a profile exports its name and avatar. Startup imports these files. Chats, model preferences, rules and prompts stay out of the folder. Anyone who can write to it can change bot identities. |
| `ONCILLA_VM_HOST`, `ONCILLA_VM_NAME` | SSH host alias and remote libvirt domain for **Check remote VM** on the primary bot. Configure a trusted host key and noninteractive SSH access first. This only reads VM status. Desktop control and email actions are unavailable. |
| `ONCILLA_PLUGIN` | Path to a compiled JavaScript suggestion expression. Use **Extensions** to reload it after editing. |

Oncilla stores an unencrypted SQLite database at `$XDG_DATA_HOME/oncilla/workspace.db` or `~/.local/share/oncilla/workspace.db`. The directory is private to the user and the database uses mode 0600. **Chat history** can clear messages, shared DM records, memory and tasks for the last 24 hours, 7 days, 30 days or all time. This retains the profile and cannot erase provider logs, backups or text already incorporated into another bot's answers.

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

## Verification scope

On x86-64 Linux with Rustup, Elan, Git and Bubblewrap, run `bash verification/check.sh` from the repository root. It downloads pinned toolchains and Google Anneal, checks the captured Rust permission predicate against its Lean specification and writes `target/receipt.json`.

The proof covers exactly one property. For the two Boolean inputs of `may_inspect`, permission is granted if and only if both `primary` and `requested` are true. The proof assumes faithful compiler capture and Anneal's experimental semantics. It does not establish the origin of those inputs, correct SSH behavior, plugin isolation or security of the entire application.
