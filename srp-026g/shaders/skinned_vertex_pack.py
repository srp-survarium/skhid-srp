#!/usr/bin/env python3
"""Build skinned-vertex: the skinned meshes' vertex programs with their two bone tables as constants
(an immediate constant buffer) in place of two indexable temps filled on every vertex, as a
resource-porter pack. Run under tools/dev.

    skinned_vertex_pack.py <stock resources.db> <weapon-decal-uv pack folder> <new pack folder>

The sources are the game's own, stock/sm_4_0/vertex_base*.vs. Compiled as they are, every permutation
of the five families must be the shipped bytecode (240 programs), or nothing is built.
/D SRP_CONST_BONE_TABLES=1 makes bone_weights.h's tables `static const`; the pack holds the programs it
changes: the skinned ones (vertex types 3 to 6), every level of detail. Each is written only when
skinned_vertex_proof.py shows it equal to the program it replaces: the same expression in every
output, the tables the same 160 floats bit for bit.

A program weapon-decal-uv replaces (the one-bone programs the weapons are drawn and unwrapped with)
is that pack's: its splice (scripts/weapon-decal-uv/shaders.py) of the stock program, which is
checked, then the same splice of the program compiled with the define. Every other program is the
stock blob's include records with the DXBC compiled with the define.

--replaced <folder> also writes the programs the pack replaces, at the same paths (tools/check
skinned-vertex draws both and compares what they write).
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

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import FAMILIES as SPLICES  # noqa: E402
from skinned_vertex_proof import same  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[2] / 'release'))
import pack_manifest  # noqa: E402

# The families whose source is here, and their shipped permutations.
FAMILIES = {'vertex_base.vs': 153, 'vertex_base_z_shifted.vs': 15, 'vertex_base_unwrap.vs': 15,
            'vertex_base_bake_decal_occlusion.vs': 15, 'vertex_base_shadow_batched.vs': 42}
# A permutation's name: one slot a macro of the engine's list, a value where the family's mask lists it.
NAME = re.compile(r'_{17}(\d)_{4}(\d+)_{8}(\d)_(\d)_{17}(\d)_(\d)_{13}')
MACROS = ('CONFIG_USE_SUBUV', 'CONFIG_VERTEX_INPUT_TYPE', 'CONFIG_LOD_INDEX', 'CONFIG_USE_INSTANCING',
          'CONFIG_USE_DISPLACEMENT', 'CONFIG_WIND_MOTION')
SWITCH = 'SRP_CONST_BONE_TABLES=1'
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
WEAPONS = 'weapon-decal-uv'
VERSION = '1'


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', '\\')


def dxbc_at(blob):
    """Where a shipped blob's DXBC starts, after its include records."""
    return 4 + 264 * struct.unpack_from('<I', blob)[0]


def compiled(out, family, permutation, *defines):
    """The family's source as DXBC for a permutation's values."""
    values = zip(MACROS, NAME.fullmatch(permutation).groups())
    run = subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'vs_4_0', '/E', 'main',
                          *(arg for name, value in values for arg in ('/D', f'{name}={value}')),
                          *(arg for define in defines for arg in ('/D', define)),
                          '/Fo', windows(out), windows(HERE / 'stock/sm_4_0' / family)], capture_output=True, text=True)
    if run.returncode:
        sys.exit(run.stdout + run.stderr)
    return out.read_bytes()


