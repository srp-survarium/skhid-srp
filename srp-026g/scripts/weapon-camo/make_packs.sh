#!/usr/bin/env bash
# usage: make_packs.sh <weapon-modules version> <its new version> <weapons-069-camo's new version>
#
# The weapons' camouflage masks made again by weapon_camo.py over a weapon-modules pack of
# $SKHID_PACKS_DIR, without porting anything, as two new packs there:
#   weapon-modules@<new>     the source pack's files with its masks made again (the files that stay
#                            are hard links; ../weapon-modules/pack_over.py);
#   weapons-069-camo@<new>   the masks of the textures the weapons-069 pack brought, which the
#                            guns' bodies draw too: the source pack holds neither them nor their masks.
# A full build of weapon-modules (../weapon-modules/make_pack.sh, step 3) makes its masks the same
# way. Prints each pack.json's sha256 for release/content.tsv. Needs Python with numpy and Pillow.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
(($# == 3)) || { sed -n '2,/^set/p' "$0" | sed '$d'; exit 2; }
: "${SKHID_PACKS_DIR:?the packs folder}"
source=$SKHID_PACKS_DIR/weapon-modules-$1 camo=$SKHID_PACKS_DIR/weapons-069-camo-$3
weapons_069=$SKHID_PACKS_DIR/weapons-069-$(grep -oP '^pack\tweapons-069@\K[^\t]+' "$root/release/content.tsv")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/bundle"
ln -s "$source/files" "$work/bundle/overlay"
ln -s "$source.modules-069d.json" "$work/bundle/modules-069d.json"
(cd "$source/files" && find textures -name '*_aoac.dds' | sort) >"$work/own"
options=$source/files/$(sed -n '1s/\.dds$/.options/p' "$work/own")
python3 -I "$here/weapon_camo.py" "$work/bundle" "$options" "$work/masks/overlay" --keep "$work/own" >/dev/null
python3 -I "$here/../weapon-modules/pack_over.py" --from "$source" --bundle "$work/masks" --version "$2" \
    --note "the camouflage masks by the whole-gun rule (scripts/weapon-camo/make_packs.sh)" | tail -n 1
python3 -I "$here/weapon_camo.py" "$work/bundle" "$options" "$camo" --textures "$weapons_069/files" \
    --skip "$work/own" --pack "weapons-069-camo@$3" | tail -n 2
