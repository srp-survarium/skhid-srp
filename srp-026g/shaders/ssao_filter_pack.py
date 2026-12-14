#!/usr/bin/env python3
"""Build the ambient occlusion filter's SSDO permutation (sm_4_0/ssao_filter_upsample.ps, SSDO 1) as the
resource-porter pack ssao-filter. Run under tools/dev:

    ssao_filter_pack.py <stock resources.db> <new pack folder>

The pack replaces ssao_filter_upsample.ps/______1___... with the stock blob's include records and the new
DXBC; the permutation without SSDO stays the stock one.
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
SOURCE = HERE / 'sm_4_0/ssao_filter_upsample.ps'
RESOURCE = 'shaders/sm_4_0/ssao_filter_upsample.ps/' + '_' * 6 + '1' + '_' * 60
STOCK_BLOB = 'db4189e6368912ccec53730461fbd6544aac987b475afddf901381c2c527aced'
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
VERSION = '1'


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
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        subprocess.run([dbgrab, args.stock_db, 'get', RESOURCE, tmp], check=True, stdout=subprocess.DEVNULL)
        stock = (tmp / RESOURCE.replace('/', '__')).read_bytes()
        if hashlib.sha256(stock).hexdigest() != STOCK_BLOB:
            parser.error('unexpected 0.26g ssao_filter_upsample.ps')
        header = 4 + 264 * struct.unpack_from('<I', stock)[0]
        assert stock[header:header + 4] == b'DXBC'
        dxbc = tmp / 'filter.dxbc'
        subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main', '/D', 'SSDO=1',
                        '/Fo', windows(dxbc), windows(SOURCE)], check=True, stdout=subprocess.DEVNULL)
        blob = stock[:header] + dxbc.read_bytes()
    pack = {
        'format_version': 1, 'id': 'ssao-filter', 'version': VERSION, 'target_build': '0.26g',
        'description': 'The ambient occlusion filter with SSDO, a pixel behind all its taps keeping the SSDO at '
                       'itself, built by srp-026g/shaders/ssao_filter_pack.py. Blob SHA-256 '
                       + hashlib.sha256(blob).hexdigest(),
        'base_db_sha256': STOCK_DB,
        'operations': [{'op': 'replace_file', 'path': RESOURCE, 'base_sha256': STOCK_BLOB}],
    }
    target = args.out / 'files' / RESOURCE
    target.parent.mkdir(parents=True)
    target.write_bytes(blob)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
