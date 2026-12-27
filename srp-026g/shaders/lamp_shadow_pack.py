#!/usr/bin/env python3
"""Build lamp-shadow: a lamp's shadow lookup starts just past its filter's own reach over the surface.

    tools/dev python3 srp-026g/shaders/lamp_shadow_pack.py <pack folder>... <new pack folder>

The pack folders, in the order they are layered, give the installed programs; shadow-steps (patch 435's
srp_shadow_steps) must be among them. In every body of the 16 shadowed point and spot programs the
receiver's offset (0.26g: normalize(0.75 N + L) * 24 / size metres; the 0.21 bodies: N * 12 or 24 / size)
becomes

    N * FOOT * texel * (|N.X| + |N.Y| + TURN),    texel = 2 * w * half / size

with X and Y the map's axes, w the place's depth along the lamp's axis, half the tangent of half the map's
angle (1 / |the matrix's first row|): renderer-026g.md 4.4, "The lookup's start".
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import Program, dest, float_bits, ins, swizzled, value, vector  # noqa: E402

STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
# The farthest texel a lookup compares: a tap is within one of the place, its bilinear 2 x 2 within one more.
FOOT = 2.0
# What a normal map may turn the normal towards the lamp: sqrt(2) * sin(16 degrees).
TURN = 0.4
ADD, DP3, DP4, MAD, MOV, MUL, RSQ = 0, 16, 17, 50, 54, 56, 68
VIEW_TO_WORLD, WORLD_TO_LIGHT = (1, 11), (0, 2)
XYZ, W = 7, 8


def constant(row, components):
    lanes = sum('xyzw'.index(c) << 2*i for i, c in enumerate(components))
    return [0x208006 | lanes << 4, *row]


def row(matrix, i):
    return matrix[0], matrix[1] + i


def size(operand):
    """Words of an operand, by its index dimension."""
    return 1 + (operand >> 20 & 3) if operand != 0x4002 else 5


def operands(op):
    out, i = [], 1
    while i < len(op):
        if op[i] >> 31:
            raise ValueError('unexpected operand modifier')
        out.append(op[i:i+size(op[i])])
        i += size(op[i])
    return out


def height(normal, ray, depth, a, b):
    """a.x = the start's height over the surface; a and b are free registers."""
    def absolute(component):
        lanes = swizzled(a, component*4)
        return [lanes[0] | 1 << 31, 0x81, a]
    point = [ins(MUL, dest(a, XYZ), ray, depth), ins(MOV, dest(a, W), value(float_bits(1.)))]
    point += [ins(DP4, dest(b, 1 << i), constant(row(VIEW_TO_WORLD, i), 'xyzw'), swizzled(a, 'xyzw')) for i in range(3)]
    point += [ins(MOV, dest(b, W), value(float_bits(1.))),
              ins(DP4, dest(a, W), constant(row(WORLD_TO_LIGHT, 3), 'xyzw'), swizzled(b, 'xyzw'))]
    turned = [ins(DP3, dest(b, 1 << i), constant(row(VIEW_TO_WORLD, i), 'xyzx'), normal) for i in range(3)]
    across = [ins(DP3, dest(a, 1 << i), constant(row(WORLD_TO_LIGHT, i), 'xyzx'), swizzled(b, 'xyzx')) for i in range(2)]
    first = constant(WORLD_TO_LIGHT, 'xyzx')
    return point + turned + across + [
        ins(ADD, dest(a, 1), absolute('x'), absolute('y')),
        ins(DP3, dest(a, 2), first, first),
        ins(RSQ, dest(a, 2), swizzled(a, 'yyyy')),                                          # half
        ins(MAD, dest(a, 1), swizzled(a, 'xxxx'), swizzled(a, 'yyyy'), value(float_bits(TURN))),
        ins(MUL, dest(a, 2), swizzled(a, 'yyyy'), swizzled(a, 'wwww')),
        ins(MUL, dest(a, 1), swizzled(a, 'xxxx'), swizzled(a, 'yyyy')),
        ins(MUL, dest(a, 1), swizzled(a, 'xxxx'), constant((0, 1), 'xxxx')),                # 1 / size
        ins(MUL, dest(a, 1), swizzled(a, 'xxxx'), value(float_bits(2 * FOOT))),
    ]


def change(base):
    """The program with every receiver's offset replaced, and how many there were."""
    program = Program(base)
    if b'srp_shadow_steps\0' not in program.chunks[b'RDEF']:
        raise ValueError('no srp_shadow_steps: build over shadow-steps')
    steps = [constant((0, 1), lanes) for lanes in ('zzzz', 'wwww')]
    a, b = program.temp(), program.temp()
    ops, out, bodies = program.ops, [], 0
    for i, op in enumerate(ops):
        if op[0] & 2047 != MUL or op[-3:] not in steps:
            out.append(op)
            continue
        target, normal, _ = operands(op)
        _, ray, depth, shift = operands(ops[i+1])
        if ops[i+1][0] & 2047 != MAD or shift[1] != target[1]:
            raise ValueError('expected the place to be moved after its offset')
        if normal[1] == target[1]:
            # The 0.26g body: mad N * 0.75 + L, dp3, rsq, mul, before this scaling.
            blend = operands(ops[i-4])
            if ([o[0] & 2047 for o in ops[i-4:i]] != [MAD, DP3, RSQ, MUL]
                    or blend[2] not in (vector(.75, .75, .75, 0.), vector(0., .75, .75, .75)) or blend[0] != target or out[-4:] != ops[i-4:i]):
                raise ValueError('expected the 0.26g offset')
            del out[-4:]
            normal = blend[1]
        plain = [normal[0] & ~0xff0 | swizzled(0, 'xyzx')[0] & 0xff0, normal[1]]
        out += height(plain, ray, depth, a, b)
        out.append(ins(MUL, target, normal, swizzled(a, 'xxxx')))
        bodies += 1
    program.ops = out
    if not bodies:
        raise ValueError('no receiver offset')
    return program.finish(), bodies


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('packs', type=Path, nargs='+')
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    operations, blobs = [], hashlib.sha256()
    for family in ('point', 'spot'):
        for quality in range(4):
            for ssdo in range(2):
                path = (f'shaders/sm_4_0/{family}_light_accumulator.ps/____{quality}_{ssdo}' + '_'*19 + '1' + '_'*40)
                holders = [p for p in args.packs if (p / 'files' / path).exists()]
                if not holders:
                    parser.error(f'{path}: in none of the packs')
                base = (holders[-1] / 'files' / path).read_bytes()
                try:
                    blob, bodies = change(base)
                except ValueError as error:
                    parser.error(f'{path}: {error}')
                print(f'{family} {quality} {ssdo}: {bodies} bodies')
                target = args.out / 'files' / path
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(blob)
                blobs.update(blob)
                operations.append({'op': 'replace_file', 'path': path, 'base_sha256': hashlib.sha256(base).hexdigest()})
    pack = {
        'format_version': 1, 'id': 'lamp-shadow', 'version': '1', 'target_build': '0.26g',
        'description': "A lamp's shadow lookup starts just past its filter's own reach over the surface. Built by "
                       'srp-026g/shaders/lamp_shadow_pack.py. SHA-256 of all 16 programs in path order '
                       + blobs.hexdigest(),
        'base_db_sha256': STOCK_DB,
        'requires': [json.loads((p / 'pack.json').read_text())['id'] for p in args.packs], 'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
