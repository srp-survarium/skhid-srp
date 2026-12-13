#!/usr/bin/env bash
# Rebuild the scene resolve shader and check the exact pack that build-content will consume.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/present_pack.py "$SKHID_STOCK_DB" "$tmp/render-scale-2"
diff -r "$tmp/render-scale-2" "$SKHID_PACKS_DIR/render-scale-2"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "render-scale@2" {print $3}' release/content.tsv)
echo "$expected  $tmp/render-scale-2/pack.json" | sha256sum --check
