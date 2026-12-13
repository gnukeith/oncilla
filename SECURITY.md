# Security and verification

Oncilla runs with the desktop user's permissions. Treat model output, search results, synchronized identities and guest data as untrusted. The local OS account, configured model endpoints, SSH configuration and installed MCP servers must be trusted. A process running as the same user can generally access the workspace. The SQLite database is unencrypted. Use disk encryption and protect backups.

## What has a proof

The application depends on the Rust library in `verification/`. Google Anneal captures every function of that library as compiler MIR. The Lean specification checks the ordered function identities. The proof establishes termination and the exact result for all 96 Boolean input combinations across the six functions.

| Rust function | Condition for permission |
| --- | --- |
| `may_dispatch` | Primary bot, approved request, local inference and manual control inactive |
| `may_approve` | Same displayed request, panel and model, with no conflicting work |
| `may_delegate` | Interactive turn, different bots, matching local or hosted settings |
| `may_run_task` | Unchanged local or hosted setting and no new search access |
| `may_restore_draft` | Same bot, conversation, local or hosted setting and search setting |
| `may_share_position` | Interactive search, same consenting bot and chat |

Kani and CBMC check the application sources in `src/authority.rs` and `src/frame.rs` through `verification/model.rs`.

- Every new permit starts pending. The transition check considers every starting state, review input and operation. Approval requires the review conditions above. Only an approved permit can be spent. Spent and revoked permits cannot return to approved. This argument requires serialized operations on the same permit. The application uses a mutex and creates a fresh permit for a new proposal.
- For arbitrary 16-bit display dimensions and rectangles and any remaining pixel budget, the model checks allocation bounds, rectangle acceptance, budget subtraction, scanline selection and byte ranges. Display geometry is limited to 4096 × 2160. This excludes the socket protocol, rendering backend and input event delivery.

These results assume correct compiler capture, Anneal's experimental pointer-free MIR semantics, the Lean kernel and its admitted foundations, Kani's translation and CBMC's solver. The checks do not prove that a click was genuine, that callers always supply accurate facts, that the deployed binary corresponds to these sources, or that a command is safe. The GUI, database, plugin runtime, third-party tools and model answers do not have end-to-end proofs. Both first-party Rust crates forbid unsafe code. Dependencies can contain unsafe or native code.

## Operational boundaries

- **Commands and MCP tools.** Review the target and full input before approval. SSH can run arbitrary shell commands in the guest. Stop and manual takeover revoke unspent authority and signal the tracked SSH or MCP process through a Linux pidfd. A local model request already in flight may continue. Detached jobs, completed effects and already dispatched MCP calls can survive. MCP discovery itself launches a trusted executable outside the plugin sandbox. Use private config files, restricted credentials, disposable guests and separate accounts.
- **Workspace.** An advisory file lock prevents two current Oncilla processes from using the same database concurrently. It cannot prevent direct SQLite writes by other programs or earlier releases. Keep the workspace on a local filesystem with working locks. Sync only the profile directory. Synced names and images affect display, so verify the selected bot and external destinations before sending private information.
- **Privacy.** Each endpoint has separate conversation context and memory. System prompts and rules apply across endpoints. Search sends the current question excerpt to the selected provider even on a local bot. Only Brave can receive location headers. A one-question location grant can cover multiple research queries. Search results, model answers and exports can still reveal private information.
- **Credentials.** The desktop keyring holds user-entered keys. SQLite stores random references and endpoint URLs. Keep secrets out of URLs, including path segments. Keyring access depends on the security of the desktop session. Matching environment keys can still apply after removing a saved key. A crash while updating a key can leave an unused keyring entry.
- **Upgrades.** Existing messages and notes without endpoint metadata remain visible but stay out of model context. Review and recreate any pending tasks that predate destination tracking. Skipped tasks appear in Activity. Older approval logs can contain tool arguments. Clear affected history if necessary and rotate any exposed credentials.
- **Extensions.** Bubblewrap, user namespaces, process limits and host validation restrict QuickJS plugins. Sandbox setup failure disables plugin loading. This provides no protection against a compromised kernel or all possible native runtime bugs.
- **Dependencies.** At the initial audit, RustSec marked eight transitive packages as unmaintained with no fixed upgrade listed. They were `bincode`, `instant`, `paste`, `rustls-pemfile`, `ttf-parser`, `zbus_names`, `zvariant` and `zvariant_derive`. Use `cargo tree --target all -i PACKAGE` to trace them. Review replacements as upstream dependencies change. Advisory scans cover known reports for locked dependencies and exclude separately installed MCP servers and OS packages.

## Reproduce the checks

Use x86-64 Linux with the [native build dependencies](docs/reference.md#run-locally), Rustup with stable Rust, Clippy and rustfmt, Bun, Elan, Git, jq, and Bubblewrap with working unprivileged namespaces. The initial run downloads toolchains, Kani and the pinned Anneal revision.

```sh
cargo install --locked cargo-audit --version 0.23.0
cargo install --locked kani-verifier --version 0.68.0
cargo kani setup
bash verification/security.sh
```

Pass `application` or `proofs` to run one group. The application checks exercise the plugin sandbox and run the Rust and Bun suites. The proof job writes `target/model-check.log` and `target/receipt.json`. It requires a clean Anneal checkout, whole-library coverage, kernel replay, the expected source hash and no unfinished declarations. The receipt checks are consistency checks on a fresh local run. A receipt supplied by someone else is not an authenticated attestation.

Live integration tests are separate. Run `cargo test --locked guest_smoke -- --ignored` only against a configured test guest. It executes `hostname` once and checks replay rejection. Run `cargo test --locked discover_configured -- --ignored` only with a test configuration containing trusted MCP servers. This starts all listed servers.

If reporting an issue, use a private channel with the maintainer. Include the affected revision, scope, redacted reproduction and observed impact. Omit credentials, personal conversations, location data, database files and SSH keys.
