#!/usr/bin/env python3
"""Build rain-map: the programs that read the rain shadow map take its taps half a texel apart again.

    tools/dev python3 srp-026g/shaders/rain_map_pack.py <game folder> <new pack folder>

Exe patch 531 makes the map 1024 texels over 1024 m where the game's was 128 over 128. Every program
that reads it (t_rain_shadow_map: the composition, the wet surfaces, the drops, the water, and their
0.44a5, 0.21 and 0.11 twins) offsets its taps by 1/256 of the map, the game's half texel and half metre;
of the wider map that would be 4 m. Here each such offset becomes 1/2048, the same half metre.

The programs are players': those of <game folder>'s resources.db with its patches over it, read with
dbgrab (tools/re-kit/common/dbgrab; DBGRAB overrides). A program that reads the map and has no such
offset (one tap) stays as it is. Any other count of offsets than three or four taps' is refused.
"""
import argparse
import collections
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
from shaders import Program  # noqa: E402

STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
READS = b't_rain_shadow_map'
PREFIX = 'shaders/sm_4_0/'
PATCH = re.compile(r'^resources\.db\.patch_([1-9][0-9]{0,2})$')
# A four-component immediate operand, and the custom-data instruction (an immediate constant buffer).
IMMEDIATE, CUSTOM_DATA = 0x4002, 53
GAME_SIDE, SIDE = 128, 1024


def bits(value):
    return struct.unpack('<I', struct.pack('<f', value))[0]


OLD, NEW = bits(0.5 / GAME_SIDE), bits(0.5 / SIDE)
SIGN = 1 << 31


def dbgrab():
    if os.environ.get('DBGRAB'):
        return Path(os.environ['DBGRAB'])
    common = subprocess.check_output(['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True)
    return Path(common.strip()).parent / 'tools/re-kit/common/dbgrab/target/release/dbgrab'


def live(game, tool, work):
    """{path: file} of every program players' game mounts: the patches over resources.db, by number."""
    numbers = sorted(int(m[1]) for p in game.iterdir() if (m := PATCH.match(p.name)))
    programs = {}
    for name in ['resources.db'] + [f'resources.db.patch_{n}' for n in numbers]:
        folder = work / name
        folder.mkdir()
        subprocess.run([tool, game / name, 'get', PREFIX, folder], check=True, stdout=subprocess.DEVNULL)
        for entry in os.scandir(folder):
            programs['/'.join(entry.name.split('__', 3))] = Path(entry.path)
    return programs


def change(resource):
    """The program with its taps' offsets of the wider map, and how many numbers were changed."""
    program = Program(resource)
    changed = 0
    for op in program.ops:
        if op[0] & 2047 == CUSTOM_DATA:
            continue
        for at in range(1, len(op) - 4):
            if op[at] != IMMEDIATE:
                continue
            for lane in range(at + 1, at + 5):
                if op[lane] & ~SIGN == OLD:
                    op[lane] = op[lane] & SIGN | NEW
                    changed += 1
    return program.finish(), changed


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('game', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    tool = dbgrab()
    if not tool.exists():
        parser.error(f'no dbgrab at {tool}: cargo build --release in tools/re-kit/common/dbgrab, or set DBGRAB')
    operations, blobs, families = [], hashlib.sha256(), collections.defaultdict(collections.Counter)
    with tempfile.TemporaryDirectory(prefix='rain-map-pack-') as temp:
        for path, file in sorted(live(args.game, tool, Path(temp)).items()):
            base = file.read_bytes()
            if READS not in base:
                continue
            family = path.split('/')[2]
            blob, changed = change(base)
            # three or four taps, two numbers each; none: a program of one tap
            if changed not in (0, 6, 8):
                parser.error(f'{path}: {changed} offsets of 1/{2*GAME_SIDE}, not three or four taps\'')
            families[family][changed] += 1
            if not changed:
                continue
            target = args.out / 'files' / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(blob)
            blobs.update(blob)
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': hashlib.sha256(base).hexdigest()})
    for family, counts in sorted(families.items()):
        print(f'{family}: ' + ', '.join(f'{n} programs with {c} numbers' if c else f'{n} of one tap, as they are'
                                        for c, n in sorted(counts.items())))
    if not operations:
        parser.error('no program reads the rain shadow map')
    pack = {
        'format_version': 1, 'id': 'rain-map', 'version': '1', 'target_build': '0.26g',
        'description': 'The programs that read the rain shadow map offset their taps by half a texel of the '
                       f'{SIDE}-texel map of exe patch 531 (1/{2*SIDE} of it), the half metre the game\'s 1/{2*GAME_SIDE} was '
                       f'of its {GAME_SIDE}. Built by srp-026g/shaders/rain_map_pack.py. SHA-256 of all {len(operations)} '
                       'programs in path order ' + blobs.hexdigest(),
        'base_db_sha256': STOCK_DB, 'requires': [], 'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
