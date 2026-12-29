#!/usr/bin/env python3
"""Build the 0.26g sun shadow pass (sm_4_0/sun_shadow.ps) as a resource-porter pack. Run under tools/dev.

    sun_pack.py <stock resources.db> <new pack folder> [/D NAME=VALUE ...]

All 32 permutations `____AB_________________________C` (A the shadow quality, B sky shadows, C the
cascade), each the stock blob's include records with the new DXBC. Extra /D set the source's
options for a local look (SRP_SHOW); the pack of release/content.tsv is built without them.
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
SOURCE = HERE / 'sm_4_0/sun_shadow.ps'
FAMILY = 'shaders/sm_4_0/sun_shadow.ps/'
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
VERSION = '3'


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', '\\')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('stock_db', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('defines', nargs='*', help='extra fxc arguments, e.g. /D SRP_SHOW=1')
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    operations = []
    blobs = hashlib.sha256()
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        subprocess.run([dbgrab, args.stock_db, 'get', FAMILY, tmp / 'stock'], check=True, stdout=subprocess.DEVNULL)
        prefix = FAMILY.replace('/', '__')
        stocks = sorted((tmp / 'stock').glob(prefix + '*'))
        if len(stocks) != 32:
            parser.error(f'{len(stocks)} stock sun_shadow.ps programs, not 32')
        for stock_file in stocks:
            permutation = stock_file.name[len(prefix):]
            quality, sky, cascade = permutation[4], permutation[5], permutation[31]
            stock = stock_file.read_bytes()
            header = 4 + 264 * struct.unpack_from('<I', stock)[0]
            assert stock[header:header + 4] == b'DXBC'
            dxbc = tmp / 'out.dxbc'
            subprocess.run([HERE / 'fxc.sh', '/nologo', '/WX', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main',
                            '/D', f'SHADOW_QUALITY={quality}', '/D', f'USE_SKY_SHADOWS={sky}', '/D', f'CASCADE={cascade}',
                            *args.defines, '/Fo', windows(dxbc), windows(SOURCE)],
                           check=True, stdout=subprocess.DEVNULL)
            target = args.out / 'files' / FAMILY / permutation
            target.parent.mkdir(parents=True, exist_ok=True)
            blob = stock[:header] + dxbc.read_bytes()
            target.write_bytes(blob)
            blobs.update(blob)
            operations.append({'op': 'replace_file', 'path': FAMILY + permutation,
                               'base_sha256': hashlib.sha256(stock).hexdigest()})
    pack = {
        'format_version': 1, 'id': 'sun-shadow', 'version': VERSION, 'target_build': '0.26g',
        'description': 'The sun shadow pass with exe patch 341, built by srp-026g/shaders/sun_pack.py'
                       + (f' with {" ".join(args.defines)}' if args.defines else '')
                       + '. SHA-256 of the 32 blobs in order ' + blobs.hexdigest(),
        'base_db_sha256': STOCK_DB,
        'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    pack_manifest.seal(args.out)
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
