"""Bake Red Dusk on the H&K 416A5 and add its single camouflage to the three packs."""
import argparse
from pathlib import Path
import subprocess
import sys

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE.parent / 'ravens'))
import bake  # noqa: E402
import painted  # noqa: E402

PARTS = ('buttstock', 'handguard', 'receiver', 'grip', 'magazine')
GLOW = painted.Glow(strength=.5, flicker=(.10, .68))


def maps(files, out):
    """Project the print on the seated parts and isolate the sun on the stock."""
    out.mkdir(exist_ok=True, parents=True)
    subprocess.run(['resvg', '--zoom', '3', HERE / 'dusk.svg', out / 'plate.png'], check=True)
    plate = np.asarray(Image.open(out / 'plate.png').convert('RGBA'))
    parts = bake.materials(files, 'hk416')
    surfaces = {Path(path).name: group for path, group in bake.group(parts).items()}
    specs = {}
    for part in PARTS:
        group = surfaces['hk416_' + part]
        surface = group[0]
        material, = {s.material for s in group}
        coords = bake.atlas(group, *bake.bounds(parts))
        bake.render(files, surface, coords, plate, out, 1220)
        prefix = out / 'textures' / surface.maps[0]
        glow = None
        if part == 'buttstock':
            rgb = np.asarray(Image.open(f'{prefix}.dds').convert('RGB'), dtype='f')
            red, green, blue = rgb.transpose(2, 0, 1)
            x = coords[..., 0]
            mask = bake.clip((green - 104) / 100) * bake.clip((red - blue - 18) / 46) * (x < 390)
            light = rgb * (mask * (x > 0))[..., None]
            assert light.any(), 'empty sun'
            bake.write_dds(files / 'textures' / (surface.maps[0] + '.dds'), Path(f'{prefix}_glow.dds'), light)
            glow = GLOW
        specs[material] = painted.Material('ember_' + part, prefix, ('', '_smap'), glow=glow,
                                          whole_only=part == 'magazine')
        del coords
    return specs


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('maps', 'packs', 'stock', 'base-19'):
        parser.add_argument('--' + name, type=Path, required=True)
    parser.add_argument('--game-data', default='srp-game-data')
    painted.options(parser)
    parser.set_defaults(modules=(82, 83), decal_uv=(50, 51), own_camo=27)
    args = parser.parse_args()
    row, = [r for r in painted.camo.rows() if r['body'] == HERE.name]
    specs = maps(args.packs / 'weapon-modules-82' / 'files', args.maps)
    painted.build(args, [(row, specs)], 'H&K 416A5 Red Dusk (3396, scripts/weapon-own-camo/hk416_red_dusk)',
                  bases=[args.base_19], ports=[args.packs / name for name in ('weapons-031-13', 'weapons-046-13')])
