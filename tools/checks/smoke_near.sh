#!/usr/bin/env bash
# Rebuild smoke-near and check the pack that build-content consumes.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/smoke_near_pack.py "$SKHID_PACKS_DIR/forward-effects-1" "$tmp/smoke-near-1"
diff -r "$tmp/smoke-near-1" "$SKHID_PACKS_DIR/smoke-near-1"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "smoke-near@1" {print $3}' release/content.tsv)
echo "$expected  $tmp/smoke-near-1/pack.json" | sha256sum --check

# Apply the real edit and verify that the two materials gain just the
# one pass override. Check the texture and effect that select this key.
main=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
mkdir "$tmp/live"
"$main/tools/re-kit/common/dbgrab/target/release/dbgrab" "$SKHID_STOCK_DB" get material_instances/fx/explosions/smoke_grenade_no_light.material "$tmp/live"
cp "$SKHID_PACKS_DIR/toxic-smoke-1/files/material_instances/fx/explosions/smoke_grenade_no_light_toxic.material" "$tmp/live/material_instances__fx__explosions__smoke_grenade_no_light_toxic.material"
tools/dev python3 srp-026g/scripts/content-edit/content_edit.py srp-026g/scripts/content-edit/smoke-near-1.json "$tmp/live" "$tmp/edited"
tools/dev python3 - "$tmp" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0, 'srp-026g/scripts/research-mode')
import bcw

root = Path(sys.argv[1])
files = sorted((root / 'live').iterdir())
assert len(files) == 2
for original in files:
    edited = root / 'edited' / original.name.replace('__', '/')
    before, after = bcw.load(original), bcw.load(edited)
    effect = after['material']['forward']['effect']
    assert effect.pop('srp_pixel_shader') == {'from': 'forward_base', 'to': 'grenade_smoke_near'}
    assert before == after
    assert effect['effect_id'] == 'forward_default'
    assert effect['texture_transparency']['value'] == 'fx/lighted_smoke/smoke1'
    assert effect['texture_emissive']['value'] == 'fx/lighted_smoke/smoke1'
    assert effect['blend_mode']['value'] == 1
    for field in ('use_temissive', 'use_ttransparency', 'use_soft_edges', 'use_uv_distortion'):
        assert effect[field]['value'], field
    for field in ('use_sequence', 'use_angle_depended_attenuation'):
        assert not effect[field]['value'], field
PY
