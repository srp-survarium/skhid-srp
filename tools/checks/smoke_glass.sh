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
"$dbgrab" "$SKHID_STOCK_DB" get material_instances/fx/explosions/smoke_grenade_no_light.material "$tmp/live"
cp "$SKHID_PACKS_DIR/toxic-smoke-1/files/material_instances/fx/explosions/smoke_grenade_no_light_toxic.material" "$tmp/live/material_instances__fx__explosions__smoke_grenade_no_light_toxic.material"
tools/dev python3 srp-026g/scripts/content-edit/content_edit.py srp-026g/scripts/content-edit/smoke-glass-1.json "$tmp/live" "$tmp/edited"
tools/dev python3 - "$tmp" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0, 'srp-026g/scripts/research-mode')
import bcw

root = Path(sys.argv[1])
files = list((root / 'live').iterdir())
assert len(files) == 2
for original in files:
    result = root / 'edited' / original.name.replace('__', '/')
    before, after = bcw.load(original), bcw.load(result)
    flag = before['material']['forward']['force_pre_distortion']
    assert flag['value'] is False
    flag['value'] = True
    assert before == after
    assert len(result.read_bytes()) == len(original.read_bytes())
    assert sum(a != b for a, b in zip(original.read_bytes(), result.read_bytes())) == 1
PY
