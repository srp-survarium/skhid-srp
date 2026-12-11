#!/usr/bin/env bash
# check.sh <lobby_menu.swf> [work dir]: the skills window's builds row (docs/notes/skill-loadouts.md)
# in Ruffle (CPU only: lavapipe on its own virtual X display, never the GPU). SkillBuildsHarness.as
# makes the lobby movie's own SrvCharWindow on a made-up tree, scaled as the lobby scales at the
# stage's size, tells it srp's presets list as LocalPlayerProfile would and the exe's skills, and
# clicks the builds' buttons: off before the first list; each button the build's icon (its
# most-ranked skill's until one is picked) and number, its points in the tip; a build drawn at the
# click and asked once; the answer kept; a refusal drawing the active loadout's build again; the
# icon picker (a right click, or a click on the build shown; the icons in the tree's order, row I left
# to right, then row II) and a pick asked, kept, and the pick again none; points not confirmed dropped
# by a switch; the `S;` rows parsed; the row on the branch tabs' grid in their place under the
# title, above the points; the tabs under the points on a pane of their own (the window's
# tab_panel.png, placed as under the row), nothing overlapping them (the points, the reset button,
# the progress, the tree, whose fifth row stays above Confirm); every language's tip; the Character panel's loadout list, each row
# its build's icon (the tab's) in a column right of its text, a tab's click and an icon pick shown
# at once. Run at 1920x1080, 2560x1440 and 3440x1440; at each, row-<size>.png, picker-<size>.png
# and loadouts-<size>.png into the work dir. Exits 0 when every run says pass.
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
lobby=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"
"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work"
harness_compile "$here/SkillBuildsHarness.as" 1920,1080 -source-path+="$work"
# The native Scaleform placements Ruffle refuses, so the window's named children exist.
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$lobby" "$work/lobby_menu.swf"
failed=0
for size in ${SKILL_BUILDS_SIZES:-1920x1080 2560x1440 3440x1440}; do
    harness_display "$size" imagemagick
    harness_run "ruffle-$size.log" -p low --width "${size%x*}" --height "${size#*x}" SkillBuildsHarness.swf
    for shot in row picker loadouts; do
        if wait_for "ruffle-$size.log" "SKILLBUILDS shot $shot" 900; then
            sleep 1.5
            DISPLAY=$display import -window root "$work/$shot-$size.png" 2>/dev/null || true
        fi
    done
    wait_for "ruffle-$size.log" 'SKILLBUILDS RESULT' 600 || true
    harness_stop
    harness_report 'SKILLBUILDS \(stage\|layout\|RESULT\).*' "ruffle-$size.log"
    grep -q 'SKILLBUILDS RESULT pass' "$work/ruffle-$size.log" || failed=1
done
exit $failed
