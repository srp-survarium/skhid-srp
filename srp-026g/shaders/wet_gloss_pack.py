#!/usr/bin/env python3
"""Specular AA through the wet pass (#4466).

    wet_gloss_pack.py <stock resources.db> <v021d-renderer pack folder> <out>

In rain the wet pass writes over the roughness the G-buffer wrote: a
surface facing up under open sky leaves it at 0 whatever it was, the
floor of `specular_aa_pack.py` included. The top of a wet pipe is then a
line of mirrored sky, thinner than a pixel on a rail a few pixels thick:
there in the frames the row's one sample lands on it, gone in the others.

With `srp_gloss_filter` on, both wet programs (0.26g's and the 0.21 maps'
twin) keep their roughness at a floor that grows with how far the
pixel's normal is from its neighbours'. Off, they write what they wrote.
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
from shaders import (INPUT, OUTPUT, Program, dest, float_bits, ins, resources, scalar, swizzled, value,  # noqa: E402
                     vector)
from specular_aa_pack import control, write_index  # noqa: E402

ROOT = 'shaders/sm_4_0/'
KEY = '_' * 67
DONOR = 'v021d-renderer'
FLOOR = 0.55  # specular_aa_pack's cap
GAIN = 0.9    # the cap is reached where a pixel's normals span the sky's whole reflection on a pipe, 35 degrees


def literal(f):
    return value(float_bits(f))


def texel(read, register, dx=0, dy=0):
    """The program's own read of a G-buffer target, dx and dy texels over."""
    if not dx and not dy:
        return [read[0], *dest(register, 15), *read[3:]]
    controls = 1 | (dx & 15) << 9 | (dy & 15) << 13
    return [read[0] & 0x7ff | 0x80000000 | (len(read) + 1) << 24, controls, *dest(register, 15), *read[3:]]


def decode(t):
    """The Lambert pair in t.xy to the view normal in t.xyz, as specular_aa_pack's filter."""
    xy = swizzled(t, 'xyxx')
    w = scalar(t, 3)
    return [
        ins(50, dest(t, 3), xy, vector(4, 4, 0, 0), vector(-2, -2, 0, 0)),
        ins(15, dest(t, 8), xy, xy),
        ins(50, dest(t, 4), w, literal(.5), literal(-1)),
        ins(50 | 0x2000, dest(t, 8), w, literal(-.25), literal(1)),
        ins(75, dest(t, 8), w),
        ins(56, dest(t, 3), xy, swizzled(t, 'wwww')),
    ]


def floor_ops(p, normal_read):
    """What leaves the floor in the returned scalar.

        n = the pixel's normal before the rain; l r u b its neighbours'
        across = max(|n - l|, |n - r|), down = max(|n - u|, |n - b|)   0 for a neighbour off the screen
        floor = min(FLOOR, GAIN * sqrt(across^2 + down^2))

    specular_aa_pack's filter measures the same slope inside a primitive.
    Here it is between pixels, so it also sees a thing thinner than a
    pixel and the turn of a pipe a few pixels thick, and it is 0 on a
    flat wet floor. Texel offsets, no screen size: any render scale.
    """
    n, t, apart, off = (p.temp() for _ in range(4))
    ops = [texel(normal_read, n), *decode(n)]
    for i, (dx, dy) in enumerate(((-1, 0), (1, 0), (0, -1), (0, 1))):
        ops += [texel(normal_read, t, dx, dy), *decode(t),
                ins(16, dest(apart, 1 << i), swizzled(t, 'xyzx'), swizzled(n, 'xyzx'))]
    every = swizzled(apart, 'xyzw')
    ops += [
        # |a - b|^2 = 2 - 2 a.b for unit normals.
        ins(50, dest(apart, 15), every, vector(-2, -2, -2, -2), vector(2, 2, 2, 2)),
        ins(52, dest(apart, 15), every, vector(0, 0, 0, 0)),
        # off: the neighbour's uv is outside 0..1 (t = uv - a texel in xz, uv + a texel in yw).
        ins(11, dest(off, 1), scalar(1, 0, INPUT)),
        ins(12, dest(off, 2), scalar(1, 1, INPUT)),
        ins(50, dest(t, 5), swizzled(off, 'xxyx'), vector(-1, 0, -1, 0), swizzled(1, 'xxyx', INPUT)),
        ins(0, dest(t, 10), swizzled(off, 'xxxy'), swizzled(1, 'xxxy', INPUT)),
        ins(49, dest(off, 5), swizzled(t, 'xyzw'), vector(0, 0, 0, 0)),
        ins(49, dest(off, 10), vector(1, 1, 1, 1), swizzled(t, 'xyzw')),
        ins(55, dest(apart, 15), swizzled(off, 'xyzw'), vector(0, 0, 0, 0), every),
        ins(52, dest(apart, 3), swizzled(apart, 'xzxx'), swizzled(apart, 'ywxx')),
        ins(0, dest(apart, 1), scalar(apart, 0), scalar(apart, 1)),
        ins(75, dest(apart, 1), scalar(apart, 0)),
        ins(56, dest(apart, 1), scalar(apart, 0), literal(GAIN)),
        ins(51, dest(apart, 1), scalar(apart, 0), literal(FLOOR)),
    ]
    return ops, scalar(apart, 0)


