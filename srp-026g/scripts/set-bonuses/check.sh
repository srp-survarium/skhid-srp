#!/usr/bin/env bash
# check.sh <lobby_menu.swf> <work directory>: the armour sets and their bonuses in the lobby
# (docs/notes/set-bonuses.md), in Ruffle (CPU only, on its own virtual X display). SetBonusHarness.as
# gives the movie the sets' tables (a check build has none) and checks: a kit in a whole set with a
# bonus has its lines (icon, value, name) right of the mask in the helmet's row, inside the panel,
# long names too; nothing for a kit short of a piece or in a set of no bonus, nothing of a set on a
# piece's card; the weight's tooltip has "Set bonus" as a source of its own; a copy counts as its
# piece; every language has the tooltip's word.
# SHOTS=whole keeps a picture of the whole set.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
exec bash "$here/../weight-ui/check_ui.sh" "$1" "$2" "$here/SetBonusHarness.as" SETBONUS
