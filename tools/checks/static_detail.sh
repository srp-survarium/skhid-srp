#!/usr/bin/env bash
# Rebuild static-detail and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/static_detail_pack.py "$SKHID_STOCK_DB" "$SKHID_PACKS_DIR/v021d-vertex-blend-4" "$SKHID_PACKS_DIR/v021d-vertex-alpha-1" "$tmp/static-detail-1"
diff -r "$tmp/static-detail-1" "$SKHID_PACKS_DIR/static-detail-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "static-detail@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/static-detail-1/pack.json" | sha256sum --check
