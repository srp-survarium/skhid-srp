#!/usr/bin/env bash
# Rebuild smooth-reflections and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/smooth_reflections_pack.py "$tmp/smooth-reflections-3"
diff -r "$tmp/smooth-reflections-3" "$SKHID_PACKS_DIR/smooth-reflections-3"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "smooth-reflections@3" {print $3}' release/content.tsv)
echo "$expected  $tmp/smooth-reflections-3/pack.json" | sha256sum --check
