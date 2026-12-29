#!/usr/bin/env python3
"""Alternative G-buffer families for specular antialiasing (#4288).

    specular_aa_pack.py <stock resources.db> <folders in LAYERS order> <out>

Take the installed programs, including ported vertex blends and weapon
decals, as the packs of LAYERS leave them: srgb-albedo's writers put the
albedo first, so the Lambert normal is o1.xy. The filtered families carry
one uniform toggle for live comparison (#4485). The ordinary families and
their masks stay untouched.
"""
import argparse
from collections import Counter
import functools
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

from post_blend_pack import HERE, STOCK_DB, dxbc_at, listed_pack

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
sys.path.insert(0, str(HERE.parent / 'scripts/research-mode'))
from shaders import (OUTPUT, Program, dest, float_bits, ins, resources, scalar, store, swizzled, uint, value, vector,  # noqa: E402
                     words)
import bcw  # noqa: E402

ROOT = 'shaders/sm_4_0/'
FAMILIES = {'gbuffer_pass': 'gbuffer_spec_aa', 'terrain_gbuffer_pass': 'terrain_gbuffer_spec_aa'}
LAYERS = [
    'v021d-material-visibility', 'v021d-vertex-blend', 'v021d-vertex-blend-normal-off',
    'v021d-vertex-blend-normal-on', 'v021d-vertex-alpha', 'v021d-vertex-alpha-parallax',
    'v021d-vertex-blend-consider-off', 'v021d-vertex-blend-parallax', 'london-v042', 'weapon-decal-uv',
    'terrain-detail', 'parallax-near', 'static-detail', 'olta-coverage', 'srgb-albedo',
]
NORMAL = 1  # the render target of the Lambert normal: srgb-albedo's writers put the albedo at 0


def filter_ops(n, work):
    """n.xy is the Lambert encoding about to be written, work.y the second
    material channel. A quad's two derivatives stay on this primitive.

        e = n.xy * 4 - 2
        q = dot(e,e) * .25
        N = float3(e * sqrt(saturate(1-q)), 2*q - 1)
        slope = sqrt(dot(ddx(N),ddx(N)) + dot(ddy(N),ddy(N)))
        o2.y = max(work.y, min(.55, 3.75 * slope))

    Despite the writer's name "gloss", a larger value widens 0.26g's
    highlight. The lighting passes set GGX alpha to .1*r + .5*r^6.
    For small r, a floor of 3.75*slope covers about .375 times the slope
    in alpha. Cap only the floor so coarse detail cannot erase the
    material response. No dependence on frame number or surface depth.
    """
    def literal(f):
        return value(float_bits(f))

    xy = swizzled(n, 'xyxx')
    xyz = swizzled(n, 'xyzx')
    w = scalar(n, 3)
    x = scalar(work, 0)
    # xzw of work hold the x derivative while y keeps the material.
    dx = swizzled(work, 'xzwx')
    return [
        ins(50, dest(n, 3), xy, vector(4, 4, 0, 0), vector(-2, -2, 0, 0)),
        ins(15, dest(n, 8), xy, xy),
        ins(50, dest(n, 4), w, literal(.5), literal(-1)),
        ins(50 | 0x2000, dest(n, 8), w, literal(-.25), literal(1)),
        ins(75, dest(n, 8), w),
        ins(56, dest(n, 3), xy, swizzled(n, 'wwww')),
        ins(11, dest(work, 13), swizzled(n, 'xxyz')),
        ins(12, dest(n, 7), xyz),
        ins(16, dest(work, 1), dx, dx),
        ins(16, dest(n, 8), xyz, xyz),
        ins(0, dest(work, 1), x, w),
        ins(75, dest(work, 1), x),
        ins(56, dest(work, 1), x, literal(3.75)),
        ins(51, dest(work, 1), x, literal(.55)),
        ins(52, dest(2, 2, OUTPUT), scalar(work, 1), x),
    ]


def write_index(ops, register, mask):
    """The single unconditional writer of the requested channels."""
    matches = []
    level = 0
    for i, op in enumerate(ops):
        kind = op[0] & 2047
        if kind in (31, 48, 76):  # if, loop, switch
            level += 1
        if kind in (21, 22, 23):
            level -= 1
        if (kind < 88 and len(op) >= 3 and op[1] & ~0xf0 == 0x102002
                and op[2] == register and op[1] & (mask << 4)):
            if level:
                raise ValueError('conditional material write')
            matches.append(i)
    if len(matches) != 1:
        raise ValueError(f'expected one write of o{register} mask {mask}')
    return matches[0]


