#!/usr/bin/env bash
# Rebuild the post blend (the stock source against the shipped programs, then the vignette's branch
# over the stock and the lighting pack's programs) and check the exact pack build-content will layer.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
lighting=$(awk -F '\t' '$1 == "pack" && $2 ~ /^three-maps-021-lighting@/ {print $2}' release/content.tsv)
tools/dev python3 srp-026g/shaders/post_blend_pack.py "$SKHID_STOCK_DB" "$SKHID_PACKS_DIR/${lighting/@/-}" "$tmp/post-blend-1"
diff -r "$tmp/post-blend-1" "$SKHID_PACKS_DIR/post-blend-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "post-blend@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/post-blend-1/pack.json" | sha256sum --check
