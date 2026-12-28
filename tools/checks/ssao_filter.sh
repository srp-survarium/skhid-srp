#!/usr/bin/env bash
# Rebuild directional occlusion and its filter and check the exact pack that build-content will consume.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/ssao_filter_pack.py "$SKHID_STOCK_DB" "$tmp/ssao-filter-3"
# the released folder lists no files: the pack built now is compared with its list, which then comes out
python3 -I release/pack_manifest.py unlist "$tmp/ssao-filter-3"
diff -r "$tmp/ssao-filter-3" "$SKHID_PACKS_DIR/ssao-filter-3"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "ssao-filter@3" {print $3}' release/content.tsv)
echo "$expected  $tmp/ssao-filter-3/pack.json" | sha256sum --check