def control(p):
    """Add one scalar in a separate buffer for the renderer's live binding.

    Write the tables where fxc puts them: the resource rows at byte 28,
    their names, the buffer rows, then each buffer's fields, and the
    compiler's name after them. Microsoft's D3DReflect follows the offsets
    wherever they point. Wine's takes the names from the bytes between
    the resource rows and the buffer rows (the compiler's name when there
    is no buffer) and faults on any other order.
    Shader_constant_table enumerates buffers in order, as does the device
    when the game binds them, so the new one takes the next slot in both.
    """
    r = p.chunks[b'RDEF']
    count, buffers, n, table, profile, _, creator = struct.unpack_from('<7I', r)
    slots = [slot for _, _, kind, slot, length in resources(r) if kind == 0 and length == 1]
    declared = [op[2] for op in p.ops if op[0] & 2047 == 89]
    names = table + n * 32
    if not count:  # terrain: the first buffer's rows go before the compiler's name
        buffers = creator
    rows = buffers + count * 24
    if (profile != 0xffff0400 or count > 4 or slots != list(range(count))
            or declared != slots or len(r) % 4 or b'srp_gloss' in r
            or table != 28 or not rows <= creator or count and buffers % 4
            or not all(names <= at < buffers for _, at, *_ in resources(r))):
        raise ValueError('unexpected G-buffer constant layout')

    def aligned(at, text):
        return text + b'\xab' * (-(at + len(text)) % 4)

    # What goes in, in file order: a resource row, its name before the
    # buffer rows, a buffer row, and the field with its name and type.
    name_at = buffers + 32
    name = aligned(name_at, b'srp_gloss_settings\0')
    row_at = rows + 32 + len(name)
    field_at = creator + 32 + len(name) + 24
    pad = aligned(field_at, b'')
    field_at += len(pad)
    toggle_at = field_at + 24
    toggle = aligned(toggle_at, b'srp_gloss_filter\0')
    type_at = toggle_at + len(toggle)
    # D3D_SVC_SCALAR, D3D_SVT_FLOAT, one row and column. The sole variable
    # starts at byte zero, occupies four bytes and has D3D_SVF_USED set.
    pieces = [
        (names, words(name_at, 0, 0, 0, 0, count, 1, 0)),
        (buffers, name),
        (rows, words(name_at, 1, field_at, 16, 0, 0)),
        (creator, pad + words(toggle_at, 0, 4, 2, type_at, 0) + toggle + struct.pack('<6HI', 0, 3, 1, 1, 0, 0, 0)),
    ]

    def move(at):
        offset = uint(r, at)
        if offset:
            store(r, at, offset + sum(len(piece) for start, piece in pieces if start <= offset))

    types = set()
    for i in range(count):
        row = buffers + i * 24
        for j in range(uint(r, row + 4)):
            field = uint(r, row + 8) + j * 24
            types.add(uint(r, field + 16))
            for at in (field, field + 16, field + 20):  # name, type, default
                move(at)
        move(row)
        move(row + 8)
    if any(struct.unpack_from('<H', r, at + 10)[0] for at in types):
        raise ValueError('unexpected structure in a G-buffer constant')
    for i in range(n):
        move(table + i * 32)
    move(24)
    struct.pack_into('<4I', r, 0, count + 1, row_at - count * 24, n + 1, table)
    for start, piece in reversed(pieces):
        r[start:start] = piece
    r.extend(b'\xab' * (-len(r) % 4))
    # dcl_constantbuffer cbN[1], immediateIndexed. Preserve any leading
    # global flags. STAT's instruction count excludes declarations.
    at = next(i for i, op in enumerate(p.ops) if op[0] & 2047 not in (106, 89))
    p.ops.insert(at, ins(89, [0x208e46, count, 1]))
    p.original_ops += 1
    return [0x20800a, count, 0]  # cbN[0].x


