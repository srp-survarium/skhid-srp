#!/usr/bin/env bash
# compare.sh [base] [work dir]: #3629's proof, this checkout's hud and player_icons movies against
# those of <base> (default: the merge-base with origin/main), in Ruffle (check.sh):
# - both pass HudRewritesHarness.as's checks, and every "STATE" line (what each element shows after
#   each step) is the same in both;
# - the display writes and redraws of each element over the harness's scenes (instrument.py's
#   counts, MODE=count), before and after. Counts of writes made, not a frame time.
# Builds with tools/checks/movie.sh (its originals and tools). A work dir given is kept.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
root=$(cd "$here/../../.." && pwd)
base=${1:-$(git -C "$root" merge-base HEAD origin/main)}
work=${2:-$(mktemp -d)}
mkdir -p "$work"
work=$(readlink -f "$work")
py=${PYTHON:-python3}

rm -rf "$work/base"
mkdir -p "$work/base"
git -C "$root" archive "$base" srp-026g/flash/hud srp-026g/flash/player_icons | tar -x -C "$work/base"
for version in base head; do
    flash=$root/srp-026g/flash
    [[ $version == base ]] && flash=$work/base/srp-026g/flash
    "$py" "$here/instrument.py" "$flash" "$work/$version-probe" >/dev/null
    for movie in hud player_icons; do
        PYTHON=$py "$root/tools/checks/movie.sh" "$movie" "$work/$version-$movie.swf" "$flash/$movie" >/dev/null
        PYTHON=$py "$root/tools/checks/movie.sh" "$movie" "$work/$version-probe-$movie.swf" "$work/$version-probe/$movie" >/dev/null
    done
    PYTHON=$py bash "$here/check.sh" "$work/$version-hud.swf" "$work/$version-player_icons.swf" "$work/$version-check" >/dev/null || true
    MODE=count PYTHON=$py bash "$here/check.sh" "$work/$version-probe-hud.swf" "$work/$version-probe-player_icons.swf" "$work/$version-count" >/dev/null || true
    grep -o 'REWRITES STATE.*' "$work/$version-check/rewrites.log" >"$work/$version.states"
    grep -o 'REWRITES COUNT.*' "$work/$version-count/rewrites.log" | cut -d' ' -f3- >"$work/$version.counts"
    echo "$version ($([[ $version == base ]] && echo "$base" || git -C "$root" rev-parse --short HEAD)):" \
        "$(grep -o 'REWRITES RESULT.*' "$work/$version-check/rewrites.log" | cut -c1-200)," \
        "$(grep -c 'REWRITES ok' "$work/$version-check/rewrites.log") checks passed, $(wc -l <"$work/$version.states") states"
done
if cmp -s "$work/base.states" "$work/head.states"; then
    echo "states: the same at every step"
else
    echo "states: DIFFERENT"
    diff "$work/base.states" "$work/head.states" || true
fi
echo "scene, element: writes base -> head, redraws base -> head (hud frames or updates each spans)"
join <(awk '{print $1"/"$3, $2, $4, $5}' "$work/base.counts" | sort) <(awk '{print $1"/"$3, $2, $4, $5}' "$work/head.counts" | sort) \
    | awk '$3 + $4 + $6 + $7 > 0 { split($1, k, "/"); printf "%-17s %-11s %6d -> %-6d %4d -> %-4d (%d, %d)\n", k[1], k[2], $3, $6, $4, $7, $2, $5 }'
