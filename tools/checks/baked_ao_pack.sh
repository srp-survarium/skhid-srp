#!/usr/bin/env bash
# Rebuild the program that draws the baked occlusion and check the exact pack that build-content will consume.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/baked_ao_pack.py "$tmp/baked-ao-2"
diff -r "$tmp/baked-ao-2" "$SKHID_PACKS_DIR/baked-ao-2"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "baked-ao@2" {print $3}' release/content.tsv)
echo "$expected  $tmp/baked-ao-2/pack.json" | sha256sum --check
