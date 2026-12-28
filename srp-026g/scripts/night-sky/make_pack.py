#!/usr/bin/env python3
"""make_pack.py: the content pack of the night's cloud layer, `textures/sky/night_clouds` (docs/notes/mission_maps.md).

usage: python3 -I make_pack.py --live <folder> --out <packs folder>/night-sky-<version>

--live  the stock overcast's `.options` at its game path (`srp-game-data get` with --paths, for the path that `--paths`
        of this script prints): how the engine reads a cloud texture
--out   the pack's folder (a new one): pack.json and files/, for the manifest's `pack` row (release/content.tsv)

The picture is made here, from noise: no game picture is in it. It is what the mission map's environment names as its
cloud layer; every other map keeps its own. The engine reads a cloud texture as the dome unrolled: across, once round
the compass; down, from overhead to the horizon. The noise is taken on a flat cloud deck seen from below, so the clouds
grow flat and small towards the horizon, nothing pinches overhead, and the picture meets itself across with no seam and
never repeats. Needs numpy and Pillow.
"""
import argparse
import hashlib
import io
import json
import struct
from pathlib import Path

import numpy as np
from PIL import Image
import sys

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

PACK_ID, VERSION = 'night-sky', '1'
TEXTURE = 'textures/sky/night_clouds'
STOCK_OPTIONS = 'textures/sky/overcast.options'
WIDTH, HEIGHT = 2048, 1024
# The game's own cloud textures: nine mip levels, then one byte (01); the header gives the length of all that
# follows it. The picture is laid out the same way, header and all.
MIPS, TAIL = 9, b'\x01'
SEED = 800
# The deck: how far a point of it is from overhead, for a zenith angle t, is sin t / (cos t + DECK_DEPTH).
DECK_DEPTH = 0.45
# The sizes of the noise: the largest clouds (cycles per unit of the deck), how many finer layers, each one's share.
SCALE, OCTAVES, GAIN = 2.3, 5, 0.5


def source_paths():
    return [STOCK_OPTIONS]


