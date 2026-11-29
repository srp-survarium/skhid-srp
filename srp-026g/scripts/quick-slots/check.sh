#!/usr/bin/env bash
# check.sh <lobby_menu.swf> [work dir]: the kit's quick places (docs/notes/quick-slots.md) in
# Ruffle (CPU only: lavapipe on its own virtual X display, never the GPU). QuickSlotsHarness.as
# makes the lobby movie's own player panel and gives it kits as the exe does: the pockets, the worn
# oxygen tank's place, the containers the six leave, the perks' marks among them. Then tank.png,
# the quick row of four kits, into the work dir. Exits 0 when it says pass; prints its lines.
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
lobby=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"
"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work" english
harness_compile "$here/QuickSlotsHarness.as" 1900,330 -source-path+="$work"
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$lobby" "$work/lobby_menu.swf" --slider-labels
cp "$here/../../client-patches/localization/english.tsv" "$work/"
harness_display 1900x330 imagemagick
HARNESS_TIMEOUT=180 harness_run ruffle.log -p low --width 1900 --height 330 QuickSlotsHarness.swf
if wait_for ruffle.log 'QUICK shot tank' 900; then
    sleep 1
    DISPLAY=$display import -window root "$work/tank.png" 2>/dev/null || true
fi
wait_for ruffle.log 'QUICK RESULT' 600 || true
harness_stop
harness_report 'QUICK .*' ruffle.log
grep -q 'QUICK RESULT pass' "$work/ruffle.log"
