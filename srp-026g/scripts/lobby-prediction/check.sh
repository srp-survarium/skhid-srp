#!/usr/bin/env bash
# check.sh <lobby_menu.swf> [work dir]: moves, buys and sales shown at once
# (docs/notes/lobby-prediction.md), in Ruffle (CPU only: lavapipe on its own virtual X display, never
# the GPU). PredictionHarness.as makes the lobby movie's own Character panel (SrvLocalPlayerProfile)
# and inventory list, feeds them as the exe does, and checks Relocation.placed and the guesses: shown
# at once, their panel unlocked, their mark after their request, the server's state that comes
# while they wait kept until their answer (`K1;1`), a refusal undone by its answer, a burst never
# showing an older state, a stack's move not guessed, the silver, a bought item moved and sold at
# once (held until its buy's answer, sent with the server's id; dropped when the buy is refused),
# `K1;0` dropping every guess; no guessed id sent in any exe call (the results screen's card bought
# from its slot used with the server's id at its buy's answer; held, renamed and dropped calls).
# One item, one item's work: the items rebuilt when the exe hands the whole inventory again after a
# modification's offer and choice (none for an unchanged one, the changed item alone otherwise).
# A kit change draws what differs (docs/notes/lobby-prediction.md): the cells whose item differs, the tiles
# of the items put on or taken off; nothing for the server's kit as the guess showed it.
# Exits 0 when it says pass; prints its lines. A work dir given is kept (the harness, Ruffle's log).
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
lobby=$(readlink -f "$1")
# Every exe call naming items (LocalPlayerProfile.ITEM_ARGS) goes through itemCall: a guessed id
# never leaves the movie. One made another way fails here.
src="$here/../../flash/lobby_menu/src"
names=$(sed -n '/ITEM_ARGS:Object = {/,/};/s/^ *\([a-z_]*\):\[.*/\1/p' "$src/survarium/player/LocalPlayerProfile.as" | paste -sd'|')
[ -n "$names" ] || { echo 'PREDICTION RESULT fail: no ITEM_ARGS in LocalPlayerProfile.as'; exit 1; }
if bypass=$(grep -rnE "ExternalInterface\.call\(\"($names)\"" "$src" --include='*.as'); then
   echo "PREDICTION RESULT fail: an exe call naming items not made through LocalPlayerProfile.itemCall:"
   echo "$bypass"
   exit 1
fi
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"
harness_compile "$here/PredictionHarness.as" 1280,720
# The native Scaleform placements Ruffle refuses, so the panel's named children exist.
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$lobby" "$work/lobby_menu.swf"
harness_display 1280x720
harness_run PredictionHarness.log -p low --width 1280 --height 720 PredictionHarness.swf
wait_for PredictionHarness.log 'PREDICTION RESULT' || true
harness_stop
harness_report 'PREDICTION .*' PredictionHarness.log
grep -q 'PREDICTION RESULT pass' "$work/PredictionHarness.log"
