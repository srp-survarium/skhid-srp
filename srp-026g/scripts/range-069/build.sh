#!/usr/bin/env bash
# build.sh [--local-unshared] DONOR.split STOCK.db PORT PACKS OUT
# The shooting range's pack range-069@2 (README.md). The release form draws textures from the earlier
# 0.69d packs; --local-unshared builds it without them, for a local test where those packs are not
# at hand: every texture is the range's own, a bigger pack, never the one release/content.tsv lists.
#   DONOR.split  the 0.69d volumes as the converter takes them (its fingerprint is port.json's)
#   STOCK.db     stock 0.26g resources.db (port.json's target_sha256)
#   PORT         resource-porter's vostok-port, built from the tip of v0.10b (map-port skill)
#   PACKS        the packs folder (<id>-<version>): the earlier 0.69d packs of release/content.tsv
#                are drawn from (--shared-pack), and range-069-2 is written there
#   OUT          a new folder: the bundle, the donor's pictures
# Then ui.py's pictures, whether content-edit/range-069-1.json is make_edits.py's, and pack.json's
# sha256 for release/content.tsv.
set -euo pipefail
local_unshared=0
if [[ ${1:-} == --local-unshared ]]; then local_unshared=1; shift; fi
[[ $# == 5 ]] || { echo 'usage: build.sh [--local-unshared] DONOR.split STOCK.db PORT PACKS OUT' >&2; exit 2; }
here=$(dirname "$(readlink -f "$0")")
donor=$1 stock=$2 port=$3 packs=$4 out=$5
shared=(rudnya-069d-14 vostok-069d-10 school-069d-13 cologne-069d-7)
mkdir "$out"
args=()
((local_unshared)) && shared=()
for pack in "${shared[@]}"; do
    [[ -f $packs/$pack/pack.json ]] || { echo "$packs/$pack: no pack" >&2; exit 1; }
    args+=(--shared-pack "$packs/$pack")
done
"$port" build-survarium-069d-map --manifest "$here/port.json" \
    --donor-db "$donor" --target-db "$stock" "${args[@]}" --output "$out/bundle"
"$port" pack from-bundle --base-db "$stock" --bundle "$out/bundle" \
    --output "$packs/range-069-2" --id range-069 --version 2
for picture in minimap:ui_hud_maps loading:ui_loading; do
    "$port" extract --db "$donor" --path "flash_movies/textures/${picture#*:}/shooting_range.png" \
        --output "$out/donor-${picture%%:*}.png"
done
"${PYTHON:-python3}" -I "$here/ui.py" "$out"
"${PYTHON:-python3}" -I "$here/make_edits.py" --check
sha256sum "$packs/range-069-2/pack.json"
((!local_unshared)) || echo 'built --local-unshared: for a local test only; the release builds it with the shared packs' >&2
