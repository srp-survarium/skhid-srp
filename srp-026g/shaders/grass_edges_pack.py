#!/usr/bin/env python3
"""Build grass-edges: the grass's G-buffer programs with a straight outline up close and a closed cover far away (#4474).

    grass_edges_pack.py <stock resources.db> <london-v042 pack folder> <new pack folder>

A blade's outline is its texture's alpha against the material's alpha_ref (0.15 on flora_2/grass_base),
one read through the anisotropic sampler. The alpha is all but binary (2.6 % of grass_base's texels are
between 0.02 and 0.98), so once a texel covers several pixels the outline is the bilinear filter's 0.15
level of a staircase of texels: a scallop a texel long on every slanted edge (0.3 texel off a smooth
line on average, 0.7 at the 95th percentile; three pixels a texel at one metre). The programs of the grass's vertex
type (11) with the alpha test read the alpha four more times where the texture is magnified, half a
texel out on the diagonals, and test their mean: the staircase through a filter three texels wide,
whose level lines are straight. The level tested is moved so that a straight edge of a binary texture
stays where it was (0.5 (alpha_ref - 0.5)^2 toward 0.5: 0.211 for 0.15), and both the taps' distance and
that shift grow from nothing at one texel a pixel to their whole at half a texel a pixel, so grass
that is not magnified takes the old read and the old test (renderer-026g.md 3.6).

Far away (from version 2) a blade is three pixels wide and the wind moves its edges over the pixels,
which the test turns on and off whole. From FAR_NEAR metres of view depth, reaching its whole over FAR_RAMP
more, the base read is FAR_BIAS mip levels coarser, alpha_ref goes to FAR_REF of itself and the colour to
1 - (1 - FAR_FLOOR) (1 - alpha) of itself: the blades close into a cover with few gaps for the wind to open,
and a pixel that only just passes is drawn darker. Every pixel drawn before still is; nothing under
FAR_NEAR metres changes.

Every other instruction, the reflection and the include records of each program stay as they are: the
programs are the installed ones (0.26g's 54 and the six London (v0.42) adds; 48 of the 60 test the
alpha), not rebuilt from source.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from post_blend_pack import HERE, STOCK_DB, listed_pack

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import INPUT, Program, dest, float_bits, ins, scalar, swizzled, uint, value, vector  # noqa: E402

FAMILY = 'shaders/sm_4_0/gbuffer_pass.ps/'
LONDON = 'london-v042'
# The vertex input type's slot in a permutation's name, and the grass's value there.
SLOT, GRASS = slice(22, 24), '11'
# How far the texture is magnified, 0 to 1: REACH (1 - texels a pixel), so 1 from 1 - 1 / REACH texels a pixel.
REACH = 2.0
# Far grass: from FAR_NEAR metres of view depth on, reaching its whole over FAR_RAMP more (W 0 to 1), the
# texture is read FAR_BIAS mip levels coarser, alpha_ref is FAR_REF of itself, and a blade's colour goes to
# 1 - (1 - FAR_FLOOR) (1 - alpha) of itself.
FAR_NEAR, FAR_RAMP = 10.0, 5.0
FAR_BIAS, FAR_REF, FAR_FLOOR = 1.0, 0.15, 0.5
ADD, DERIV_RTX, DERIV_RTY, DISCARD, DIV, DP2, ENDIF, IF, LT, MAD, MAX, MUL = 0, 11, 12, 13, 14, 15, 21, 31, 49, 50, 52, 56
RESINFO, SAMPLE, SAMPLE_L, SAMPLE_B, SQRT, DCL_INPUT_PS_SIV = 61, 69, 72, 74, 75, 100
LINEAR_NOPERSPECTIVE, NAME_POSITION = 4, 1
SATURATE, NONZERO, RCP_FLOAT = 1 << 13, 1 << 18, 1 << 11
NEGATED, ABSOLUTE = 0x41, 0x81


def is_grass(key):
    return len(key) == 68 and key[SLOT] == GRASS


def components(operand):
    """The four components a swizzled source operand reads."""
    if operand[0] & 0xc != 4:
        raise ValueError('expected a swizzled operand')
    return ['xyzw'[operand[0] >> 4 + 2 * i & 3] for i in range(4)]


def swizzle(operand, order):
    bits = sum('xyzw'.index(c) << 2 * i for i, c in enumerate(order))
    return [operand[0] & ~0xff0 | bits << 4, *operand[1:]]


def modified(operand, modifier):
    if operand[0] >> 31:
        raise ValueError('operand already modified')
    return [operand[0] | 1 << 31, modifier, *operand[1:]]


def straight_outline(resource):
    """The program with the alpha test's four more reads, or None when it has no alpha test."""
    p = Program(resource)
    ops = p.ops
    discards = [i for i, op in enumerate(ops) if op[0] & 2047 == DISCARD]
    if not discards:
        return None
    if len(discards) != 1:
        raise ValueError('expected one discard')
    at = discards[0] - 2
    test, below, cut = ops[at:at + 3]
    # add a, a, -alpha_ref; lt a, a, 0; discard_nz a
    if (len(test) != 9 or test[0] & 2047 != ADD or test[1] & ~0xf0 != 0x100002 or test[6] != NEGATED
            or (test[5] >> 12 & 255) != 8):
        raise ValueError('unrecognized alpha test')
    register, mask = test[2], test[1] >> 4 & 15
    if mask not in (1, 2, 4, 8):
        raise ValueError('expected a scalar alpha')
    alpha = scalar(register, mask.bit_length() - 1)
    reference = test[5:]
    if (test[3:5] != alpha or below != ins(LT, dest(register, mask), alpha, value(0))
            or cut != ins(DISCARD | NONZERO, alpha)):
        raise ValueError('unrecognized alpha test')
    # The read the alpha comes from: its coordinates, texture and sampler.
    reads = [op for op in ops[:at] if op[0] & 2047 == SAMPLE and len(op) == 9 and op[1] & ~0xf0 == 0x100002
             and op[2] == register and op[1] >> 4 & mask and components(op[5:7])[mask.bit_length() - 1] == 'w']
    if not reads:
        raise ValueError('no read of the alpha')
    base = reads[-1]
    _, _, _, *rest = base
    coordinates, texture, sampler = rest[0:2], rest[2:4], rest[4:6]
    u, v = components(coordinates)[:2]
    size, around, taps = p.temp(), p.temp(), p.temp()
    alpha_only = swizzle(texture, 'wwww')

    def tap(register, component, at, pair):
        return ins(SAMPLE_L, dest(register, 1 << component), swizzled(at, pair), alpha_only, sampler, value(0))

    outline = [
        # Texels a pixel along the screen's axes, and how far the texture is magnified: 0 at one texel a
        # pixel, 1 from half a texel a pixel.
        ins(RESINFO | RCP_FLOAT, dest(size, 3), value(0), swizzle(texture, 'xyzw')),
        ins(DERIV_RTX, dest(around, 3), swizzle(coordinates, u + v + u + u)),
        ins(DERIV_RTY, dest(around, 12), swizzle(coordinates, u + u + u + v)),
        ins(DIV, dest(around, 15), swizzled(around, 'xyzw'), swizzled(size, 'xyxy')),
        ins(DP2, dest(size, 4), swizzled(around, 'xyxx'), swizzled(around, 'xyxx')),
        ins(DP2, dest(size, 8), swizzled(around, 'zwzz'), swizzled(around, 'zwzz')),
        ins(MAX, dest(size, 4), scalar(size, 2), scalar(size, 3)),
        ins(SQRT, dest(size, 4), scalar(size, 2)),
        ins(MAD | SATURATE, dest(size, 4), scalar(size, 2), value(float_bits(-REACH)), value(float_bits(REACH))),
        ins(LT, dest(size, 8), value(0), scalar(size, 2)),
        ins(IF | NONZERO, scalar(size, 3)),
        # Four reads of the largest level, half a magnified texel out on the diagonals.
        ins(MUL, dest(around, 3), swizzled(size, 'xyxx'), swizzled(size, 'zzzz')),
        ins(MAD, dest(taps, 15), swizzled(around, 'xyxy'), vector(.5, .5, -.5, .5), swizzle(coordinates, u + v + u + v)),
        ins(MAD, dest(around, 15), swizzled(around, 'xyxy'), vector(-.5, -.5, .5, -.5), swizzle(coordinates, u + v + u + v)),
        tap(size, 0, taps, 'xyxx'),
        tap(size, 1, taps, 'zwzz'),
        tap(size, 3, around, 'xyxx'),
        tap(taps, 0, around, 'zwzz'),
        ins(ADD, dest(size, 1), scalar(size, 0), scalar(size, 1)),
        ins(ADD, dest(size, 1), scalar(size, 0), scalar(size, 3)),
        ins(ADD, dest(size, 1), scalar(size, 0), scalar(taps, 0)),
        # e = 0.5 - alpha_ref: the mean is tested against alpha_ref + 0.5 e |e|, the level a straight
        # binary edge has through the four reads where one read has alpha_ref.
        ins(ADD, dest(size, 2), reference, value(float_bits(.5))),
        ins(MUL, dest(size, 8), scalar(size, 1), modified(scalar(size, 1), ABSOLUTE)),
        ins(MUL, dest(size, 8), scalar(size, 3), scalar(size, 2)),
        ins(MUL, dest(size, 8), scalar(size, 3), value(float_bits(-.5))),
        ins(MAD, dest(register, mask), scalar(size, 0), value(float_bits(.25)), scalar(size, 3)),
        ins(ENDIF),
    ]
    ops[at:at] = outline
    far_shading(p, at + len(outline), alpha, reference, base)
    return p.finish()


