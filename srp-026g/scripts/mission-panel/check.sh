#!/usr/bin/env bash
# check.sh <hud.swf> [work dir]: the mission panel (docs/notes/mission_panel.md) in Ruffle on a private
# CPU-only virtual display: MissionPanelHarness.as feeds the hud movie the match server's lines of
# lines.txt, notes.txt and fallen.txt (fallen.txt's last case in the twelve dictionaries) and checks what shows after them, then plays fallen.txt again on a 2560x1440 and
# a 2560x1080 screen. Pictures into the work dir: mission-<name>.png. Exits 0
# when it says pass; prints its lines. A work dir given is kept. Java and Flex from
# private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
hud=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"
# Calls Ruffle does and the game's engine does not.
"${PYTHON:-python3}" "$here/../../../tools/actionscript/refused_calls.py" "$here/../../flash/hud/src" \
    || { echo "MISSION FAIL a call the game does differently"; exit 1; }
# The texts the game gives the movie, from the twelve dictionaries.
"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work"
harness_compile "$here/MissionPanelHarness.as" 1280,720 -default-background-color=0x4A5257 -source-path+="$work"
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$hud" "$work/hud.swf"
cp "$here/../../crates/mission-run/src/tell/tests/whole.txt" "$work/"
cat "$here/lines.txt" "$here/notes.txt" "$here/fallen.txt" > "$work/lines.txt"
harness_display 1280x720 ffmpeg-full
harness_run MissionPanelHarness.log -p high --no-gui --width 1280 --height 720 MissionPanelHarness.swf
for name in $(sed -n 's/^shot //p' "$here/lines.txt" "$here/notes.txt"); do
    wait_for MissionPanelHarness.log "MISSION SHOT $name\$\|MISSION RESULT" || break
    ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size 1280x720 -i "$display" -frames:v 1 "$work/mission-$name.png"
done
wait_for MissionPanelHarness.log 'MISSION RESULT' || true
harness_stop
harness_report 'MISSION .*' MissionPanelHarness.log
grep -q 'MISSION RESULT pass' "$work/MissionPanelHarness.log"

cp "$here/fallen.txt" "$work/lines.txt"
for size in 2560x1440 2560x1080; do
    harness_compile "$here/MissionPanelHarness.as" "${size/x/,}" -default-background-color=0x4A5257 -source-path+="$work"
    harness_display "$size" ffmpeg-full
    harness_run "MissionPanel-$size.log" -p high --no-gui --width "${size%x*}" --height "${size#*x}" MissionPanelHarness.swf
    wait_for "MissionPanel-$size.log" 'MISSION RESULT' || true
    harness_stop
    harness_report 'MISSION .*' "MissionPanel-$size.log"
    grep -q 'MISSION RESULT pass' "$work/MissionPanel-$size.log"
done
