#!/usr/bin/env bash
# The lighting adapter plus all point, spot, area and post-process changes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tools/dev python3 srp-026g/shaders/check_lighting_pack.py "$SKHID_STOCK_DB" "$SKHID_PACKS_DIR"
