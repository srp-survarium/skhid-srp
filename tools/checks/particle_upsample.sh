#!/usr/bin/env bash
# Rebuild particle-upsample and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/particle_upsample_pack.py "$SKHID_STOCK_DB" "$tmp/particle-upsample-1"
diff -r "$tmp/particle-upsample-1" "$SKHID_PACKS_DIR/particle-upsample-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "particle-upsample@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/particle-upsample-1/pack.json" | sha256sum --check
