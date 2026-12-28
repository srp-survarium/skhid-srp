#!/usr/bin/env python3
"""make_rain_grass.py: the two grass layers 0.11e's rain never baked, as content pack v011w-rain-grass.

usage: python3 -I make_rain_grass.py --porter <vostok-port> --donor <0.11e resources.db> --out <packs>/v011w-rain-grass-1

A layer's .veg is chunks `u32 id, u32 size, payload`: 0x4d the editor's painting, a mask of 0.5 m cells
(x from -107.5, z from -283, 384 cells a row; every plant 0.11e baked lies on a painted cell of its own
layer), 0x58 the plants' positions and 0x59 their normals, which the game draws. 0.11e's level_03_rain has
the painting of `_gra_green_most` (the dense green grass) and `mushroom_muxomor` but none of their plants
(both arrays empty), so Vostok Radar Station (v0.11)'s rain had bare ground where its day and evening have
that grass (the owner, 2026-12-14, near -4.5 -23.5). Every other layer of the three weathers has its plants.

- `mushroom_muxomor`: the rain's painting is the evening's byte for byte; the evening's plants.
- `_gra_green_most`: the rain's painting differs from the day's in 487 cells (111 painted only on the rain,
  376 only on the day). The day's plants on the cells the rain paints, then the evening's on the cells the
  rain paints and the day does not: plants 0.11e baked, on the rain's own painting. Its 96 cells painted on
  neither the day nor the evening keep none: no build baked a plant there.

Each file is written as the port writes a runtime layer (vegetation-runtime-1): 0x58, then 0x59.
"""
import argparse
import hashlib
import json
import math
import struct
import subprocess
import tempfile
from pathlib import Path
import sys

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

DONOR = {
    'level_03/_gra_green_most': '3efcbc214a4a414834bd73788d3c7bcc63095d11176ef53a5eb731d63d24d2ff',
    'level_03_evn/_gra_green_most': 'a039fd20f3ee9696f09f256d27dadc886b55339a102c611c77e76d456d20f5bf',
    'level_03_rain/_gra_green_most': '3166ea13017545e97ca2baaa488a07dedd925f70e676d079058e3544f8195c01',
    'level_03_evn/mushroom_muxomor': '6cc33e141bf3795bff80de03b5467badb4ed613fccd3a77fecbec0795c7b619e',
    'level_03_rain/mushroom_muxomor': '18dcd86796b9eb9440f34b72e794b4827dffa4f9dfda63d1616158122a8d9244',
}
# pack v011e-radar-weather's rain layers: the port's empty runtime file (0x58 and 0x59 of no plants)
EMPTY = 'df6538e1cd423c14123c079a43e2d1a499a0eb233a8968bb9c3d6ed2c89c176a'
TARGET = 'projects/v011w_level_03_rain/vegetation/{}.veg'
X0, Z0, CELL, ROW = -107.5, -283.0, 0.5, 384


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def chunks(raw):
    out, at = {}, 0
    while at < len(raw):
        cid, size = struct.unpack_from('<II', raw, at)
        if cid in out or at + 8 + size > len(raw):
            raise ValueError(f'chunk {cid:#x} at {at}: repeated or truncated')
        out[cid] = raw[at + 8:at + 8 + size]
        at += 8 + size
    return out


class Layer:
    def __init__(self, raw):
        c = chunks(raw)
        self.mask = c[0x4d]
        if set(self.mask) - {0, 1}:
            raise ValueError('painting is not a 0/1 mask')
        if len(c[0x58]) != len(c[0x59]) or len(c[0x58]) % 12:
            raise ValueError('positions and normals differ in count')
        self.positions = [c[0x58][i:i + 12] for i in range(0, len(c[0x58]), 12)]
        self.normals = [c[0x59][i:i + 12] for i in range(0, len(c[0x59]), 12)]

    def painted(self, mask):
        """Whether each of this layer's plants lies on a painted cell of `mask`."""
        if len(mask) % ROW:
            raise ValueError('painting is not of 384-cell rows')
        out = []
        for position in self.positions:
            x, _, z = struct.unpack('<3f', position)
            row, col = math.floor((z - Z0) / CELL), math.floor((x - X0) / CELL)
            out.append(0 <= col < ROW and 0 <= row * ROW + col < len(mask) and mask[row * ROW + col] == 1)
        return out


