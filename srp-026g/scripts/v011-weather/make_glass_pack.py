"""make_glass_pack.py DB OUT builds vostok-glass@2: the Radar's glass bricks on every row (#4472).

DB holds maps-v011e's files (the players' resources.db, or resources.db.patch_22).
Needs numpy, Pillow and ImageMagick:
nix-shell -p 'python3.withPackages(p: [p.numpy p.pillow])' imagemagick

Both window LODs of the antenna base use `ported/v011e/tiled/window/glass_tile`, a G-buffer
material with one-layer transparency (renderer-026g.md 9.3). Its half-transparent texels are
dropped on every other screen row, and olta_blend mixes the room behind into the glass at half
the rows. The room is dark, so its outlines cross the bricks as horizontal bands that move with
the camera. This pack keeps the port's material and draws it on every row (use_olta off). Its
colour is the port's times its own opacity, in linear light. That is what the release shows of
the glass over the dark room. Normal, gloss, Fresnel and lighting stay the port's.
"""
import hashlib
import io
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'content-edit')]
from content_edit import set_bool, set_string, subtree  # noqa: E402
from make_fog_pack import REPO, STOCK_DB_SHA  # noqa: E402

MATERIAL = 'material_instances/ported/v011e/tiled/window/glass_tile.material'
WINDOW = 'ported/v011e/tiled/window/window'
OPAQUE = WINDOW + '_opaque'
SOURCES = {
    MATERIAL: 'ec692020ad2b89abb99e00523fce31454d1974b9ffdb797b7b7e711026ef60d4',
    f'textures/{WINDOW}.dds': '979c77e4203f646ced785df30683ec5ffff81f852cf86bea3feeab8a2ecbdbe1',
    f'textures/{WINDOW}.options': 'ed4bb0515f0be5bca15d2a3651c4c4a68a6cd750dc729e02b8cad279b4589962',
}


def material(data):
    effect = 'material/g_stage/effect/'
    result = bytearray(data)
    set_bool(result, effect + 'use_olta/value', True, False)
    set_string(result, effect + 'texture_diffuse/value', WINDOW, OPAQUE)
    expected = subtree(data, 0)
    expected['material']['g_stage']['effect']['use_olta']['value'] = False
    expected['material']['g_stage']['effect']['texture_diffuse']['value'] = OPAQUE
    if subtree(result, 0) != expected:
        raise ValueError('unexpected change outside use_olta and the diffuse texture')
    return bytes(result)


def level(dds, width, height, blocks):
    """A one-mip DXT5 .dds of `blocks` at that size, with `dds`'s header otherwise."""
    header = bytearray(dds[:128])
    struct.pack_into('<III', header, 12, height, width, len(blocks))
    struct.pack_into('<I', header, 28, 1)
    return bytes(header) + blocks


def premultiplied(pixels):
    """RGBA (0..255, sRGB colour) to its colour times its alpha in linear light."""
    colour, alpha = pixels[..., :3] / 255, pixels[..., 3:] / 255
    linear = np.where(colour <= 0.04045, colour / 12.92, ((colour + 0.055) / 1.055) ** 2.4) * alpha
    colour = np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)
    return np.round(np.concatenate([colour, alpha], axis=2) * 255).astype(np.uint8)


def texture(dds):
    """The window premultiplied, mip by mip (the port's own mips), with its header and sRGB byte."""
    height, width = struct.unpack_from('<II', dds, 12)
    mips = struct.unpack_from('<I', dds, 28)[0]
    sizes = [(max(4, width >> m), max(4, height >> m)) for m in range(mips)]
    if dds[84:88] != b'DXT5' or len(dds) != 128 + sum(w * h for w, h in sizes) + 1 or dds[-1] != 1:
        raise ValueError('expected an sRGB DXT5 with its mips and the sRGB byte')
    at, body = 128, b''
    with tempfile.TemporaryDirectory() as work:
        for w, h in sizes:
            source = level(dds, w, h, dds[at:at + w * h])
            at += w * h
            pixels = np.asarray(Image.open(io.BytesIO(source)).convert('RGBA'), dtype=np.float64)
            # names relative to the folder: ImageMagick 7.1 refuses some absolute paths
            Image.fromarray(premultiplied(pixels), 'RGBA').save(Path(work) / 'w.png')
            subprocess.run(['magick', 'w.png', '-define', 'dds:compression=dxt5', '-define', 'dds:mipmaps=0',
                            'w.dds'], check=True, capture_output=True, cwd=work)
            made = (Path(work) / 'w.dds').read_bytes()
            if made[84:88] != b'DXT5' or struct.unpack_from('<II', made, 12) != (h, w) or len(made) != 128 + w * h:
                raise ValueError('the encoder made another format or size')
            body += made[128:]
    return dds[:128] + body + dds[-1:]


def build(db, out):
    if out.exists():
        sys.exit(f'{out} already exists')
    dbgrab = os.environ.get('DBGRAB', REPO / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    sources = {}
    with tempfile.TemporaryDirectory() as work:
        for path, digest in SOURCES.items():
            subprocess.run([dbgrab, db, 'get', path, work], check=True, stdout=subprocess.DEVNULL)
            data = (Path(work) / path.replace('/', '__')).read_bytes()
            if hashlib.sha256(data).hexdigest() != digest:
                sys.exit(f'{path} is not maps-v011e\'s')
            sources[path] = data
    files = {
        MATERIAL: material(sources[MATERIAL]),
        f'textures/{OPAQUE}.dds': texture(sources[f'textures/{WINDOW}.dds']),
        f'textures/{OPAQUE}.options': sources[f'textures/{WINDOW}.options'],
    }
    for path, data in files.items():
        target = out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    pack = {
        'format_version': 1, 'id': 'vostok-glass', 'version': '2', 'target_build': '0.26g',
        'description': 'The Radar\'s glass bricks drawn on every row, their colour times their opacity (#4472). '
                       'Built by srp-026g/scripts/v011-weather/make_glass_pack.py.',
        'requires': [], 'base_db_sha256': STOCK_DB_SHA,
        'operations': [{'op': 'replace_file', 'path': MATERIAL, 'base_sha256': SOURCES[MATERIAL]},
                       *({'op': 'add_file', 'path': path} for path in files if path != MATERIAL)],
    }
    manifest = out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(hashlib.sha256(manifest.read_bytes()).hexdigest(), out)


if __name__ == '__main__':
    build(Path(sys.argv[1]), Path(sys.argv[2]))
