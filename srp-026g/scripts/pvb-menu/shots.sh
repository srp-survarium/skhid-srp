#!/usr/bin/env bash
# shots.sh <lobby_menu.swf> <out dir> [<case> ...]: the Player vs Bots menu as the lobby movie draws it
# (PvbMenuShots.as) in Ruffle (CPU only: lavapipe on its own virtual X display, never the GPU). A case is
# <name>:<language>:<mode>[:<open>[:<size>]], open the menu shown open (0 size, 1 mode, 2 map; - none).
# Default: each version chosen, each menu open on a version and on the batteries, the size menu open in every
# language, the mode menu in the languages of the longest names. SHOTS_SIZE is the stage's (default 1280x720,
# the game's smallest). One PNG a case, <out>/<name>.png.
# Java and Flex from private/actionscript/tools.json, or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
lobby=$(readlink -f "$1")
mkdir -p "$2"
out=$(readlink -f "$2")
shift 2
size=${SHOTS_SIZE:-1280x720}
cases=("$@")
if [[ ${#cases[@]} -eq 0 ]]; then
    cases=(batteries:english:2 batteries-modes:english:2:1 batteries-sizes:english:2:0 batteries-maps:english:2:2)
    for mode in 8 20 19 9 16 18 10 11; do cases+=("mode-$mode:english:$mode"); done
    cases+=(ffa-modes:english:8:1 ffa-maps:english:8:2 racket-maps:english:9:2 ffa-8-players:english:8:-:8)
    for language in belarusian croatian czech english finnish german hungarian polish portuguese russian serbian ukrainian; do
        cases+=("sizes-$language:$language:8:0")
    done
    cases+=(modes-croatian:croatian:11:1 modes-hungarian:hungarian:20:1 modes-russian:russian:11:1 modes-ukrainian:ukrainian:11:1)
fi
. "$here/../ruffle_harness.sh"
harness_work
"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work"
harness_compile "$here/PvbMenuShots.as" "${size/x/,}" -source-path+="$work" -default-background-color=0x30302c
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$lobby" "$work/lobby_menu.swf"
harness_display "$size" ffmpeg-full
for case in "${cases[@]}"; do
    IFS=: read -r name language mode open players <<<"$case"
    arguments=(-Planguage="$language" -Pmode="$mode")
    [[ -z ${open:-} || $open == - ]] || arguments+=(-Popen="$open")
    [[ -z ${players:-} ]] || arguments+=(-Psize="$players")
    harness_run "$name.log" -p high --no-gui --width "${size%x*}" --height "${size#*x}" "${arguments[@]}" PvbMenuShots.swf
    wait_for "$name.log" 'SHOT \(ready\|fail\)' || { tail "$work/$name.log"; exit 1; }
    grep -o 'SHOT ready.*' "$work/$name.log" || { tail "$work/$name.log"; exit 1; }
    ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size "$size" -i "$display" -frames:v 1 "$out/$name.png"
    kill "$ruffle_pid" 2>/dev/null || true
    wait "$ruffle_pid" 2>/dev/null || true
    ruffle_pid=
done
harness_stop
