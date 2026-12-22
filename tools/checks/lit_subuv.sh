#!/usr/bin/env bash
# Rebuild lit-subuv and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/lit_subuv_pack.py "$SKHID_STOCK_DB" \
  "$SKHID_PACKS_DIR/forward-effects-1" "$tmp/lit-subuv-2"
diff -r "$tmp/lit-subuv-2" "$SKHID_PACKS_DIR/lit-subuv-2"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "lit-subuv@2" {print $3}' release/content.tsv)
echo "$expected  $tmp/lit-subuv-2/pack.json" | sha256sum --check
