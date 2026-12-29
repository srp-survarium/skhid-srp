#!/usr/bin/env python3
"""make_unshipped.py: the content pack unshipped-textures, the textures stock 0.26g materials name that
no Survarium build ships (docs/notes/missing-textures.md), each as the texture the game draws in its
place today.

usage: python3 -I make_unshipped.py --srp-game-data <program> --stock <resources.db> --out <packs folder>/unshipped-textures-1

--srp-game-data  srp-026g's srp-game-data (its `get` reads the stock resources.db)
--stock          0.26g's stock resources.db: engine/ssao_rotate, the game's own uncompressed texture, gives
                 the files' layout and their options
--out            the pack's folder (a new one): pack.json and files/, for the manifest's `pack` row
                 (release/content.tsv)

A texture that did not load is drawn with resource_manager::get_default_texture's (fill_changes_buffer
0x3D6B10), which create_default_texture (0x3BC710) makes: 16 x 16, one mip, texel (x, y) =
(16x, 16y, 0, 255). Each file here is that texture, texel for texel, so the picture stays as every 0.26g
player has seen it and the load no longer logs "Texture resources/textures/<path>.dds not found". No build
from 0.11 to 0.69 has these maps; one drawn for a material, or a flat one, would change its picture.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

PACK_ID, VERSION = 'unshipped-textures', '1'
SSAO = 'textures/engine/ssao_rotate'
# game path: who names it
TEXTURES = {
    'textures/terrain/debrisstone_bump':
        "the parallax height map of the debris-stone trim (stock tiled/trash/debrisstone_s, Vector Laboratory's "
        "centre_lab, and its v0.21 port)",
    'textures/fx/level_05_anomaly/uran_crystals/uran_smap':
        "the roughness map of level 5's uranium crystals (stock fx/level_5_anomaly/uran_crystals)",
}
SIDE = 16

def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    ap.add_argument('--srp-game-data', required=True)
    ap.add_argument('--stock', required=True)
    ap.add_argument('--out', required=True)
    a = ap.parse_args()
    out = Path(a.out)
    if out.exists():
        sys.exit(f'{out}: already there')
    with tempfile.TemporaryDirectory() as tmp:
        got = Path(tmp) / 'stock'
        subprocess.run([a.srp_game_data, 'get', '--db', a.stock, '--out', str(got), SSAO + '.dds', SSAO + '.options'],
                       check=True, stdout=subprocess.DEVNULL)
        like, options = (got / (SSAO + '.dds')).read_bytes(), (got / (SSAO + '.options')).read_bytes()
    # ssao_rotate: a legacy A8R8G8B8 DDS of 4 x 4 with one mip, then the archive's sRGB byte (0)
    if like[:4] != b'DDS ' or struct.unpack_from('<II', like, 12) != (4, 4) or len(like) != 128 + 4 * 4 * 4 + 1:
        sys.exit(f'{SSAO}.dds of {a.stock} is not the 4 x 4 uncompressed texture this was written against')
    header = bytearray(like[:128])
    struct.pack_into('<II', header, 12, SIDE, SIDE)
    # B, G, R, A (the header's masks: R 0xFF0000, G 0xFF00, B 0xFF, A 0xFF000000)
    pixels = b''.join(bytes((0, 16 * y, 16 * x, 255)) for y in range(SIDE) for x in range(SIDE))
    texture = bytes(header) + pixels + b'\0'
    for path in TEXTURES:
        (out / 'files' / path).parent.mkdir(parents=True, exist_ok=True)
        (out / 'files' / (path + '.dds')).write_bytes(texture)
        (out / 'files' / (path + '.options')).write_bytes(options)
    manifest = {
        'format_version': 1, 'id': PACK_ID, 'version': VERSION, 'target_build': '0.26g',
        'description': "textures stock 0.26g materials name that no Survarium build ships, each as the texture the "
                       "game draws in its place: the engine's 16x16 default (create_default_texture 0x3BC710: red "
                       "16x, green 16y, blue 0, alpha 255, one mip), in engine/ssao_rotate's uncompressed layout "
                       "and with its options (srp-026g/scripts/missing-textures/make_unshipped.py)",
        'operations': [{'op': 'add_file', 'path': path + ext} for path in sorted(TEXTURES) for ext in ('.dds', '.options')],
        'notes': [f'{path}: {who}' for path, who in sorted(TEXTURES.items())],
    }
    (out / 'pack.json').write_text(json.dumps(manifest, indent=2) + '\n')
    print(f'{out}: pack.json sha256 {hashlib.sha256((out / "pack.json").read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
