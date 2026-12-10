#!/usr/bin/env bash
# check.sh <player_icons.swf> [work dir]: exe patch 321's direct writes against the movie's own rows
# (MarkersHarness.as, docs/notes/hud-icons-on-change.md) in Ruffle on a private CPU-only virtual
# display (lavapipe, never the GPU). A work dir given is kept.
set -euo pipefail
[[ $# -ge 1 && $# -le 2 ]] || { echo 'usage: check.sh <player_icons.swf> [work dir]' >&2; exit 2; }
here=$(dirname "$(readlink -f "$0")")
movie=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"
harness_compile "$here/MarkersHarness.as" 320,240
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$movie" "$work/player_icons.swf"
harness_display 320x240
harness_run markers.log -p high --no-gui --width 320 --height 240 MarkersHarness.swf
wait_for markers.log 'MARKERS RESULT' || true
harness_stop
harness_report 'MARKERS .*' markers.log
grep -q 'MARKERS RESULT pass' "$work/markers.log"
