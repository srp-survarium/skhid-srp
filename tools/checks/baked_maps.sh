#!/usr/bin/env bash
# baked_maps.sh: tools/check's baked-maps: release/check-bakes over what players would have of this tree: the offered
# patches and, over them, the next one (release/build; none when nothing changed).
# Run by tools/check: $CHECK_WORK is its folder.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=${CHECK_WORK:?run by tools/check}
"$here/release_build.sh" >"$work/release-build.log" 2>&1 ||
    { tail -n 20 "$work/release-build.log" >&2; echo "release/build failed ($work/release-build.log)" >&2; exit 1; }
with=()
for patch in "$work"/release/content/resources.db.patch_*; do
    [[ ! -f $patch ]] || with=(--with "$patch")
done
"$here/../../release/check-bakes" "${with[@]}"
