#!/usr/bin/env bash
# Rebuild the 32 sun shadow programs and check the exact pack that build-content will consume.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/sun_pack.py "$SKHID_STOCK_DB" "$tmp/sun-shadow-3"
diff -r "$tmp/sun-shadow-3" "$SKHID_PACKS_DIR/sun-shadow-3"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "sun-shadow@3" {print $3}' release/content.tsv)
echo "$expected  $tmp/sun-shadow-3/pack.json" | sha256sum --check
