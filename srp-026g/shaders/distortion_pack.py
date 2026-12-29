#!/usr/bin/env python3
"""Build distortion-behind: the distortion's apply (apply_distortion.ps) bending a pixel whose offset
ends in front of the distortion, as a resource-porter pack. Run under tools/dev.

    distortion_pack.py <stock resources.db> <new pack folder>

The source is the game's own, stock/sm_4_0/apply_distortion.ps. Compiled as it is, it must be the
shipped bytecode, or nothing is built. /D SRP_BEHIND_ONLY=1 gives the pack's program, with the stock
blob's include records.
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
SOURCE = HERE / 'stock/sm_4_0/apply_distortion.ps'
RESOURCE = 'shaders/sm_4_0/apply_distortion.ps/' + '_' * 67
STOCK_BLOB = '4ee1b485a0b6255b86dca4d1a491e36500ddbfb1a75d3600b67086f873d272e1'
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', chr(92))


def compiled(out, *defines):
    subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main',
                    *(arg for define in defines for arg in ('/D', define)),
                    '/Fo', windows(out), windows(SOURCE)], check=True, stdout=subprocess.DEVNULL)
    return out.read_bytes()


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
        header = 4 + 264 * struct.unpack_from('<I', stock)[0]
        if hashlib.sha256(stock).hexdigest() != STOCK_BLOB:
            parser.error('unexpected stock 0.26g apply_distortion.ps')
        if compiled(tmp / 'stock.dxbc') != stock[header:]:
            parser.error(f'{SOURCE.name} does not rebuild the shipped program')
        print(f'{SOURCE.name} rebuilds the shipped program')
        blob = stock[:header] + compiled(tmp / 'behind.dxbc', 'SRP_BEHIND_ONLY=1')
    target = args.out / 'files' / RESOURCE
    target.parent.mkdir(parents=True)
    target.write_bytes(blob)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps({
        'format_version': 1, 'id': 'distortion-behind', 'version': '2', 'target_build': '0.26g',
        'description': 'The distortion bends a pixel whose offset ends in front of it (#4496). Built by '
                       'srp-026g/shaders/distortion_pack.py. Blob SHA-256 ' + hashlib.sha256(blob).hexdigest(),
        'base_db_sha256': STOCK_DB,
        'operations': [{'op': 'replace_file', 'path': RESOURCE, 'base_sha256': STOCK_BLOB}],
    }, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
