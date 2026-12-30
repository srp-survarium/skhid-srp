#!/usr/bin/env python3
"""make_pack.py: the content pack that gives the tyres an inside (../../docs/notes/tyres-inside.md).

usage: python3 -I make_pack.py --live <folder> --out <packs folder>/tyres-inside-<version>

--live  the released files at their game paths (`srp-game-data get --db <base> --patch <each listed patch>...
        --out <folder> <path>...`): the texture, and of each model of MODELS render/wheels' two files.
--out   the pack's folder (a new one): pack.json and files/, for the manifest's `pack` row (release/content.tsv).

The tyres of the 0.26 and 0.21 maps (models props/cover/tyres_*, and their ported/v021d copies) are closed bodies.
Their insides take their colour from one upright strip of the texture that was painted black (22 of 255), as the
barrels of the big tyres' wheel rims do; nothing else reads it. The strip's black pixels get the plain rubber of the
same texture, from beside the big tyre's tread, whose brightness is that of the tyres' outsides. The texture stays
DXT1 with its mips; only the 4x4 blocks with painted pixels are encoded again.

The insides were two straight cones from holes of 13 to 22 corners. The piles are copies of the single tyres, so three
shapes (SHAPES) give every open tyre a round hole, a bead and the hollow under it (inside.py), in the most detailed level.
The lesser level, the tyres on rims, the collision and every outside stay.
"""
import argparse
import importlib.util
import json
from pathlib import Path
import sys

import numpy as np
from scipy import ndimage

PACK_ID = 'tyres-inside'
VERSION = '2'
# The packs that made tyres_cover_c's and _e's v0.21 copies: a pack may only replace a file of one it requires.
REQUIRES = ['maps-021d-school-fort', 'maps-021d-rudnya']
TEXTURE = 'textures/props/covers/tyres.dds'
LIVE = '413a23d4451447108c8e7ef40ad39321ec09565faf21a86297fe8576f0c78d64'
STRIP = (slice(136, 520), slice(500, 572))   # rows and columns the black is in, a few pixels wider,
BLACK = 34                                   # and what is black there: darker than this (0..255)
RUBBER = (668, 120)                          # the top left of the plain rubber, which lies on its side there

SCRIPTS = Path(__file__).resolve().parents[1]


def script(path):
    spec = importlib.util.spec_from_file_location(path.replace('/', '_').replace('-', '_'), SCRIPTS / f'{path}.py')
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


dxt1, meshes, inside = script('exo-gear/make_pack'), script('closed-seams/make_pack'), script('tyres-inside/inside')

MODELS = [f'models/{of}props/cover/tyres_{name}.model/render/wheels/' for of in ('', 'ported/v021d/')
          for name in ('b2', 'cover_a', 'cover_b', 'cover_c', 'cover_d', 'cover_e', 's1', 's2')]
# The open tyres by the triangles they had: the cut of their new insides.
SHAPES = {
    216: inside.Shape(.2644, ((.003, -.024),), ((.075, .008), (.136, -.022))),
    338: inside.Shape(.2237, ((.003, -.024),), ((.085, .006), (.149, -.025))),
    312: inside.Shape(.4838, ((.005, -.038),), ((.105, -.018), (.205, -.050))),
}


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


def remodelled(converted, properties):
    """A model's two files with the new insides of its open tyres."""
    mesh = meshes.Mesh(converted)
    triangles = []
    for piece in meshes.pieces(mesh):
        triangles += inside.remodel(mesh, piece, SHAPES[len(piece)]) if len(piece) in SHAPES else piece
    used = sorted({i for t in triangles for i in t})
    number = {old: new for new, old in enumerate(used)}
    mesh.vertices = [mesh.vertices[i] for i in used]
    mesh.triangles = [tuple(number[i] for i in t) for t in triangles]
    tools = meshes.tools
    props = tools.parse(bytearray(properties))
    for key, was, now in zip(('vertices', 'primitives'), mesh.stock, (len(mesh.vertices), len(mesh.triangles))):
        assert tools.get(props, f'source/{key}')[1] == was
        tools.put(props, f'source/{key}', (tools.T_INT, now))
    return mesh, mesh.blob(), tools.serialize(props)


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
    stock, files = {TEXTURE: dds}, {TEXTURE: dxt1.with_painted(dds, painted, mask)}
    for folder in MODELS:
        paths = [folder + name for name in ('converted_model', 'export_properties')]
        stock |= {path: (args.live / path).read_bytes() for path in paths}
        mesh, *made = remodelled(*(stock[path] for path in paths))
        files |= dict(zip(paths, made))
        print(f'{folder}: {mesh.stock[1]} -> {len(mesh.triangles)} triangles, {mesh.stock[0]} -> {len(mesh.vertices)} vertices')
    for path, data in files.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    pack = {
        'format_version': 1,
        'id': PACK_ID,
        'version': VERSION,
        'target_build': '0.26g',
        'description': 'the insides of the tyres of the 0.26 and 0.21 maps: rubber instead of black, a round hole with a bead, and '
                       'the hollow under it',
        'requires': REQUIRES,
        'operations': [{'op': 'replace_file', 'path': path, 'base_sha256': dxt1.sha256(stock[path])} for path in sorted(files)],
        'notes': ['made by srp-026g/scripts/tyres-inside/make_pack.py from the released files'],
    }
    (args.out / 'pack.json').write_text(json.dumps(pack, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    digest = dxt1.sha256((args.out / 'pack.json').read_bytes())
    print(f'manifest row: pack\t{PACK_ID}@{VERSION}\t{digest}\t{pack["description"]} (scripts/tyres-inside/make_pack.py)')


if __name__ == '__main__':
    main()
