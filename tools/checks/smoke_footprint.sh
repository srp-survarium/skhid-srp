#!/usr/bin/env bash
# Apply the edit to the source assets from the stock archive and the Toxic Smoke pack.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
main=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
dbgrab="$main/tools/re-kit/common/dbgrab/target/release/dbgrab"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/live"
"$dbgrab" "$SKHID_STOCK_DB" get particles/fx/explosions/smoke_grenade.particle "$tmp/live"
cp "$SKHID_PACKS_DIR/toxic-smoke-1/files/particles/fx/explosions/smoke_grenade_toxic.particle" "$tmp/live/particles__fx__explosions__smoke_grenade_toxic.particle"
tools/dev python3 srp-026g/scripts/content-edit/content_edit.py srp-026g/scripts/content-edit/smoke-footprint-1.json "$tmp/live" "$tmp/edited"
tools/dev python3 - "$tmp" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0, 'srp-026g/scripts/research-mode')
import bcw

root = Path(sys.argv[1])


def domain(emitters, name):
    emitter, = [v for v in emitters.values() if v['properties']['Name'] == name]
    action, = [v for v in emitter['children'].values() if v['properties']['Name'] == 'InitDomain']
    return action['properties']


for path in ('particles/fx/explosions/smoke_grenade.particle',
             'particles/fx/explosions/smoke_grenade_toxic.particle'):
    expected = bcw.load(root / 'live' / path.replace('/', '__'))
    emitters = expected['LOD 0']['children']
    body = domain(emitters, 'smoke')
    centre = domain(emitters, 'smoke_centr')
    assert body['DomainType']['selected_value'] == 'Cylinder'
    assert centre['DomainType']['selected_value'] == 'Sphere'
    body['DomainType']['Cylinder']['RadiusOuter'] = 6
    body['Scale'] = (1, 0.625, 1)
    centre['Translate'] = (0, 1, 0)
    centre['Scale'] = (1, 0.5, 1)
    assert bcw.load(root / 'edited' / path) == expected, path
    print(path, 'only the intended smoke domains changed')
PY