def runtime(positions, normals):
    p, n = b''.join(positions), b''.join(normals)
    return struct.pack('<II', 0x58, len(p)) + p + struct.pack('<II', 0x59, len(n)) + n


def build(donor):
    layers = {key: Layer(raw) for key, raw in donor.items()}
    for key in ('level_03/_gra_green_most', 'level_03_evn/_gra_green_most'):
        if not all(layers[key].painted(layers[key].mask)):
            raise ValueError(f'{key}: a plant off its own painting: the cell mapping is wrong')
    for key in ('level_03_rain/_gra_green_most', 'level_03_rain/mushroom_muxomor'):
        if len(layers[key].positions):
            raise ValueError(f'{key}: has plants already')
    rain_muxomor, evening_muxomor = layers['level_03_rain/mushroom_muxomor'], layers['level_03_evn/mushroom_muxomor']
    if rain_muxomor.mask != evening_muxomor.mask:
        raise ValueError('mushroom_muxomor: the rain paints otherwise than the evening')
    day, evening, rain = (layers[f'{w}/_gra_green_most'] for w in ('level_03', 'level_03_evn', 'level_03_rain'))
    from_day = day.painted(rain.mask)
    from_evening = [r and not d for r, d in zip(evening.painted(rain.mask), evening.painted(day.mask))]
    pick = lambda items, keep: [item for item, k in zip(items, keep) if k]
    grass = runtime(pick(day.positions, from_day) + pick(evening.positions, from_evening),
                    pick(day.normals, from_day) + pick(evening.normals, from_evening))
    report = (f'_gra_green_most: {sum(from_day)} of the day\'s {len(day.positions)} plants, {sum(from_evening)} of the '
              f'evening\'s; mushroom_muxomor: the evening\'s {len(evening_muxomor.positions)}')
    return {'_gra_green_most': grass,
            'mushroom_muxomor': runtime(evening_muxomor.positions, evening_muxomor.normals)}, report


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--porter', type=Path, required=True)
    parser.add_argument('--donor', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    donor = {}
    with tempfile.TemporaryDirectory(prefix='rain-grass-') as temp:
        for key, want in DONOR.items():
            level, layer = key.split('/')
            path = Path(temp) / key.replace('/', '_')
            subprocess.run([str(args.porter), 'extract', '--db', str(args.donor), '--path',
                            f'projects/{level}/vegetation/{layer}.veg', '--output', str(path)],
                           check=True, capture_output=True)
            raw = path.read_bytes()
            if sha(raw) != want:
                raise ValueError(f'{key}: the donor file differs from the reviewed one')
            donor[key] = raw
    made, report = build(donor)
    operations = [{'op': 'replace_file', 'path': TARGET.format(layer), 'base_sha256': EMPTY} for layer in made]
    manifest = {'format_version': 1, 'id': 'v011w-rain-grass', 'version': '1', 'target_build': '0.26g',
                'requires': ['v011e-radar-weather'], 'operations': operations,
                'notes': ['The two grass layers 0.11e\'s rain painted and never baked (scripts/v011-weather/make_rain_grass.py): '
                          + report + '.']}
    args.out.mkdir(parents=True, exist_ok=False)
    for layer, raw in made.items():
        dest = args.out / 'files' / TARGET.format(layer)
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(raw)
    raw = (json.dumps(manifest, indent=2) + '\n').encode()
    (args.out / 'pack.json').write_bytes(raw)
    raw = pack_manifest.seal(args.out)
    print(f'v011w-rain-grass@1: {report}; pack.json {sha(raw)}')


if __name__ == '__main__':
    main()
