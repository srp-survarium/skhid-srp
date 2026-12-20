#!/usr/bin/env python3
"""Build a dedicated pixel shader for normal and toxic grenade smoke (#4330).

    smoke_near_pack.py <forward-effects pack folder> <new pack folder>

Patch 221 selects the family via the material. The ordinary forward_base
permutation is shared by other particle effects. The new family has no
switches and keeps the installed shader's complete weather dispatch.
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
EXPECTED = '23e487b85c4d331f0537bcc40780f309ece9d9e3da627fec5087e0f9d4a76b57'
OUTPUT_PATH = 'shaders/sm_4_0/grenade_smoke_near.ps/' + '_' * 67


def change(resource):
    if hashlib.sha256(resource).hexdigest() != EXPECTED:
        raise ValueError('the grenade shader has changed, check its alpha path')
    program = Program(resource)
    code = program.ops
    # exp2(-log2(e) * z), then (1 - exp(-z))^3. Change only the
    # multiplier of view depth. The depth test and soft edge keep their
    # original distances, including the 3.99 soft-intersection slope.
    y = scalar(0, 1)
    rate = float_bits(-1.4426950408889634)
    if code[-10] != ins(56, dest(0, 2), y, value(rate)) or code[-9] != ins(25, dest(0, 2), y):
        raise ValueError('unexpected near fade')
    code[-10][-1] = float_bits(-4 * 1.4426950408889634)
    return program.finish()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('effects', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    effects = listed_pack(args.effects, 'forward-effects')
    if not any(op['path'] == BASE for op in effects['operations']):
        parser.error(f'{BASE} missing from forward-effects')
    output = change((args.effects / 'files' / BASE).read_bytes())
    pack = {
        'format_version': 1, 'id': 'smoke-near', 'version': '1', 'target_build': '0.26g',
        'description': 'Shorten the camera fade for smoke grenade cards to a quarter of its depth. '
                       'SHA-256 of the shader resource ' + hashlib.sha256(output).hexdigest(),
        'base_db_sha256': STOCK_DB, 'requires': ['forward-effects', 'toxic-smoke'],
        'operations': [{'op': 'add_file', 'path': OUTPUT_PATH}],
    }
    path = args.out / 'files' / OUTPUT_PATH
    path.parent.mkdir(parents=True)
    path.write_bytes(output)
    (args.out / 'pack.json').write_text(json.dumps(pack, indent=2) + '\n')
    print(OUTPUT_PATH, len(output))


if __name__ == '__main__':
    main()
