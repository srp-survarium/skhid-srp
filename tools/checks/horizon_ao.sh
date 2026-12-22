#!/usr/bin/env bash
# Rebuild horizon-ao and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/horizon_ao_pack.py "$tmp/horizon-ao-18"
diff -r "$tmp/horizon-ao-18" "$SKHID_PACKS_DIR/horizon-ao-18"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "horizon-ao@18" {print $3}' release/content.tsv)
echo "$expected  $tmp/horizon-ao-18/pack.json" | sha256sum --check
