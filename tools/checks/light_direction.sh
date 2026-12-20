#!/usr/bin/env bash
# Rebuild light-direction and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/light_direction_pack.py "$SKHID_PACKS_DIR/three-maps-021-lighting-29" "$SKHID_PACKS_DIR/light-skip-1" "$tmp/light-direction-1"
diff -r "$tmp/light-direction-1" "$SKHID_PACKS_DIR/light-direction-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "light-direction@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/light-direction-1/pack.json" | sha256sum --check
