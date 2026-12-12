#!/usr/bin/env bash
# Run from the workspace root. No real guest, model, provider or MCP config required.
set -euo pipefail
unset ONCILLA_VM_GUEST ONCILLA_VM_HOST ONCILLA_VM_DISPLAY ONCILLA_PLUGIN ONCILLA_MCP_CONFIG
unset ONCILLA_PROFILE_DIR BRAVE_SEARCH_API_KEY ONCILLA_API_KEY
case "${1:-all}" in
  all|application|proofs) ;;
  *) echo 'Expected all, application or proofs' >&2; exit 2 ;;
esac
if [[ ${1:-all} != proofs ]]; then
  cargo fmt --all --check
  cargo clippy --locked --all-targets -- -D warnings
  cargo test --locked
  cargo audit
  bun install --frozen-lockfile --ignore-scripts
  bun audit
  bun run typecheck
  bun run build
  bun test
  git diff --exit-code HEAD -- plugins/starter.js
  cargo run --locked -- --check-plugin
fi
if [[ ${1:-all} != application ]]; then
  rustfmt --edition 2024 --check --config skip_children=true verification/model.rs
  mkdir -p target
  RUSTFLAGS=--edition=2024 kani --output-format terse verification/model.rs | tee target/model-check.log
  grep -Fq '3 successfully verified harnesses, 0 failures, 3 total' target/model-check.log
  bash verification/check.sh
fi
