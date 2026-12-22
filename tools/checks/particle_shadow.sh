#!/usr/bin/env bash
# Rebuild particle-shadow and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/particle_shadow_pack.py "$SKHID_PACKS_DIR/forward-effects-1" "$SKHID_PACKS_DIR/lit-subuv-2" "$tmp/particle-shadow-2"
diff -r "$tmp/particle-shadow-2" "$SKHID_PACKS_DIR/particle-shadow-2"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "particle-shadow@2" {print $3}' release/content.tsv)
echo "$expected  $tmp/particle-shadow-2/pack.json" | sha256sum --check
