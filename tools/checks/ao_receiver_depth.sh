#!/usr/bin/env bash
# Rebuild ao-receiver-depth and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/ao_receiver_depth_pack.py "$tmp/ao-receiver-depth-2"
diff -r "$tmp/ao-receiver-depth-2" "$SKHID_PACKS_DIR/ao-receiver-depth-2"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "ao-receiver-depth@2" {print $3}' release/content.tsv)
echo "$expected  $tmp/ao-receiver-depth-2/pack.json" | sha256sum --check
