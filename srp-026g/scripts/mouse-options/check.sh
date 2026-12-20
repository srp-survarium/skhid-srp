#!/usr/bin/env bash
# check.sh <main_menu.swf> [work dir] [WxH...]: Settings > Controls with exe patch 112's sliders and the Bindings
# window's Key hold time (docs/notes/mouse-options.md) in Ruffle, on a private CPU-only virtual display, driven
# with the pointer and the keyboard (xdotool): MouseOptionsHarness.as prints each slider's thumb, track and value
# field; this drags the thumb, clicks the track and types a value with Enter, telling the harness after each
# (the pointer brought into the stage's top left corner), which checks the value changed or is the one typed; then every dictionary's tip on one line. At each
# size (default 1920x1080 and 2560x1440). Screenshots into the work dir: mouse-<size>-<shot>.png (controls, the
# window). Exits 0 when the harness says pass at every size. No game, no server.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
menu=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"
export HARNESS_TIMEOUT=${HARNESS_TIMEOUT:-3000}
sizes=("${@:3}")
[[ ${#sizes[@]} -gt 0 ]] || sizes=(1920x1080 2560x1440)

main=$(git -C "$here" worktree list --porcelain | sed -n '1s/^worktree //p')
exe=${SKHID_ORIGINAL_EXE:-$main/private/function-map/inputs/026g/survarium.exe}
rows=$("${PYTHON:-python3}" "$here/../keys-window/rows.py" "$here/../../client-patches" "$exe" rows)
# every dictionary's texts of the page (MouseOptionsHarness's AIM .. BINDINGS)
texts=$("${PYTHON:-python3}" - "$here/../../client-patches" <<'PY'
import json, sys
sys.path.insert(0, sys.argv[1])
from localization_026g import CATALOG, LANGUAGES, read_translations
keys = ('st_srp_mouse_aim_option', 'st_srp_mouse_scope_option', 'st_srp_mouse_accel_option',
        'st_srp_mouse_accel_start_option', 'st_srp_mouse_accel_limit_option', 'st_srp_mouse_accel_hint',
        'st_srp_mouse_vertical_option', 'st_srp_mouse_lock_option', 'st_srp_hold_time_option', 'st_srp_key_bindings')
print(json.dumps([[read_translations(CATALOG / f'{name}.tsv')[k] for k in keys] for name, *_ in LANGUAGES],
                 ensure_ascii=False, separators=(',', ':')))
PY
)

cp "$menu" "$work/main_menu.swf"
status=0
for size in "${sizes[@]}"; do
    w=${size%x*} h=${size#*x}
    log=mouse-$size.log
    harness_compile "$here/MouseOptionsHarness.as" "$w,$h"
    harness_display "$size" ffmpeg-full xdotool
    harness_run "$log" -p high --no-gui --dummy-external-interface --width "$w" --height "$h" \
        "-Prows=$rows" "-Ptexts=$texts" MouseOptionsHarness.swf
    window=$(DISPLAY=$display timeout 30 xdotool search --sync --onlyvisible --name "." | head -1 || true)
    x() { DISPLAY=$display xdotool "$@"; }
    # mark <x> <what>: the pointer held in the corner's mark until the harness says what it saw (Ruffle on the CPU
    # draws a 1440p stage at a few frames a second), then away
    mark() {
        x mousemove --window "$window" "$1" 5
        wait_for "$log" "MOUSE $name $2:" 600 || true
        x mousemove --window "$window" 200 200; sleep 0.3
    }
    done_at=0 shots=' '
    while kill -0 "$ruffle_pid" 2>/dev/null && ! grep -q "MOUSE END" "$work/$log"; do
        for shot in $(grep -o 'MOUSE SHOT [a-z-]*$' "$work/$log" | cut -d' ' -f3); do
            if [[ $shots != *" $shot "* ]]; then
                sleep 1
                ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size "$size" -i "$display" -frames:v 1 \
                    "$work/mouse-$size-$shot.png"
                shots+="$shot "
            fi
        done
        count=$(grep -c 'MOUSE AT ' "$work/$log" || true)
        if ((count > done_at)); then
            read -r _ _ name tx ty x0 x1 ky fx fy value < <(grep -o 'MOUSE AT .*' "$work/$log" | sed -n "${count}p")
            done_at=$count
            x windowfocus "$window" || true
            # the thumb pressed and dragged a quarter of the track to the right, then let go
            x mousemove --window "$window" "$tx" "$ty" mousedown 1
            for step in 1 2 3 4 5 6; do x mousemove --window "$window" $((tx + (x1 - x0) * step / 24)) "$ty"; sleep 0.05; done
            x mouseup 1; sleep 0.5; mark 5 drag
            # the track clicked at three quarters of its length
            x mousemove --window "$window" $((x0 + (x1 - x0) * 3 / 4)) "$ky" click 1; sleep 0.5; mark 15 "track click"
            # the value typed into its field and applied with Enter
            x mousemove --window "$window" "$fx" "$fy" click 1; sleep 0.3
            x type --delay 60 "$value"; x key Return; sleep 0.5; mark 25 typed
        fi
        sleep 0.2
    done
    harness_stop
    harness_report 'MOUSE .*' "$log"
    grep -q "MOUSE RESULT pass" "$work/$log" && ! grep -q "MOUSE RESULT fail" "$work/$log" || status=1
done
exit $status
