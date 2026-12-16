#!/usr/bin/env bash
# check.sh <lobby_menu.swf> <work directory>: the armour sets and their bonuses in the lobby
# (docs/notes/set-bonuses.md), in Ruffle (CPU only, on its own virtual X display). SetBonusHarness.as
# checks the badge beside the helmet and the item pictures on its card. The bonus is muted
# while incomplete and counted in the weight breakdown only when the last piece is equipped.
# SHOTS="partial whole" captures the open card before and after the last piece.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
exec bash "$here/../weight-ui/check_ui.sh" "$1" "$2" "$here/SetBonusHarness.as" SETBONUS
