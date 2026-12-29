#!/usr/bin/env bash
# Rebuild the one grenade shader and apply the new edit over revision 116's changes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
main=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
dbgrab="$main/tools/re-kit/common/dbgrab/target/release/dbgrab"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
glass="$SKHID_PACKS_DIR/glass-layer-2"
tools/dev python3 srp-026g/shaders/smoke_near_pack.py "$glass" "$tmp/smoke-near-2"
diff -r "$tmp/smoke-near-2" "$SKHID_PACKS_DIR/smoke-near-2"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "smoke-near@2" {print $3}' release/content.tsv)
echo "$expected  $tmp/smoke-near-2/pack.json" | sha256sum --check

mkdir "$tmp/stock"
for path in particles/fx/explosions/smoke_grenade.particle material_instances/fx/explosions/smoke_grenade.material; do
    "$dbgrab" "$SKHID_STOCK_DB" get "$path" "$tmp/stock"
done
toxic="$SKHID_PACKS_DIR/toxic-smoke-1/files"
cp "$toxic/particles/fx/explosions/smoke_grenade_toxic.particle" "$tmp/stock/particles__fx__explosions__smoke_grenade_toxic.particle"
edit=srp-026g/scripts/content-edit
tools/dev python3 "$edit/content_edit.py" "$edit/lit-smoke-1.json" "$tmp/stock" "$tmp/live"
"$dbgrab" "$SKHID_STOCK_DB" get material_instances/fx/explosions/smoke_grenade_no_light.material "$tmp/stock"
cp "$tmp/stock/material_instances__fx__explosions__smoke_grenade_no_light.material" "$tmp/live/material_instances/fx/explosions/smoke_grenade_no_light.material"
cp "$toxic/material_instances/fx/explosions/smoke_grenade_no_light_toxic.material" "$tmp/live/material_instances/fx/explosions/"
tools/dev python3 "$edit/content_edit.py" "$edit/grenade-smoke-order-1.json" "$tmp/live" "$tmp/edited"
tools/dev python3 - "$tmp" "$glass" <<'PY'
from pathlib import Path
import sys

sys.path[:0] = ['srp-026g/shaders', 'srp-026g/scripts/gen-data-026g']
import bincfg
from smoke_near_pack import BASE, OUTPUT, Program, float_bits

root, glass = map(Path, sys.argv[1:])
original = Program((glass / 'files' / BASE).read_bytes())
edited = Program((root / 'smoke-near-2/files' / OUTPUT).read_bytes())
assert original.header == edited.header and original.chunks.keys() == edited.chunks.keys()
assert all(original.chunks[k] == edited.chunks[k] for k in original.chunks if k != b'SHDR')
assert original.ops[-7][-1] == float_bits(3.99)
original.ops[-10][-1] = float_bits(-4 * 1.4426950408889634)
assert original.ops == edited.ops

for suffix in ('', '_toxic'):
    system = f'particles/fx/explosions/smoke_grenade{suffix}.particle'
    assert bincfg.load(root / 'stock' / system.replace('/', '__')) == bincfg.load(root / 'edited' / system)
    material = f'material_instances/fx/explosions/smoke_grenade_no_light{suffix}.material'
    after = bincfg.load(root / 'edited' / material)
    effect = after['material']['forward']['effect']
    assert effect.pop('srp_pixel_shader') == {'from': 'forward_base', 'to': 'grenade_smoke_near'}
    assert after == bincfg.load(root / 'live' / material)
    assert effect['effect_id'] == 'forward_default' and effect['blend_mode']['value'] == 1
    assert effect['texture_transparency']['value'] == 'fx/lighted_smoke/smoke1'
    for field in ('use_temissive', 'use_ttransparency', 'use_soft_edges', 'use_uv_distortion'):
        assert effect[field]['value'], field
    for field in ('use_sequence', 'use_angle_depended_attenuation'):
        assert not effect[field]['value'], field
assert sum(p.is_file() for p in (root / 'edited').rglob('*')) == 4
PY
