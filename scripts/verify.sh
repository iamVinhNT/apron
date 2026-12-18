#!/usr/bin/env bash
# Project verify command. Tiers:
#   fast    - fmt check + clippy (host and wasm UI)
#   changed - fast + all workspace tests
#   full    - changed + release UI build + .deb bundle
# Run through ~/.agents/bin/verify-receipt run <tier> -- scripts/verify.sh <tier>
set -euo pipefail
cd "$(dirname "$0")/.."

tier="${1:-}"
case "$tier" in fast|changed|full) ;; *) echo "usage: $0 fast|changed|full" >&2; exit 2 ;; esac

step() { printf '\n== %s\n' "$*"; "$@"; }

step cargo fmt --all --check
step cargo clippy --workspace --all-targets -- -D warnings
step cargo clippy -p apron-ui --target wasm32-unknown-unknown -- -D warnings
[ "$tier" = fast ] && exit 0

step cargo test --workspace
[ "$tier" = changed ] && exit 0

(cd ui && step trunk build --release)
step cargo tauri build --bundles deb
