#!/usr/bin/env python3
"""Pair the original depth average with a GatherRed path for patch 425.

    tools/dev python3 srp-026g/shaders/ao_depth_gather_pack.py <stock resources.db> <new pack folder>
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile

from shader_models import pair

HERE = Path(__file__).resolve().parent
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
SOURCE = 'shaders/sm_4_0/downsample.ps/' + '_' * 67
TARGET = 'shaders/sm_4_0/ao_depth.ps/' + '_' * 67
DIGEST = 'e66f867977fea935c466ad7b47c6c1cd9f0a39793099eb919b44fea3b0765bd9'


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', '\\')


def compile_depth(tmp, model):
    binary = tmp / f'depth{model}.dxbc'
    # /WX also changes the flags recorded in RDEF. Preserve the retail flags.
    subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', f'ps_{model}_0',
                    '/E', 'main', '/D', f'GATHER={int(model == 5)}', '/Fo', windows(binary),
                    windows(HERE / 'sm_4_0/ao_depth.ps')], check=True, stdout=subprocess.DEVNULL)
    return binary.read_bytes()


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
        subprocess.run([dbgrab, args.stock_db, 'get', SOURCE, tmp], check=True, stdout=subprocess.DEVNULL)
        stock = (tmp / SOURCE.replace('/', '__')).read_bytes()
        if hashlib.sha256(stock).hexdigest() != DIGEST:
            parser.error('unexpected 0.26g downsample.ps')
        header = 4 + 264 * struct.unpack_from('<I', stock)[0]
        four = compile_depth(tmp, 4)
        if stock[header:] != four:
            parser.error('the fallback must reproduce the shared downsample program exactly')
        # A new family with no includes. The shared program stays untouched.
        blob = bytes(4) + pair(four, compile_depth(tmp, 5))
    pack = {
        'format_version': 1, 'id': 'ao-depth-gather', 'version': '1', 'target_build': '0.26g',
        'description': 'The AO depth average as a gather on feature level 11. Built by '
                       'srp-026g/shaders/ao_depth_gather_pack.py. SHA-256 ' + hashlib.sha256(blob).hexdigest(),
        'base_db_sha256': STOCK_DB,
        'operations': [{'op': 'add_file', 'path': TARGET}],
    }
    out = args.out / 'files' / TARGET
    out.parent.mkdir(parents=True)
    out.write_bytes(blob)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
