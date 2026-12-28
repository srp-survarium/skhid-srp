#!/usr/bin/env python3
"""Build the 3D render scale's final resolve, preserving the stock shader's include records."""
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
RESOURCE = 'shaders/sm_4_0/present.ps/' + '_' * 67
STOCK_BLOB = 'b49fbda1bbe22ee73a1bb2c3aa56a5bd82c607b5d25208749bf76a45d7a35987'
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', chr(92))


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
        subprocess.run([dbgrab, args.stock_db, 'get', RESOURCE, tmp], check=True, stdout=subprocess.DEVNULL)
        stock = (tmp / RESOURCE.replace('/', '__')).read_bytes()
        header = 4 + 264 * struct.unpack_from('<I', stock)[0]
        if hashlib.sha256(stock).hexdigest() != STOCK_BLOB or stock[header:header + 4] != b'DXBC':
            parser.error('unexpected stock 0.26g presentation shader')
        compiled = tmp / 'present.dxbc'
        subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main',
                        '/Fo', windows(compiled), windows(HERE / 'sm_4_0/present.ps')], check=True)
        blob = stock[:header] + compiled.read_bytes()
    target = args.out / 'files' / RESOURCE
    target.parent.mkdir(parents=True)
    target.write_bytes(blob)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps({
        'format_version': 1, 'id': 'render-scale', 'version': '3', 'target_build': '0.26g',
        'description': 'Scene resolve before the HUD. Blob SHA-256 ' + hashlib.sha256(blob).hexdigest(),
        'base_db_sha256': STOCK_DB,
        'operations': [{'op': 'replace_file', 'path': RESOURCE, 'base_sha256': STOCK_BLOB}],
    }, indent=2) + '\n')
    pack_manifest.seal(args.out)
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
