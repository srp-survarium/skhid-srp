#!/usr/bin/env python3
"""Build the hi-Z programs of exe patch 392 as a resource-porter pack (renderer-026g.md 5.7): the
depth's copy and levels with the nearest depth beside the farthest, and the test that says of a
hidden bound how far the camera may step with it still hidden. Run under tools/dev:

    python3 srp-026g/shaders/hiz_pack.py <stock resources.db> <new pack folder>
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import sys

sys.path.append(str(Path(__file__).resolve().parents[2] / 'release'))
import pack_manifest  # noqa: E402

HERE = Path(__file__).resolve().parent
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
PERMUTATION = '_' * 67
# program: the stock blob's SHA-256
PROGRAMS = {
    'hiz_copy_scene_depth.ps': '75b1ea79db2315c29a6c03764eb1bfe1042d9c280e62ed33ff86dbf61aaff864',
    'hiz_downsample_depth.ps': 'bd1fb3710f626a898914f283ffcd17c4e95c3d7ca3971e739f21a3abd25e6cc5',
    'hiz_fill_culling_results_buffer.ps': '5669102ff6adc337ad324ef02b3bc2449db66c4729f9b1eec5d3290ebbe7a81b',
}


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
    operations, blobs = [], {}
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        for program, stock_sha in PROGRAMS.items():
            resource = f'shaders/sm_4_0/{program}/{PERMUTATION}'
            subprocess.run([dbgrab, args.stock_db, 'get', resource, tmp], check=True, stdout=subprocess.DEVNULL)
            stock = (tmp / resource.replace('/', '__')).read_bytes()
            if hashlib.sha256(stock).hexdigest() != stock_sha:
                parser.error(f'unexpected 0.26g {program}')
            header = 4 + 264 * struct.unpack_from('<I', stock)[0]
            assert stock[header:header + 4] == b'DXBC'
            dxbc = tmp / f'{program}.dxbc'
            subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main',
                            '/Fo', windows(dxbc), windows(HERE / 'sm_4_0' / program)], check=True)
            blobs[resource] = stock[:header] + dxbc.read_bytes()
            operations.append({'op': 'replace_file', 'path': resource, 'base_sha256': stock_sha})
    pack = {
        'format_version': 1, 'id': 'hiz-travel', 'version': '6', 'target_build': '0.26g',
        'description': 'The hi-Z occlusion of exe patch 392: the nearest depth kept beside the farthest, and how far the '
                       'camera may step with a hidden bound still hidden. Bounds hidden entirely in first-person depth stay visible. '
                       'Built by srp-026g/shaders/hiz_pack.py. Blob '
                       'SHA-256 ' + ', '.join(hashlib.sha256(blob).hexdigest() for blob in blobs.values()),
        'base_db_sha256': STOCK_DB,
        'operations': operations,
    }
    for resource, blob in blobs.items():
        target = args.out / 'files' / resource
        target.parent.mkdir(parents=True)
        target.write_bytes(blob)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    pack_manifest.seal(args.out)
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
