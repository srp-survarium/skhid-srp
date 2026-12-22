#!/usr/bin/env bash
# Rebuild the grass's G-buffer programs and check the exact blobs that build-content will consume.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
london=$(awk -F '\t' '$1 == "pack" && $2 ~ /^london-v042@/ {sub("@", "-", $2); print $2}' release/content.tsv)
tools/dev python3 srp-026g/shaders/grass_edges_pack.py "$SKHID_STOCK_DB" "$SKHID_PACKS_DIR/$london" "$SKHID_PACKS_DIR/srgb-albedo-2" "$SKHID_PACKS_DIR/specular-aa-4" "$tmp/grass-edges-3"
diff -r "$tmp/grass-edges-3" "$SKHID_PACKS_DIR/grass-edges-3"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "grass-edges@3" {print $3}' release/content.tsv)
echo "$expected  $tmp/grass-edges-3/pack.json" | sha256sum --check
