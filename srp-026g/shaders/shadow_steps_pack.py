#!/usr/bin/env python3
"""Local shadows use the four texel offsets supplied by patch 435.

    shadow_steps_pack.py <stock resources.db> <three-maps-021-lighting> <light-skip> <out>

Adjust the installed SM4 code. The shadowed point programs in light-skip
already contain the point-light-faces receiver test. The other point and
spot programs come from light-skip or the lighting pack. Both include the
earlier map profiles and the native body.
"""
import argparse
from collections import Counter
import hashlib
import json
import os
import struct
from pathlib import Path
import subprocess
import sys
import tempfile

from post_blend_pack import HERE, LIGHTING, STOCK_DB, listed_pack

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import Program, dest, float_bits, ins, store, string, uint  # noqa: E402

FAMILIES = {'point': 16, 'spot': 16, 'obb': 8, 'plane_spot': 8, 'capsule': 1}
SKIP = 'light-skip'


def sha(data):
    return hashlib.sha256(data).hexdigest()


# cb0[1] holds (+1, -1, 12, 24) / the bound shadow-map width.
# The step and its negative let the small kernel use adds only.
HOST = b'srp_shadow_steps'
ADD, MUL, MAD = 0, 56, 50
ONE, MINUS = float_bits(1.), float_bits(-1.)


def steps(lanes):
    swizzle = sum('xyzw'.index(c) << (2*i) for i, c in enumerate(lanes))
    return [0x208006 | (swizzle << 4), 0, 1]


def bind(p):
    """Reuse the unused globals row. Leave every other buffer untouched."""
    r = p.chunks[b'RDEF']
    globals_at = uint(r, 4)
    if string(r, uint(r, globals_at)) != '$Globals':
        raise ValueError('expected globals first')
    fields, first = uint(r, globals_at+4), uint(r, globals_at+8)

    def desc(at):
        name, start, size, flags, kind, initial = struct.unpack_from('<6I', r, at)
        return string(r, name), start, size, flags, kind, initial

    # These descriptors precede every matrix. The two larger shapes
    # declare lighting_model after their matrix, outside the new row.
    dead = [at for at in range(first, first+24*fields, 24) if 16 <= desc(at)[1] < 32]
    names = ['light_diffuse_influence_factor', 'light_specular_influence_factor']
    if len(dead) == 3:
        names.append('lighting_model')
    if ([desc(at)[0] for at in dead] != names
            or any(at != first+48+i*24 or desc(at)[1:4] != (16+i*4, 4, 0)
                   for i, at in enumerate(dead))):
        raise ValueError('unexpected globals at byte 16')
    weight, = (at for at in range(first, first+24*fields, 24) if desc(at)[0] == 'shadow_map_size')
    if desc(weight)[1:4] not in ((104, 4, 2), (184, 4, 2)):
        raise ValueError('unexpected shadow size')
    vector, = (desc(at)[4]
               for buf in range(globals_at, globals_at+24*uint(r, 0), 24)
               for at in (uint(r, buf+8)+24*j for j in range(uint(r, buf+4)))
               if desc(at)[0] == 'screen_res')
    if struct.unpack_from('<4H', r, vector) != (1, 3, 1, 4):
        raise ValueError('expected float4 screen_res')
    # Drop the old size binding. Preserve shadow_transparency in its row.
    store(r, weight+12, 0)
    trim = len(dead)-1
    start = first+24*trim
    store(r, globals_at+4, fields-trim)
    store(r, globals_at+8, start)
    r[start:start+48] = r[first:first+48]
    struct.pack_into('<6I', r, dead[-1], len(r), 16, 16, 2, vector, 0)
    r.extend(HOST + b'\0')
    r.extend(bytes(-len(r) % 4))


def corner(ops, at, reg, lanes):
    op = ops[at]
    if op[0] != 0x07000000 or op[5:] != reg:
        raise ValueError('unexpected corner add')
    ops[at] = ins(ADD, op[1:5], steps(lanes))


