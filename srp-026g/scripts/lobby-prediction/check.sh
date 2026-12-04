#!/usr/bin/env bash
# check.sh <lobby_menu.swf> [work dir]: moves, buys and sales shown at once
# (docs/notes/lobby-prediction.md), in Ruffle (CPU only: lavapipe on its own virtual X display, never
# the GPU). PredictionHarness.as makes the lobby movie's own Character panel (SrvLocalPlayerProfile)
# and inventory list, feeds them as the exe does, and checks Relocation.placed and the guesses: shown
# at once, their panel unlocked, their mark after their request, the server's state that comes
# while they wait kept until their answer (`K1;1`), a refusal undone by its answer, a burst never
# showing an older state, a stack's move not guessed, the silver, a bought item moved and sold at
# once (held until its buy's answer, sent with the server's id; dropped when the buy is refused),
# `K1;0` dropping every guess.
# Exits 0 when it says pass; prints its lines. A work dir given is kept (the harness, Ruffle's log).
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
lobby=$(readlink -f "$1")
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
