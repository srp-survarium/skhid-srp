#!/usr/bin/env bash
# check.sh <hud.swf> <player_icons.swf> [work dir]: #3629's writes made only on a change, in Ruffle on
# a private CPU-only virtual display (lavapipe, never the GPU): HudRewritesHarness.as feeds the hud's
# and the player icons movie's own roots as the game does and checks that each element (the
# countdowns under a mode's row, the minimaps, Catch the Artifact's and Artifact Hunt's rows, the row
# and the bars centred, Research's markers) follows a changed value and shows right when shown again,
# a window resize too. Exits 0 when it says pass; prints its lines (its "STATE" lines are what
# compare.sh compares). MODE=count runs its count of writes instead (on instrument.py's movies). A work
# dir given is kept. Java and Flex from private/actionscript/tools.json, or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
hud=$(readlink -f "$1")
icons=$(readlink -f "$2")
. "$here/../ruffle_harness.sh"
harness_work "${3:-}"

harness_compile "$here/HudRewritesHarness.as" 1280,720 -default-background-color=0x4A5257
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$hud" "$work/hud.swf"
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$icons" "$work/player_icons.swf"
harness_display 1600x900 xdotool

harness_run rewrites.log -p high --no-gui --width 1280 --height 720 -P "mode=${MODE:-check}" HudRewritesHarness.swf
# the window sizes the harness asks for, until it ends
answered=0
while kill -0 "$ruffle_pid" 2>/dev/null && ! grep -q 'REWRITES RESULT' "$work/rewrites.log"; do
    asked=$(grep -c 'REWRITES RESIZE' "$work/rewrites.log" || true)
    if (( asked > answered )); then
        read -r width height < <(grep 'REWRITES RESIZE' "$work/rewrites.log" | sed -n "$((answered + 1))s/.*REWRITES RESIZE //p")
        window=$(DISPLAY=$display xdotool search --onlyvisible --name Ruffle | head -1)
        DISPLAY=$display xdotool windowsize "$window" "$width" "$height"
        answered=$((answered + 1))
    fi
    sleep 0.2
done
harness_stop

harness_report 'REWRITES .*' rewrites.log
grep -q 'REWRITES RESULT pass' "$work/rewrites.log"
