#!/usr/bin/env bash
# Rebuild water-cascade and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/water_shadow_pack.py "$SKHID_STOCK_DB" "$SKHID_PACKS_DIR/three-maps-021-lighting-29" "$tmp/water-cascade-1"
diff -r "$tmp/water-cascade-1" "$SKHID_PACKS_DIR/water-cascade-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "water-cascade@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/water-cascade-1/pack.json" | sha256sum --check
