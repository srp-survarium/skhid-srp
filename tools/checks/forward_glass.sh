#!/usr/bin/env bash
# Rebuild forward-glass and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/forward_glass_pack.py "$SKHID_STOCK_DB" \
    "$SKHID_PACKS_DIR/forward-effects-1" "$SKHID_PACKS_DIR/v021d-forward-fog-5" "$tmp/forward-glass-2"
diff -r "$tmp/forward-glass-2" "$SKHID_PACKS_DIR/forward-glass-2"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "forward-glass@2" {print $3}' release/content.tsv)
echo "$expected  $tmp/forward-glass-2/pack.json" | sha256sum --check
