#!/usr/bin/env python3
"""Build skin-scattering: the skin's screen-space scattering (subsurface_scattering.ps) with its table of
16 Poisson directions as constants (an immediate constant buffer) in place of an indexable temp filled
on every pixel, as a resource-porter pack. Run under tools/dev.

    skin_scattering_pack.py <stock resources.db> <new pack folder>

The source is the game's own, stock/sm_4_0/subsurface_scattering.ps. Compiled as it is, all 34
permutations must be the shipped bytecode, or nothing is built. /D SRP_CONST_SKIN_TABLE=1 makes the
table `static const` and changes all 34. The pack holds a program (the stock blob's include records with
the DXBC compiled with the define) only when skin_scattering_proof.py shows it equal to the stock one:
the same operations in the same order but the table's, the same expression in every output, the same
texture reads, the table the same 32 floats bit for bit; and only where the table is multiplied by
literals alone (30 programs). The four of the post-process quad (vertex type 12), where fxc multiplies
the table by `screen_res` and that by a literal, stay as shipped: equal instruction by instruction, they
are not on a device whose compiler regroups products (Wine's OpenGL path; shaders/README.md).

--replaced <folder> also writes the programs the pack replaces, at the same paths (tools/check
skin-scattering draws both and compares what they write).
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile

from skin_scattering_proof import same

HERE = Path(__file__).resolve().parent
SOURCE = HERE / 'stock/sm_4_0/subsurface_scattering.ps'
FAMILY = 'shaders/sm_4_0/subsurface_scattering.ps/'
PROGRAMS = 34
# A permutation's name: one slot a macro of the engine's list, a value where the family's mask lists it.
NAME = re.compile(r'_{17}(\d)_{4}(\d+)_{8}(\d)_(\d)_{15}(\d)(\d)(\d)_(\d)_{13}')
MACROS = ('CONFIG_USE_SUBUV', 'CONFIG_VERTEX_INPUT_TYPE', 'CONFIG_LOD_INDEX', 'CONFIG_USE_INSTANCING',
          'CONFIG_USE_THICKNESS_MAP', 'CONFIG_USE_SUBSURFACE_SCATTERING_MASK_MAP', 'CONFIG_USE_DISPLACEMENT',
          'CONFIG_WIND_MOTION')
SWITCH = 'SRP_CONST_SKIN_TABLE=1'
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
VERSION = '1'


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', '\\')


def dxbc_at(blob):
    """Where a shipped blob's DXBC starts, after its include records."""
    return 4 + 264 * struct.unpack_from('<I', blob)[0]


def compiled(out, permutation, *defines):
    """The source's DXBC for a permutation's values."""
    values = zip(MACROS, NAME.fullmatch(permutation).groups())
    run = subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main',
                          *(arg for name, value in values for arg in ('/D', f'{name}={value}')),
                          *(arg for define in defines for arg in ('/D', define)),
                          '/Fo', windows(out), windows(SOURCE)], capture_output=True, text=True)
    if run.returncode:
        sys.exit(run.stdout + run.stderr)
    return out.read_bytes()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('stock_db', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--replaced', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    if not os.environ.get('DXSDK_SHADER_COMPILER'):   # once, not at every fxc.sh
        os.environ['DXSDK_SHADER_COMPILER'] = subprocess.check_output(
            ['nix', 'build', '-f', HERE / 'fxc.nix', '--no-link', '--print-out-paths'], text=True).strip() + '/bin'
    made, replaced, operations, shown = {}, {}, [], {}
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        subprocess.run([dbgrab, args.stock_db, 'get', FAMILY, tmp / 'stock'], check=True, stdout=subprocess.DEVNULL)
        prefix = FAMILY.replace('/', '__')
        stocks = {file.name[len(prefix):]: file.read_bytes() for file in sorted((tmp / 'stock').glob(prefix + '*'))}
        if len(stocks) != PROGRAMS or not all(NAME.fullmatch(permutation) for permutation in stocks):
            parser.error(f'{len(stocks)} stock {SOURCE.name} programs, not {PROGRAMS} of the known names')
        jobs = [(permutation, *defines) for permutation in stocks for defines in ((), (SWITCH,))]
        with ThreadPoolExecutor(4) as pool:
            built = dict(zip(jobs, pool.map(lambda job: compiled(tmp / f'{job[0]}.dxbc', *job[1]), enumerate(jobs))))
        for permutation, stock in stocks.items():
            if built[permutation,] != stock[dxbc_at(stock):]:
                parser.error(f'{SOURCE.name} does not rebuild the shipped {permutation}')
        print(f'{SOURCE.name} rebuilds the {len(stocks)} shipped programs')
        for permutation, stock in stocks.items():
            constant = built[permutation, SWITCH]
            if constant == built[permutation,]:
                continue
            path = FAMILY + permutation
            blob = stock[:dxbc_at(stock)] + constant
            try:
                result = same(stock, blob)
            except ValueError as error:
                parser.error(f'{permutation}: {error}')
            kind = (result['by literals'], result['products'], result['renamed'], result['turns'][0], result['in the loop'])
            shown.setdefault(kind, []).append(result)
            if not result['by literals']:
                continue
            made[path], replaced[path] = blob, stock
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': hashlib.sha256(stock).hexdigest()})
    if sum(len(programs) for programs in shown.values()) != len(stocks):
        parser.error('the define leaves a program as it is')
    for (literal, products, renamed, turns, reads), programs in shown.items():
        slots = sorted({result['slots'] for result in programs})
        run = sorted({result['run'] for result in programs})
        print(f'{len(programs)} programs {"in the pack" if literal else "left as shipped (equal too)"}: the table by '
              f'{"literals" if literal else "a value that is not a literal"} in {products} product{"s"[:products != 1]}, '
              f'{renamed} instructions with other register numbers, {turns} turns with {reads} texture reads; '
              f'instructions {slots[0][0]} to {slots[-1][0]} -> {slots[0][1]} to {slots[-1][1]}, '
              f'run a pixel {run[0][0]} to {run[-1][0]} -> {run[0][1]} to {run[-1][1]}')
    blobs = hashlib.sha256()
    for folder, files in ((args.out / 'files', made), (args.replaced, replaced)):
        for path, blob in files.items() if folder else ():
            target = folder / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(blob)
    for blob in made.values():
        blobs.update(blob)
    pack = {
        'format_version': 1, 'id': 'skin-scattering', 'version': VERSION, 'target_build': '0.26g',
        'description': 'The skin\'s screen-space scattering reads its 16 Poisson directions from an immediate constant '
                       'buffer in place of an indexable temp filled on every pixel; the same picture. Built by '
                       f'srp-026g/shaders/skin_scattering_pack.py. SHA-256 of the {len(made)} blobs in order '
                       + blobs.hexdigest(),
        'base_db_sha256': STOCK_DB,
        'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
