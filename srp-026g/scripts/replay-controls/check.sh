#!/usr/bin/env bash
# Exercise the replay movie's native and viewer input paths.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
movie=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"
harness_compile "$here/ReplayControlsHarness.as" 1280,720
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$movie" "$work/replay.swf"
"${PYTHON:-python3}" "$here/ruffle_slider.py" "$work/replay.swf"
harness_display 1280x720
harness_run replay.log --dummy-external-interface --no-gui ReplayControlsHarness.swf
wait_for replay.log 'REPLAY RESULT' 400 || true
harness_stop
harness_report 'REPLAY .*' replay.log
grep -q 'REPLAY RESULT pass' "$work/replay.log"
