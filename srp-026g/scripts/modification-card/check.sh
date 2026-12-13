#!/usr/bin/env bash
# check.sh <lobby_menu tree> <its original .swf> [work dir]: the modification window's item card is
# the inventory's, at its size, on the screen (also grown), gone with the pointer and the window;
# an item tip is drawn at the lobby's scale once (docs/notes/reroll-keep-old.md); a reroll offering two shows
# two rows (two.png in the work dir); Possible modifiers a group at a time (groups.png), at 2560 x 1440 in
# Ruffle (CPU only: lavapipe on its own virtual X display, never the GPU), with the lobby movie's own
# root. The window plays sounds (ExternalInterface, the exe; Ruffle has none) as it is made: a test
# copy of the tree is built (flash_tree.py) with ../message-focus/HarnessExternal.as in its place.
# The original is revision 24's flash_movies/lobby_menu.swf (movie.json; srp-game-data get).
# Exits 0 when it says pass; prints its lines. A work dir given is kept (the harness, Ruffle's log).
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
tree=$(readlink -f "$1")
original=$2
. "$here/../ruffle_harness.sh"
harness_work "${3:-}"

# The test copy: the recorder for ExternalInterface. It sits where a tree does (srp-026g/flash/<movie>):
# movie.json's data and made tables are the repository's, three levels up (the scripts, linked).
copy=$work/repo/srp-026g/flash/lobby_menu
rm -rf "$work/repo" "$work/lobby_menu.built.swf"
mkdir -p "$(dirname "$copy")"
cp -r "$tree" "$copy"
ln -s "$(readlink -f "$tree/../../scripts")" "$work/repo/srp-026g/scripts"
cp "$here/../message-focus/HarnessExternal.as" "$copy/src/HarnessExternal.as"
grep -rlZ "ExternalInterface" "$copy/src" | xargs -0 perl -pi -e 's/^\s*import flash\.external\.ExternalInterface;\n//; s/\bExternalInterface\./HarnessExternal./g'
if [[ $original == --cached-original ]]; then
    "$here/../../../tools/checks/movie.sh" lobby_menu "$work/lobby_menu.built.swf" "$copy"
else
    "${PYTHON:-python3}" "$here/../../../tools/actionscript/flash_tree.py" --tools "$tools" build "$copy" \
        "$(readlink -f "$original")" "$work/lobby_menu.built.swf"
fi
lobby=$work/lobby_menu.built.swf

harness_compile "$here/ModificationCardHarness.as" 2560,1440
# The native Scaleform placements Ruffle refuses, and the sliders' labels, so the root sets up its cards.
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$lobby" "$work/lobby_menu.swf" --slider-labels
harness_display 2560x1440 imagemagick
HARNESS_TIMEOUT=120 harness_run ModificationCardHarness.log -p low --width 2560 --height 1440 ModificationCardHarness.swf
# The window offering two: two.png in the work dir.
if wait_for ModificationCardHarness.log 'MODCARD shot two' 1200; then
    sleep 4
    DISPLAY=$display import -window root "$work/two.png" 2>/dev/null || true
fi
# Possible modifiers a group at a time: groups.png in the work dir.
if wait_for ModificationCardHarness.log 'MODCARD shot groups' 1200; then
    sleep 4
    DISPLAY=$display import -window root "$work/groups.png" 2>/dev/null || true
fi
wait_for ModificationCardHarness.log 'MODCARD RESULT' 1200 || true
harness_stop
harness_report 'MODCARD .*' ModificationCardHarness.log
grep -q 'MODCARD RESULT pass' "$work/ModificationCardHarness.log"
