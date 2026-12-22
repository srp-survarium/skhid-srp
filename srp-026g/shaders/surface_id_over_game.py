#!/usr/bin/env python3
"""surface_id_pack.py over what a game folder mounts, not over the packs of release/content.tsv: a local
setup's overlays also change the G-buffer's programs, and a map with baked occlusion needs each of them.

    surface_id_over_game.py <game folder> <new folder> [--listings N]

Writes <new folder>/shaders/...: the files of an overlay that goes last. Every program of the families the
folder mounts is edited and checked as surface_id_pack.py says; one refused, or one missing of the numbers
FAMILIES gives, and nothing is written. SRP_GAME_DATA_BIN is srp-game-data (tools/testpatch.py).
"""
import argparse
import collections
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from post_blend_pack import HERE, dxbc_at
from recover import Fxc
import surface_id_pack as sid

sys.path.insert(0, str(HERE.parents[1] / 'tools'))
from testpatch import game_data_bin, layers  # noqa: E402


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('game', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--listings', type=int, default=24)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    tool, (mounted, _) = game_data_bin(), layers(args.game)
    names = subprocess.run([tool, 'files', *mounted], check=True, capture_output=True, text=True).stdout.splitlines()
    names = [name.split('\t')[0] for name in names]
    paths = sorted(name for name in names if name.startswith('shaders/sm_4_0/') and name.split('/')[2] in sid.FAMILIES)
    found = collections.Counter(path.split('/')[2] for path in paths)
    if found != sid.FAMILIES:
        parser.error(f'the game mounts {dict(found)}, not {sid.FAMILIES}')
    outputs, registers, refused, bases = {}, {}, [], {}
    with tempfile.TemporaryDirectory(dir=args.out.parent) as work:
        (Path(work) / 'paths').write_text('\n'.join(paths) + '\n')
        subprocess.run([tool, 'get', *mounted, '--out', Path(work) / 'files', '--paths', Path(work) / 'paths'],
                       check=True, stdout=subprocess.DEVNULL)
        for path in paths:
            base = (Path(work) / 'files' / path).read_bytes()
            at = dxbc_at(base)
            try:
                made = sid.surface_id(base[at:])
                registers[path], _ = sid.check(base[at:], made)
            except ValueError as error:
                refused.append(f'{path}: {error}')
                continue
            outputs[path] = base[:at] + made
            bases[path] = base
    sample = sid.spread(registers, args.listings)
    fxc = Fxc(4) if sample else None
    for path in sample:
        at = dxbc_at(bases[path])
        try:
            sid.listed(fxc, bases[path][at:], outputs[path][at:], registers[path])
        except ValueError as error:
            refused.append(f'{path}: {error}')
    if refused:
        parser.error(f'{len(refused)} programs refused, nothing written:\n' + '\n'.join(refused))
    for path, data in outputs.items():
        target = args.out / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    print(f'{len(outputs)} programs, {sum(map(len, outputs.values()))} bytes, 0 refused, {len(sample)} read by fxc')


if __name__ == '__main__':
    main()
