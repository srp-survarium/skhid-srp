#!/usr/bin/env bash
# Rebuild forward-shadow and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/forward_shadow_pack.py "$SKHID_STOCK_DB" "$SKHID_PACKS_DIR/v021d-forward-fog-5" "$tmp/forward-shadow-1"
diff -r "$tmp/forward-shadow-1" "$SKHID_PACKS_DIR/forward-shadow-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "forward-shadow@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/forward-shadow-1/pack.json" | sha256sum --check
