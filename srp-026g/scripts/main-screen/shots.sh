#!/usr/bin/env bash
# shots.sh <lobby_menu.swf> <out dir> [<case> ...]: the lobby's main screen (the top bar, its tabs and
# the bottom bar) as the lobby movie draws it (MainScreenShots.as) in Ruffle (CPU only: lavapipe on
# its own virtual X display, never the GPU), at <width>x1080. A case is
# <name>:<language>[:<offline 0/1>[:<notices 0/1>[:<tab>[:<width>]]]]; default: English, Russian,
# Polish and Hungarian, English offline with the server's notices, English at 2560x1080. One PNG a
# case, <out>/<name>.png. Java and Flex from private/actionscript/tools.json, or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
lobby=$(readlink -f "$1")
out=$(readlink -f "$2")
shift 2
cases=("$@")
[[ ${#cases[@]} -gt 0 ]] || cases=(english:english russian:russian polish:polish hungarian:hungarian
    notices:english:1:1 wide:english:0:0::2560)
mkdir -p "$out"
. "$here/../ruffle_harness.sh"
harness_work "${SHOTS_WORK:-}"
"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work" english russian polish hungarian
harness_compile "$here/MainScreenShots.as" 1920,1080 -source-path+="$work" -default-background-color=0x30302c
# Ruffle needs the movie's Scaleform placements adapted (a copy).
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$lobby" "$work/lobby_menu.swf"
harness_display 2560x1080 ffmpeg-full
for case in "${cases[@]}"; do
    IFS=: read -r name language offline notices tab width <<<"$case"
    width=${width:-1920}
    harness_run "$name.log" -p high --no-gui --width "$width" --height 1080 \
        -Planguage="$language" -Poffline="${offline:-0}" -Pnotices="${notices:-0}" -Ptab="${tab:-}" -PtabWidth="${SHOTS_TAB_WIDTH:-}" MainScreenShots.swf
    wait_for "$name.log" 'SHOT ' || { tail "$work/$name.log"; exit 1; }
    grep 'SHOT ready' "$work/$name.log" || { grep 'SHOT' "$work/$name.log"; tail "$work/$name.log"; exit 1; }
    ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size "${width}x1080" -i "$display" -frames:v 1 "$out/$name.png"
    echo "$out/$name.png"
    kill "$ruffle_pid" 2>/dev/null || true
    wait "$ruffle_pid" 2>/dev/null || true
    ruffle_pid=
done
harness_stop
