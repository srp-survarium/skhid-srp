#!/usr/bin/env python3
"""Build the 0.26g SSDO and its non-temporal filter as the resource-porter pack ssao-filter.

    tools/dev python3 srp-026g/shaders/ssao_filter_pack.py <stock resources.db> <new pack folder>

Every program keeps the stock blob's include records.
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
VERSION = '7'
# File, permutation, original blob SHA-256, preprocessor arguments, the source's folder.
PROGRAMS = [
    ('ssao_filter_upsample.ps', '_' * 6 + '0' + '_' * 60,
     'afe2849475f38cdf5433f89c678473aacc9019f899d4c190db739560d348db2d', ['/D', 'SSDO=0'], 'sm_4_0'),
    ('ssao_filter_upsample.ps', '_' * 6 + '1' + '_' * 60,
     'db4189e6368912ccec53730461fbd6544aac987b475afddf901381c2c527aced', ['/D', 'SSDO=1'], 'sm_4_0'),
    ('ssdo.ps', '_' * 67, 'f1b3d19fbaed31d472dae3f0ffff07219259be9f0dcf2261ba4ed274fcc1d96b', [], 'sm_4_0'),
    # The game's own temporal filter (its source rebuilds both shipped programs) with the history
    # of what a nearer surface hides (#4562).
    ('ssao_filter_upsample_temporal.ps', '_' * 6 + '0' + '_' * 60,
     '5667c487745700cc48e08939d9e112cb77ac834de2a45f7bd6229a3998f041da',
     ['/D', 'CONFIG_TNORMAL=0', '/D', 'SRP_AO_HISTORY=1'], 'stock/sm_4_0'),
    ('ssao_filter_upsample_temporal.ps', '_' * 6 + '1' + '_' * 60,
     'f745d19c6ed427059455291f56cc0965186cc7d3a5e91aa5208333e28e1c2f65',
     ['/D', 'CONFIG_TNORMAL=1', '/D', 'SRP_AO_HISTORY=1'], 'stock/sm_4_0'),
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
        for name, permutation, digest, defines, folder in PROGRAMS:
            resource = f'shaders/sm_4_0/{name}/{permutation}'
            subprocess.run([dbgrab, args.stock_db, 'get', resource, tmp], check=True, stdout=subprocess.DEVNULL)
            stock = (tmp / resource.replace('/', '__')).read_bytes()
            if hashlib.sha256(stock).hexdigest() != digest:
                parser.error(f'unexpected 0.26g {name}')
            header = 4 + 264 * struct.unpack_from('<I', stock)[0]
            assert stock[header:header + 4] == b'DXBC'
            dxbc = tmp / f'{name}.dxbc'
            subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main', *defines,
                            '/Fo', windows(dxbc), windows(HERE / folder / name)], check=True, stdout=subprocess.DEVNULL)
            blobs[resource] = stock[:header] + dxbc.read_bytes()
            operations.append({'op': 'replace_file', 'path': resource, 'base_sha256': digest})
    pack = {
        'format_version': 1, 'id': 'ssao-filter', 'version': VERSION, 'target_build': '0.26g',
        'description': 'Directional occlusion from full-precision depth and the SSDO filter that keeps the centre '
                       'tap when all neighbours are nearer. A sky pixel takes no taps in the first and the centre '
                       'tap alone in the second, with and without SSDO. The temporal filter keeps the shade an '
                       'earlier frame saw where a nearer surface has come to hide what cast it. Built by '
                       'srp-026g/shaders/ssao_filter_pack.py. SHA-256 '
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
