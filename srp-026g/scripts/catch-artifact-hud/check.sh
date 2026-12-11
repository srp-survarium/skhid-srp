#!/usr/bin/env bash
# check.sh <hud.swf> [work dir]: Catch the Artifact's hud (mode 19, docs/notes/catch-the-battery.md
# "The hud and the messages") in Ruffle on a private CPU-only virtual display (lavapipe, never the
# GPU): CatchHudHarness.as feeds the hud movie's own root a match's start and made-up
# root.catch_battery_update states (the row under the timer, both minimaps' lying artefacts and
# carriers, the pickup offer, refused calls, another mode after it). Screenshots into the work dir:
# catch-<state>.png. Exits 0 when it says pass; prints its lines. A work dir given is kept. Java and
# Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
hud=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"

harness_compile "$here/CatchHudHarness.as" 1280,720 -default-background-color=0x4A5257
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$hud" "$work/hud.swf"
harness_display 5120x1440 ffmpeg-full xdotool

shot() { ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size 1280x720 -i "$display" -frames:v 1 "$work/$1"; }

harness_run CatchHudHarness.log -p high --no-gui --width 1280 --height 720 CatchHudHarness.swf
for state in lying you-carry; do
    wait_for CatchHudHarness.log "CATCH SHOT $state\$\|CATCH RESULT" && shot "catch-$state.png"
done
wait_for CatchHudHarness.log 'Arms Race timer .* on 1280x720'
window=$(DISPLAY=$display xdotool search --onlyvisible --name Ruffle | head -1)
for width in 2560 3440 5120; do
    DISPLAY=$display xdotool windowsize "$window" "$width" 1440
    wait_for CatchHudHarness.log "Arms Race timer .* on ${width}x1440"
done
wait_for CatchHudHarness.log 'CATCH RESULT' || true
harness_stop

harness_report 'CATCH .*' CatchHudHarness.log
! grep -q "CATCH RESULT fail" "$work/CatchHudHarness.log" && grep -q "CATCH RESULT pass" "$work/CatchHudHarness.log"
