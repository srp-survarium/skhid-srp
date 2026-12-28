#!/usr/bin/env bash
# check.sh <player_icons.swf> [work dir]: a mission's goal in the world (docs/notes/mission_panel.md) in
# Ruffle on a private CPU-only virtual display: MissionPinHarness.as tells the player icons movie the pin as
# the game does and checks what shows. Pictures into the work dir: mission-pin.png, mission-pin-marks.png. Exits 0 when it says
# pass; prints its lines. A work dir given is kept. Java and Flex from private/actionscript/tools.json
# (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
movie=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"
harness_compile "$here/MissionPinHarness.as" 640,320 -default-background-color=0x4A5257 -source-path+="$here"
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$movie" "$work/player_icons.swf"
harness_display 640x320 ffmpeg-full
harness_run MissionPinHarness.log -p high --no-gui --width 640 --height 320 MissionPinHarness.swf
wait_for MissionPinHarness.log 'PIN SHOT\|PIN RESULT' && sleep 1 && \
    ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size 640x320 -i "$display" -frames:v 1 "$work/mission-pin.png"
wait_for MissionPinHarness.log 'PIN SHOT marks\|PIN RESULT' && sleep 1 && \
    ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size 640x320 -i "$display" -frames:v 1 "$work/mission-pin-marks.png"
wait_for MissionPinHarness.log 'PIN RESULT' || true
harness_stop
harness_report 'PIN .*' MissionPinHarness.log
grep -q 'PIN RESULT pass' "$work/MissionPinHarness.log"
