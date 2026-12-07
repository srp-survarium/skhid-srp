#!/usr/bin/env bash
# check.sh <hud.swf> [work dir]: "Names on minimap" (exe patch 83's srp_minimap_names, docs/notes/tab-map-names.md)
# in Ruffle on a private CPU-only virtual display (lavapipe, never the GPU), at 1920x1080 and 1280x720:
# MinimapNamesHarness.as, the hud movie's own root fed a match; screenshots minimap-names-on-<w>x<h>.png (a turning
# minimap), minimap-names-static-<w>x<h>.png (Static minimap) and
# minimap-names-off-<w>x<h>.png into the work dir. Exits 0 when every run says pass; prints their lines.
# A work dir given is kept. Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md),
# or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
hud=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"

"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$hud" "$work/hud.swf"
logs=()
for size in 1920x1080 1280x720; do
    harness_compile "$here/MinimapNamesHarness.as" "${size/x/,}" -default-background-color=0x4A5257
    mv "$work/MinimapNamesHarness.swf" "$work/MinimapNamesHarness-$size.swf"
    harness_display "$size" ffmpeg-full
    log=MinimapNamesHarness-$size.log
    harness_run "$log" -p high --no-gui --width "${size%x*}" --height "${size#*x}" "MinimapNamesHarness-$size.swf"
    for shot in static on off; do
        wait_for "$log" "MINIMAP SHOT $shot\|MINIMAP RESULT" && sleep 0.3 &&
            ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size "$size" -i "$display" -frames:v 1 \
                "$work/minimap-names-$shot-$size.png"
    done
    wait_for "$log" 'MINIMAP RESULT' || true
    harness_stop
    logs+=("$log")
done

harness_report 'MINIMAP .*' "${logs[@]}"
! grep -q "MINIMAP RESULT fail" "${logs[@]/#/$work/}" && for log in "${logs[@]}"; do
    grep -q "MINIMAP RESULT pass" "$work/$log" || exit 1
done
