#!/usr/bin/env bash
# Rebuild hiz-travel and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/hiz_pack.py "$SKHID_STOCK_DB" "$tmp/hiz-travel-5"
diff -r "$tmp/hiz-travel-5" "$SKHID_PACKS_DIR/hiz-travel-5"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "hiz-travel@5" {print $3}' release/content.tsv)
echo "$expected  $tmp/hiz-travel-5/pack.json" | sha256sum --check
