#!/usr/bin/env python3
"""Build the box environment probes' lighting (sm_4_0/environment_probe_lighting.ps, TIER 0) with
/D SRP_BOX_PARALLAX=1 as a resource-porter pack, over the packs that change these programs before it.
Run under tools/dev.

    probe_parallax_pack.py <stock resources.db> <london-probes folder> <normal-decode folder> <new pack folder>

The 8 permutations `___A_B____________________0C___0_________1` of the box probes without smart
attenuation (A the lighting quality, B affect_diffuse, C blend): each compiled with the box lookup,
then given the edits the two packs beneath make to the shipped program: london-probes@2's (a probe
with affect_diffuse 0 leaves the diffuse as it is: the diffuse target's alpha 0) and normal-decode@2's
(`normal_decode_pack.change`). The same edits on the stock program must give the installed program
byte for byte, which the build checks for each of the 8, so the box lookup is all that differs. The
sphere probes and the boxes with smart attenuation keep their programs: the source is the box
program's alone.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile

from normal_decode_pack import change
from point_light_pack import HERE, listed_pack, windows
from post_blend_pack import STOCK_DB
from shaders import Program

SOURCE = HERE / 'sm_4_0/environment_probe_lighting.ps'
FAMILY = 'shaders/sm_4_0/environment_probe_lighting.ps/'
LAYERS = ['london-probes', 'normal-decode']
VERSION = '2'
MOV, DIFFUSE_ALPHA, ZERO = 54, [0x102082, 0], [0x4001, 0]


def sha(data):
    return hashlib.sha256(data).hexdigest()


def diffuse_kept(data):
    """london-probes@2's edit: `mov o0.w, r.c` (the probe's weight over the diffuse) moves 0."""
    program = Program(data)
    moves = [op for op in program.ops if op[0] & 2047 == MOV and op[1:3] == DIFFUSE_ALPHA]
    if len(moves) != 1 or moves[0][3] & ~0x30 != 0x10000a:
        raise ValueError('expected one move of a temporary into the diffuse alpha')
    moves[0][3:5] = ZERO
    return program.finish()


def installed_edits(data, kept):
    result, sites = change(diffuse_kept(data) if kept else data)
    if not sites:
        raise ValueError('no normal decode to guard')
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('stock_db', type=Path)
    parser.add_argument('folders', type=Path, nargs=len(LAYERS), help=', '.join(LAYERS))
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    london, decode = (listed_pack(folder, ident) for folder, ident in zip(args.folders, LAYERS, strict=True))
    kept = {op['path'] for op in london['operations'] if op['path'].startswith(FAMILY)}
    decoded = {op['path'] for op in decode['operations'] if op['path'].startswith(FAMILY)}
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    operations = []
    blobs = hashlib.sha256()
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        subprocess.run([dbgrab, args.stock_db, 'get', FAMILY, tmp / 'stock'], check=True, stdout=subprocess.DEVNULL)
        prefix = FAMILY.replace('/', '__')
        stocks = sorted(f for f in (tmp / 'stock').glob(prefix + '*')
                        if f.name[len(prefix) + 31] == '0' and f.name[len(prefix) + 41] == '1')
        if len(stocks) != 8:
            parser.error(f'{len(stocks)} stock box probe programs, not 8')
        for stock_file in stocks:
            permutation = stock_file.name[len(prefix):]
            path = FAMILY + permutation
            if path not in decoded:
                parser.error(f'{path}: not in {LAYERS[1]}')
            quality, diffuse, blend = permutation[3], permutation[5], permutation[27]
            stock = stock_file.read_bytes()
            base = (args.folders[1] / 'files' / path).read_bytes()
            if installed_edits(stock, path in kept) != base:
                parser.error(f'{path}: the edits on the stock program do not give the installed one')
            header = 4 + 264 * struct.unpack_from('<I', stock)[0]
            dxbc = tmp / 'out.dxbc'
            subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main',
                            '/D', f'LIGHTING_QUALITY={quality}', '/D', f'AFFECT_DIFFUSE={diffuse}', '/D', f'BLEND={blend}',
                            '/D', 'SRP_BOX_PARALLAX=1', '/Fo', windows(dxbc), windows(SOURCE)],
                           check=True, stdout=subprocess.DEVNULL)
            blob = installed_edits(stock[:header] + dxbc.read_bytes(), path in kept)
            target = args.out / 'files' / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(blob)
            blobs.update(blob)
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    pack = {
        'format_version': 1, 'id': 'probe-parallax', 'version': VERSION, 'target_build': '0.26g',
        'description': "The box environment probes' reflection read where the reflected ray leaves the probe's box, "
                       f'over {LAYERS[0]}@{london["version"]} and {LAYERS[1]}@{decode["version"]}, '
                       'built by srp-026g/shaders/probe_parallax_pack.py. SHA-256 of the 8 blobs in order '
                       + blobs.hexdigest(),
        'base_db_sha256': STOCK_DB, 'requires': LAYERS,
        'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {sha(manifest.read_bytes())}')


if __name__ == '__main__':
    main()
