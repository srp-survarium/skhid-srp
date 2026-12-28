#!/usr/bin/env bash
# Rebuild hiz-travel and check the pack that release/build consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/hiz_pack.py "$SKHID_STOCK_DB" "$tmp/hiz-travel-6"
diff -r "$tmp/hiz-travel-6" "$SKHID_PACKS_DIR/hiz-travel-6"
tools/checks/repinned.sh hiz-travel 6 7
