#!/usr/bin/env bash
# build_content.sh: release/build-content of this checkout for the revision above
# the base and every listed patch, into $CHECK_WORK (tools/check removes it after a pass).
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
last=$(sed -En 's/^resources[.]db[.](base|patch)_([0-9]+)[[:space:]].*/\2/p' "$root/release/"{base,patches}.tsv | sort -n | tail -1)
"$root/release/build-content" "$((last + 1))" --slow --out "${CHECK_WORK:?run by tools/check}/content"
