#!/usr/bin/env bash
# Rebuild rain-composition and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/rain_composition_pack.py "$SKHID_STOCK_DB" "$SKHID_PACKS_DIR/three-maps-021-lighting-29" "$SKHID_PACKS_DIR/srgb-albedo-2" "$tmp/rain-composition-2"
diff -r "$tmp/rain-composition-2" "$SKHID_PACKS_DIR/rain-composition-2"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "rain-composition@2" {print $3}' release/content.tsv)
echo "$expected  $tmp/rain-composition-2/pack.json" | sha256sum --check
