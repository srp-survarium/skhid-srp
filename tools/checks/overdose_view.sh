#!/usr/bin/env bash
# Rebuild the overdose's last-pass shaders and check the exact blobs that build-content will consume.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/overdose_pack.py "$SKHID_STOCK_DB" "$tmp/overdose-view-1"
# the released folder lists no files: the pack built now is compared with its list, which then comes out
python3 -I release/pack_manifest.py unlist "$tmp/overdose-view-1"
diff -r "$tmp/overdose-view-1" "$SKHID_PACKS_DIR/overdose-view-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "overdose-view@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/overdose-view-1/pack.json" | sha256sum --check
