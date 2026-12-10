#!/usr/bin/env bash
# check.sh <lobby_menu.swf> <work directory>: the armour sets and their bonuses in the lobby
# (docs/notes/set-bonuses.md), in Ruffle (CPU only, on its own virtual X display). SetBonusHarness.as
# gives the movie the sets' tables (a check build has none) and checks: a kit in a whole set with a
# bonus has the set's mark left of the helmet, in the helmet's row, its tooltip a card
# titled "Set bonus (total)" with the bonus's lines; nothing for a kit short of a piece or in a set
# of no bonus; a piece's card has its set's bonus under "Set bonus" (none for a set of no bonus or an
# item of no set); the weight's tooltip has "Set bonus" as a source of its own; a copy counts as its
# piece; every language's words.
# SHOTS=whole keeps a picture of the whole set.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
exec bash "$here/../weight-ui/check_ui.sh" "$1" "$2" "$here/SetBonusHarness.as" SETBONUS
