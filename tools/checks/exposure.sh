#!/usr/bin/env bash
# The same eleven operations must occur in the compiled bokeh shader and
# the installed readers. Compare the package including both 1x1 programs.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/exposure_pack.py "$SKHID_STOCK_DB" \
    "$SKHID_PACKS_DIR/three-maps-021-lighting-29" "$SKHID_PACKS_DIR/post-blend-2" "$tmp/exposure-1"
diff -r "$tmp/exposure-1" "$SKHID_PACKS_DIR/exposure-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "exposure@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/exposure-1/pack.json" | sha256sum --check
