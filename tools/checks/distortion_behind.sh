#!/usr/bin/env bash
# Rebuild the distortion's apply and check the exact pack that build-content will consume.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/distortion_pack.py "$SKHID_STOCK_DB" "$tmp/distortion-behind-1"
diff -r "$tmp/distortion-behind-1" "$SKHID_PACKS_DIR/distortion-behind-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "distortion-behind@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/distortion-behind-1/pack.json" | sha256sum --check
