#!/usr/bin/env bash
# check.sh <srp-026g/flash/lobby_menu> [work dir] [old lobby_menu.swf]: the Player vs Bots menu's modes and
# maps, which are the server's rows (docs/notes/lobby.md 2.16.2), in Ruffle (CPU only: lavapipe on its own
# virtual X display, never the GPU). PvbMenuHarness.as tells the movie's own match settings the status and
# checks: every mode of the rows listed and named, a free-for-all's versions each a mode; the maps of the mode
# chosen alone; a mode the movie has not neither listed nor taken for the batteries; Free for All's sizes and
# hint, a team mode's own again; the request a press on Play makes; the loading screen's icon of the match it
# starts; a version gone from the next status; the names' widths in every language. An old movie given (the base
# commit's, tools/checks/movie.sh of its tree) shows the versions' rows nowhere, or lists them itself (a base with
# the versions): then nothing is compared.
# The movie is built from the tree with the match settings' ExternalInterface recorded (weapon-kit's
# HarnessExternal: Ruffle has none), over the original tools/checks/movie.sh keeps.
# Exits 0 when every run says pass; prints their lines. A work dir given is kept.
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
tree=$(readlink -f "$1")
before=${3:+$(readlink -f "$3")}
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"

sha=$(sed -n 's/.*"movie_sha256": *"\([^"]*\)".*/\1/p' "$tree/movie.json")
original=${SKHID_CHECKS_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/skhid-checks}/originals/$sha.swf
[[ -f $original ]] || { echo "check.sh: $original: missing (tools/checks/movie.sh lobby_menu keeps it)" >&2; exit 1; }
# The test copy, where a tree sits (movie.json's data are the repository's tables, the scripts linked).
copy=$work/repo/srp-026g/flash/lobby_menu
rm -rf "$work/repo" "$work/lobby_menu.built.swf"
mkdir -p "$(dirname "$copy")"
cp -r "$tree" "$copy"
ln -s "$(readlink -f "$tree/../../scripts")" "$work/repo/srp-026g/scripts"
cp "$here/../weapon-kit/HarnessExternal.as" "$copy/src/HarnessExternal.as"
perl -pi -e 's/^\s*import flash\.external\.ExternalInterface;\n//; s/\bExternalInterface\./HarnessExternal./g' \
    "$copy/src/survarium/gsearch/MatchMakingSettings.as"
"${PYTHON:-python3}" "$here/../../../tools/actionscript/flash_tree.py" --tools "$tools" build "$copy" "$original" \
    "$work/lobby_menu.built.swf" >"$work/lobby_menu.build.log" 2>&1 || { cat "$work/lobby_menu.build.log"; exit 1; }

"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work"
harness_compile "$here/PvbMenuHarness.as" 1280,720 -source-path+="$work"
# Ruffle needs the movie's Scaleform placements adapted (a copy; the top bar's named parts).
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$work/lobby_menu.built.swf" "$work/lobby_menu.swf"
movies=(lobby_menu.swf)
if [[ -n $before ]]; then
    "${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$before" "$work/lobby_menu_before.swf"
    movies+=(lobby_menu_before.swf)
fi
harness_display 1280x720
logs=()
for movie in "${movies[@]}"; do
    log=PvbMenuHarness-${movie%.swf}.log
    old=0
    [[ $movie != lobby_menu_before.swf ]] || old=1
    HARNESS_TIMEOUT=120 harness_run "$log" -p low --width 1280 --height 720 -Pmovie="$movie" -Pold="$old" PvbMenuHarness.swf
    wait_for "$log" 'MENU RESULT' 1200 || true
    kill "$ruffle_pid" 2>/dev/null || true
    wait "$ruffle_pid" 2>/dev/null || true
    ruffle_pid=
    logs+=("$log")
done
harness_stop
harness_report 'MENU .*' "${logs[@]}"
for log in "${logs[@]}"; do
    grep -q 'MENU RESULT pass' "$work/$log"
done
