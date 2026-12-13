#!/usr/bin/env bash
# shots.sh <lobby_menu.swf> <out dir> [<case> ...]: the lobby's top bar as the lobby movie draws it
# (OfflineShots.as) in Ruffle (CPU only: lavapipe on its own virtual X display, never the GPU), at
# 1920x1080, offline (exe patch 389, docs/notes/offline-mode.md) or not. A case is
# <name>:<offline 0/1>:<search 0/1>:<language>[:<notices 0/1>]; default: online, offline, offline with
# the match search shown, offline with the server's notices under it, offline in Russian and in
# Portuguese (the longest line). One PNG a case,
# <out>/<name>.png. Java and Flex from private/actionscript/tools.json, or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
lobby=$(readlink -f "$1")
out=$(readlink -f "$2")
shift 2
cases=("$@")
[[ ${#cases[@]} -gt 0 ]] || cases=(online:0:0:english offline:1:0:english offline-search:1:1:english offline-notices:1:0:english:1
    offline-russian:1:0:russian offline-portuguese:1:0:portuguese)
mkdir -p "$out"
. "$here/../ruffle_harness.sh"
harness_work
"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work" english russian portuguese
harness_compile "$here/OfflineShots.as" 1920,1080 -source-path+="$work" -default-background-color=0x30302c
# Ruffle needs the movie's Scaleform placements adapted (a copy; the top bar's named parts).
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$lobby" "$work/lobby_menu.swf"
harness_display 1920x1080 ffmpeg-full
for case in "${cases[@]}"; do
    IFS=: read -r name offline search language notices <<<"$case"
    harness_run "$name.log" -p high --no-gui --width 1920 --height 1080 \
        -Poffline="$offline" -Psearch="$search" -Planguage="$language" -Pnotices="${notices:-0}" OfflineShots.swf
    wait_for "$name.log" 'SHOT ' || { tail "$work/$name.log"; exit 1; }
    grep 'SHOT ready' "$work/$name.log" || { tail "$work/$name.log"; exit 1; }
    ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size 1920x1080 -i "$display" -frames:v 1 "$out/$name.png"
    echo "$out/$name.png"
    kill "$ruffle_pid" 2>/dev/null || true
    wait "$ruffle_pid" 2>/dev/null || true
    ruffle_pid=
done
harness_stop