def instructions(blob):
    """A blob's instruction count, from its STAT chunk (the programs have no branch)."""
    dxbc = blob[dxbc_at(blob):]
    stat = struct.unpack_from('<5I', dxbc, 32)[4]
    return struct.unpack_from('<I', dxbc, stat + 8)[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('stock_db', type=Path)
    parser.add_argument('weapons', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--replaced', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    weapons = json.loads((args.weapons / 'pack.json').read_text())
    if weapons['id'] != WEAPONS:
        parser.error(f'{args.weapons} is not {WEAPONS}')
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    if not os.environ.get('DXSDK_SHADER_COMPILER'):   # once, not at every fxc.sh
        os.environ['DXSDK_SHADER_COMPILER'] = subprocess.check_output(
            ['nix', 'build', '-f', HERE / 'fxc.nix', '--no-link', '--print-out-paths'], text=True).strip() + '/bin'
    made, replaced, operations, counts = {}, {}, [], {}
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        stocks = {}
        for family, count in FAMILIES.items():
            subprocess.run([dbgrab, args.stock_db, 'get', f'shaders/sm_4_0/{family}/', tmp / family],
                           check=True, stdout=subprocess.DEVNULL)
            prefix = f'shaders__sm_4_0__{family}__'
            blobs = {file.name[len(prefix):]: file.read_bytes() for file in sorted((tmp / family).iterdir())}
            if len(blobs) != count or not all(NAME.fullmatch(permutation) for permutation in blobs):
                parser.error(f'{len(blobs)} stock {family} programs, not {count} of the known names')
            stocks.update({(family, permutation): blob for permutation, blob in blobs.items()})
        jobs = [(*key, *defines) for key in stocks for defines in ((), (SWITCH,))]
        with ThreadPoolExecutor(4) as pool:
            built = dict(zip(jobs, pool.map(lambda job: compiled(tmp / f'{job[0]}.dxbc', *job[1]), enumerate(jobs))))
        for (family, permutation), stock in stocks.items():
            if built[family, permutation] != stock[dxbc_at(stock):]:
                parser.error(f'{family} does not rebuild the shipped {permutation}')
        print(f'the {len(FAMILIES)} sources rebuild the {len(stocks)} shipped programs')
        for (family, permutation), stock in stocks.items():
            constant = built[family, permutation, SWITCH]
            if constant == built[family, permutation]:
                continue
            path = f'shaders/sm_4_0/{family}/{permutation}'
            base, blob = stock, stock[:dxbc_at(stock)] + constant
            tables, reads = same(base, blob)
            live = args.weapons / 'files' / path
            if live.exists():
                base = live.read_bytes()
                if SPLICES[family](stock) != base:
                    parser.error(f'{path}: {WEAPONS}\'s program is not its splice of the stock one')
                blob = SPLICES[family](blob)
                same(base, blob)
            made[path], replaced[path] = blob, base
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': hashlib.sha256(base).hexdigest()})
            vertex_type, lod = NAME.fullmatch(permutation).group(2, 3)
            counts.setdefault((family, vertex_type, min(int(lod), 1), live.exists(), reads, len(tables)), []).append(
                (instructions(base), instructions(blob)))
    for (family, vertex_type, lod, weapon, reads, tables), programs in counts.items():
        if len(set(programs)) != 1:
            parser.error(f'{family}, vertex type {vertex_type}: programs of one kind differ in size')
        print(f'{family} type {vertex_type} LOD {"1 and 2" if lod else "0"}{", over " + WEAPONS if weapon else ""}: '
              f'{len(programs)} programs, {tables} tables read {reads} times, '
              f'{programs[0][0]} instructions -> {programs[0][1]}')
    blobs = hashlib.sha256()
    for folder, files in ((args.out / 'files', made), (args.replaced, replaced)):
        for path, blob in files.items() if folder else ():
            target = folder / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(blob)
    for blob in made.values():
        blobs.update(blob)
    pack = {
        'format_version': 1, 'id': 'skinned-vertex', 'version': VERSION, 'target_build': '0.26g',
        'description': 'The skinned vertex programs read their two bone tables from an immediate constant buffer '
                       'in place of two indexable temps filled on every vertex; the same outputs. Built by '
                       f'srp-026g/shaders/skinned_vertex_pack.py over {WEAPONS}@{weapons["version"]}. '
                       f'SHA-256 of the {len(made)} blobs in order ' + blobs.hexdigest(),
        'requires': [WEAPONS],
        'base_db_sha256': STOCK_DB,
        'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    pack_manifest.seal(args.out)
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