def far_shading(p, at, alpha, reference, base):
    """Far grass, W 0 to FAR_NEAR metres of view depth (SV_Position.w) and 1 from FAR_NEAR + FAR_RAMP: the base
    read (`base`) FAR_BIAS W levels coarser, its colour times 1 - W (1 - FAR_FLOOR) (1 - alpha), and the test at
    `at` against alpha_ref (1 - (1 - FAR_REF) W). Far away a blade is a pixel or two wide and the wind moves its
    edges over the pixels, which the test turns on and off whole: read coarser and tested lower, the blades close
    into a cover with few gaps to open, and a pixel whose alpha only just passes is drawn darker
    (renderer-026g.md 3.6)."""
    ops = p.ops
    signature = p.chunks[b'ISGN']
    for i in range(uint(signature, 0)):
        entry = 8 + 24 * i
        if uint(signature, entry + 8) == NAME_POSITION and uint(signature, entry + 16) == 0:
            signature[entry + 21] |= 8
            break
    else:
        raise ValueError('no SV_Position in v0')
    register, mask = alpha[1], 1 << (alpha[0] >> 4 & 3)
    colour = base[1] >> 4 & 15 & ~mask
    if not colour:
        raise ValueError('the alpha read reads no colour')
    far = p.temp()
    ops[at:at] = [
        ins(MUL, dest(far, 4), reference, value(float_bits(FAR_REF - 1))),
        ins(MAD, dest(register, mask), scalar(far, 2), scalar(far, 0), alpha),
    ]
    read = next(i for i, op in enumerate(ops) if op is base)
    ops[read:read + 1] = [
        ins(MUL, dest(far, 8), scalar(far, 0), value(float_bits(FAR_BIAS))),
        ins(SAMPLE_B, base[1:3], base[3:5], base[5:7], base[7:9], scalar(far, 3)),
        ins(ADD | SATURATE, dest(far, 2), modified(alpha, NEGATED), value(float_bits(1.0))),
        ins(MUL, dest(far, 2), scalar(far, 0), scalar(far, 1)),
        ins(MAD, dest(far, 2), scalar(far, 1), value(float_bits(FAR_FLOOR - 1)), value(float_bits(1.0))),
        ins(MUL, dest(register, colour), swizzled(register, 'xyzw'), swizzled(far, 'yyyy')),
    ]
    first = next(i for i, op in enumerate(ops) if not 88 <= op[0] & 2047 <= 106)
    ops[first:first] = [
        ins(ADD, dest(far, 1), scalar(0, 3, INPUT), value(float_bits(-FAR_NEAR))),
        ins(MUL | SATURATE, dest(far, 1), scalar(far, 0), value(float_bits(1 / FAR_RAMP))),
    ]
    p.declare(ins(DCL_INPUT_PS_SIV | LINEAR_NOPERSPECTIVE << 11, dest(0, 8, INPUT), [NAME_POSITION]))


