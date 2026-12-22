#!/usr/bin/env bash
# Rebuild weather-share and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/weather_share_pack.py "$SKHID_PACKS_DIR/three-maps-021-lighting-29" "$SKHID_PACKS_DIR/v021d-forward-fog-5" "$SKHID_PACKS_DIR/forward-effects-1" "$SKHID_PACKS_DIR/point-light-faces-1" "$SKHID_PACKS_DIR/light-skip-1" "$tmp/weather-share-1"
diff -r "$tmp/weather-share-1" "$SKHID_PACKS_DIR/weather-share-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "weather-share@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/weather-share-1/pack.json" | sha256sum --check
