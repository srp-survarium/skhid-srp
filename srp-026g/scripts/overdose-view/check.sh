#!/usr/bin/env bash
# check.sh <hud.swf> [work dir]: the overdose's look (docs/notes/medicines.md, "The overdose's look")
# in Ruffle (CPU only: lavapipe on its own virtual X display), by OverdoseHarness.as. Exits 0 when
# it says pass; prints its lines.
# check.sh --stills <out dir> <hud.swf> <backdrop.png> [work dir]: 1280x720 pictures over the
# backdrop (none, the overlap's start between beats and at a beat, its full at a beat).
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
stills=''
if [[ ${1:-} == --stills ]]; then
    stills=$(readlink -f "$2")
    shift 2
fi
hud=$(readlink -f "$1")
shift
backdrop=''
if [[ -n $stills ]]; then
    backdrop=$(readlink -f "$1")
    shift
fi
. "$here/../ruffle_harness.sh"
harness_work "${1:-}"
if [[ -n $stills ]]; then width=1280 height=720; else width=640 height=360; fi
harness_compile "$here/OverdoseHarness.as" $width,$height -default-background-color=0x5A6066
cp "$hud" "$work/hud.swf"
params=(-Pmovie=hud.swf)
if [[ -n $stills ]]; then
    cp "$backdrop" "$work/backdrop.png"
    params+=(-Pmode=stills -Pbackdrop=backdrop.png)
fi
harness_display ${width}x${height} ffmpeg-full
log=$work/OverdoseHarness.log
HARNESS_TIMEOUT=120 harness_run OverdoseHarness.log -p high --no-gui --width $width --height $height "${params[@]}" OverdoseHarness.swf
if [[ -n $stills ]]; then
    mkdir -p "$stills"
    for name in none start start-beat full-beat; do
        wait_for OverdoseHarness.log "OVERDOSE still $name" 600 || { echo "no still $name: see $log" >&2; exit 1; }
        sleep 0.7
        ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size ${width}x${height} -i "$display" \
            -frames:v 1 "$stills/$name.png"
    done
    echo "stills: $stills"
fi
wait_for OverdoseHarness.log 'OVERDOSE RESULT' 600 || true
harness_stop
harness_report 'OVERDOSE .*' OverdoseHarness.log
grep -q 'OVERDOSE RESULT pass' "$log"
