#!/usr/bin/env bash
# Recompile both receiver tests over the same map programs build-content will layer them on.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
lighting=$(awk -F '\t' '$1 == "pack" && $2 ~ /^three-maps-021-lighting@/ {print $2}' release/content.tsv)
tools/dev python3 srp-026g/shaders/point_light_pack.py "$SKHID_PACKS_DIR/${lighting/@/-}" "$tmp/pack"
# the released folder lists no files: the pack built now is compared with its list, which then comes out
python3 -I release/pack_manifest.py unlist "$tmp/pack"
diff -r "$tmp/pack" "$SKHID_PACKS_DIR/point-light-faces-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "point-light-faces@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/pack/pack.json" | sha256sum --check
