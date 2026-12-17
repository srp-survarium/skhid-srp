#!/usr/bin/env bash
# usage: make_pack.sh <vostok-port> <0.69d0 .split> <0.69d0 donor.db with gameplay/game.options> <work> <version>
#
# The content pack ppsh-reload-069@<version> into $SKHID_PACKS_DIR (docs/notes/weapon-parts.md, "The PPSh
# and its drum"): 0.69d0's PPSh reloads its 30-round box with two clips of its own, reload_tactic and
# reload (its item `ppsh`; the drum's, *_drum_magazine, are pack weapons-069's). They go beside the
# drum's, under animations/single/weapons/ppsh_drum/ (weapons-069's name for 0.69d0's ppsh/), for the
# one PPSh, which plays 0.69d0's clips on 0.69d0's rig (ppsh-069-1.json).
#   1. the clips the donor's reload state names and its gameplay/game.options as an archive (the .split's
#      volume of game.options is not extracted here: the donor.db of make_pack.sh in weapon-modules has
#      it);
#   2. vostok-port port-animation-set (animations-ppsh-069d.json) over players' files (release/base.tsv's
#      base and the patches after it, from the release's cache): it checks the clips drive 0.26g's rigs,
#      the reload's sound lists are the PPSh's, and converts them;
#   3. the bundle less the PPSh's config (ppsh-069-1.json gives it its states), as a pack.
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
    for clip in reload reload_tactic; do
        for ext in b-spline bones_names; do
            path=animations/single/weapons/ppsh/$view/$clip.$ext
            "$port" extract --db "$split" --path "$path" --output "$work/tree/$path" >/dev/null
        done
    done
done
porter=$(cd "$(dirname "$port")/../.." && pwd)
"$porter/target/release/examples/pack-donor-tree" "$work/tree" "$work/donor.db" >/dev/null
"$port" port-animation-set --manifest "$here/animations-ppsh-069d.json" --donor "$work/donor.db" \
    "${layers[@]}" --output "$work/bundle" >"$work/animation-set.log"
config=gameplay/items/weapons/wpn_ppsh.options
rm "$work/bundle/overlay/$config"
python3 -I - "$work/bundle/port-manifest.json" "$config" <<'PY'
import json, sys
path, config = sys.argv[1:]
manifest = json.load(open(path))
manifest['files'] = [f for f in manifest['files'] if f['path'] != config]
manifest['items'] = []
json.dump(manifest, open(path, 'w'), indent=2)
PY
"$port" pack from-bundle "${bases[@]}" --bundle "$work/bundle" --output "$pack" --id ppsh-reload-069 \
    --version "$version" >/dev/null
echo "ppsh-reload-069@$version: $(sha256sum "$pack/pack.json" | cut -d' ' -f1)"
