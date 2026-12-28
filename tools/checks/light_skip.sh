#!/usr/bin/env bash
# Rebuild the local light programs over the packs build-content will layer them on.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
folder() { awk -F '\t' -v id="$1" '$1 == "pack" && index($2, id "@") == 1 {sub("@", "-", $2); print $2}' release/content.tsv; }
tools/dev python3 srp-026g/shaders/light_skip_pack.py "$SKHID_STOCK_DB" \
  "$SKHID_PACKS_DIR/$(folder three-maps-021-lighting)" "$SKHID_PACKS_DIR/$(folder point-light-faces)" "$tmp/pack"
# the released folder lists no files: the pack built now is compared with its list, which then comes out
python3 -I release/pack_manifest.py unlist "$tmp/pack"
diff -r "$tmp/pack" "$SKHID_PACKS_DIR/light-skip-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "light-skip@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/pack/pack.json" | sha256sum --check
