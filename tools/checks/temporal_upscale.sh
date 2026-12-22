#!/usr/bin/env bash
# Rebuild temporal-upscale and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/temporal_upscale_pack.py "$tmp/temporal-upscale-2"
diff -r "$tmp/temporal-upscale-2" "$SKHID_PACKS_DIR/temporal-upscale-2"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "temporal-upscale@2" {print $3}' release/content.tsv)
echo "$expected  $tmp/temporal-upscale-2/pack.json" | sha256sum --check
