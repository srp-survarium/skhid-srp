#!/usr/bin/env python3
"""The pack fog-volume: the programs of exe patch 590's fog volumes and their swirls.

    tools/dev python3 srp-026g/shaders/fog_volume_pack.py <version> <new pack folder>

- shaders/sm_4_0/fog_volume.ps, fog_volume_smooth.ps, fog_volume_apply.ps: the programs of those names in sm_4_0,
  techniques 1, 2 and 3 the exe appends to effect_exponential_volume_fog. Built with SRP_EXE_SLOTS; the reflection is of the
  build without it, so the engine does not see the textures the exe binds by slot.
- textures/engine/fog_volume_shape: the swirls, `shape()`.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import random
import struct
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / 'scripts/research-mode'), str(HERE.parent / 'scripts/weapon-decal-uv')]
import bcw  # noqa: E402
from recover import Fxc  # noqa: E402
from shaders import Program, resources  # noqa: E402

STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
SIDE = 64       # the swirls' volume, a side; it repeats
ACROSS = 8      # the atlas's slices a row and a column
TILE = SIDE + 2  # a slice with its border, so that a bilinear read never leaves it


def program(name):
    built = []
    for slots in ([('SRP_EXE_SLOTS', '1')], []):
        made, error = Fxc(1).compile(HERE / 'sm_4_0' / name, 'ps_4_0', slots)
        if error:
            raise ValueError(error)
        built.append(Program(bytes(4) + made.data))
    ours, engine = built
    if any(ours.chunks[tag] != engine.chunks[tag] for tag in (b'ISGN', b'OSGN')):
        raise ValueError(f'{name}: the slots change its interface')
    # The engine sets what the reflection names: all the code reads but the exe's textures, at the code's slots.
    ours_reads, named = ({(name, kind, slot) for name, _, kind, slot, _ in resources(built.chunks[b'RDEF'])}
                         for built in (ours, engine))
    missing = sorted(row for row in ours_reads - named if not row[0].startswith('srp_'))
    if missing:
        raise ValueError(f'{name}: the engine would not set {missing}')
    ours.chunks[b'RDEF'] = engine.chunks[b'RDEF']
    # No include records: the engine has no source of them.
    return bytes(4) + ours.finish()[4:]


def fade(t):
    return t * t * t * (t * (t * 6 - 15) + 10)


def gradient(cells, seed):
    """Gradient noise that repeats after `cells` cells, at each voxel of the volume."""
    random_ = random.Random(seed)
    directions = []
    for _ in range(cells ** 3):
        z, turn = random_.uniform(-1, 1), random_.uniform(0, 2 * math.pi)
        r = math.sqrt(1 - z * z)
        directions.append((r * math.cos(turn), r * math.sin(turn), z))
    axis = []
    for i in range(SIDE):
        at = (i + 0.5) * cells / SIDE
        low = int(at)
        axis.append((low, (low + 1) % cells, at - low, fade(at - low)))
    out = []
    for z0, z1, fz, uz in axis:
        for y0, y1, fy, uy in axis:
            rows = [(directions[(z * cells + y) * cells:(z * cells + y + 1) * cells], dy, dz)
                    for z, dz in ((z0, fz), (z1, fz - 1)) for y, dy in ((y0, fy), (y1, fy - 1))]
            for x0, x1, fx, ux in axis:
                v = []
                for row, dy, dz in rows:
                    (a, b, c), (d, e, f) = row[x0], row[x1]
                    left, right = a * fx + b * dy + c * dz, d * (fx - 1) + e * dy + f * dz
                    v.append(left + ux * (right - left))
                low, high = v[0] + uy * (v[1] - v[0]), v[2] + uy * (v[3] - v[2])
                out.append(low + uz * (high - low))
    return out


def billows(cells, seed):
    """How near the nearest of one point a cell is, repeating after `cells` cells: round, as smoke's heads."""
    random_ = random.Random(seed)
    points = [(random_.random(), random_.random(), random_.random()) for _ in range(cells ** 3)]
    out = []
    for k in range(SIDE):
        z = (k + 0.5) * cells / SIDE
        for j in range(SIDE):
            y = (j + 0.5) * cells / SIDE
            for i in range(SIDE):
                x = (i + 0.5) * cells / SIDE
                if i % (SIDE // cells) == 0:
                    near = []
                    for dz in (-1, 0, 1):
                        for dy in (-1, 0, 1):
                            for dx in (-1, 0, 1):
                                cell = (int(x) + dx, int(y) + dy, int(z) + dz)
                                px, py, pz = points[(cell[2] % cells * cells + cell[1] % cells) * cells + cell[0] % cells]
                                near.append((cell[0] + px, (cell[1] + py - y) ** 2 + (cell[2] + pz - z) ** 2))
                out.append(-math.sqrt(min((px - x) ** 2 + rest for px, rest in near)))
    return out


def level(field):
    """0 to 1, half of it on each side of 0.5, 2 % of it at either end."""
    ranked = sorted(field)
    low, middle, high = (ranked[int(len(ranked) * part)] for part in (0.01, 0.5, 0.99))
    return [min(max(0.5 + 0.5 * (v - middle) / ((high if v > middle else low) - middle) * (1 if v > middle else -1), 0), 1)
            for v in field]


def mixed(*parts):
    parts = [(weight, level(field)) for weight, field in parts]
    return level([sum(weight * field[i] for weight, field in parts) for i in range(SIDE ** 3)])


def shape():
    """The two fields the programs read (fog_shape in fog_volume.h), as a DDS: R and G a voxel's large and
    small shapes, B and A those of the voxel in the next slice."""
    large = mixed((0.5, gradient(4, 1)), (0.3, gradient(8, 2)), (0.35, billows(4, 3)))
    small = mixed((0.45, billows(8, 4)), (0.3, billows(16, 5)), (0.35, gradient(16, 6)))
    width = ACROSS * TILE
    texels = bytearray(width * width * 4)
    for k in range(SIDE):
        for y in range(TILE):
            for x in range(TILE):
                here = ((y - 1) % SIDE) * SIDE + (x - 1) % SIDE
                own, following = k * SIDE * SIDE + here, (k + 1) % SIDE * SIDE * SIDE + here
                r, g, b, a = (round(255 * v) for v in (large[own], small[own], large[following], small[following]))
                at = ((k // ACROSS * TILE + y) * width + k % ACROSS * TILE + x) * 4
                texels[at:at + 4] = bytes((b, g, r, a))
    words = [0] * 31
    words[:7] = [124, 0x100F, width, width, 4 * width, 0, 1]
    words[18:27] = [32, 0x41, 0, 32, 0xFF0000, 0xFF00, 0xFF, 0xFF000000, 0x1000]
    # The byte after the DDS is Vostok's sRGB flag.
    return b'DDS ' + struct.pack('<31I', *words) + bytes(texels) + bytes(1)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('version')
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    files = {f'shaders/sm_4_0/{name}/' + '_' * 67: program(name) for name in ('fog_volume.ps', 'fog_volume_smooth.ps', 'fog_volume_apply.ps')}
    files['textures/engine/fog_volume_shape.dds'] = shape()
    files['textures/engine/fog_volume_shape.options'] = bcw.dump({'options': {
        'ver': '1.2', 'has_mip_levels': 0, 'srgb': 0, 'texture_dimension': 1, 'format': 'UNCOMPRESSED',
    }})
    for path, blob in files.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps({
        'format_version': 1, 'id': 'fog-volume', 'version': args.version, 'target_build': '0.26g',
        'description': "The fog volumes' programs and swirls (exe patch 590), built by "
                       'srp-026g/shaders/fog_volume_pack.py. SHA-256 '
                       + ', '.join(hashlib.sha256(blob).hexdigest() for blob in files.values()),
        'base_db_sha256': STOCK_DB,
        'operations': [{'op': 'add_file', 'path': path} for path in files],
    }, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
