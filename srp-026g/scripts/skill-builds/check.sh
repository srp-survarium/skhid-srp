#!/usr/bin/env bash
# check.sh <lobby_menu.swf> [work dir]: the skills window's build tabs (docs/notes/skill-loadouts.md)
# in Ruffle (CPU only: lavapipe on its own virtual X display, never the GPU). SkillBuildsHarness.as
# makes the lobby movie's own SrvCharWindow on a made-up tree, tells it srp's presets list as
# LocalPlayerProfile would (each build's ranks, the active loadout's build) and the exe's skills, and
# clicks the tabs: hidden before the first list; a build drawn at the click and asked (one ask,
# its number); the answer kept; a refusal drawing the active loadout's build again; points not
# confirmed dropped by a switch; the `S;` rows parsed (a long build in two rows); every language's
# word and five tabs within the window. Then tabs.png (the window with the second build shown) into
# the work dir. Exits 0 when it says pass; prints its lines.
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
lobby=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"
"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work"
harness_compile "$here/SkillBuildsHarness.as" 1280,960 -source-path+="$work"
# The native Scaleform placements Ruffle refuses, so the window's named children exist.
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$lobby" "$work/lobby_menu.swf"
harness_display 1280x960 imagemagick
harness_run ruffle.log -p low --width 1280 --height 960 SkillBuildsHarness.swf
if wait_for ruffle.log 'SKILLBUILDS shot tabs' 900; then
    sleep 1
    DISPLAY=$display import -window root "$work/tabs.png" 2>/dev/null || true
fi
wait_for ruffle.log 'SKILLBUILDS RESULT' 600 || true
harness_stop
harness_report 'SKILLBUILDS .*' ruffle.log
grep -q 'SKILLBUILDS RESULT pass' "$work/ruffle.log"
