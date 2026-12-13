"""Build The Ferryman's Toll as a separate TOZ-34 appearance with a slow emissive pulse."""

import argparse
from pathlib import Path
import sys
import tempfile

from bake import make_maps

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import painted  # noqa: E402

MODEL = 'models/weapons/remodel_069/toz_34/toz_34.skinned_model'
MATERIAL = 'weapons/shotguns/toz_34/toz_34'
GLOW = painted.Glow(strength=.5, flicker=(.25, .86))  # One pulse every four seconds.


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--packs', type=Path, required=True)
    parser.add_argument('--stock', type=Path, required=True)
    parser.add_argument('--game-data', default='srp-game-data')
    parser.add_argument('--resvg', default='resvg')
    painted.options(parser)
    parser.set_defaults(modules=(43, 44), decal_uv=(27, 28), own_camo=23)
    args = parser.parse_args()
    files = args.packs / f'weapon-modules-{args.modules[0]}/files'
    row = next(r for r in painted.camo.rows() if r['body'] == 'toz_34_moonwake')
    mesh = next(p for p in painted.renderer.right_handed(painted.renderer.rifle_parts(files, MODEL)) if p.name == 'toz_34_s')
    with tempfile.TemporaryDirectory() as work:
        material = painted.Material('obolus', Path(work) / 'obolus', ('', '_smap', '_fmap'), glow=GLOW)
        make_maps(mesh, files / 'textures' / MATERIAL, material.maps, args.resvg)
        painted.build(args, [(row, {MATERIAL: material})],
                      "The Ferryman's Toll (TOZ-34, scripts/weapon-own-camo/toz_34_moonwake)")


if __name__ == '__main__':
    main()
