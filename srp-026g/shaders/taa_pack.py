#!/usr/bin/env python3
"""Build the 0.26g default temporal resolve as a resource-porter pack. Run under tools/dev."""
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
SOURCE = HERE / 'sm_4_0/temporal_antialiasing.ps'
RESOURCE = 'shaders/sm_4_0/temporal_antialiasing.ps/' + '_' * 67
STOCK_BLOB = '2303845340b12cf5d4fb6a9166cf51ebff1489451e0ffcc0b3634ab2bf4d30cb'
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', '\\')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock_db', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        subprocess.run([dbgrab, args.stock_db, 'get', RESOURCE, tmp], check=True)
        stock = (tmp / RESOURCE.replace('/', '__')).read_bytes()
        if hashlib.sha256(stock).hexdigest() != STOCK_BLOB:
            parser.error('unexpected 0.26g temporal shader')
        header = 4 + 264 * struct.unpack_from('<I', stock)[0]
        assert stock[header:header + 4] == b'DXBC'
        dxbc = tmp / 'taa.dxbc'
        subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main',
                        '/Fo', windows(dxbc), windows(SOURCE)], check=True)
        blob = stock[:header] + dxbc.read_bytes()
    pack = {
        'format_version': 1, 'id': 'temporal-aa', 'version': '21', 'target_build': '0.26g',
        'description': 'Default accumulating TAA resolve (with exe patch 347), built by srp-026g/shaders/taa_pack.py. Blob SHA-256 '
                       + hashlib.sha256(blob).hexdigest(),
        'base_db_sha256': STOCK_DB,
        'operations': [{'op': 'replace_file', 'path': RESOURCE, 'base_sha256': STOCK_BLOB}],
    }
    target = args.out / 'files' / RESOURCE
    target.parent.mkdir(parents=True)
    target.write_bytes(blob)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    pack_manifest.seal(args.out)
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
