#!/usr/bin/env python3
"""Build bloom-combine: the six-level bloom combine (bloom_combine.ps) without its level array, as a
resource-porter pack. Run under tools/dev.

    bloom_combine_pack.py <stock resources.db> <new pack folder>

The source is the game's own, stock/sm_4_0/bloom_combine.ps. Compiled as it is, both permutations
`_____T___...` (T: six levels picked by the lens dirt, else three fixed ones) must be the shipped
bytecode, or nothing is built. /D SRP_BLOOM_NO_ARRAY=1 picks a level by comparison; the pack holds
the program it changes (the six-level one): the stock blob's include records with the DXBC compiled
with the define, once bloom_combine_proof.py has shown it to compute the shipped program's output.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from bloom_combine_proof import same
from point_light_pack import HERE, windows

SOURCE = HERE / 'stock/sm_4_0/bloom_combine.ps'
FAMILY = 'shaders/sm_4_0/bloom_combine.ps/'
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
VERSION = '1'


def compiled(out, permutation, *defines):
    """The source's DXBC for a permutation's value."""
    run = subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main',
                          '/D', f'CONFIG_TDIFFUSE={permutation[5]}',
                          *(arg for define in defines for arg in ('/D', define)),
                          '/Fo', windows(out), windows(SOURCE)], capture_output=True, text=True)
    if run.returncode:
        sys.exit(run.stdout + run.stderr)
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
    operations, made = [], {}
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        subprocess.run([dbgrab, args.stock_db, 'get', FAMILY, tmp / 'stock'], check=True, stdout=subprocess.DEVNULL)
        prefix = FAMILY.replace('/', '__')
        stocks = {file.name[len(prefix):]: file.read_bytes() for file in sorted((tmp / 'stock').glob(prefix + '*'))}
        if len(stocks) != 2:
            parser.error(f'{len(stocks)} stock bloom_combine.ps programs, not 2')
        # A shipped blob: a count, that many 264-byte include records, the DXBC.
        records = {permutation: 4 + 264 * int.from_bytes(stock[:4], 'little') for permutation, stock in stocks.items()}
        for permutation, stock in stocks.items():
            if compiled(tmp / 'out.dxbc', permutation) != stock[records[permutation]:]:
                parser.error(f'{SOURCE.name} does not rebuild the shipped {permutation}')
        print(f'{SOURCE.name} rebuilds the 2 shipped programs')
        for permutation, stock in stocks.items():
            picked = compiled(tmp / 'out.dxbc', permutation, 'SRP_BLOOM_NO_ARRAY=1')
            if picked == stock[records[permutation]:]:
                print(f'{permutation}: not changed by the define')
                continue
            print(f'{permutation}: the shipped output in {same(stock, picked)} cases of the level indices')
            made[permutation] = stock[:records[permutation]] + picked
            operations.append({'op': 'replace_file', 'path': FAMILY + permutation,
                               'base_sha256': hashlib.sha256(stock).hexdigest()})
    blobs = hashlib.sha256()
    for permutation, blob in made.items():
        target = args.out / 'files' / FAMILY / permutation
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
        blobs.update(blob)
    pack = {
        'format_version': 1, 'id': 'bloom-combine', 'version': VERSION, 'target_build': '0.26g',
        'description': 'The six-level bloom combine picks its levels by comparison: no indexable temps. Built by '
                       'srp-026g/shaders/bloom_combine_pack.py. SHA-256 of the blob ' + blobs.hexdigest(),
        'base_db_sha256': STOCK_DB,
        'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
