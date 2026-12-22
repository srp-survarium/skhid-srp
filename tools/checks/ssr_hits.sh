#!/usr/bin/env bash
# Rebuild ssr-hits and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/ssr_hits_pack.py "$SKHID_STOCK_DB" "$tmp/ssr-hits-1"
diff -r "$tmp/ssr-hits-1" "$SKHID_PACKS_DIR/ssr-hits-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "ssr-hits@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/ssr-hits-1/pack.json" | sha256sum --check
