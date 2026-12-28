#!/usr/bin/env bash
# check.sh <player_icons.swf> [work dir]: the arrows over players' heads beside the stock movie's
# (ArrowShadowHarness.as) in Ruffle on a private CPU-only virtual display (lavapipe, never the GPU).
# The stock movie is the original flash/player_icons/movie.json names, as tools/checks/movie.sh keeps
# it. Screenshot: <work>/arrows.png (pairs: stock, ours; three columns of twelve). A work dir given is
# kept.
set -euo pipefail
[[ $# -ge 1 && $# -le 2 ]] || { echo 'usage: check.sh <player_icons.swf> [work dir]' >&2; exit 2; }
here=$(dirname "$(readlink -f "$0")")
movie=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"
sha=$(sed -n 's/.*"movie_sha256": *"\([^"]*\)".*/\1/p' "$here/../../flash/player_icons/movie.json")
stock=${SKHID_CHECKS_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/skhid-checks}/originals/$sha.swf
[[ -f $stock ]] || { echo "check.sh: $stock: missing (tools/checks/movie.sh player_icons keeps it)" >&2; exit 1; }
harness_compile "$here/ArrowShadowHarness.as" 576,1152 -default-background-color=0x8A9299
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$movie" "$work/player_icons.swf"
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$stock" "$work/stock.swf"
harness_display 576x1152 ffmpeg-full
harness_run arrows.log -p high --no-gui --width 576 --height 1152 ArrowShadowHarness.swf
# Ruffle presents a frame a little after the movie's trace
wait_for arrows.log 'ARROWS SHOT\|ARROWS RESULT' && sleep 1 && \
    ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size 576x1152 -i "$display" -frames:v 1 "$work/arrows.png"
wait_for arrows.log 'ARROWS RESULT' || true
harness_stop
harness_report 'ARROWS .*' arrows.log
grep -q 'ARROWS RESULT pass' "$work/arrows.log"
