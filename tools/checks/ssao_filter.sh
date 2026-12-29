#!/usr/bin/env bash
# Rebuild directional occlusion and its filter and check the exact pack that release/build will consume.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/ssao_filter_pack.py "$SKHID_STOCK_DB" "$tmp/ssao-filter-4"
# the released folder lists no files: the pack built now is compared with its list, which then comes out
python3 -I release/pack_manifest.py unlist "$tmp/ssao-filter-4"
diff -r "$tmp/ssao-filter-4" "$SKHID_PACKS_DIR/ssao-filter-4"
tools/checks/repinned.sh ssao-filter 4 8
