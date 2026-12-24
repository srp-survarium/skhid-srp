#!/usr/bin/env bash
# check.sh <lobby_menu.swf> [work dir] [--cards-only]: rooms and player actions
# (docs/notes/rooms.md) in Ruffle (CPU only: lavapipe on its own virtual X display, never the GPU).
# RoomsHarness.as makes the lobby movie's own rooms window and tells it room states: Start and the
# move buttons (» «) for a private room's owner only, never for a member, an open room or a room
# playing its match; its two team columns, a member in the other after a move; no "N v N" and no
# max level for a private room (its info line, the facts beside the list); the list's three parts and
# what a newcomer finds in each room; the create window: each choice of bots, PIN, modes and maps, what
# is greyed, counted and still needed for it, the server's own rows of all this (server_rows.tsv, held to
# what it writes by a test of survarium), each reason of 18 to 22 in every language, a free-for-all's version, the player's last room, a press on
# the PIN putting the caret after it; squads' icons (docs/notes/squads.md)
# after their names in the room and the list's side panel, ours green, the names not moved; a
# squad soldier's greyed Join, New room and "IN SQUAD" Play. Then in
# every language (the dictionaries' texts): the list (a room's queue ours too), a room in each phase
# and hint (with squads too), the create window and the preset offer's buttons, no text or button
# label cut by its field, no two on one line meeting and none off its row by its letters (RowMeasure.as;
# a "ROOMS OVERLAP" line each); and the top
# bar's Play as the rooms' Leave (LEAVE ROOM, LEAVE QUEUE) and IN SQUAD, whole; the match settings'
# "Player vs Bots" opening the create window with bots. A second run
# checks the player menu (friend, Mute chat and its choices, message, squad) and the server-pushed
# friend and ignore lists, on a copy adapted by medical-cards/ruffle_movie.py. A third, on a copy built
# with ExternalInterface recorded (weapon-kit's HarnessExternal), checks what Create and Play now ask the
# server for: the room as chosen, and with Play now its Start, once, when the room is there. Before them, the vote's four or eight
# cards at the game's 1920x1080 and 1280x720, the window laid out as the game lays it out: each
# whole in the window, apart, over the players' panel, its texts whole, in every language; and there
# the create window's "Only" tip, beside its button, and its versions' list, closed by a press elsewhere.
# Exits 0 when it says pass; prints its lines. A work dir given is kept (the harness, Ruffle's log).
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
lobby=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"

# The texts the exe gives the movie (set_localization_data), from the dictionaries.
"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work"
# The server's own rows (survarium's lobby/rooms.rs writes them and holds the file to them): ROWS[case].
"${PYTHON:-python3}" - "$here/server_rows.tsv" "$work/ServerRows.as" <<'PY'
import json, sys
rows = {}
for line in open(sys.argv[1], encoding='utf-8').read().splitlines()[1:]:
    case, place, row = line.split('\t')
    rows.setdefault(case, []).append({'place': int(place), 'nickname': row})
with open(sys.argv[2], 'w', encoding='utf-8') as out:
    out.write('package\n{\n   public class ServerRows\n   {\n      public static const ROWS:Object = %s;\n   }\n}\n' % json.dumps(rows))
PY
harness_compile "$here/RoomsHarness.as" 1280,720 -source-path+="$work"
# Big enough for the 1920x1080 run of the cards (Ruffle's window has its menu bar too).
harness_display 1920x1300

# The vote's four or eight cards at the game's resolutions first (RoomsHarness.checkCardsAt): the window
# laid out and scaled as in the game, every card whole, apart and over the players in every language.
cp "$lobby" "$work/lobby_menu.swf"
for size in 1920x1080 1280x720; do
log=RoomsHarness-cards-$size.log
harness_run "$log" -p low --width "${size%x*}" --height "${size#*x}" -Pmovie=lobby_menu.swf -Pcards=1 RoomsHarness.swf
wait_for "$log" 'ROOMS RESULT' || true
kill "$ruffle_pid" 2>/dev/null || true
wait "$ruffle_pid" 2>/dev/null || true
ruffle_pid=
harness_report 'ROOMS .*' "$log"
grep -q 'ROOMS RESULT pass' "$work/$log"
done

if [[ ${3:-} == --cards-only ]]; then
    exit 0
fi

for players in 0 1 asks; do
if [[ $players == 0 ]]; then
    cp "$lobby" "$work/lobby_menu.swf"
elif [[ $players == asks ]]; then
    # The test copy, where a tree sits (movie.json's data are the repository's tables, the scripts linked).
    copy=$work/repo/srp-026g/flash/lobby_menu
    rm -rf "$work/repo" "$work/lobby_menu.asks.swf"
    mkdir -p "$(dirname "$copy")"
    cp -r "$here/../../flash/lobby_menu" "$copy"
    ln -s "$(readlink -f "$here/..")" "$work/repo/srp-026g/scripts"
    cp "$here/../weapon-kit/HarnessExternal.as" "$copy/src/HarnessExternal.as"
    grep -rlZ "ExternalInterface" "$copy/src/survarium/rooms" | xargs -0 perl -pi -e 's/^\s*import flash\.external\.ExternalInterface;\n//; s/\bExternalInterface\./HarnessExternal./g'
    "$here/../../../tools/checks/movie.sh" lobby_menu "$work/lobby_menu.asks.swf" "$copy" \
        >"$work/lobby_menu.build.log" 2>&1 || { cat "$work/lobby_menu.build.log"; exit 1; }
    mv "$work/lobby_menu.asks.swf" "$work/lobby_menu.swf"
else
    # Friends/context-menu symbols use native Scaleform placements that Ruffle
    # rejects. Adapt only the test copy, retaining the production ActionScript.
    "${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$lobby" "$work/lobby_menu.swf"
fi
log=RoomsHarness-$players.log
harness_run "$log" -p low --width 1280 --height 720 -Pmovie=lobby_menu.swf -Pplayers="$players" RoomsHarness.swf
wait_for "$log" 'ROOMS RESULT' || true
kill "$ruffle_pid" 2>/dev/null || true
wait "$ruffle_pid" 2>/dev/null || true
ruffle_pid=
harness_report 'ROOMS .*' "$log"
grep -q 'ROOMS RESULT pass' "$work/$log"
done
