"""Bake The Pilgrim for the ASh-12 and add it as one appearance."""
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


def insets(atlas):
    """The two strips above the side print cover the stock and fore-end from above.
    The two strips under the fore-end wrap the narrow edges of the curved magazine.
    Depth in the projector's frame runs across these strips, in drawing pixels.
    """
    x, y, z = np.moveaxis(atlas, 2, 0)
    flat = (y >= 183) & (y < 191) & (abs(z) <= 38)
    stock = flat & (x >= 139) & (x < 630)
    front = flat & (x >= 630) & (x < 1238)
    rear_edge = (x > 398) & (x < 445) & (y > 340) & (y < 586) & (abs(z - .55) < 25.8)
    front_edge = (x > 595) & (x < 653) & (y > 352) & (y < 516) & (abs(z - .55) < 17.5)
    assert all(region.any() for region in (stock, front, rear_edge, front_edge))
    y[stock] = 45 - z[stock]
    x[front] -= 614
    y[front] = 126 - z[front]
    x[rear_edge] = 997 + z[rear_edge]
    x[front_edge] = 1055 + z[front_edge]


def materials(files, out):
    out.mkdir(exist_ok=True, parents=True)
    subprocess.run(['resvg', '--zoom', '3', HERE / 'pilgrim.svg', out / 'plate.png'], check=True)
    plate = np.asarray(Image.open(out / 'plate.png').convert('RGBA'))
    parts = bake.materials(files, 'ash_12')
    group = bake.group(parts)['weapons/assault/ash_12/ash_12']
    material, = {part.material for part in group}
    atlas = bake.atlas(group, *bake.bounds(parts))
    insets(atlas)
    bake.render(files, group[0], atlas, plate, out, 1360)
    prefix = out / 'textures' / group[0].maps[0]
    return {material: painted.Material('wander', prefix, ('', '_smap'))}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('maps', 'packs', 'stock', 'base-19'):
        parser.add_argument('--' + name, type=Path, required=True)
    parser.add_argument('--game-data', default='srp-game-data')
    painted.options(parser)
    parser.set_defaults(modules=(83, 85), decal_uv=(51, 53), own_camo=28)
    args = parser.parse_args()
    row, = [r for r in painted.camo.rows() if r['body'] == HERE.name]
    specs = materials(args.packs / f'weapon-modules-{args.modules[0]}' / 'files', args.maps)
    painted.build(args, [(row, specs)], 'ASh-12 The Pilgrim (3398, scripts/weapon-own-camo/ash_12_pilgrim)',
                  bases=[args.base_19], ports=[args.packs / name for name in ('weapons-031-13', 'weapons-046-13')])
