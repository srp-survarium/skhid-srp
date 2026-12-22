#!/usr/bin/env bash
# Rebuild luminance-load and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/luminance_load_pack.py "$SKHID_PACKS_DIR/three-maps-021-lighting-29" "$SKHID_PACKS_DIR/post-blend-2" "$tmp/luminance-load-1"
diff -r "$tmp/luminance-load-1" "$SKHID_PACKS_DIR/luminance-load-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "luminance-load@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/luminance-load-1/pack.json" | sha256sum --check
