#!/usr/bin/env bash
# check.sh <srp-026g/flash/lobby_menu> [work dir]: the right-click menu's Buy buys the item the menu was opened
# on (docs/notes/shop-character-menu.md), and its "Go to shooting range" with the launch it starts
# (docs/notes/shooting-range-menu.md), in Ruffle (CPU only: lavapipe on its own virtual X
# display, never the GPU). InventoryMenuHarness.as makes the lobby movie's own inventory list, item
# card, character menu and shop, right-clicks a list row, the kit's items in the inventory and in the
# shop, a bundle whose id is an owned item's, and a shop entry locked at its seller, chooses Buy and checks what reaches the buy dialog
# (GangShop.buyFunction); then the range's entry on an owned, a kit's, a buyable and a locked weapon,
# the text it sends and the launch against scripted lobby answers.
# The movie is built from the tree with the range's own ExternalInterface calls recorded (weapon-kit's
# HarnessExternal, in survarium/range only: the rest of the movie keeps Ruffle's dummy interface, as
# the menu's other steps were written against it), over the original tools/checks/movie.sh keeps.
# Exits 0 when it says pass; prints its lines. A work dir given is kept (the harness, Ruffle's log).
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
tree=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"

# The test copy, where a tree sits (movie.json's data are the repository's tables, the scripts linked).
copy=$work/repo/srp-026g/flash/lobby_menu
rm -rf "$work/repo" "$work/lobby_menu.built.swf"
mkdir -p "$(dirname "$copy")"
cp -r "$tree" "$copy"
ln -s "$(readlink -f "$tree/../../scripts")" "$work/repo/srp-026g/scripts"
cp "$here/../weapon-kit/HarnessExternal.as" "$copy/src/HarnessExternal.as"
grep -rlZ "ExternalInterface" "$copy/src/survarium/range" | xargs -0 perl -pi -e 's/^\s*import flash\.external\.ExternalInterface;\n//; s/\bExternalInterface\./HarnessExternal./g'
"$here/../../../tools/checks/movie.sh" lobby_menu "$work/lobby_menu.built.swf" "$copy" \
    >"$work/lobby_menu.build.log" 2>&1 || { cat "$work/lobby_menu.build.log"; exit 1; }

"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work" english
harness_compile "$here/InventoryMenuHarness.as" 1280,720 -source-path+="$work"
# The native Scaleform placements Ruffle refuses, so the list's and the card's named children exist.
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$work/lobby_menu.built.swf" "$work/lobby_menu.swf" --slider-labels
harness_display 1280x720
HARNESS_TIMEOUT=120 harness_run InventoryMenuHarness.log -p low --dummy-external-interface --width 1280 --height 720 InventoryMenuHarness.swf
wait_for InventoryMenuHarness.log 'INVMENU RESULT' 1200 || true
harness_stop
harness_report 'INVMENU .*' InventoryMenuHarness.log
grep -q 'INVMENU RESULT pass' "$work/InventoryMenuHarness.log"
