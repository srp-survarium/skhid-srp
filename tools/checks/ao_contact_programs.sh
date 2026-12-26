#!/usr/bin/env bash
# Check both quality variants against the pack that the release will use.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
main=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
export DBGRAB=${DBGRAB:-$main/tools/re-kit/common/dbgrab/target/release/dbgrab}
tools/dev bash srp-026g/shaders/ao.sh pack "$SKHID_STOCK_DB" "$tmp/ao-contact-4" 4
# the released folder lists no files: the pack built now is compared with its list, which then comes out
python3 -I release/pack_manifest.py unlist "$tmp/ao-contact-4"
diff -r "$tmp/ao-contact-4" "$SKHID_PACKS_DIR/ao-contact-4"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "ao-contact@4" {print $3}' release/content.tsv)
echo "$expected  $tmp/ao-contact-4/pack.json" | sha256sum --check
