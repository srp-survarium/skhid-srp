#!/usr/bin/env bash
# Rebuild srgb-albedo and check the pack that release/build consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/srgb_albedo_pack.py "$SKHID_STOCK_DB" "$SKHID_PACKS_DIR" "$tmp/srgb-albedo-3"
diff -r "$tmp/srgb-albedo-3" "$SKHID_PACKS_DIR/srgb-albedo-3"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "srgb-albedo@3" {print $3}' release/content.tsv)
echo "$expected  $tmp/srgb-albedo-3/pack.json" | sha256sum --check
