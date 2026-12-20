#!/usr/bin/env python3
"""Build a dedicated pixel shader for normal and toxic grenade smoke (#4328).

    smoke_fog_pack.py <forward-effects pack folder> <new pack folder>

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
from shaders import OUTPUT, Program, dest, float_bits, ins, scalar, value  # noqa: E402

KEY = '______1________2_010__7________0_0__________0_0_1__000_0________0__'
BASE = 'shaders/sm_4_0/forward_base.ps/' + KEY
EXPECTED = '23e487b85c4d331f0537bcc40780f309ece9d9e3da627fec5087e0f9d4a76b57'
OUTPUT_PATH = 'shaders/sm_4_0/grenade_smoke_fog.ps/' + '_' * 67


def change(resource):
    if hashlib.sha256(resource).hexdigest() != EXPECTED:
        raise ValueError('the grenade shader has changed, check its alpha path')
    program = Program(resource)
    code = program.ops
    # After the RGB lerp, r0.x receives 1 - fog.a and is read only in
    # the final multiply. Route the preceding near-fade × soft coverage
    # directly to the alpha output, keeping the RGB instructions intact.
    x, y, z = (scalar(0, channel) for channel in range(3))
    one_minus_fog = ins(0, dest(0, 1), [y[0] | 0x80000000, 0x41, 0], value(float_bits(1)))
    out = dest(0, 8, OUTPUT)
    if code[-17] != one_minus_fog or code[-3:] != [
        ins(56, dest(0, 2), y, z), ins(56, out, x, y), ins(62),
    ]:
        raise ValueError('unexpected fog attenuation')
    del code[-17]
    code[-3:-1] = [ins(56, out, y, z)]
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
        'format_version': 1, 'id': 'smoke-fog', 'version': '1', 'target_build': '0.26g',
        'description': 'Preserve grenade smoke coverage in fog while still fogging its colour. '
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
