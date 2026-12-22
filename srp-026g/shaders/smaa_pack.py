#!/usr/bin/env python3
"""Build the smaa shaders for 0.26g.

    tools/dev python3 srp-026g/shaders/smaa_pack.py <new pack folder>
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'scripts/research-mode'))
import bcw

STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'


PROGRAMS = (
    ('smaa_edge', 'smaa.ps', 'EDGE=1'),
    ('smaa_weight', 'smaa.ps', 'WEIGHT=1'),
    ('smaa_blend', 'smaa.ps', 'BLEND=1'),
    ('smaa_resolve', 'smaa.ps', 'RESOLVE=1'),
)


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', '\\')


def lookup(header, width, height, channels):
    """Expand R8 or RG8 into the engine/ssao_rotate single-level BGRA8 layout."""
    table = bytes(int(x, 16) for x in re.findall(r'0x([0-9a-fA-F]{2})', header.read_text()))
    if len(table) != width * height * channels:
        raise ValueError(f'{header} has {len(table)} table bytes')
    words = [0] * 31
    words[:7] = [124, 0x100F, height, width, 4 * width, 0, 1]
    words[18:27] = [32, 0x41, 0, 32, 0xFF0000, 0xFF00, 0xFF, 0xFF000000, 0x1000]
    bgra = bytearray(width * height * 4)
    bgra[2::4] = table[::channels]
    if channels == 2:
        bgra[1::4] = table[1::2]
    bgra[3::4] = bytes([255]) * (width * height)
    # The byte after the DDS is Vostok's sRGB flag. These tables are linear.
    return b'DDS ' + struct.pack('<31I', *words) + bgra + bytes(1)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    library = Path(subprocess.check_output(
        ['nix', 'build', '--no-link', '--print-out-paths', '-f', HERE / 'smaa.nix'], text=True).strip())
    blobs = {}
    for name, width, height, channels in [('Area', 160, 560, 2), ('Search', 64, 16, 1)]:
        path = 'textures/engine/smaa_' + name.lower()
        blobs[path + '.dds'] = lookup(library / (name + 'Tex.h'), width, height, channels)
        blobs[path + '.options'] = bcw.dump({'options': {
            'ver': '1.2', 'has_mip_levels': 0, 'srgb': 0, 'texture_dimension': 1, 'format': 'UNCOMPRESSED',
        }})
    with tempfile.TemporaryDirectory() as work:
        for family, source, defines in PROGRAMS:
            dxbc = Path(work) / f'{family}.dxbc'
            arguments = [arg for define in defines.split() for arg in ('/D', define)]
            subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/WX', '/T', 'ps_4_0', '/E', 'main',
                            '/I', windows(library), *arguments, '/Fo', windows(dxbc), windows(HERE / 'sm_4_0' / source)], check=True)
            # New families, no game-side includes or configuration mask.
            blobs[f'shaders/sm_4_0/{family}.ps/' + '_' * 67] = bytes(4) + dxbc.read_bytes()
    pack = {
        'format_version': 1, 'id': 'smaa', 'version': '5', 'target_build': '0.26g',
        'description': 'SMAA 1x and SMAA T2x for the 0.26g antialiasing selector. '
                       'Built by srp-026g/shaders/smaa_pack.py. SHA-256 '
                       + ', '.join(hashlib.sha256(blob).hexdigest() for blob in blobs.values()),
        'base_db_sha256': STOCK_DB,
        'operations': [{'op': 'add_file', 'path': resource} for resource in blobs],
    }
    for resource, blob in blobs.items():
        target = args.out / 'files' / resource
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
