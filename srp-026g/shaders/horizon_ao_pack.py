#!/usr/bin/env python3
"""Build patch 240's optional horizon AO programs for 0.26g: the search and its spatial and temporal resolves.

    tools/dev python3 srp-026g/shaders/horizon_ao_pack.py <new pack folder>
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', '\\')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    blobs = {}
    with tempfile.TemporaryDirectory() as work:
        for name in ('horizon_ao', 'horizon_filter', 'horizon_temporal'):
            for directional in (0, 1):
                family = name + ('_bent' if directional else '')
                source = HERE / 'sm_4_0' / f'{name}.ps'
                dxbc = Path(work) / f'{family}.dxbc'
                subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/WX', '/T', 'ps_4_0', '/E', 'main',
                                '/D', f'DIRECTIONAL={directional}', '/Fo', windows(dxbc), windows(source)],
                               check=True)
                # New families, no include records or shader configuration mask.
                blobs[f'shaders/sm_4_0/{family}.ps/' + '_' * 67] = bytes(4) + dxbc.read_bytes()
    pack = {
        'format_version': 1, 'id': 'horizon-ao', 'version': '11', 'target_build': '0.26g',
        'description': 'Optional horizon occlusion and its spatial and temporal resolves, with or without the directional target. '
                       'Built by srp-026g/shaders/horizon_ao_pack.py. SHA-256 '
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
