#!/usr/bin/env bash
# check.sh <lobby_menu tree> [work dir]: a mission's results screen (MissionResults) in Ruffle (CPU only:
# lavapipe on its own virtual X display, never the GPU). The screen asks the game for its match's report
# (srp_mission_report; Ruffle has no ExternalInterface): a test copy of the tree is built with
# HarnessExternal.as in its place, and in the place of removeChildren, which throws in the game on an empty
# container, over the original movie.json names as tools/checks/movie.sh keeps it
# (run that first). MissionResultsHarness.as first opens and closes the screen of a match of every kind that
# is no mission's, won and not, then checks the column's words for many tasks, a lost mission, a
# list too long for its column, a reason under the list, a done task that lost the mission, no report and
# another match's screen after it; then every page in the twelve dictionaries: no word cut, nothing past its
# box, no two texts over each other.
# Exits 0 when it says pass; prints its lines. A work dir given is kept (the harness, Ruffle's log).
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
ln -s "$(readlink -f "$tree/../../scripts")" "$work/repo/srp-026g/scripts"
find "$copy/src" -name '*.as' -exec perl -pi -e 's/(?:\b([\w.]+)\.)?\bremoveChildren\([^()]*\)/"HarnessExternal.removeChildren(" . ($1 \/\/ "this") . ")"/ge' {} +
cp "$here/HarnessExternal.as" "$copy/src/HarnessExternal.as"
grep -rlZ "ExternalInterface" "$copy/src" | xargs -0 perl -pi -e 's/^\s*import flash\.external\.ExternalInterface;\n//; s/\bExternalInterface\./HarnessExternal./g'
"${PYTHON:-python3}" "$here/../../../tools/actionscript/flash_tree.py" --tools "$tools" build "$copy" "$original" \
    "$work/lobby_menu.built.swf" >"$work/lobby_menu.build.log" 2>&1 || { cat "$work/lobby_menu.build.log"; exit 1; }

# The texts the exe gives the movie (set_localization_data), from the dictionaries.
"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work"
"${PYTHON:-python3}" "$here/game_text.py" "$work"
harness_compile "$here/MissionResultsHarness.as" 1920,1080 -source-path+="$work"
# The native Scaleform placements Ruffle refuses, so the screen's named children exist.
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$work/lobby_menu.built.swf" "$work/lobby_menu.swf"
harness_display 1920x1080
HARNESS_TIMEOUT=400 harness_run MissionResultsHarness.log -p low --width 1920 --height 1080 MissionResultsHarness.swf
wait_for MissionResultsHarness.log 'MISSIONRESULTS RESULT' 4000 || true
harness_stop
harness_report 'MISSIONRESULTS .*' MissionResultsHarness.log
grep -q 'MISSIONRESULTS RESULT pass' "$work/MissionResultsHarness.log"
