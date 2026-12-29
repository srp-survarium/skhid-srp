#!/usr/bin/env bash
# check.sh <lobby_menu.swf> [work dir]: a room's size in the lobby movie (srp's RoomSize) in Ruffle
# (CPU only: lavapipe on its own virtual X display, never the GPU). RoomSizesHarness.as makes the
# movie's own rooms window, tells it what the server tells it and checks: a room's state without a `Z`
# row says "8 vs 8" or has its two teams, with `Z;10` "10 players" and one list of 10 places; the rooms
# list's count of such a room's match; the size names with their numbers in every language.
# Exits 0 when it says pass; prints its lines. A work dir given is kept.
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
lobby=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"

# The texts the exe gives the movie (set_localization_data), from the dictionaries.
"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work"
harness_compile "$here/RoomSizesHarness.as" 1280,720 -source-path+="$work"
# Ruffle needs the movie's Scaleform placements adapted (a copy; the top bar's named parts).
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$lobby" "$work/lobby_menu.swf"
harness_display 1280x720
HARNESS_TIMEOUT=120 harness_run RoomSizesHarness.log -p low --width 1280 --height 720 -Pmovie=lobby_menu.swf RoomSizesHarness.swf
wait_for RoomSizesHarness.log 'SIZES RESULT' 1200 || true
harness_stop
harness_report 'SIZES .*' RoomSizesHarness.log
grep -q 'SIZES RESULT pass' "$work/RoomSizesHarness.log"
