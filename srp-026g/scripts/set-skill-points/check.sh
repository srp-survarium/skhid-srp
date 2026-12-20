#!/usr/bin/env bash
# check.sh <lobby_menu.swf> [work dir]: the skills window's set points (docs/notes/set-skill-points.md)
# in Ruffle (CPU only: lavapipe on its own virtual X display, never the GPU). SetPointsHarness.as
# makes the lobby movie's own SrvCharWindow for the owner's test account of 2026-12-19 (set points in
# three trees from three kits, the technical tree's five in its row I) and spends every free point on
# its technical tab: own points first, in the rows the set's points open, the set's last; then shows
# the survival tab; the points bar with no set points, the set's unspent and some spent (its second
# counter), and tried with the tree's emblem; the kit panel's set card of a set of each tree (its skill
# points' line names the tree, never a key the movie lacks, with its tab's emblem); every language's
# bar measured between its ornaments. <shot>-<size>.png of each into the work dir (SET_POINTS_SIZE,
# default 1920x1080). Exits 0 when the run says pass. Runs on a movie before the emblems too (its
# pictures).
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
lobby=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"
"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work"
harness_compile "$here/SetPointsHarness.as" 1920,1080 -source-path+="$work"
# The native Scaleform placements Ruffle refuses, so the window's named children exist.
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$lobby" "$work/lobby_menu.swf"
size=${SET_POINTS_SIZE:-1920x1080}
harness_display "$size" imagemagick
harness_run "ruffle.log" -p low --width "${size%x*}" --height "${size#*x}" SetPointsHarness.swf
for shot in technical survival bar-none bar-unspent bar-spent bar-emblem cards; do
    if wait_for ruffle.log "SETPOINTS shot $shot" 900; then
        sleep 1.5
        DISPLAY=$display import -window root "$work/$shot-$size.png" 2>/dev/null || true
    fi
done
wait_for ruffle.log 'SETPOINTS RESULT' 600 || true
harness_stop
harness_report 'SETPOINTS .*' ruffle.log
grep -q 'SETPOINTS RESULT pass' "$work/ruffle.log"
