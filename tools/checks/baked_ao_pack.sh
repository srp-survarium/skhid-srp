#!/usr/bin/env bash
# Rebuild the pass that reads the baked occlusion grid and check the exact pack that build-content will consume.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/baked_ao_pack.py "$SKHID_STOCK_DB" "$tmp/baked-ao-1"
diff -r "$tmp/baked-ao-1" "$SKHID_PACKS_DIR/baked-ao-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "baked-ao@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/baked-ao-1/pack.json" | sha256sum --check
