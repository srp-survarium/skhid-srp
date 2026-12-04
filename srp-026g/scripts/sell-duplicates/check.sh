#!/usr/bin/env bash
# check.sh <lobby_menu.swf> [work dir]: the inventory's Sell duplicates button and its tip of the rules
# (docs/notes/sell-duplicates.md) in Ruffle (CPU only: lavapipe on its own virtual X display, never
# the GPU). SellDuplicatesHarness.as makes the lobby movie's own inventory list; a real pointer
# (xdotool) on the button, lit and greyed, shows the tip: its lines the dictionary's, each whole, on
# the screen, in every language.
# Screenshots into the work dir: english.png (the lit button), english-greyed.png, <language>.png.
# Exits 0 when it says pass; prints its lines. A work dir given is kept (the harness, the shots,
# Ruffle's log). Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md),
# or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
lobby=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"

"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work"
harness_compile "$here/SellDuplicatesHarness.as" 1280,720 -source-path+="$work"
# The native Scaleform placements Ruffle refuses, so the list's named children exist.
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$lobby" "$work/lobby_menu.swf"
harness_display 1280x720 imagemagick xdotool
HARNESS_TIMEOUT=180 harness_run SellDuplicatesHarness.log -p low --width 1280 --height 720 SellDuplicatesHarness.swf
log=$work/SellDuplicatesHarness.log

# The harness's requests, one at a time: "SELLTIP DO <n> <what>".
window='' dx=0 dy=0 done=0
while :; do
    request=''
    for _ in $(seq 1800); do
        request=$(sed -n "s/^.*SELLTIP DO $((done + 1)) //p" "$log" | head -1)
        [[ -n $request ]] && break
        grep -q 'SELLTIP RESULT' "$log" && break
        sleep 0.1
    done
    [[ -n $request ]] || break
    read -r what a b <<<"$request"
    case $what in
    calibrate)
        # the one window on this display: Ruffle's; where its (400, 300) lands on the stage
        window=$(DISPLAY=$display timeout 20 xdotool search --sync --onlyvisible --name "." | head -1)
        DISPLAY=$display xdotool mousemove --window "$window" 400 300
        wait_for SellDuplicatesHarness.log 'SELLTIP mouse at' 600 || true
        read -r sx sy < <(sed -n 's/.*SELLTIP mouse at \([0-9]*\),\([0-9]*\).*/\1 \2/p' "$log" | head -1)
        dx=$((400 - sx)) dy=$((300 - sy))
        ;;
    move) DISPLAY=$display xdotool mousemove --window "$window" $((a + dx)) $((b + dy)) ;;
    shot)
        sleep 0.5
        DISPLAY=$display import -window root "$work/$a.png" 2>/dev/null || true
        ;;
    esac
    done=$((done + 1))
done
wait_for SellDuplicatesHarness.log 'SELLTIP RESULT' 1200 || true
harness_stop
harness_report 'SELLTIP .*' SellDuplicatesHarness.log
grep -q 'SELLTIP RESULT pass' "$log"