def screen_read(p, name):
    """The program's one read of the named target at the pixel itself."""
    slot, = (slot for found, _, kind, slot, count in resources(p.chunks[b'RDEF'])
             if found == name and kind == 2 and count == 1)
    read, = (op for op in p.ops if op[0] == 0xb000048 and op[3:5] == swizzled(1, 'xyxx', INPUT)
             and op[5:7] == [0x107e46, slot] and op[9:] == literal(0))
    return read


def filtered(resource):
    p = Program(resource)
    if p.ops[-1] != ins(62) or sum(op[0] & 2047 == 62 for op in p.ops) != 1:
        raise ValueError('expected one return at the end')
    normal_read = screen_read(p, 't_normal')
    at = write_index(p.ops, 1, 2)
    if p.ops[at][0] & 2047 != 0 or p.ops[at][1:3] != dest(1, 2, OUTPUT):  # add o1.y, -wet, 1
        raise ValueError('unexpected write of the wet roughness')
    wet = p.temp()
    p.ops[at][1:3] = dest(wet, 1)
    ops, floor = floor_ops(p, normal_read)
    enabled = control(p)
    p.ops[-1:-1] = [
        ins(31 | 0x40000, enabled),
        *ops,
        ins(52, dest(1, 2, OUTPUT), scalar(wet, 0), floor),
        ins(18),
        ins(54, dest(1, 2, OUTPUT), scalar(wet, 0)),
        ins(21),
    ]
    return p.finish()


def stock_program(db, directory):
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    subprocess.run([dbgrab, db, 'get', ROOT + 'wet_surface.ps/', directory], check=True, stdout=subprocess.DEVNULL)
    file, = directory.iterdir()
    return file.read_bytes()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('stock', type=Path)
    parser.add_argument('donor', type=Path, help=DONOR)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    twin = ROOT + 'wet_surface_v021d.ps/' + KEY
    if not any(op == {'op': 'add_file', 'path': twin} for op in listed_pack(args.donor, DONOR)['operations']):
        parser.error(f'{args.donor} does not add {twin}')
    with tempfile.TemporaryDirectory() as tmp:
        sources = {ROOT + 'wet_surface.ps/' + KEY: stock_program(args.stock, Path(tmp)),
                   twin: (args.donor / 'files' / twin).read_bytes()}
    digest = hashlib.sha256()
    operations = []
    for path, base in sorted(sources.items()):
        try:
            result = filtered(base)
        except ValueError as exc:
            parser.error(f'{path}: {exc}')
        operations.append({'op': 'replace_file', 'path': path, 'base_sha256': hashlib.sha256(base).hexdigest()})
        digest.update(result)
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(result)
    pack = {
        'format_version': 1, 'id': 'wet-gloss', 'version': '1', 'target_build': '0.26g',
        'description': 'Specular AA through the wet pass: with srp_specular_aa on, a wet surface keeps a roughness '
                       'floor that grows with how far its normal is from its neighbours\' on the screen. Built by '
                       'srp-026g/shaders/wet_gloss_pack.py. SHA-256 of both programs in path order '
                       + digest.hexdigest(),
        'base_db_sha256': STOCK_DB, 'requires': [DONOR], 'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
