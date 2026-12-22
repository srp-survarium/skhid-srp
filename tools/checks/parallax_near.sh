#!/usr/bin/env bash
# Rebuild parallax-near and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/parallax_near_pack.py "$SKHID_STOCK_DB" "$SKHID_PACKS_DIR/v021d-vertex-blend-parallax-1" "$tmp/parallax-near-1"
diff -r "$tmp/parallax-near-1" "$SKHID_PACKS_DIR/parallax-near-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "parallax-near@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/parallax-near-1/pack.json" | sha256sum --check