def smooth(low, high, value):
    t = np.clip((value - low) / (high - low), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def value_noise(x, y, lattice):
    """Smooth noise in 0..1 at the points (x, y), from a lattice of random values that is larger than what is asked."""
    ix, iy = np.floor(x).astype(np.int64), np.floor(y).astype(np.int64)
    fx, fy = x - ix, y - iy
    fx, fy = fx * fx * fx * (fx * (fx * 6 - 15) + 10), fy * fy * fy * (fy * (fy * 6 - 15) + 10)
    size = lattice.shape[0]
    a, b = lattice[iy % size, ix % size], lattice[iy % size, (ix + 1) % size]
    c, d = lattice[(iy + 1) % size, ix % size], lattice[(iy + 1) % size, (ix + 1) % size]
    return (a * (1 - fx) + b * fx) * (1 - fy) + (c * (1 - fx) + d * fx) * fy


def fractal(x, y, random):
    total, weight, amplitude = np.zeros_like(x), 0.0, 1.0
    for octave in range(OCTAVES):
        lattice = random.random((256, 256))
        # Each layer is turned and shifted, so that no lattice line shows through.
        angle = 0.6 * (octave + 1)
        u = (x * np.cos(angle) - y * np.sin(angle)) * 2**octave + 37.2 * octave
        v = (x * np.sin(angle) + y * np.cos(angle)) * 2**octave + 11.7 * octave
        total += amplitude * value_noise(u, v, lattice)
        weight += amplitude
        amplitude *= GAIN
    return total / weight


def picture():
    """The layer as (height, width, 4) bytes: grey cloud, its alpha how much of the sky behind it hides."""
    random = np.random.default_rng(SEED)
    down = (np.arange(HEIGHT) + 0.5) / HEIGHT
    across = (np.arange(WIDTH) + 0.5) / WIDTH * 2 * np.pi
    zenith = np.minimum(down, 1.0) * np.pi / 2
    far = np.sin(zenith) / (np.cos(zenith) + DECK_DEPTH)
    x = np.outer(far, np.cos(across)) * SCALE
    y = np.outer(far, np.sin(across)) * SCALE
    # The clouds' shapes are bent by two coarser noises, so that they read as drifts and not as blots.
    bend_x = fractal(x * 0.7 + 5.1, y * 0.7 + 1.3, random) - 0.5
    bend_y = fractal(x * 0.7 + 8.4, y * 0.7 + 9.2, random) - 0.5
    noise = fractal(x + 0.9 * bend_x, y + 0.9 * bend_y, random)
    low, high = np.percentile(noise, (3, 97))
    cloud = smooth(low, high, noise)

    row = down[:, None]
    # Low over the horizon the far clouds melt into one another: nothing hard or busy there.
    cloud = cloud + (0.5 - cloud) * 0.6 * smooth(0.82, 1.0, row)
    # A little lighter towards the horizon, where one looks through more of the lit air.
    lift = 0.9 + 0.45 * smooth(0.45, 1.0, row)
    grey = np.clip((30 + 135 * cloud) * lift, 0, 255)
    alpha = 80 + 160 * cloud
    return np.stack([grey, grey, grey, np.broadcast_to(alpha, grey.shape)], axis=-1).round().astype(np.uint8)


def dds(pixels):
    """A DXT5 DDS laid out as the game's cloud textures are."""
    image = Image.fromarray(pixels)
    levels = []
    for level in range(MIPS):
        size = (WIDTH >> level, HEIGHT >> level)
        saved = io.BytesIO()
        (image if level == 0 else image.resize(size, Image.BOX)).save(saved, 'DDS', pixel_format='DXT5')
        levels.append(saved.getvalue())
    body = b''.join(level[128:] for level in levels) + TAIL
    header = bytearray(levels[0][:128])
    # As in the game's: flags (caps, height, width, pitch, pixel format, mip count, linear size), the body's length,
    # the levels, no bit count for a compressed format, caps (complex, texture, mip map).
    struct.pack_into('<I', header, 8, 0xA100F)
    struct.pack_into('<I', header, 20, len(body))
    struct.pack_into('<I', header, 28, MIPS)
    struct.pack_into('<I', header, 88, 0)
    struct.pack_into('<I', header, 108, 0x401008)
    return bytes(header) + body


def build(live):
    """{the game's path: the bytes} of the pack; `live` gives the bytes of a path."""
    return {f'{TEXTURE}.dds': dds(picture()), f'{TEXTURE}.options': live(STOCK_OPTIONS)}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--paths', action='store_true', help='print the paths that --live has to hold')
    parser.add_argument('--live', type=Path)
    parser.add_argument('--out', type=Path)
    args = parser.parse_args()
    if args.paths:
        print('\n'.join(source_paths()))
        return
    if not args.live or not args.out or args.out.exists():
        parser.error('--live, and --out as a new folder')
    files = build(lambda path: (args.live / path).read_bytes())
    for path, data in files.items():
        (args.out / 'files' / path).parent.mkdir(parents=True, exist_ok=True)
        (args.out / 'files' / path).write_bytes(data)
    pack = {
        'format_version': 1, 'id': PACK_ID, 'version': VERSION, 'target_build': '0.26g',
        'description': "The night's cloud layer, a texture of its own for the mission map's environment",
        'operations': [{'op': 'add_file', 'path': path} for path in sorted(files)],
        'notes': ['made by srp-026g/scripts/night-sky/make_pack.py from noise'],
    }
    text = (json.dumps(pack, indent=2) + '\n').encode()
    (args.out / 'pack.json').write_bytes(text)
    text = pack_manifest.seal(args.out)
    print(f'{args.out}: {len(files)} files, {sum(map(len, files.values()))} bytes; '
          f'pack.json sha256 {hashlib.sha256(text).hexdigest()}')


if __name__ == '__main__':
    main()
