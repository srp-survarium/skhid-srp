#!/usr/bin/env bash
# check.sh <lobby_menu tree> [work dir]: another player's skills in the lobby (docs/notes/player_gear.md)
# in Ruffle (CPU only: lavapipe on its own virtual X display, never the GPU). The skills window calls
# the exe (Ruffle has no ExternalInterface): a test copy of the tree is built (flash_tree.py) with the
# skills window harness's HarnessExternal.as, which records the calls, over the original movie.json
# names as tools/checks/movie.sh keeps it (run that first). PlayerSkillsHarness.as gives srp's rows
# (PlayerSkills), opens the game's player information window with them and its Skills button's
# window, read only (see its header), at 1920x1080 and at 2560x1440, and captures info-<size>.png,
# skills-<size>.png and tab-<size>.png into the work dir. Exits 0 when both say pass; prints their lines.
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
tree=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"

sha=$(sed -n 's/.*"movie_sha256": *"\([^"]*\)".*/\1/p' "$tree/movie.json")
original=${SKHID_CHECKS_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/skhid-checks}/originals/$sha.swf
[[ -f $original ]] || { echo "check.sh: $original: missing (tools/checks/movie.sh lobby_menu keeps it)" >&2; exit 1; }
# The test copy sits where a tree does (srp-026g/flash/<movie>): movie.json's data are the repository's
# tables, three levels up (the scripts, linked).
copy=$work/repo/srp-026g/flash/lobby_menu
rm -rf "$work/repo" "$work/lobby_menu.built.swf"
mkdir -p "$(dirname "$copy")"
cp -r "$tree" "$copy"
ln -s "$(readlink -f "$tree/../../scripts")" "$work/repo/srp-026g/scripts"
cp "$here/../skills-take-back/HarnessExternal.as" "$copy/src/HarnessExternal.as"
grep -rlZ "ExternalInterface" "$copy/src" | xargs -0 perl -pi -e 's/^\s*import flash\.external\.ExternalInterface;\n//; s/\bExternalInterface\./HarnessExternal./g'
"${PYTHON:-python3}" "$here/../../../tools/actionscript/flash_tree.py" --tools "$tools" build "$copy" "$original" \
    "$work/lobby_menu.built.swf" >"$work/lobby_menu.build.log" 2>&1 || { cat "$work/lobby_menu.build.log"; exit 1; }
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$work/lobby_menu.built.swf" "$work/lobby_menu.swf"
cp "$here"/../../client-patches/localization/*.tsv "$work/"

harness_compile "$here/PlayerSkillsHarness.as" 1920,1080
status=0
for size in 1920x1080 2560x1440; do
    log=PlayerSkillsHarness-$size.log
    harness_display "$size" imagemagick
    harness_run "$log" -p low --width "${size%x*}" --height "${size#*x}" PlayerSkillsHarness.swf
    for shot in info skills tab loadouts; do
        wait_for "$log" "PSKILLS shot $shot" 900 || break
        sleep 1
        DISPLAY=$display import -window root "$work/$shot-$size.png" 2>/dev/null || true
    done
    wait_for "$log" 'PSKILLS RESULT' 900 || true
    harness_stop
    echo "$size:"
    harness_report 'PSKILLS .*' "$log"
    grep -q 'PSKILLS RESULT pass' "$work/$log" || status=1
done
exit $status
