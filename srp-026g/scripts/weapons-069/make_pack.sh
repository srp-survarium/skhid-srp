#!/usr/bin/env bash
# usage: make_pack.sh <resource-porter checkout> <donor.db> <work folder> <version>
#            [<pack id>@<version> ...]
#
# The content pack weapons-069@<version> (the 0.69d0 weapons, docs/notes/weapons-069.md) into
# $SKHID_PACKS_DIR; prints its pack.json's sha256 for release/content.tsv. The camouflage masks of
# its textures (the pack weapons-069-camo) are made of the bodies every gun draws now, by
# ../weapon-camo/make_packs.sh.
#   0. the packs named after the versions (weapons-031@3 weapons-046@3: the other weapon batches,
#      whose rows come before this one's) composed into one archive over that base, so the port
#      reuses what they add (the MP5's sounds, weapons-046's, that the G3SG/1 plays) instead of
#      adding it again;
#   1. resource-porter's port-weapons-069d (its shared weapon core with 0.69d0 as the donor,
#      docs/weapons-069d-026.md): the bundle of ports/weapons-069d.json and its sidecar, from
#      <donor.db> (the 0.69d0 files, its scripts/weapons-069d-donor.py) over what packs are
#      composed over: the stock resources.db and the manifest's base patches (with each gun's
#      lobby icon: 0.69d0's own, levelled);
#   2. vostok-port pack from-bundle against the same files.
# Needs cargo (nix-shell -p cargo rustc gcc zlib) and magick (the porter's texture encoder). Writes
# <work folder> (new) and the pack folder (new).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
(($# >= 4)) || { sed -n '2,/^set/p' "$0" | sed '$d'; exit 2; }
porter=$(cd "$1" && pwd) donor=$(realpath "$2") work=$3 version=$4
shift 4
: "${SKHID_STOCK_DB:?the stock resources.db}" "${SKHID_PACKS_DIR:?the packs folder}"
pack=$SKHID_PACKS_DIR/weapons-069-$version
[[ ! -e $work && ! -e $pack ]] || { echo "$work or $pack is already there" >&2; exit 1; }
mkdir -p "$work"
# What packs are composed over (release/content.tsv's base rows).
cache=$HOME/.cache/skhid-release/patches
layers=() bases=()
while IFS=$'\t' read -r kind name _; do
    [[ $kind == base ]] || continue
    [[ -f $cache/$name ]] || { echo "$cache/$name is missing (release/build-content fetches it)" >&2; exit 1; }
    layers+=(--target-patch "$cache/$name") bases+=(--base-patch "$cache/$name")
done <"$root/release/content.tsv"
(cd "$porter" && cargo build -q --release --bin vostok-port)
port=$porter/target/release/vostok-port
if (($#)); then
    over=()
    for p in "$@"; do
        # vostok-port does not read a pack's file list: it gets the pack without it
        python3 -I "$root/release/pack_manifest.py" porter-view "$SKHID_PACKS_DIR/${p%@*}-${p#*@}" "$work/$p"
        over+=(--pack "$work/$p")
    done
    "$port" pack patch --base-db "$SKHID_STOCK_DB" "${bases[@]}" "${over[@]}" --out-dir "$work/over" \
        --archive "$work/resources.db.patch_255" >/dev/null
    layers+=(--target-patch "$work/resources.db.patch_255") bases+=(--base-patch "$work/resources.db.patch_255")
fi
"$port" port-weapons-069d --manifest "$porter/ports/weapons-069d.json" \
    --donor-spec "$porter/ports/donor-weapons-069d.json" --donor "$donor" \
    --target-db "$SKHID_STOCK_DB" "${layers[@]}" --output "$work/bundle" >"$work/port.log"
"$port" pack from-bundle --base-db "$SKHID_STOCK_DB" "${bases[@]}" --bundle "$work/bundle" \
    --output "$pack" --id weapons-069 --version "$version"
python3 -I "$root/release/pack_manifest.py" seal "$pack" >/dev/null
echo "weapons-069@$version: $(sha256sum "$pack/pack.json" | cut -d' ' -f1)"