def change(base, shape):
    p = Program(base)
    ops = p.ops
    direct = shape in ('point', 'spot')
    row = 6 if direct else 11
    erase = set()
    counts = Counter()
    for i, op in enumerate(ops):
        if op[0] & 2047 != 14 or op[-2:] != [0, row] or op[-3] not in (0x208aa6, 0x20802a):
            continue
        if op[0] == 0x0800000e:
            # Receiver offset. Preserve the 12 texel factor for the
            # earlier spot profiles and 24 texels for the other paths.
            mul = ops[i-1]
            if (mul[0] != 0x0a000038 or mul[1:3] != op[1:3] or mul[5] != 0x4002
                    or op[3:5] not in ([0x100e56, 1], [0x100246, 3])):
                raise ValueError('unexpected receiver')
            factor = mul[7]
            expected = [0, factor, factor, factor] if op[2] == 1 else [factor, factor, factor, 0]
            if mul[6:] != expected or factor not in (float_bits(12.), float_bits(24.)):
                raise ValueError('unexpected bias')
            lanes = 'zzzz' if factor == float_bits(12.) else 'wwww'
            ops[i-1] = ins(MUL, mul[1:5], steps(lanes))
            counts[lanes] += 1
        elif op[0] != 0x0b00000e or op[3] != 0x4002:
            raise ValueError('unexpected shadow offset')
        elif op[4:8] == [MINUS, MINUS, ONE, MINUS]:
            # r2 = (-1,-1,+1,-1) / size, consumed by two adds.
            if op[1:3] != dest(2, 15):
                raise ValueError('unexpected corners')
            corner(ops, i+1, [0x100e46, 2], 'yyxy')
            second = {0x100bf6: 'yyyx', 0x100fb6: 'yxyy'}[ops[i+5][5]]
            corner(ops, i+5, ops[i+5][5:6]+[2], second)
            counts['three'] += 1
        elif op[4:8] == [ONE]*4:
            # The fourth corner adds the positive step in both axes.
            add = ops[i+1]
            lane, = (n for n in range(4) if op[1:3] == dest(op[2], 1 << n))
            use = [0x100006 | lane*0x550, op[2]]
            if add[0] != 0x07000000:
                raise ValueError('expected fourth corner')
            if add[3:5] == use:
                ops[i+1] = ins(ADD, add[1:3], steps('xxxx'), add[5:])
            else:
                corner(ops, i+1, use, 'xxxx')
            counts['fourth'] += 1
        else:
            # Each pair of Poisson offsets has one consumer. A power of
            # two width makes their scaling exact before the UV addition.
            add = ops[i+1]
            if (op[1:3] != dest(op[2], 15) or add[0] != 0x07000000
                    or add[5:] != [0x100e46, op[2]]):
                raise ValueError('unexpected Poisson add')
            ops[i+1] = ins(MAD, add[1:3], op[3:8], steps('xxxx'), add[3:5])
            counts['pairs'] += 1
        erase.add(i)
    if not erase:
        return base
    bodies = 19 if direct else 1
    short = 18 if shape == 'spot' else 0
    expected = Counter({'three': bodies, 'fourth': bodies} if counts['three'] else {'pairs': 8*bodies})
    if direct:
        expected.update({'zzzz': short, 'wwww': bodies-short})
    if counts != expected:
        raise ValueError(f'{counts} shadow steps, expected {expected}')
    bind(p)
    p.ops = [op for i, op in enumerate(ops) if i not in erase]
    # The installed STAT describes one compiled path. The earlier map
    # profiles were inserted after compilation without changing it.
    saved = len(erase)//bodies
    p.original_ops = len(p.ops)+saved
    stats = p.chunks[b'STAT']
    store(stats, 16, uint(stats, 16)-saved)  # all removed instructions are float
    return p.finish()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('lighting', type=Path)
    parser.add_argument('skip', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    installed = {}
    for folder, ident in ((args.lighting, LIGHTING), (args.skip, SKIP)):
        for op in listed_pack(folder, ident)['operations']:
            if op['op'] == 'replace_file' and '_light_accumulator.ps/' in op['path']:
                installed[op['path']] = folder / 'files' / op['path'], ident

    counts, sources = Counter(), Counter()
    operations, outputs = [], {}
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run([dbgrab, args.stock, 'get', 'light_accumulator.ps/', tmp],
                       check=True, stdout=subprocess.DEVNULL)
        for file in sorted(Path(tmp).iterdir()):
            _, _, family, key = file.name.split('__', 3)
            shape = family.removesuffix('_light_accumulator.ps')
            path = f'shaders/sm_4_0/{family}/{key}'
            src, ident = installed.pop(path, (file, 'stock'))
            base = src.read_bytes()
            counts[shape] += 1
            sources[ident] += 1
            try:
                blob = change(base, shape)
            except ValueError as exc:
                parser.error(f'{path}: {exc}')
            if blob != base:
                outputs[path] = blob
                operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    if installed or counts != FAMILIES or sources != {LIGHTING: 8, SKIP: 32, 'stock': 9} or len(outputs) != 24:
        parser.error(f'unexpected lighting coverage {counts} {sources}, {len(outputs)} changed')
    pack = {
        'format_version': 1, 'id': 'shadow-steps', 'version': '1', 'target_build': '0.26g',
        'description': 'Local shadows use the four texel offsets supplied by patch 435. Built by srp-026g/shaders/shadow_steps_pack.py. '
                       'SHA-256 of all 24 resources in path order ' + sha(b''.join(outputs.values())),
        'base_db_sha256': STOCK_DB, 'requires': [LIGHTING, SKIP], 'operations': operations,
    }
    for path, data in outputs.items():
        dest = args.out / 'files' / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {sha(manifest.read_bytes())}')


if __name__ == '__main__':
    main()
