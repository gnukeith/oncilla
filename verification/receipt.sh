#!/usr/bin/env bash
# Require the intended proof, not just a successful tool exit or an old receipt.
set -euo pipefail
digest=$(sha256sum verification/gate.rs | cut -d' ' -f1)
jq -e --arg digest "$digest" '
  .status == "crate_verified" and .scope.kind == "crate" and
  .configuration.crate_name == "oncilla_gate" and
  .sources == [{"relative_path":"gate.rs","sha256":$digest}] and
  .taint_reasons == [] and .spec_warnings == [] and
  (.elaboration_sandbox == "linux_bwrap" or
    error("Expected Anneal sandbox linux_bwrap, got \(.elaboration_sandbox). Check Bubblewrap and user namespace permissions.")) and
  .audit.canonicalRoot == "Trusted.MirSemantics.CrateTheorem" and
  .audit.exactType == true and .audit.replay == true and
  .audit.sorryDeclarations == [] and (.audit.axioms - ["propext"] == []) and
  ([.census[] | select(.required and .selected) | .path] | sort) ==
    ["may_approve","may_delegate","may_dispatch","may_restore_draft","may_run_task","may_share_position"]
' "${1:-target/receipt.json}" >/dev/null
