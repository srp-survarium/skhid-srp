#!/usr/bin/env bash
# Rebuild the 32 sun shadow programs and check the exact pack that release/build will consume.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/sun_pack.py "$SKHID_STOCK_DB" "$tmp/sun-shadow-3"
# the released folder lists no files: the pack built now is compared with its list, which then comes out
python3 -I release/pack_manifest.py unlist "$tmp/sun-shadow-3"
diff -r "$tmp/sun-shadow-3" "$SKHID_PACKS_DIR/sun-shadow-3"
tools/checks/repinned.sh sun-shadow 3 4
