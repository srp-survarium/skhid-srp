#!/usr/bin/env bash
# check.sh <lobby_menu.swf> [work dir]: the kit panel's "0.21 animations" box
# (docs/notes/weapon-handling-021.md, "The choice") in Ruffle (CPU only, on its own virtual X display).
# AnimationSetHarness.as makes the lobby movie's own kit panel and checks: the box right of the
# boots, in their row, inside the gloves' column, in every language; unticked from a sign-in until srp's
# word; ticked by srp's word of 0.21; a click shown at once, a refusal back to srp's set, the last
# of several clicks kept. Captures panel.png into the work dir. Exits 0 when it says pass.
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
lobby=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"
"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work"
harness_compile "$here/AnimationSetHarness.as" 960,720 -source-path+="$work"
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$lobby" "$work/lobby_menu.swf"
harness_display 960x720 imagemagick
HARNESS_TIMEOUT=120 harness_run ruffle.log -p low --width 960 --height 720 -P shots=1 AnimationSetHarness.swf
wait_for ruffle.log "ANIMSET shot panel" 900 && sleep 1 && { DISPLAY=$display import -window root "$work/panel.png" 2>/dev/null || true; }
wait_for ruffle.log 'ANIMSET RESULT' 600 || true
harness_stop
harness_report 'ANIMSET .*' ruffle.log
grep -q 'ANIMSET RESULT pass' "$work/ruffle.log"
