#!/usr/bin/env bash
# Rebuild log-luminance and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/log_luminance_pack.py "$SKHID_PACKS_DIR/three-maps-021-lighting-29" "$tmp/log-luminance-1"
diff -r "$tmp/log-luminance-1" "$SKHID_PACKS_DIR/log-luminance-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "log-luminance@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/log-luminance-1/pack.json" | sha256sum --check
