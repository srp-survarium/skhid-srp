#!/usr/bin/env bash
# shot-eye: which eye a shot reads (srp-026g/docs/notes/weapon_fire.md, "Which eye a shot reads"), on the recorded
# matches of the world corpus (private/world-corpus of the main checkout, $SKHID_WORLD_CORPUS names another; or the
# folders of recordings given as arguments): srp-rec-table's tables of each recording (inputs, worlds, bullets), then
# scripts/frame-warp/shot_eye.py over them. Fails when a class of shots with a measurable spread of turns reads the
# other eye than the note says, or when the press's own turn and an earlier input's are not both measured.
# Run by tools/check: $CHECK_WORK is its folder.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source-path=SCRIPTDIR source=../../release/lib.sh
. "$here/../../release/lib.sh"
work=${CHECK_WORK:?run by tools/check}
main=$(dirname "$(git -C "$ROOT" rev-parse --path-format=absolute --git-common-dir)")
corpus=${SKHID_WORLD_CORPUS:-$main/private/world-corpus}
(($#)) || set -- "$corpus/live" "$corpus/local"

# The recordings' rosters (the 0xED masks, the kits' items) are read with server game data that has their items:
# $SRP_GAME_DATA, else this tree's as world-check makes it (release/build-content's quick build of the next patch),
# else the offered-patch list's when the manifest ships nothing new.
data=${SRP_GAME_DATA:-}
if [[ -z $data ]]; then
    say "the server game data of this tree (release/build-content, a quick build) ..." >&2
    "$here/build_content.sh" >"$work/build-content.log" 2>&1 ||
        { tail -n 20 "$work/build-content.log" >&2; die "build-content failed ($work/build-content.log)"; }
    data=$work/content/$DATA_NAME
fi
if [[ ! -f $data ]]; then
    say "the manifest ships no new patch: the list's server game data" >&2
    load_env SKHID_STOCK_DB
    use_patches live
    read_patch_list
    cache_patches >&2
    args=()
    while read -r name _ _ urls; do
        [[ -n $name ]] || continue
        args+=(--patch "$PATCH_CACHE/$name=$urls")
    done <<<"$LIST"
    data=$work/$DATA_NAME
    "$(game_data_bin)" build --db "$SKHID_STOCK_DB" "${args[@]}" --out "$data" >/dev/null
fi

bin=$(host_tool match-server srp-rec-table)
mapfile -t recordings < <(for folder in "$@"; do [[ -d $folder ]] && find "$folder" -name '*.srprec'; done | LC_ALL=C sort)
((${#recordings[@]})) || die "no recording in $*"
say "srp-rec-table of ${#recordings[@]} recording(s) ..."
mkdir -p "$work/tables"
printf '%s\n' "${recordings[@]}" | SRP_GAME_DATA=$data SRP_REC_TABLE_OLD_DATA=1 \
    xargs -P "${SHOT_EYE_JOBS:-4}" -I{} sh -c '
        out=$2/$(basename "$1" .srprec)
        "$0" "$1" "$out" >/dev/null 2>&1 || { rm -rf "$out"; exit 0; }
        rm -f "$out/rec_motion.csv" "$out/rec_levels.csv"
        gzip -1 -f "$out/rec_inputs.csv" "$out/rec_worlds.csv" "$out/rec_bullets.csv"' "$bin" {} "$work/tables"
read=$(find "$work/tables" -mindepth 2 -maxdepth 2 -name rec_bullets.csv.gz | wc -l)
((read == ${#recordings[@]})) || say "$((${#recordings[@]} - read)) recording(s) not read with $data: left out"
python3 "$ROOT/srp-026g/scripts/frame-warp/shot_eye.py" "$work/tables"
