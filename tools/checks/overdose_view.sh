#!/usr/bin/env bash
# Rebuild the last pass's shaders (the overdose's look, the sharpen's floor) and check the exact blobs that release/build will consume.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/overdose_pack.py "$SKHID_STOCK_DB" "$tmp/overdose-view-2"
# the released folder lists no files: the pack built now is compared with its list, which then comes out
python3 -I release/pack_manifest.py unlist "$tmp/overdose-view-2"
diff -r "$tmp/overdose-view-2" "$SKHID_PACKS_DIR/overdose-view-2"
tools/checks/repinned.sh overdose-view 2 3
