#!/usr/bin/env bash
# check.sh <lobby_menu.swf> [work dir] [old lobby_menu.swf]: a room's size in the lobby movie (srp's
# RoomSize) in Ruffle (CPU only: lavapipe on its own virtual X display, never the GPU).
# RoomSizesHarness.as makes the movie's own match settings (their Player vs Bots menus) and rooms
# window, tells them what the server tells them and checks: a team mode's size list, choice, menus
# and hint the same with the status header of before and with Free for All's sizes as its last
# fields; a free-for-all's mode with Free for All's sizes ("8 players", "10 players"), its default
# first, its hint, each kind of sides keeping its own choice, none with the header of before; in
# every language the size names with their number inside the size menu; the rooms window without a
# `Z` row as before, with `Z;10` "10 players" and one list of 10 places; the rooms list's count of such a
# room's match. An old movie given (the base
# commit's, tools/checks/movie.sh of its tree) has its team menus the same with both headers and its
# rooms window the same with `Z` as without, or counts players in all itself (a base with the sizes):
# then nothing is compared.
# Exits 0 when every run says pass; prints their lines. A work dir given is kept.
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
lobby=$(readlink -f "$1")
before=${3:+$(readlink -f "$3")}
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"

# The texts the exe gives the movie (set_localization_data), from the dictionaries.
"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work"
harness_compile "$here/RoomSizesHarness.as" 1280,720 -source-path+="$work" -source-path+="$here/../pvb-menu"
# Ruffle needs the movie's Scaleform placements adapted (a copy; the top bar's named parts).
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$lobby" "$work/lobby_menu.swf"
movies=(lobby_menu.swf)
if [[ -n $before ]]; then
    "${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$before" "$work/lobby_menu_before.swf"
    movies+=(lobby_menu_before.swf)
fi
harness_display 1280x720
logs=()
for movie in "${movies[@]}"; do
    log=RoomSizesHarness-${movie%.swf}.log
    old=0
    [[ $movie != lobby_menu_before.swf ]] || old=1
    HARNESS_TIMEOUT=120 harness_run "$log" -p low --width 1280 --height 720 -Pmovie="$movie" -Pold="$old" RoomSizesHarness.swf
    wait_for "$log" 'SIZES RESULT' 1200 || true
    kill "$ruffle_pid" 2>/dev/null || true
    wait "$ruffle_pid" 2>/dev/null || true
    ruffle_pid=
    logs+=("$log")
done
harness_stop
harness_report 'SIZES .*' "${logs[@]}"
for log in "${logs[@]}"; do
    grep -q 'SIZES RESULT pass' "$work/$log"
done
