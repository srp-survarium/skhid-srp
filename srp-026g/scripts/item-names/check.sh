#!/usr/bin/env bash
# check.sh <srp-026g/flash/lobby_menu> [work dir]: equipment's and loadouts' names (docs/notes/item-names.md) in Ruffle
# (CPU only: lavapipe on its own virtual X display, never the GPU). ItemNamesHarness.as makes the lobby
# movie's own inventory list, Character panel, rename window and information window, fed as the exe
# feeds them, and checks: the profiles' rename icon at the right end of an owned weapon's or armour's
# name bar (none on a stack); its click opens the rename window (no item click); Accept shows the name at once on
# the tile, the card (the own name alone) and the kit slot and sends srp_rename_item; srp's answer keeps
# it, a refusal's takes it back and the lobby's message box says why (every dictionary has the text),
# a relog's page shows it again, an empty name is the stock name again; the search by
# the stock name or the own one (every word, any order, part of a word, any script; one name on
# several weapons lists them together); another player's information window with its weapons' names;
# armour renamed as a weapon is; the loadout list's rename icons, the window, srp_rename_loadout, the
# name at once in the list, the title and the sale's question, an empty name "Loadout N" again.
# Pictures in the work dir: tiles.png, window.png, tag.png, viewed.png, card.png, refused.png,
# armour-window.png, armour.png, loadout-window.png, loadouts.png.
# The movie is built from the tree with ExternalInterface recorded (weapon-kit's HarnessExternal:
# Ruffle has none, and the rename window calls it as it opens), over the original
# tools/checks/movie.sh keeps.
# Exits 0 when it says pass; prints its lines. A work dir given is kept (the harness, Ruffle's log).
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
tree=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"

sha=$(sed -n 's/.*"movie_sha256": *"\([^"]*\)".*/\1/p' "$tree/movie.json")
original=${SKHID_CHECKS_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/skhid-checks}/originals/$sha.swf
[[ -f $original ]] || { echo "check.sh: $original: missing (tools/checks/movie.sh lobby_menu keeps it)" >&2; exit 1; }
# The test copy, where a tree sits (movie.json's data are the repository's tables, the scripts linked).
copy=$work/repo/srp-026g/flash/lobby_menu
rm -rf "$work/repo" "$work/lobby_menu.built.swf"
mkdir -p "$(dirname "$copy")"
cp -r "$tree" "$copy"
ln -s "$(readlink -f "$tree/../../scripts")" "$work/repo/srp-026g/scripts"
cp "$here/../weapon-kit/HarnessExternal.as" "$copy/src/HarnessExternal.as"
grep -rlZ "ExternalInterface" "$copy/src" | xargs -0 perl -pi -e 's/^\s*import flash\.external\.ExternalInterface;\n//; s/\bExternalInterface\./HarnessExternal./g'
"${PYTHON:-python3}" "$here/../../../tools/actionscript/flash_tree.py" --tools "$tools" build "$copy" "$original" \
    "$work/lobby_menu.built.swf" >"$work/lobby_menu.build.log" 2>&1 || { cat "$work/lobby_menu.build.log"; exit 1; }

"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work"
harness_compile "$here/ItemNamesHarness.as" 1280,720 -source-path+="$work"
# The native Scaleform placements Ruffle refuses, so the list's named children exist.
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$work/lobby_menu.built.swf" "$work/lobby_menu.swf"
harness_display 1280x720 imagemagick
harness_run ItemNamesHarness.log -p low --width 1280 --height 720 ItemNamesHarness.swf
for shot in tiles window tag viewed card refused armour-window armour loadout-window loadouts; do
    wait_for ItemNamesHarness.log "ITEMNAMES shot $shot\\|ITEMNAMES RESULT" || true
    if grep -q "ITEMNAMES shot $shot" "$work/ItemNamesHarness.log"; then
        sleep 2
        DISPLAY=$display import -window root "$work/$shot.png" 2>/dev/null || true
    fi
done
wait_for ItemNamesHarness.log 'ITEMNAMES RESULT' || true
harness_stop
harness_report 'ITEMNAMES .*' ItemNamesHarness.log
grep -q 'ITEMNAMES RESULT pass' "$work/ItemNamesHarness.log"
