#!/usr/bin/env bash
# check.sh: the shooting range's minimap (hud) and loading picture, tile and name (lobby_menu) in the
# movies this tree builds, in Ruffle on a private CPU-only display (RangeHarness.as). Exits 0 when
# both runs say pass. $CHECK_WORK, or a temporary folder, holds the movies and logs. Java and Flex
# from the main checkout's private/actionscript/tools.json, or $SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
root=$(cd "$here/../../.." && pwd)
. "$here/../ruffle_harness.sh"
harness_work "${CHECK_WORK:-}"
"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work"
harness_compile "$here/RangeHarness.as" 1280,720 -source-path+="$work"
for movie in hud lobby_menu; do
    "$root/tools/checks/movie.sh" "$movie" "$work/$movie.swf"
done
harness_display 1280x720
logs=()
for movie in hud lobby_menu; do
    log=$movie.log
    harness_run "$log" -p low --no-gui --width 1280 --height 720 -Pmovie="$movie.swf" RangeHarness.swf
    wait_for "$log" 'RANGE RESULT' || true
    kill "$ruffle_pid" 2>/dev/null || true
    wait "$ruffle_pid" 2>/dev/null || true
    ruffle_pid=
    logs+=("$log")
done
harness_report 'RANGE .*' "${logs[@]}"
for log in "${logs[@]}"; do
    grep -q 'RANGE RESULT pass' "$work/$log"
done
