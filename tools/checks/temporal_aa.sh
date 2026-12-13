#!/usr/bin/env bash
# Rebuild the shader and check the exact blob that build-content will consume.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/taa_pack.py "$SKHID_STOCK_DB" "$tmp/temporal-aa-10"
diff -r "$tmp/temporal-aa-10" "$SKHID_PACKS_DIR/temporal-aa-10"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "temporal-aa@10" {print $3}' release/content.tsv)
echo "$expected  $tmp/temporal-aa-10/pack.json" | sha256sum --check
