#!/usr/bin/env python3
"""Build grass-edges: the grass's G-buffer programs with a straight outline up close (#4474).

    grass_edges_pack.py <stock resources.db> <london-v042 folder> <srgb-albedo folder> <specular-aa folder> <new pack folder>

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

Every other instruction, the reflection and the include records of each program stay as they are: the
programs are the installed ones (0.26g's 54 and the six London (v0.42) adds; 48 of the 60 test the
alpha), as srgb-albedo leaves them (its linear albedo write), not rebuilt from source; and their
specular-aa twins (gbuffer_spec_aa.ps), so that the outline is the same with Specular AA on.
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
from shaders import Program, dest, float_bits, ins, scalar, swizzled, value, vector  # noqa: E402

FAMILY = 'shaders/sm_4_0/gbuffer_pass.ps/'
LONDON = 'london-v042'
SRGB = 'srgb-albedo'
SPECULAR = 'specular-aa'
TWINS = 'shaders/sm_4_0/gbuffer_spec_aa.ps/'
# The vertex input type's slot in a permutation's name, and the grass's value there.
SLOT, GRASS = slice(22, 24), '11'
# How far the texture is magnified, 0 to 1: REACH (1 - texels a pixel), so 1 from 1 - 1 / REACH texels a pixel.
REACH = 2.0
ADD, DERIV_RTX, DERIV_RTY, DISCARD, DIV, DP2, ENDIF, IF, LT, MAD, MAX, MUL = 0, 11, 12, 13, 14, 15, 21, 31, 49, 50, 52, 56
RESINFO, SAMPLE, SAMPLE_L, SQRT = 61, 69, 72, 75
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
    _, _, _, *rest = reads[-1]
    coordinates, texture, sampler = rest[0:2], rest[2:4], rest[4:6]
    u, v = components(coordinates)[:2]
    size, around, taps = p.temp(), p.temp(), p.temp()
    alpha_only = swizzle(texture, 'wwww')

    def tap(register, component, at, pair):
        return ins(SAMPLE_L, dest(register, 1 << component), swizzled(at, pair), alpha_only, sampler, value(0))

    ops[at:at] = [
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
    return p.finish()


def installed(stock, london, srgb, specular, directory):
    """{path: file} of the grass's G-buffer programs and their specular-aa twins as the packs under
    this one leave them."""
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
    for op in listed_pack(srgb, SRGB)['operations']:
        path = op.get('path', '')
        if path.startswith(FAMILY) and is_grass(path[len(FAMILY):]):
            key = path[len(FAMILY):]
            if op['op'] != 'replace_file' or op['base_sha256'] != hashlib.sha256(files[key].read_bytes()).hexdigest():
                raise ValueError(f'{SRGB}: {path}: expected a replace of the program under it')
            files[key] = srgb / 'files' / path
    files = {FAMILY + key: file for key, file in files.items()}
    for op in listed_pack(specular, SPECULAR)['operations']:
        path = op.get('path', '')
        if path.startswith(TWINS) and FAMILY + path[len(TWINS):] in files:
            if op['op'] != 'add_file':
                raise ValueError(f'{SPECULAR}: {path}: expected a twin of its own')
            files[path] = specular / 'files' / path
    if len(files) != 120:
        raise ValueError(f'expected 60 grass programs and their twins, found {len(files)}')
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('london', type=Path, help=f'the {LONDON} pack release/content.tsv lists')
    parser.add_argument('srgb', type=Path, help=f'the {SRGB} pack release/content.tsv lists')
    parser.add_argument('specular', type=Path, help=f'the {SPECULAR} pack release/content.tsv lists')
    parser.add_argument('out', type=Path)
    parser.add_argument('--version', default='3')
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    operations, digest = [], hashlib.sha256()
    with tempfile.TemporaryDirectory() as tmp:
        for path, file in sorted(installed(args.stock, args.london, args.srgb, args.specular, Path(tmp)).items()):
            base = file.read_bytes()
            try:
                result = straight_outline(base)
            except ValueError as exc:
                parser.error(f'{file}: {exc}')
            if result is None:
                continue
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': hashlib.sha256(base).hexdigest()})
            digest.update(result)
            target = args.out / 'files' / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(result)
    if len(operations) != 96:
        parser.error(f'expected 48 grass programs with an alpha test and their twins, found {len(operations)}')
    pack = {
        'format_version': 1, 'id': 'grass-edges', 'version': args.version, 'target_build': '0.26g',
        'description': 'The grass\'s G-buffer programs with a straight outline where the texture is magnified, '
                       '(and their specular-aa twins), built by srp-026g/shaders/grass_edges_pack.py. '
                       'SHA-256 of the 96 programs in path order '
                       + digest.hexdigest(),
        'base_db_sha256': STOCK_DB, 'requires': [LONDON, SRGB, SPECULAR], 'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
