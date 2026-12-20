#!/usr/bin/env python3
"""Build the 0.26g fxaa-edge shaders as the resource-porter pack fxaa-edge.

    tools/dev python3 srp-026g/shaders/fxaa_edge_pack.py <stock resources.db> <new pack folder>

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

from recover import Dxbc, closure

HERE = Path(__file__).resolve().parent
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
VERSION = '1'
# File, permutation, original blob SHA-256, preprocessor arguments.
PROGRAMS = [
    ('post_process_fxaa.ps', '_' * 67, '039135daa711979653199337dd910dfe2155f46522a48e802925311e5a01054d', []),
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
        for name, permutation, digest, defines in PROGRAMS:
            resource = f'shaders/sm_4_0/{name}/{permutation}'
            subprocess.run([dbgrab, args.stock_db, 'get', resource, tmp], check=True, stdout=subprocess.DEVNULL)
            stock = (tmp / resource.replace('/', '__')).read_bytes()
            if hashlib.sha256(stock).hexdigest() != digest:
                parser.error(f'unexpected 0.26g {name}')
            header = 4 + 264 * struct.unpack_from('<I', stock)[0]
            assert stock[header:header + 4] == b'DXBC'
            source = HERE / 'stock/sm_4_0' / name
            for path, data in closure(source).items():
                (tmp / path.name).write_bytes(data)
            text = source.read_bytes()
            if text.count(b's_base') != 1:
                parser.error('expected the one FXAA frame sampler')
            shader = tmp / name
            shader.write_bytes(text.replace(b's_base', b's_rtlinear'))
            dxbc = tmp / f'{name}.dxbc'
            subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main', *defines,
                            '/Fo', windows(dxbc), windows(shader)], check=True, stdout=subprocess.DEVNULL)
            original = Dxbc(stock[header:])
            built = Dxbc(dxbc.read_bytes())
            if (built.chunks.keys() != original.chunks.keys()
                    or any(original.chunks[k] != built.chunks[k] for k in original.chunks if k != 'RDEF')
                    or b's_rtlinear\0' not in built.chunks['RDEF'] or b's_base\0' in built.chunks['RDEF']):
                parser.error('only the sampler name may change, all instructions must match')
            blobs[resource] = stock[:header] + built.data
            operations.append({'op': 'replace_file', 'path': resource, 'base_sha256': digest})
    pack = {
        'format_version': 1, 'id': 'fxaa-edge', 'version': VERSION, 'target_build': '0.26g',
        'description': 'Clamp the FXAA search to the visible frame. '
                       'Built by srp-026g/shaders/fxaa_edge_pack.py. SHA-256 '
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
