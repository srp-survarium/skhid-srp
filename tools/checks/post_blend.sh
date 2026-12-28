#!/usr/bin/env bash
# Rebuild the post blend (the stock source against the shipped programs, then the vignette's branch
# over the stock and the lighting pack's programs) and check the exact pack build-content will layer.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
lighting=$(awk -F '\t' '$1 == "pack" && $2 ~ /^three-maps-021-lighting@/ {print $2}' release/content.tsv)
input="$SKHID_PACKS_DIR/${lighting/@/-}"
builder=srp-026g/shaders/post_blend_pack.py
# A draft of @29 reused the version but lacked the shooting range's exposure.
# Keep the same valid JSON and version, and change only the manifest's digest.
mkdir "$tmp/draft"
{ cat "$input/pack.json"; echo; } > "$tmp/draft/pack.json"
if python3 "$builder" "$SKHID_STOCK_DB" "$tmp/draft" "$tmp/rejected" 2>"$tmp/error"; then
    echo "accepted an unlisted lighting manifest" >&2
    exit 1
fi
grep -qF 'release/content.tsv expects' "$tmp/error" || { cat "$tmp/error" >&2; exit 1; }
tools/dev python3 "$builder" "$SKHID_STOCK_DB" "$input" "$tmp/post-blend-2"
# the released folder lists no files: the pack built now is compared with its list, which then comes out
python3 -I release/pack_manifest.py unlist "$tmp/post-blend-2"
diff -r "$tmp/post-blend-2" "$SKHID_PACKS_DIR/post-blend-2"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "post-blend@2" {print $3}' release/content.tsv)
echo "$expected  $tmp/post-blend-2/pack.json" | sha256sum --check
