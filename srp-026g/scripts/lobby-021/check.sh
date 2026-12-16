#!/usr/bin/env bash
# exercise the separate 0.21d movie on a private display
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
. "$here/../ruffle_harness.sh"
harness_work "$2"
export LP_NUM_THREADS=2 JAVA_TOOL_OPTIONS="-XX:ActiveProcessorCount=2"
if [[ ${3:-} == menu ]]; then
    driver=MenuCheck
    screens=(escape leave options controls bindings key-prompt graphics sound)
    "${PYTHON:-python3}" -B "$here/../medical-cards/ruffle_movie.py" "$1" "$work/lobby_menu.swf"
    size=${4:-1920x1080}
else
    driver=HomeCheck
    screens=(ready squad-members squad-invite portrait bot-form create-room waiting rooms room-offer room-pin inside member-list inventory set-progress set-card set-active filters kit-rename loadouts perks magazines rename comparison alt expanded appearance attachments appearance-page modifications upgrade shop buy quantity sale factions history chooser character clan founder invited players chat nickname friends matchmaking player-info player-character clan-members clan-ranks results results-quiet)
    size=${3:-1920x1080}
    "${PYTHON:-python3}" -B "$here/../medical-cards/ruffle_movie.py" "$1" "$work/lobby_menu.swf" --slider-labels
    "${PYTHON:-python3}" -B "$here/../localization-check/harness_text.py" "$work" english
fi
cp "$here/$driver.as" "$here/Capture.asinc" "$here/ResultsCheck.asinc" "$work/"
harness_compile "$work/$driver.as" 1920,1080 -default-background-color=0x30302c
"${PYTHON:-python3}" -B "$here/fixture.py" "$work" "$driver"
harness_display "$size" ffmpeg-full xdotool
args=()
if [[ -f $work/stage.png && $size == 1920x1080 ]]; then args=(-P scene=1); fi
HARNESS_TIMEOUT=480 harness_run home.log --dummy-external-interface -p high --no-gui --width "${size%x*}" --height "${size#*x}" "${args[@]}" test.swf
for screen in "${screens[@]}"; do
    wait_for home.log "HOME $screen\|HOME RESULT" 1800 || break
    grep -q "HOME $screen" "$work/home.log" || break
    # Ruffle can log several Flash frames before it presents one X11 frame.
    # Leave the pane parked across a compositor refresh before sampling it.
    sleep 0.20
    ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size "$size" -i "$display" -frames:v 1 -threads 2 "$work/${screen/ready/home}.png"
    DISPLAY=$display xdotool search --onlyvisible --name Ruffle windowfocus key F12
done
wait_for home.log 'HOME RESULT' 1400 || true
harness_stop
if [[ $driver == HomeCheck ]]; then
    # The dummy external interface records the kit write. A repeat click
    # and closing the drawer must not send additional updates.
    awk '
        /HOME before magazine edit/ { editing = 1 }
        /HOME magazines/ { editing = 0 }
        /method: apply_profile_items/ { writes++; during += editing }
        END { exit !(writes == 1 && during == 1) }
    ' "$work/home.log"
fi
grep -E 'HOME |Error #' "$work/home.log"
grep -q 'HOME RESULT pass' "$work/home.log" && ! grep -q 'HOME ERROR\|ERROR ruffle_core::avm2' "$work/home.log"