@functools.cache
def alternative(dx):
    # The game skips each blob's source include records. Keep the two
    # signature tables. Only varying normals need the new binding.
    p = Program(bytes(4) + dx)
    ops = p.ops
    if ops[-1] != ins(62) or sum(op[0] & 2047 == 62 for op in ops) != 1:
        raise ValueError('expected one return at the end of the material')
    i = write_index(ops, NORMAL, 3)
    j = write_index(ops, 2, 2)
    if ops[i] == ins(54, dest(NORMAL, 15, OUTPUT), vector(.5, .5, 0, 0)):
        return bytes(4) + dx  # a constant normal, both derivatives zero
    if (ops[i][0] & 2047 != 0 or ops[i][1:3] != dest(NORMAL, 3, OUTPUT)
            or ops[i][5:] != vector(.5, .5, 0, 0) or ops[j][0] & 2047 not in (54, 56)
            or ops[j][1:3] != dest(2, 2, OUTPUT)):
        raise ValueError('unexpected Lambert or material output')
    n, work = p.temp(), p.temp()
    ops[i][1:3] = dest(n, 3)
    ops[j][1:3] = dest(work, 2)
    enabled = control(p)
    # if_nz on a draw-uniform value. With the filter off move the untouched
    # material channel. The other outputs and all texture reads are shared.
    ops[-1:-1] = [
        ins(54, dest(NORMAL, 3, OUTPUT), swizzled(n, 'xyxx')),
        ins(31 | 0x40000, enabled),
        *filter_ops(n, work),
        ins(18),
        ins(54, dest(2, 2, OUTPUT), scalar(work, 1)),
        ins(21),
    ]
    return p.finish()


def stock_programs(db, directory):
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    for search in ['shaders/masks', *(ROOT + name + '.ps/' for name in FAMILIES)]:
        subprocess.run([dbgrab, db, 'get', search, directory], check=True, stdout=subprocess.DEVNULL)
    masks = bcw.load(directory / 'shaders__masks')
    files = {}
    for file in directory.glob('shaders__sm_4_0__*'):
        _, _, family, key = file.name.split('__', 3)
        files[family.removesuffix('.ps'), key] = file
    if Counter(f for f, _ in files) != {'gbuffer_pass': 5918, 'terrain_gbuffer_pass': 60}:
        raise ValueError('unexpected stock G-buffer coverage')
    return {twin: {'table': {'ps': masks[name]['ps']}} for name, twin in FAMILIES.items()}, files


def overlay(files, folders):
    for folder, ident in zip(folders, LAYERS, strict=True):
        for op in listed_pack(folder, ident)['operations']:
            path = op.get('path', '')
            family = path[len(ROOT):].split('/')[0].removesuffix('.ps')
            if path.startswith(ROOT) and family in FAMILIES:
                key = (family, path.split('/')[-1])
                expected = 'replace_file' if key in files else 'add_file'
                if op['op'] != expected:
                    raise ValueError(f'{ident}: {path}: expected {expected}')
                if expected == 'replace_file' and hashlib.sha256(files[key].read_bytes()).hexdigest() != op['base_sha256']:
                    raise ValueError(f'{ident}: {path}: unexpected input')
                files[key] = folder / 'files' / path
    if Counter(f for f, _ in files) != {'gbuffer_pass': 9058, 'terrain_gbuffer_pass': 60}:
        raise ValueError('unexpected installed G-buffer coverage')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('folders', type=Path, nargs=len(LAYERS), help=', '.join(LAYERS))
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    digest = hashlib.sha256()
    changed = 0
    with tempfile.TemporaryDirectory() as tmp:
        masks, files = stock_programs(args.stock, Path(tmp))
        overlay(files, args.folders)
        operations = [{'op': 'config_set', 'path': 'shaders/masks', 'values': masks}]
        for (family, key), file in sorted(files.items()):
            path = ROOT + FAMILIES[family] + '.ps/' + key
            base = file.read_bytes()
            dx = base[dxbc_at(base):]
            try:
                result = alternative(dx)
            except ValueError as exc:
                parser.error(f'{file}: {exc}')
            changed += result[4:] != dx
            operations.append({'op': 'add_file', 'path': path})
            digest.update(result)
            target = args.out / 'files' / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(result)
    if changed != 7230:
        parser.error(f'unexpected number of varying normals, {changed}')
    pack = {
        'format_version': 1, 'id': 'specular-aa', 'version': '4', 'target_build': '0.26g',
        'description': 'Live specular AA on G-buffer materials and terrain built by srp-026g/shaders/specular_aa_pack.py. '
                       'SHA-256 of all 9118 resources in path order ' + digest.hexdigest(),
        'base_db_sha256': STOCK_DB, 'requires': LAYERS, 'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
