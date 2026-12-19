#!/usr/bin/env bash
# shot-eye: which eye a shot reads (srp-026g/docs/notes/weapon_fire.md, "Which eye a shot reads"), on the recorded
# matches of the world corpus (private/world-corpus of the main checkout, $SKHID_WORLD_CORPUS names another; or the
# folders of recordings given as arguments): srp-rec-table's tables of each recording (inputs, worlds, bullets), then
# scripts/frame-warp/shot_eye.py over them. Fails when a class of shots with a measurable spread of turns reads the
# other eye than the note says. Run by tools/check: $CHECK_WORK is its folder.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source-path=SCRIPTDIR source=../../release/lib.sh
. "$here/../../release/lib.sh"
work=${CHECK_WORK:?run by tools/check}
main=$(dirname "$(git -C "$ROOT" rev-parse --path-format=absolute --git-common-dir)")
corpus=${SKHID_WORLD_CORPUS:-$main/private/world-corpus}
(($#)) || set -- "$corpus/live" "$corpus/local"

# The server game data of the stock db and the offered-patch list's patches (cached), as worlds.sh's: the tables
# read only the recordings' rosters with it.
load_env SKHID_STOCK_DB
use_patches live
read_patch_list
cache_patches >&2
args=()
while read -r name _ _ urls; do
    [[ -n $name ]] || continue
    args+=(--patch "$PATCH_CACHE/$name=$urls")
done <<<"$LIST"
"$(game_data_bin)" build --db "$SKHID_STOCK_DB" "${args[@]}" --out "$work/game-data.db" >/dev/null

bin=$(host_tool match-server srp-rec-table)
mapfile -t recordings < <(for folder in "$@"; do [[ -d $folder ]] && find "$folder" -name '*.srprec'; done | LC_ALL=C sort)
((${#recordings[@]})) || die "no recording in $*"
say "srp-rec-table of ${#recordings[@]} recording(s) ..."
mkdir -p "$work/tables"
printf '%s\n' "${recordings[@]}" | SRP_GAME_DATA=$work/game-data.db SRP_REC_TABLE_OLD_DATA=1 \
    xargs -P "${SHOT_EYE_JOBS:-4}" -I{} sh -c '
        out=$2/$(basename "$1" .srprec)
        "$0" "$1" "$out" >/dev/null 2>&1 || exit 0
        rm -f "$out/rec_motion.csv" "$out/rec_levels.csv"
        gzip -1 -f "$out/rec_inputs.csv" "$out/rec_worlds.csv" "$out/rec_bullets.csv"' "$bin" {} "$work/tables"
python3 "$ROOT/srp-026g/scripts/frame-warp/shot_eye.py" "$work/tables"
