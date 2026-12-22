#!/usr/bin/env python3
"""Build the pass that reads a map's baked occlusion grid (patch 446) as the pack baked-ao.

    tools/dev python3 srp-026g/shaders/baked_ao_pack.py <stock resources.db> <new pack folder>

Both programs keep the stock blob's include records. The grids themselves are the pack baked-ao-grids
(srp-026g/crates/ao-bake).
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
VERSION = '1'
SOURCE = 'apply_ssao_and_hba.ps'
# Permutation (CONFIG_LOD_INDEX at 31: 1 with the height-based ambient), original blob SHA-256, preprocessor arguments.
PROGRAMS = [
    ('_' * 31 + '0' + '_' * 35, '56a9fefbdad900b473f8c2c27c79623fabf571a9d65e744556d761137528e24b', ['/D', 'HBA=0']),
    ('_' * 31 + '1' + '_' * 35, '15754b27fdf32445226a51683601c98246ac91e4f6eab70ae7c14b5b4619939e', ['/D', 'HBA=1']),
]


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', '\\')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('stock_db', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    blobs = {}
    operations = []
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        for permutation, digest, defines in PROGRAMS:
            resource = f'shaders/sm_4_0/{SOURCE}/{permutation}'
            subprocess.run([dbgrab, args.stock_db, 'get', resource, tmp], check=True, stdout=subprocess.DEVNULL)
            stock = (tmp / resource.replace('/', '__')).read_bytes()
            if hashlib.sha256(stock).hexdigest() != digest:
                parser.error(f'unexpected 0.26g {resource}')
            header = 4 + 264 * struct.unpack_from('<I', stock)[0]
            assert stock[header:header + 4] == b'DXBC'
            dxbc = tmp / f'{permutation[31]}.dxbc'
            subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/WX', '/T', 'ps_4_0', '/E', 'main', *defines,
                            '/Fo', windows(dxbc), windows(HERE / 'sm_4_0' / SOURCE)], check=True, stdout=subprocess.DEVNULL)
            blobs[resource] = stock[:header] + dxbc.read_bytes()
            operations.append({'op': 'replace_file', 'path': resource, 'base_sha256': digest})
    pack = {
        'format_version': 1, 'id': 'baked-ao', 'version': VERSION, 'target_build': '0.26g',
        'description': 'The ambient occlusion pass reads the map\'s baked grid at the pixel\'s place in the world '
                       'and takes the darker of it and the screen-space occlusion (patch 446 binds the grid; '
                       'without it the pass returns the game\'s value). Built by '
                       'srp-026g/shaders/baked_ao_pack.py. SHA-256 '
                       + ', '.join(hashlib.sha256(blob).hexdigest() for blob in blobs.values()),
        'base_db_sha256': STOCK_DB,
        'operations': operations,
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
