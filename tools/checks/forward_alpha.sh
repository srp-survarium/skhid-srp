#!/usr/bin/env bash
# Rebuild forward-alpha and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/forward_alpha_pack.py "$SKHID_PACKS_DIR/v021d-forward-fog-5" "$SKHID_PACKS_DIR/forward-shadow-1" "$tmp/forward-alpha-2"
diff -r "$tmp/forward-alpha-2" "$SKHID_PACKS_DIR/forward-alpha-2"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "forward-alpha@2" {print $3}' release/content.tsv)
echo "$expected  $tmp/forward-alpha-2/pack.json" | sha256sum --check
