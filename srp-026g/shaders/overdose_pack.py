#!/usr/bin/env python3
"""Build the last post-process pass (aberration.ps _____<ABERRATION><SHARPEN>___..._<GRAIN>___...) as a
resource-porter pack, compiled from srp-026g/shaders/sm_4_0/aberration.ps, each program with its stock
blob's include records: the four permutations with the aberration, which carry the overdose's look (exe
patch 94, medicines.md "The overdose's look"), and from version 2 the two with the sharpen alone, for
the sharpen's floor (renderer-026g.md 10.3). The two with neither are not in the pack. Run under
tools/dev: overdose_pack.py <stock resources.db> <new pack folder> [--version <n>]."""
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
SOURCE = HERE / 'sm_4_0/aberration.ps'
FAMILY = 'shaders/sm_4_0/aberration.ps/'
# (ABERRATION, SHARPEN, GRAIN): the stock blob's sha256
STOCK_BLOBS = {
    (0, 1, 0): 'bf2c5035cfdbc2acd7eded36bf18e8a413eeb19641f4ed6104f6863fd194a571',
    (0, 1, 1): '8e25d15ecdf67c6c2ff4c7e74787def952b9f037fa013fbe9221912d123e74ef',
    (1, 0, 0): 'a687515f74319ae0f98a6220484d516eea43a9aa0b639f5ea54b41ce42da8e3c',
    (1, 0, 1): '6d70f5fd54a6ddd631aa2695e315df1e239ebc90c7116a2b57f0a1bd3afe6b2c',
    (1, 1, 0): 'bd84e4ca434f7072a6788b2e38592656a9b6217c2e47d75c563a6ad93d783f30',
    (1, 1, 1): '17e916102dfa2c39d68c99adbffa3da685ffcae1c889401b51f3288eed0c3d3a',
}
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'


def permutation(aberration, sharpen, grain):
    return f'_____{aberration}{sharpen}' + '_' * 33 + f'{grain}' + '_' * 26


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', '\\')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock_db', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--version', default='2')
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    operations, blobs = [], {}
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        for (aberration, sharpen, grain), stock_sha in STOCK_BLOBS.items():
            resource = FAMILY + permutation(aberration, sharpen, grain)
            subprocess.run([dbgrab, args.stock_db, 'get', resource, tmp], check=True, stdout=subprocess.DEVNULL)
            stock = (tmp / resource.replace('/', '__')).read_bytes()
            if hashlib.sha256(stock).hexdigest() != stock_sha:
                parser.error(f'unexpected 0.26g {resource}')
            header = 4 + 264 * struct.unpack_from('<I', stock)[0]
            assert stock[header:header + 4] == b'DXBC'
            dxbc = tmp / f'aberration_{aberration}{sharpen}{grain}.dxbc'
            subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main',
                            '/D', f'ABERRATION={aberration}', '/D', f'SHARPEN={sharpen}', '/D', f'GRAIN={grain}',
                            '/Fo', windows(dxbc), windows(SOURCE)], check=True, stdout=subprocess.DEVNULL)
            blobs[resource] = stock[:header] + dxbc.read_bytes()
            operations.append({'op': 'replace_file', 'path': resource, 'base_sha256': stock_sha})
    pack = {
        'format_version': 1, 'id': 'overdose-view', 'version': args.version, 'target_build': '0.26g',
        'description': 'The last post-process pass with the overdose\'s look (exe patch 94) and the sharpen\'s '
                       'floor, built by srp-026g/shaders/overdose_pack.py. Blobs SHA-256 '
                       + ', '.join(hashlib.sha256(b).hexdigest() for b in blobs.values()),
        'base_db_sha256': STOCK_DB,
        'operations': operations,
    }
    for resource, blob in blobs.items():
        target = args.out / 'files' / resource
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    pack_manifest.seal(args.out)
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
