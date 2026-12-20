#!/usr/bin/env bash
# Exact set used by the lighting@29 and fog@5 adapters, including patch 14.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_DB_021D
tools/dev python3 srp-026g/shaders/lighting_inputs.py \
    "$SKHID_STOCK_DB" "$SKHID_DB_021D" "$CHECK_WORK/programs"
# Capture the same list as both generators' --record-shader-inputs, first
# column only, sorted and deduplicated. Use the actual contents of each file.
find "$CHECK_WORK/programs" -type f -name '*.dxbc' -exec sha256sum {} + \
    | cut -d ' ' -f1 | LC_ALL=C sort -u > "$CHECK_WORK/inputs"
test "$(wc -l < "$CHECK_WORK/inputs")" = 1432
echo "39979a13cb9ee18325cca5fa7904865bba45e88d04c89612a7471dd8bbf0e234  $CHECK_WORK/inputs" | sha256sum --check
