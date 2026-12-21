#!/usr/bin/env bash
# Rebuild smooth-reflections and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/smooth_reflections_pack.py "$tmp/smooth-reflections-2"
diff -r "$tmp/smooth-reflections-2" "$SKHID_PACKS_DIR/smooth-reflections-2"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "smooth-reflections@2" {print $3}' release/content.tsv)
echo "$expected  $tmp/smooth-reflections-2/pack.json" | sha256sum --check
