#!/usr/bin/env bash
# wine-case.sh <folder of pin.exe and dot.exe> <pin: shared|alone> <dot: opaque|through|noactivate|none>
#
# One case under Wine's virtual desktop: the stand-in game, the dot, three clicks at the screen's
# middle, then both logs. The caller gives the display and the prefix, its own, not a player's:
# DISPLAY (an X server of 1280x720, e.g. Xvfb), WINEPREFIX, WINE and WINESERVER (the Wine build),
# xdotool on PATH. It ends that prefix's Wine server when done.
set -euo pipefail
folder=$(cd "$1" && pwd) pin=$2 dot=$3
: "${DISPLAY:?}" "${WINEPREFIX:?}" "${WINE:?}" "${WINESERVER:?}"
unset WAYLAND_DISPLAY XDG_SESSION_TYPE
windows="Z:${folder//\//\\}"
rm -f "$folder/pin.log" "$folder/dot.log"
"$WINE" explorer /desktop=rawmouse,1280x720 "$windows\\pin.exe" "$pin" >/dev/null 2>&1 &
sleep 4
if [[ $dot != none ]]; then
    "$WINE" explorer /desktop=rawmouse,1280x720 "$windows\\dot.exe" "$dot" >/dev/null 2>&1 &
    sleep 3
fi
xdotool mousemove 640 360
sleep 0.5
for _ in 1 2 3; do
    xdotool mousedown 1
    sleep 0.12
    xdotool mouseup 1
    sleep 1.5
done
"$WINESERVER" -k || true
sleep 1
cat "$folder/pin.log"
[[ $dot == none ]] || cat "$folder/dot.log"