def installed(stock, london, directory):
    """{permutation: file} of the grass's G-buffer programs as players have them."""
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    subprocess.run([dbgrab, stock, 'get', FAMILY, directory], check=True, stdout=subprocess.DEVNULL)
    files = {}
    for file in directory.glob('shaders__sm_4_0__gbuffer_pass.ps__*'):
        key = file.name[len('shaders__sm_4_0__gbuffer_pass.ps__'):]
        if is_grass(key):
            files[key] = file
    if len(files) != 54:
        raise ValueError(f'expected 0.26g\'s 54 grass programs, found {len(files)}')
    for op in listed_pack(london, LONDON)['operations']:
        path = op.get('path', '')
        if path.startswith(FAMILY) and is_grass(path[len(FAMILY):]):
            if op['op'] != 'add_file' or path[len(FAMILY):] in files:
                raise ValueError(f'{LONDON}: {path}: expected a program of its own')
            files[path[len(FAMILY):]] = london / 'files' / path
    if len(files) != 60:
        raise ValueError(f'expected 60 installed grass programs, found {len(files)}')
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('london', type=Path, help=f'the {LONDON} pack release/content.tsv lists')
    parser.add_argument('out', type=Path)
    parser.add_argument('--version', default='2')
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    operations, digest = [], hashlib.sha256()
    with tempfile.TemporaryDirectory() as tmp:
        for key, file in sorted(installed(args.stock, args.london, Path(tmp)).items()):
            base = file.read_bytes()
            try:
                result = straight_outline(base)
            except ValueError as exc:
                parser.error(f'{file}: {exc}')
            if result is None:
                continue
            operations.append({'op': 'replace_file', 'path': FAMILY + key, 'base_sha256': hashlib.sha256(base).hexdigest()})
            digest.update(result)
            target = args.out / 'files' / FAMILY / key
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(result)
    if len(operations) != 48:
        parser.error(f'expected 48 grass programs with an alpha test, found {len(operations)}')
    pack = {
        'format_version': 1, 'id': 'grass-edges', 'version': args.version, 'target_build': '0.26g',
        'description': 'The grass\'s G-buffer programs with a straight outline where the texture is magnified and, '
                       'from 10 m of view depth, a closed cover (a mip coarser, alpha_ref lower, an edge darker), built by '
                       'srp-026g/shaders/grass_edges_pack.py. SHA-256 of the 48 programs in path order '
                       + digest.hexdigest(),
        'base_db_sha256': STOCK_DB, 'requires': [LONDON], 'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
