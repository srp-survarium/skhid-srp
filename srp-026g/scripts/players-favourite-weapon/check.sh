#!/usr/bin/env bash
# check.sh <lobby_menu tree> [work dir]: the Players page's favourite weapon column (the stock ranking
# window, PlayerRanking; docs/notes/lobby.md §2.16) in Ruffle (CPU only: lavapipe on its own virtual X
# display, never the GPU). The page asks the exe for its rows (Ruffle has no ExternalInterface): a test
# copy of the tree is built (flash_tree.py) with the skills window harness's HarnessExternal.as, which
# records the calls, over the original movie.json names as tools/checks/movie.sh keeps it (run that
# first). PlayersHarness.as makes the movie's own page, gives it srp's rows as the exe does (the games
# in `ranking`, the weapon `ranking - ranking_diff`) and checks each row's icon and number, the order,
# the own row, and the title and heading in every dictionary (see its header). Captures page.png into
# the work dir. Exits 0 when it says pass; prints its lines.
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
tree=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"

sha=$(sed -n 's/.*"movie_sha256": *"\([^"]*\)".*/\1/p' "$tree/movie.json")
original=${SKHID_CHECKS_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/skhid-checks}/originals/$sha.swf
[[ -f $original ]] || { echo "check.sh: $original: missing (tools/checks/movie.sh lobby_menu keeps it)" >&2; exit 1; }
# The test copy sits where a tree does (srp-026g/flash/<movie>): movie.json's data are the repository's
# tables, three levels up (the scripts, linked).
copy=$work/repo/srp-026g/flash/lobby_menu
rm -rf "$work/repo" "$work/lobby_menu.built.swf"
mkdir -p "$(dirname "$copy")"
cp -r "$tree" "$copy"
ln -s "$(readlink -f "$here/..")" "$work/repo/srp-026g/scripts"
cp "$here/../skills-take-back/HarnessExternal.as" "$copy/src/HarnessExternal.as"
grep -rlZ "ExternalInterface" "$copy/src" | xargs -0 perl -pi -e 's/^\s*import flash\.external\.ExternalInterface;\n//; s/\bExternalInterface\./HarnessExternal./g'
"${PYTHON:-python3}" "$here/../../../tools/actionscript/flash_tree.py" --tools "$tools" build "$copy" "$original" \
    "$work/lobby_menu.built.swf" >"$work/lobby_menu.build.log" 2>&1 || { cat "$work/lobby_menu.build.log"; exit 1; }
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$work/lobby_menu.built.swf" "$work/lobby_menu.swf"
cp "$here"/../../client-patches/localization/*.tsv "$work/"

harness_compile "$here/PlayersHarness.as" 1920,1080
harness_display 1920x1080 imagemagick
HARNESS_TIMEOUT=120 harness_run ruffle.log -p low --width 1920 --height 1080 PlayersHarness.swf
if wait_for ruffle.log 'PLAYERS shot page' 900; then
    sleep 1
    DISPLAY=$display import -window root "$work/page.png" 2>/dev/null || true
fi
wait_for ruffle.log 'PLAYERS RESULT' 600 || true
harness_stop
harness_report 'PLAYERS .*' ruffle.log
grep -q 'PLAYERS RESULT pass' "$work/ruffle.log"
