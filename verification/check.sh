#!/usr/bin/env bash
# Run from the repository root on x86_64 Linux. Requires Rustup, Elan and Bubblewrap.
set -euo pipefail
mkdir -p target
rm -f target/receipt.json
base="$PWD/target/tools/anneal"
revision=c3adbfecb5076779b8275546f92d622d323a8e59
nightly=nightly-2026-05-31
lean=leanprover/lean4:v4.35.0
if [[ ! -d "$base/.git" ]]; then
  git init -q "$base"
  git -C "$base" fetch --depth=1 https://github.com/google/anneal "$revision"
  git -C "$base" checkout -q --detach FETCH_HEAD
fi
[[ $(git -C "$base" rev-parse HEAD) == "$revision" ]]
[[ -z $(git -C "$base" status --porcelain) ]]
rustup toolchain install "$nightly" --profile minimal --component rustc-dev,llvm-tools-preview
elan toolchain install "$lean"
cargo +stable build --locked --manifest-path "$base/Cargo.toml" -p cargo-anneal
cargo +"$nightly" build --locked --manifest-path "$base/Cargo.toml" -p anneal-rustc-capture
sysroot=$(rustc +"$nightly" --print sysroot)
export LD_LIBRARY_PATH="$sysroot/lib"
"$base/target/debug/cargo-anneal" verify \
  --capture "$base/target/debug/anneal-rustc-capture" --sysroot "$sysroot" \
  --lean "$(ELAN_TOOLCHAIN=$lean elan which lean)" --request verification/request.json \
  --artifacts target/checked --overwrite-artifacts --receipt-out target/receipt.json
bash verification/receipt.sh
