#!/usr/bin/env bash
# Rebuild specular-aa and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/specular_aa_pack.py "$SKHID_STOCK_DB" "$SKHID_PACKS_DIR/v021d-material-visibility-3" "$SKHID_PACKS_DIR/v021d-vertex-blend-4" "$SKHID_PACKS_DIR/v021d-vertex-blend-normal-off-3" "$SKHID_PACKS_DIR/v021d-vertex-blend-normal-on-1" "$SKHID_PACKS_DIR/v021d-vertex-alpha-1" "$SKHID_PACKS_DIR/v021d-vertex-alpha-parallax-1" "$SKHID_PACKS_DIR/v021d-vertex-blend-consider-off-1" "$SKHID_PACKS_DIR/v021d-vertex-blend-parallax-1" "$SKHID_PACKS_DIR/london-v042-7" "$SKHID_PACKS_DIR/weapon-decal-uv-54" "$SKHID_PACKS_DIR/terrain-detail-1" "$SKHID_PACKS_DIR/parallax-near-1" "$SKHID_PACKS_DIR/static-detail-1" "$SKHID_PACKS_DIR/olta-coverage-1" "$SKHID_PACKS_DIR/srgb-albedo-2" "$tmp/specular-aa-4"
diff -r "$tmp/specular-aa-4" "$SKHID_PACKS_DIR/specular-aa-4"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "specular-aa@4" {print $3}' release/content.tsv)
echo "$expected  $tmp/specular-aa-4/pack.json" | sha256sum --check
