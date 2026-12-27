#!/usr/bin/env python3
"""make_pack.py: the content pack that gives the insides of the tyres rubber instead of black
(../../docs/notes/tyres-inside.md).

usage: python3 -I make_pack.py --live <folder> --out <packs folder>/tyres-inside-<version>

--live  the released file at its game path (`srp-game-data get --db <base> --patch <each listed patch>...
        --out <folder> textures/props/covers/tyres.dds`), checked by its sha256.
--out   the pack's folder (a new one): pack.json and files/, for the manifest's `pack` row (release/content.tsv).

The tyres of the 0.26 and 0.21 maps (models props/cover/tyres_*, and their ported/v021d copies) are hollow:
their inner walls are there, and take their colour from one upright strip of the texture that is painted
black (22 of 255). Nothing else reads it. The strip's black pixels get the plain rubber of the same texture,
from beside the big tyre's tread, whose brightness is that of the tyres' outsides. The texture stays DXT1
with its mips; only the 4x4 blocks with painted pixels are encoded again.
"""
import argparse
import importlib.util
import json
from pathlib import Path
import sys

import numpy as np
from scipy import ndimage

PACK_ID = 'tyres-inside'
VERSION = '1'
TEXTURE = 'textures/props/covers/tyres.dds'
LIVE = '413a23d4451447108c8e7ef40ad39321ec09565faf21a86297fe8576f0c78d64'
STRIP = (slice(136, 520), slice(500, 572))   # rows and columns the black is in, a few pixels wider,
BLACK = 34                                   # and what is black there: darker than this (0..255)
RUBBER = (668, 120)                          # the top left of the plain rubber, which lies on its side there

spec = importlib.util.spec_from_file_location('exo_gear', Path(__file__).resolve().parents[1] / 'exo-gear' / 'make_pack.py')
dxt1 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(dxt1)


def paint(image):
    """The image with rubber where the strip is black, and the mask of the painted pixels."""
    labels, count = ndimage.label(image[STRIP].mean(-1) < BLACK)
    largest = 1 + np.argmax(ndimage.sum(labels > 0, labels, range(1, count + 1)))
    black = ndimage.binary_closing(labels == largest, iterations=2) | (labels == largest)
    mask = np.zeros(image.shape[:2], bool)
    mask[STRIP] = black
    (height, width), (top, left) = black.shape, RUBBER
    out = image.copy()
    out[STRIP][black] = image[top:top + width, left:left + height].transpose(1, 0, 2)[black]
    return out, mask


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--live', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    if args.out.exists():
        sys.exit(f'{args.out}: exists; the pack goes in a new folder')
    dds = (args.live / TEXTURE).read_bytes()
    if dxt1.sha256(dds) != LIVE:
        sys.exit(f'--live: {TEXTURE} is not the released file (sha256 {LIVE})')
    width, height, at, size = dxt1.dds_levels(dds)[0]
    image = dxt1.decode(dds[at:at + size], width, height)
    painted, mask = paint(image)
    print(f'{int(mask.sum())} pixels: {image[mask].mean():.1f} of 255 before, {painted[mask].mean():.1f} now')
    target = args.out / 'files' / TEXTURE
    target.parent.mkdir(parents=True)
    target.write_bytes(dxt1.with_painted(dds, painted, mask))
    pack = {
        'format_version': 1,
        'id': PACK_ID,
        'version': VERSION,
        'target_build': '0.26g',
        'description': 'the insides of the tyres of the 0.26 and 0.21 maps are rubber, not black: the black strip of their '
                       'texture painted over with the plain rubber of the same texture',
        'operations': [{'op': 'replace_file', 'path': TEXTURE, 'base_sha256': LIVE}],
        'notes': ['made by srp-026g/scripts/tyres-inside/make_pack.py from the released file'],
    }
    (args.out / 'pack.json').write_text(json.dumps(pack, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    digest = dxt1.sha256((args.out / 'pack.json').read_bytes())
    print(f'manifest row: pack\t{PACK_ID}@{VERSION}\t{digest}\t{pack["description"]} (scripts/tyres-inside/make_pack.py)')


if __name__ == '__main__':
    main()
