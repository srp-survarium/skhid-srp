#!/usr/bin/env bash
# check.sh <lobby_menu.swf> <work directory>: the armour sets and their bonuses in the lobby
# (docs/notes/set-bonuses.md), in Ruffle (CPU only, on its own virtual X display). SetBonusHarness.as
# gives the movie the sets' tables (a check build has none) and checks: a piece's card under the item's
# own lines (the set and its count, the bonus lines grey short of a piece and live for the whole set,
# with Shift the missing pieces; a copy counts as its piece; a set of no bonus its count alone;
# nothing on an item of no set), the kit panel's line and the set as a source of its own in the
# weight's tooltip, every language's texts.
# SHOTS="short whole" keeps a picture of each.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
exec bash "$here/../weight-ui/check_ui.sh" "$1" "$2" "$here/SetBonusHarness.as" SETBONUS
