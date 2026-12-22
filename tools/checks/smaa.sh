#!/usr/bin/env bash
# Rebuild smaa and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/smaa_pack.py "$tmp/smaa-3"
diff -r "$tmp/smaa-3" "$SKHID_PACKS_DIR/smaa-3"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "smaa@3" {print $3}' release/content.tsv)
echo "$expected  $tmp/smaa-3/pack.json" | sha256sum --check
