#!/usr/bin/env bash
# Rebuild light-products and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/light_products_pack.py "$SKHID_STOCK_DB" "$SKHID_PACKS_DIR/three-maps-021-lighting-29" "$SKHID_PACKS_DIR/point-light-faces-1" "$SKHID_PACKS_DIR/light-skip-1" "$SKHID_PACKS_DIR/light-direction-1" "$SKHID_PACKS_DIR/light-range-2" "$SKHID_PACKS_DIR/shadow-steps-2" "$tmp/light-products-2"
diff -r "$tmp/light-products-2" "$SKHID_PACKS_DIR/light-products-2"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "light-products@2" {print $3}' release/content.tsv)
echo "$expected  $tmp/light-products-2/pack.json" | sha256sum --check
