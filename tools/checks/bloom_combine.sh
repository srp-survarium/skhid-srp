#!/usr/bin/env bash
# Rebuild the bloom combine (the stock source against the shipped programs, then without its level
# array, shown to compute the shipped output) and check the exact pack build-content will layer.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/bloom_combine_pack.py "$SKHID_STOCK_DB" "$tmp/bloom-combine-1"
diff -r "$tmp/bloom-combine-1" "$SKHID_PACKS_DIR/bloom-combine-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "bloom-combine@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/bloom-combine-1/pack.json" | sha256sum --check
