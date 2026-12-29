#!/usr/bin/env bash
# Compare every stock 0.26g shader permutation with a rebuild from source.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB
tools/dev python3 srp-026g/shaders/recover.py verify "$SKHID_STOCK_DB"
