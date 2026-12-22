#!/usr/bin/env bash
# Rebuild water-rain and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/water_shadow_pack.py --pack water-rain "$SKHID_STOCK_DB" "$SKHID_PACKS_DIR/three-maps-021-lighting-29" --under "$SKHID_PACKS_DIR/water-skip-1" "$tmp/water-rain-2"
diff -r "$tmp/water-rain-2" "$SKHID_PACKS_DIR/water-rain-2"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "water-rain@2" {print $3}' release/content.tsv)
echo "$expected  $tmp/water-rain-2/pack.json" | sha256sum --check
