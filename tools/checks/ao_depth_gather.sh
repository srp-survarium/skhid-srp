#!/usr/bin/env bash
# Rebuild ao-depth-gather and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/ao_depth_gather_pack.py "$SKHID_STOCK_DB" "$tmp/ao-depth-gather-1"
diff -r "$tmp/ao-depth-gather-1" "$SKHID_PACKS_DIR/ao-depth-gather-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "ao-depth-gather@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/ao-depth-gather-1/pack.json" | sha256sum --check
