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
"$dbgrab" "$SKHID_STOCK_DB" get material_instances/fx/explosions/smoke_grenade.material "$tmp/live"
mkdir "$tmp/check"
for t in fx/lighted_smoke/smoke1 fx/lighted_smoke/smoke1_nmap fx/artifacts/uv_distortion_nmap; do
    "$dbgrab" "$SKHID_STOCK_DB" get "textures/$t.dds" "$tmp/check"
    test -s "$tmp/check/textures__${t//\//__}.dds"
done
tools/dev python3 srp-026g/scripts/content-edit/content_edit.py srp-026g/scripts/content-edit/lit-smoke-1.json "$tmp/live" "$tmp/edited"
tools/dev python3 - "$tmp" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0, 'srp-026g/scripts/research-mode')
import bcw

root = Path(sys.argv[1])
donor = bcw.load(root / 'live/material_instances__fx__explosions__smoke_grenade.material')
for suffix in ('', '_toxic'):
    src = f'particles/fx/explosions/smoke_grenade{suffix}.particle'
    before = bcw.load(root / 'live' / src.replace('/', '__'))
    after = bcw.load(root / 'edited' / src)
    target = f'fx/explosions/smoke_grenade_lit{suffix}'
    edits = 0
    for emitter in before['LOD 0']['children'].values():
        props = emitter['properties']
        if props['Material'] == f'fx/explosions/smoke_grenade_no_light{suffix}':
            props['Material'] = target
            edits += 1
    assert edits == 2 and before == after
    m = bcw.load(root / 'edited' / f'material_instances/{target}.material')
    effect = m['material']['lighting']['effect']
    assert effect['effect_id'] == 'particle_lighting'
    assert effect['texture_normal']['value'] == 'fx/lighted_smoke/smoke1_nmap'
    assert effect['uv_distortion_texture']['value'] == 'fx/artifacts/uv_distortion_nmap'
    changes = {key for key, v in effect.items() if v != donor['material']['lighting']['effect'][key]}
    expected = {'uv_distortion_texture', 'uv_distortion_multiplier', 'uv_distortion_tile',
                'distortion_1_moving_direction', 'distortion_2_moving_direction'}
    if suffix:
        expected.add('constant_diffuse')
        grey = donor['material']['lighting']['effect']['constant_diffuse']['value']
        for original, new, tint in zip(grey, effect['constant_diffuse']['value'], (.4, .52, .38)):
            assert abs(new / original - tint / .47995594) < 1e-6
    assert changes == expected
assert sum(p.is_file() for p in (root / 'edited').rglob('*')) == 4
PY
