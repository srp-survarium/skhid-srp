#!/usr/bin/env bash
# make_pack.sh <resource-porter checkout> <split-capable vostok-port> <0.69d.split> <donor path list> <new work folder>
# Build the unscoped Barrett pack from the original donor volumes.
set -euo pipefail
(($# == 5)) || { head -n 3 "$0" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
porter=$(realpath "$1")
extract=$(realpath "$2")
split=$(realpath "$3")
work=$5
out=${SKHID_PACKS_DIR:?}/ffa-instagib-2
stock=${SKHID_STOCK_DB:?}
[[ ! -e $work && ! -e $out ]]
mkdir "$work"
python3 "$porter/scripts/weapons-069d-donor.py" "$extract" "$split" "$4" "$work/paths" barrett
prefix=()
while IFS= read -r path; do prefix+=(--prefix "$path"); done < "$work/paths"
"$extract" extract-bundle --db "$split" "${prefix[@]}" --output "$work/tree"
python3 -I "$here/strip_scope.py" "$work/tree/overlay/gameplay/game.options"
port=$porter/target/release/vostok-port
"$porter/target/release/examples/pack-donor-tree" "$work/tree/overlay" "$work/donor.db"
layers=() base=()
while IFS=$'\t' read -r kind file _; do
    [[ $kind == base ]] || continue
    archive=$HOME/.cache/skhid-release/patches/$file
    layers+=(--target-patch "$archive")
    base+=(--base-patch "$archive")
done < "$here/../../../release/content.tsv"
"$port" port-weapons-069d --manifest "$here/weapon.json" --donor-spec "$here/donor.json" \
    --donor "$work/donor.db" --target-db "$stock" "${layers[@]}" --output "$work/bundle"
"$port" pack from-bundle --base-db "$stock" "${base[@]}" --bundle "$work/bundle" \
    --output "$out" --id ffa-instagib --version 2
sha256sum "$out/pack.json"
