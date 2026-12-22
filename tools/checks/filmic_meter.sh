#!/usr/bin/env bash
# Rebuild filmic-meter and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/filmic_meter_pack.py "$SKHID_PACKS_DIR/three-maps-021-lighting-29" "$tmp/filmic-meter-1"
diff -r "$tmp/filmic-meter-1" "$SKHID_PACKS_DIR/filmic-meter-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "filmic-meter@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/filmic-meter-1/pack.json" | sha256sum --check
