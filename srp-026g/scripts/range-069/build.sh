#!/usr/bin/env bash
# build.sh [--local-unshared] DONOR.split STOCK.db PORT PACKS OUT
# The shooting range's pack range-069@2 (README.md). The release form draws textures from the earlier
# 0.69d packs, over the stock db, lit by the donor (port.json as it is). --local-unshared is a local
# test's stand-in, never the pack release/content.tsv lists: no shared packs (every texture the range's
# own, a bigger pack); STOCK.db the players' base resources.db.base_96 (db9073e7...) instead of the stock
# db; and port.json with native probes (the template's sky, fog, post-process and occlusion, a map-wide
# sphere at the donor's global probe), because today's converter refuses this donor's environment for a
# donor-lit scene (it has no ssao_intensity / ssao_radius: README.md, "Still to do").
#   DONOR.split  the 0.69d volumes as the converter takes them (its fingerprint is port.json's)
#   STOCK.db     stock 0.26g resources.db (port.json's target_sha256)
#   PORT         resource-porter's vostok-port, built from the tip of v0.10b (map-port skill)
#   PACKS        the packs folder (<id>-<version>): the earlier 0.69d packs of release/content.tsv
#                are drawn from (--shared-pack), and range-069-2 is written there
#   OUT          a new folder: the bundle, the donor's pictures
# Then the converter's empty srp_* tables out of the pack's project (built.py), ui.py's pictures, whether content-edit/range-069-1.json is make_edits.py's, and pack.json's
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
manifest=$here/port.json
if ((local_unshared)); then
    shared=()
    manifest=$out/port-local.json
    "${PYTHON:-python3}" - "$here/port.json" "$manifest" <<'PY'
import json, sys
port = json.load(open(sys.argv[1]))
port['target_sha256'] = 'db9073e7c19df0a66a10778db6837229feb3408cccf3a26311e2d45a0fc1c8a9'
port['map']['probes'] = {'native': {'classes': []}}
port['map']['global_probe_position'] = [-36.809, 2.597, 3.955]
port['map']['global_probe_radius'] = 300.0
json.dump(port, open(sys.argv[2], 'w'), indent=2)
PY
fi
for pack in "${shared[@]}"; do
    [[ -f $packs/$pack/pack.json ]] || { echo "$packs/$pack: no pack" >&2; exit 1; }
    args+=(--shared-pack "$packs/$pack")
done
"$port" build-survarium-069d-map --manifest "$manifest" \
    --donor-db "$donor" --target-db "$stock" "${args[@]}" --output "$out/bundle"
"$port" pack from-bundle --base-db "$stock" --bundle "$out/bundle" \
    --output "$packs/range-069-2" --id range-069 --version 2
# The converter copies its template's root keys the donor lacks as empty tables: over the players' base
# that is srp_lamps (an empty one crashes the game at the map's load) and srp_sound_environments. The
# range has neither: built.py takes them out of the pack's project and checks it carries no srp_* key.
"${PYTHON:-python3}" -I "$here/built.py" strip "$packs/range-069-2/files/projects/v069d_shooting_range/day_4/client_project"
for picture in minimap:ui_hud_maps loading:ui_loading; do
    "$port" extract --db "$donor" --path "flash_movies/textures/${picture#*:}/shooting_range.png" \
        --output "$out/donor-${picture%%:*}.png"
done
"${PYTHON:-python3}" -I "$here/ui.py" "$out"
"${PYTHON:-python3}" -I "$here/make_edits.py" --check
sha256sum "$packs/range-069-2/pack.json"
((!local_unshared)) || echo 'built --local-unshared: for a local test only; the release builds it with the shared packs' >&2
