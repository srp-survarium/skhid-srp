#!/usr/bin/env bash
# check.sh <hud.swf> <player_icons.swf> <replay_player.swf> [work dir]: a mission's body that shows another man
# (root.mission_man, patch 600) in Ruffle on a private CPU-only virtual display: MissionManHarness.as makes
# each movie's list, icons or players bar as the game does, tells it of other men and checks what shows.
# Pictures into the work dir: <movie>-before.png, -after.png and replay-namesakes.png. Exits 0 when all three
# movies say pass; prints their lines. A work dir given is kept. Java and Flex from
# private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
hud=$(readlink -f "$1")
icons=$(readlink -f "$2")
replay=$(readlink -f "$3")
. "$here/../ruffle_harness.sh"
harness_work "${4:-}"
harness_compile "$here/MissionManHarness.as" 1280,720 -default-background-color=0x4A5257
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$hud" "$work/hud.swf"
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$icons" "$work/player_icons.swf"
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$replay" "$work/replay_player.swf"
harness_display 1280x720 ffmpeg-full

failed=0
for movie in hud player_icons replay_player; do
    harness_run "$movie.log" -p high --no-gui --dummy-external-interface --width 1280 --height 720 \
        -P "movie=$movie" MissionManHarness.swf
    taken=0
    for _ in $(seq 600); do
        name=$(sed -n 's/.*MAN SHOT \([a-z_-]*\).*/\1/p' "$work/$movie.log" | sed -n "$((taken + 1))p")
        if [[ -n $name ]]; then
            sleep 1
            ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size 1280x720 -i "$display" -frames:v 1 "$work/$name.png"
            taken=$((taken + 1))
        elif grep -q 'MAN RESULT' "$work/$movie.log"; then
            break
        else
            sleep 0.1
        fi
    done
    kill "$ruffle_pid" 2>/dev/null || true
    harness_report 'MAN .*' "$movie.log"
    grep -q 'MAN RESULT pass' "$work/$movie.log" || failed=1
done
harness_stop
exit "$failed"
