# Oncilla

Oncilla is a **pre-alpha** Linux app for chatting and doing research with AI. It uses a model on your computer by default, with web search turned off.

## Can a local bot send your work to a cloud bot?

No. A local bot can ask another local bot for help. Oncilla blocks any attempt to pass that work to a cloud bot, regardless of what the model says.

We use **Anneal** and **Lean** to prove that this rule holds. Anneal translates Oncilla’s permission code into a form Lean can check. Lean verifies that the code follows the [written rules](verification/Spec.lean) for every possible input.

The [proof](verification/Proof.lean) covers all 96 input combinations across [six permission checks](verification/gate.rs). Anneal is experimental, and the proof assumes the app supplies accurate information to each check. It doesn’t cover the whole app.

## What you control

- **Switch to a cloud provider.** Oncilla sends your new message and the bot’s instructions. It leaves your local chat history and saved memories out of the request.
- **Change settings after scheduling a task.** Oncilla skips the task if you switch model servers or give it web search access. You decide whether to reschedule.
- **Approve a tool call once.** You review the exact request. Running it again takes another approval.

## What to keep in mind

Oncilla stores chats without encrypting them. Stick to non-sensitive data during pre-alpha.

If you enable web search, even a local bot can automatically send part of your question to a search provider.

Only connect apps you trust. Oncilla starts them to discover their tools before you approve any calls.

[See what we verify and how to check it yourself](SECURITY.md) · [Project reference](docs/reference.md)
