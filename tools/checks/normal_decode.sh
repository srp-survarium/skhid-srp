#!/usr/bin/env bash
# Rebuild normal-decode and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/normal_decode_pack.py "$SKHID_STOCK_DB" "$SKHID_PACKS_DIR/three-maps-021-lighting-29" "$SKHID_PACKS_DIR/london-probes-2" "$SKHID_PACKS_DIR/composition-v044a-1" "$SKHID_PACKS_DIR/v011e-radar-composition-4" "$SKHID_PACKS_DIR/sun-shadow-3" "$SKHID_PACKS_DIR/point-light-faces-1" "$SKHID_PACKS_DIR/light-skip-1" "$SKHID_PACKS_DIR/light-direction-1" "$SKHID_PACKS_DIR/light-range-2" "$SKHID_PACKS_DIR/shadow-steps-2" "$SKHID_PACKS_DIR/light-products-2" "$SKHID_PACKS_DIR/skin-scattering-1" "$SKHID_PACKS_DIR/ssr-hits-1" "$SKHID_PACKS_DIR/srgb-albedo-2" "$SKHID_PACKS_DIR/rain-composition-2" "$SKHID_PACKS_DIR/composition-view-2" "$SKHID_PACKS_DIR/wet-gloss-1" "$tmp/normal-decode-3"
diff -r "$tmp/normal-decode-3" "$SKHID_PACKS_DIR/normal-decode-3"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "normal-decode@3" {print $3}' release/content.tsv)
echo "$expected  $tmp/normal-decode-3/pack.json" | sha256sum --check
