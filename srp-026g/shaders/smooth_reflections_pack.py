#!/usr/bin/env python3
"""Build the smooth-reflections shaders for 0.26g.

    tools/dev python3 srp-026g/shaders/smooth_reflections_pack.py <new pack folder>
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'


PROGRAMS = (
    ('smooth_mask', 'smooth_reflections.ps', 'MASK=1'),
    ('smooth_trace', 'smooth_reflections.ps', 'TRACE=1'),
    ('smooth_resolve', 'smooth_reflections.ps', ''),
    ('smooth_depth', 'smooth_depth.ps', 'FIRST=1'),
    ('smooth_reduce', 'smooth_depth.ps', ''),
)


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
        for family, source, defines in PROGRAMS:
            dxbc = Path(work) / f'{family}.dxbc'
            arguments = [arg for define in defines.split() for arg in ('/D', define)]
            subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/WX', '/T', 'ps_4_0', '/E', 'main',
                            *arguments, '/Fo', windows(dxbc), windows(HERE / 'sm_4_0' / source)], check=True)
            # New families, no include records or shader configuration mask.
            blobs[f'shaders/sm_4_0/{family}.ps/' + '_' * 67] = bytes(4) + dxbc.read_bytes()
    pack = {
        'format_version': 1, 'id': 'smooth-reflections', 'version': '3', 'target_build': '0.26g',
        'description': 'Optional deterministic reflections on smooth opaque surfaces at High lighting. '
                       'Built by srp-026g/shaders/smooth_reflections_pack.py. SHA-256 '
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
