#!/usr/bin/env bash
# usage: make_pack.sh <resource-porter checkout> <survey vostok-port> <0.69d0 .split> <work folder> <version>
#            [--maps-from <weapon-modules pack>] [<0.69d0 item>...]
#
# The content pack weapon-modules@<version> into $SKHID_PACKS_DIR (docs/notes/attachments.md,
# docs/notes/remodel-069.md): every gun of ../remodel-069/remodel-069d.json on 0.69d0's model in two
# bodies (whole and bare), 0.69d0's modules as static models, the modules table
# (gameplay/weapon_modules.srpm) and the bodies' camouflage masks; and the weapons' own camouflages'
# bodies (../weapon-own-camo/paints-069d.json, laid over the sidecar, its `plain` on the sidecar's
# guns a paint is the body of), a record each in the table
# keyed by the camouflage item (../weapon-own-camo/camouflages.tsv; docs/notes/weapon-camo.md).
# Prints the pack.json's sha256 for release/content.tsv.
#   1. 0.69d0's weapon models, materials and textures (all of them: which modules a gun takes is what
#      the build works out) as one archive with gameplay/game.options; kept in the work folder
#      (donor.db) and made once;
#   2. resource-porter's port-modules (its docs/modules-069d-026.md) over what players had before
#      the pack (the stock resources.db and the patches of release/patches.tsv below 69), with the released scope pairs
#      (../scope-fits/released-pairs.tsv: one 0.69d0 does not give is a legacy row); its check of
#      every gun and fit against 0.69d0 is in <work folder>/bundle/modules-069d.json, and a failure
#      is printed;
#   3. the camouflage masks (_aoac, client patch 44) of the textures the whole bodies draw, into the
#      bundle, by ../weapon-camo/weapon_camo.py (the whole gun painted but the parts a fit replaces
#      and the cartridges), less the textures players have a mask for: those are an earlier port's
#      pack's (weapons-069-camo, made by ../weapon-camo/make_packs.sh);
#   4. vostok-port pack from-bundle against the same files; the build's record
#      (bundle/modules-069d.json) is kept in the pack's folder.
# --maps-from keeps the source pack’s existing gloss and Fresnel maps for a geometry change.
# Newly introduced maps still come from the donor.
# With 0.69d0 items named: those guns alone (a quick pack for a local test; its id says so; a mask
# of it paints the parts its own guns draw of a texture, not those of a gun left out).
# $SKHID_RENDERS: a folder for the pictures of the check (review.py makes the pages of them).
# <survey vostok-port>: one that reads 0.69d0's compressed volumes and .split lists.
# Needs cargo (nix-shell -p cargo rustc gcc zlib), magick (the porter's texture encoder) and Python
# with numpy and Pillow (weapon_camo.py).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
(($# >= 5)) || { sed -n '2,/^set/p' "$0" | sed '$d'; exit 2; }
porter=$(cd "$1" && pwd) survey=$2 split=$3 work=$4 version=$5
shift 5
: "${SKHID_STOCK_DB:?the stock resources.db}" "${SKHID_PACKS_DIR:?the packs folder}"
maps=()
if [[ ${1-} == --maps-from ]]; then maps=("$2"); shift 2; fi
id=weapon-modules only=()
for item in "$@"; do only+=(--only "$item"); id=weapon-modules-quick; done
pack=$SKHID_PACKS_DIR/$id-$version
for d in "$work/bundle" "$pack"; do
    [[ ! -e $d ]] || { echo "$d is already there" >&2; exit 1; }
done
mkdir -p "$work"
cache=$HOME/.cache/skhid-release/patches
# The players' files before this pack's first release (patch 69): a remodel's or a module's path
# must be new to them, and release/build-content packs only what differs from what players have
# (as fix/builtin-suppressors, 176ebfec6, which this follows).
first=69
layers=() bases=()
while read -r n; do
    ((n < first)) || continue
    [[ -f $cache/resources.db.patch_$n ]] || { echo "$cache/resources.db.patch_$n is missing (release/build-content fetches it)" >&2; exit 1; }
    layers+=(--target-patch "$cache/resources.db.patch_$n") bases+=(--base-patch "$cache/resources.db.patch_$n")
done < <(grep -v '^#' "$root/release/patches.tsv" | cut -f1 | grep -oE '[0-9]+$')
(cd "$porter" && cargo build -q --release --bin vostok-port --example pack-donor-tree)
port=$porter/target/release/vostok-port
if [[ ! -f $work/donor.db ]]; then
    "$survey" extract-bundle --db "$split" --prefix models/weapons/ --prefix material_instances/weapons/ \
        --prefix textures/weapons/ --prefix textures/editor/ --output "$work/tree" >/dev/null
    "$survey" extract --db "$split" --path gameplay/game.options --output "$work/tree/overlay/gameplay/game.options" >/dev/null
    "$porter/target/release/examples/pack-donor-tree" "$work/tree/overlay" "$work/donor.db" >/dev/null
    rm -r "$work/tree"
fi
mkdir -p "$work/spec"
python3 -I -c 'import json, sys
spec, paints = (json.load(open(f)) for f in sys.argv[1:3])
assert not spec["guns"].keys() & paints["guns"].keys(), "a paint is a live gun already"
spec["guns"].update(paints["guns"])
for gun, plain in paints.get("plain", {}).items():
    spec["guns"][gun]["plain"] = plain
json.dump(spec, open(sys.argv[3], "w"), indent=1)' "$here/../remodel-069/remodel-069d.json" \
    "$here/../weapon-own-camo/paints-069d.json" "$work/spec/remodel-069d.json"
# A hand-painted paint is no 0.69d0 item: the port leaves it out, and it is laid over the finished
# packs (its body a folder of ../weapon-own-camo: painted.py; the ASh-12's: ariadne/build.py).
awk -F'\t' 'NR == FNR { painted[$1]; next } /^#/ || !($4 in painted)' \
    <(cd "$here/../weapon-own-camo" && ls -d */ | tr -d /; echo ash_12_ariadne) \
    "$here/../weapon-own-camo/camouflages.tsv" >"$work/spec/donor-paints.tsv"
"$port" port-modules --id "$id" --donor-spec "$work/spec/remodel-069d.json" \
    --items "$here/../remodel-069/items.tsv" --paints "$work/spec/donor-paints.tsv" \
    --ids "$here/ids.tsv" "${only[@]}" \
    --released "$here/../scope-fits/released-pairs.tsv" --donor "$work/donor.db" \
    --target-db "$SKHID_STOCK_DB" "${layers[@]}" ${SKHID_RENDERS:+--renders "$SKHID_RENDERS"} --output "$work/bundle" \
    | tee "$work/port-modules.log"
# The camouflage masks: weapon_camo.py reads the bundle's models and textures and copies the stock
# _aoac options.
masks=$work/masks
rm -rf "$masks"
mkdir -p "$masks"
for db in "$SKHID_STOCK_DB" "${layers[@]}"; do
    [[ $db == --target-patch ]] || "$port" list --db "$db" --prefix textures/
done | grep '_aoac\.dds$' | sort -u >"$masks/players.aoac"
"$port" extract --db "$SKHID_STOCK_DB" --output "$masks/aoac.options" \
    --path textures/character/human/black_market_01/black_market_01_torso_aoac.options >/dev/null
python3 -I "$here/../weapon-camo/weapon_camo.py" "$work/bundle" "$masks/aoac.options" "$masks/out" \
    --skip "$masks/players.aoac" >"$masks/camo.log"
python3 -I "$here/masks.py" "$masks/out" "$work/bundle" "${maps[@]}"
"$port" pack from-bundle --base-db "$SKHID_STOCK_DB" "${bases[@]}" --bundle "$work/bundle" \
    --output "$pack" --id "$id" --version "$version" >/dev/null
cp "$work/bundle/modules-069d.json" "$pack/modules-069d.json"
cp "$work/bundle/modules-069d.json" "$pack.modules-069d.json"
echo "$id@$version: $(sha256sum "$pack/pack.json" | cut -d' ' -f1)"
