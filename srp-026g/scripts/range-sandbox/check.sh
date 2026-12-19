#!/usr/bin/env bash
# check.sh <lobby_menu tree> [work dir]: the shooting range's sandbox (docs/notes/shooting-range-menu.md,
# "The sandbox"), in Ruffle (CPU only: lavapipe on its own virtual X display, never the GPU).
# SandboxHarness.as makes the lobby movie's own workshop window (SrvModifiersControlReskin,
# UpgradeWindow), inventory list, shop and profile, opens the sandbox from the right-click menu's
# "Go to shooting range" on an owned rifle, a buyable shop rifle and a locked pistol that nothing fits,
# fits and removes each kind of attachment (scope, muzzle device, grip, second sight and its side,
# parts with an exclusion, the round), and checks the bench's calls (srp_range_preview), the SR1 text
# Go sends, that NO call that changes the account (an item call, a move, a sale, a buy) and no lobby
# request leaves the movie while it is open, and that the stock workshop of an owned rifle still
# sends its calls before and after.
# The movie is built from a test copy of the tree with every ExternalInterface call recorded
# (weapon-kit's HarnessExternal) and the harness's own derived tables (derived/: the AK-74's parts and
# an exclusion, the HK416's second sights), over the original tools/checks/movie.sh keeps.
# Exits 0 when it says pass; prints its lines. A work dir given is kept (the harness, Ruffle's log).
# Java and Flex from private/actionscript/tools.json (tools/actionscript/README.md), or SRP_AS_TOOLS.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
tree=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"

# The original, as tools/checks/movie.sh keeps it by its sha256.
sha=$(sed -n 's/.*"movie_sha256": *"\([^"]*\)".*/\1/p' "$tree/movie.json")
original=${SKHID_CHECKS_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/skhid-checks}/originals/$sha.swf
[[ -f $original ]] || { echo "check.sh: $original: missing (tools/checks/movie.sh lobby_menu keeps it)" >&2; exit 1; }
# The test copy where a tree sits (srp-026g/flash/<movie>: movie.json's data are the repository's
# tables, the scripts linked), every ExternalInterface call the recorder's.
copy=$work/repo/srp-026g/flash/lobby_menu
rm -rf "$work/repo" "$work/lobby_menu.built.swf"
mkdir -p "$(dirname "$copy")"
cp -r "$tree" "$copy"
ln -s "$(readlink -f "$tree/../../scripts")" "$work/repo/srp-026g/scripts"
cp "$here/../weapon-kit/HarnessExternal.as" "$copy/src/HarnessExternal.as"
grep -rlZ "ExternalInterface" "$copy/src" | xargs -0 perl -pi -e 's/^\s*import flash\.external\.ExternalInterface;\n//; s/\bExternalInterface\./HarnessExternal./g'
"${PYTHON:-python3}" "$here/../../../tools/actionscript/flash_tree.py" --tools "$tools" build "$copy" "$original" \
    "$work/lobby_menu.built.swf" --derived "$here/derived" >"$work/lobby_menu.build.log" 2>&1 || { cat "$work/lobby_menu.build.log"; exit 1; }

"${PYTHON:-python3}" "$here/../localization-check/harness_text.py" "$work" english
harness_compile "$here/SandboxHarness.as" 1280,720 -source-path+="$work"
# The native Scaleform placements Ruffle refuses, so the window's and the list's named children exist.
"${PYTHON:-python3}" "$here/../medical-cards/ruffle_movie.py" "$work/lobby_menu.built.swf" "$work/lobby_menu.swf" --slider-labels
harness_display 1280x720
HARNESS_TIMEOUT=180 harness_run SandboxHarness.log -p low --width 1280 --height 720 SandboxHarness.swf
wait_for SandboxHarness.log 'SANDBOX RESULT' 1700 || true
harness_stop
harness_report 'SANDBOX .*' SandboxHarness.log
grep -q 'SANDBOX RESULT pass' "$work/SandboxHarness.log"
