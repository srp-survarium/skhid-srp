#!/usr/bin/env python3
"""Shorten the camera fade of grenade smoke while keeping the wall intersection fade.

    smoke_near_pack.py <glass-layer-2 folder> <new pack folder>

The two forward grenade materials select this copy through patch 221. Start from
the program with the glass-layer test so smoke stays on the correct side of panes.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

from post_blend_pack import HERE, STOCK_DB, listed_pack

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import Program, dest, float_bits, ins, scalar, value  # noqa: E402

KEY = '______1________2_010__7________0_0__________0_0_1__000_0________0__'
BASE = 'shaders/sm_4_0/forward_base.ps/' + KEY
EXPECTED = '46d383b35cc189b97b7f110dcada9b8dcb29f79557fbb8e25681813abb12ae45'
OUTPUT = 'shaders/sm_4_0/grenade_smoke_near.ps/' + '_' * 67


def change(resource):
    if hashlib.sha256(resource).hexdigest() != EXPECTED:
        raise ValueError('the grenade shader has changed, check its alpha path')
    program = Program(resource)
    code = program.ops
    # exp2(-log2(e) * z), followed by (1 - exp(-z))^3. Only this exponent
    # changes. The other exponential is part of the weather calculation.
    y = scalar(0, 1)
    rate = float_bits(-1.4426950408889634)
    if (code[-10] != ins(56, dest(0, 2), y, value(rate)) or code[-9] != ins(25, dest(0, 2), y)
            or code[-7][-1] != float_bits(3.99)):
        raise ValueError('unexpected camera or intersection fade')
    code[-10][-1] = float_bits(-4 * 1.4426950408889634)
    return program.finish()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('glass', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    glass = listed_pack(args.glass, 'glass-layer')
    if not any(op['path'] == BASE for op in glass['operations']):
        parser.error(f'{BASE} missing from glass-layer')
    output = change((args.glass / 'files' / BASE).read_bytes())
    pack = {
        'format_version': 1, 'id': 'smoke-near', 'version': '2', 'target_build': '0.26g',
        'description': 'Shorten the camera fade of grenade smoke, keeping the soft intersection with walls. '
                       'SHA-256 of the shader resource ' + hashlib.sha256(output).hexdigest(),
        'base_db_sha256': STOCK_DB, 'requires': ['glass-layer', 'toxic-smoke'],
        'operations': [{'op': 'add_file', 'path': OUTPUT}],
    }
    path = args.out / 'files' / OUTPUT
    path.parent.mkdir(parents=True)
    path.write_bytes(output)
    (args.out / 'pack.json').write_text(json.dumps(pack, indent=2) + '\n')
    print(OUTPUT, len(output))


if __name__ == '__main__':
    main()
