#!/usr/bin/env bash
# usage: make_pack.sh <vostok-port> <0.69d0 .split> <0.69d0 donor.db with gameplay/game.options> <work> <version>
#
# The content pack ppsh-reload-069@<version> into $SKHID_PACKS_DIR (docs/notes/weapon-parts.md, "The PPSh
# and its drum"): the PPSh's two magazines' reloads as 0.69d0 plays them, each two clips of its own
# (reload_tactic and reload, the tactical and the empty one):
#   - the box magazine's, its item `ppsh`'s (animations-ppsh-069d.json): under
#     animations/single/weapons/ppsh_drum/, beside the clips of 0.69d0's PPSh pack weapons-069 brought,
#     which the PPSh plays (ppsh-069-1.json);
#   - the drum's, its item `ppsh_drum`'s reload_tactic_drum_magazine and reload_drum_magazine
#     (animations-ppsh-drum-069d.json): under animations/single/weapons/ppsh_762x25_71_round_mag/, the
#     drum part's own, which a PPSh wearing the drum plays (parts.py OWN_CLIPS).
#   1. the clips the donor's reload states name and its gameplay/game.options as an archive (the .split's
#      volume of game.options is not extracted here: the donor.db of make_pack.sh in weapon-modules has
#      it);
#   2. vostok-port port-animation-set, one run a magazine, over players' files (release/base.tsv's base
#      and the patches after it, from the release's cache): it checks the clips drive 0.26g's rigs and
#      the reload's sound lists are the PPSh's (0.69d0's two items have the same), and converts them;
#   3. the two bundles' clips (not the PPSh's config each run writes) as a pack.
# Prints the pack.json's sha256 for release/content.tsv.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
(($# == 5)) || { sed -n '2,/^set/p' "$0" | sed '$d'; exit 2; }
port=$1 split=$2 donor=$3 work=$4 version=$5
: "${SKHID_PACKS_DIR:?the packs folder}"
pack=$SKHID_PACKS_DIR/ppsh-reload-069-$version
for d in "$work" "$pack"; do
    [[ ! -e $d ]] || { echo "$d is already there" >&2; exit 1; }
done
cache=$HOME/.cache/skhid-release/patches
base=$(grep -v '^#' "$root/release/base.tsv" | grep -m1 -oE '^resources\.db\.base_[0-9]+')
first=${base##*_}
layers=(--target-db "$cache/$base") bases=(--base-db "$cache/$base")
while read -r n; do
    ((n > first)) || continue
    [[ -f $cache/resources.db.patch_$n ]] || { echo "$cache/resources.db.patch_$n is missing (release/build-content fetches it)" >&2; exit 1; }
    layers+=(--target-patch "$cache/resources.db.patch_$n") bases+=(--base-patch "$cache/resources.db.patch_$n")
done < <(grep -v '^#' "$root/release/patches.tsv" | cut -f1 | grep -oE '[0-9]+$' | sort -n)
mkdir -p "$work/tree/gameplay"
"$port" extract --db "$donor" --path gameplay/game.options --output "$work/tree/gameplay/game.options" >/dev/null
for view in item/stand/3rd_view player/stand/3rd_view/on_site/hands_only; do
    for clip in reload reload_tactic reload_drum_magazine reload_tactic_drum_magazine; do
        for ext in b-spline bones_names; do
            path=animations/single/weapons/ppsh/$view/$clip.$ext
            "$port" extract --db "$split" --path "$path" --output "$work/tree/$path" >/dev/null
        done
    done
done
porter=$(cd "$(dirname "$port")/../.." && pwd)
"$porter/target/release/examples/pack-donor-tree" "$work/tree" "$work/donor.db" >/dev/null
config=gameplay/items/weapons/wpn_ppsh.options
mkdir -p "$work/bundle/overlay"
for magazine in ppsh ppsh-drum; do
    "$port" port-animation-set --manifest "$here/animations-$magazine-069d.json" --donor "$work/donor.db" \
        "${layers[@]}" --output "$work/$magazine" >"$work/$magazine.log"
    rm "$work/$magazine/overlay/$config"
    cp -r "$work/$magazine/overlay/." "$work/bundle/overlay/"
done
python3 -I - "$work/ppsh/port-manifest.json" "$work/ppsh-drum/port-manifest.json" "$work/bundle/port-manifest.json" "$config" <<'PY'
import json, sys
box, drum, out, config = sys.argv[1:]
manifest = json.load(open(box))
manifest['files'] = [f for path in (box, drum) for f in json.load(open(path))['files'] if f['path'] != config]
manifest['items'] = []
json.dump(manifest, open(out, 'w'), indent=2)
PY
"$port" pack from-bundle "${bases[@]}" --bundle "$work/bundle" --output "$pack" --id ppsh-reload-069 \
    --version "$version" >/dev/null
python3 -I "$root/release/pack_manifest.py" seal "$pack" >/dev/null
echo "ppsh-reload-069@$version: $(sha256sum "$pack/pack.json" | cut -d' ' -f1)"
