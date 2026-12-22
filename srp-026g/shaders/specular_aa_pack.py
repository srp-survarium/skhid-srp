#!/usr/bin/env python3
"""Alternative G-buffer families for specular antialiasing (#4288).

    specular_aa_pack.py <stock resources.db> <folders in LAYERS order> <out>

Take the installed programs, including ported vertex blends and weapon
decals. The option picks a family at effect compile time. The ordinary
families, their masks and their instructions stay untouched.
"""
import argparse
from collections import Counter
import functools
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from post_blend_pack import HERE, STOCK_DB, dxbc_at, listed_pack

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
sys.path.insert(0, str(HERE.parent / 'scripts/research-mode'))
from shaders import OUTPUT, Program, dest, float_bits, ins, scalar, swizzled, value, vector  # noqa: E402
import bcw  # noqa: E402

ROOT = 'shaders/sm_4_0/'
FAMILIES = {'gbuffer_pass': 'gbuffer_spec_aa', 'terrain_gbuffer_pass': 'terrain_gbuffer_spec_aa'}
LAYERS = [
    'v021d-material-visibility', 'v021d-vertex-blend', 'v021d-vertex-blend-normal-off',
    'v021d-vertex-blend-normal-on', 'v021d-vertex-alpha', 'v021d-vertex-alpha-parallax',
    'v021d-vertex-blend-consider-off', 'v021d-vertex-blend-parallax', 'london-v042', 'weapon-decal-uv',
]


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


@functools.cache
def alternative(dx):
    # The game skips each blob's source include records. New families
    # carry zero records and retain all three original reflection tables.
    p = Program(bytes(4) + dx)
    ops = p.ops
    if ops[-1] != ins(62) or sum(op[0] & 2047 == 62 for op in ops) != 1:
        raise ValueError('expected one return at the end of the material')
    i = write_index(ops, 0, 3)
    j = write_index(ops, 2, 2)
    if ops[i] == ins(54, dest(0, 15, OUTPUT), vector(.5, .5, 0, 0)):
        return bytes(4) + dx  # a constant normal, both derivatives zero
    if (ops[i][0] & 2047 != 0 or ops[i][1:3] != dest(0, 3, OUTPUT)
            or ops[i][5:] != vector(.5, .5, 0, 0) or ops[j][0] & 2047 not in (54, 56)
            or ops[j][1:3] != dest(2, 2, OUTPUT)):
        raise ValueError('unexpected Lambert or material output')
    n, work = p.temp(), p.temp()
    ops[i][1:3] = dest(n, 3)
    ops[j][1:3] = dest(work, 2)
    ops[-1:-1] = [ins(54, dest(0, 3, OUTPUT), swizzled(n, 'xyxx')), *filter_ops(n, work)]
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
            if path.startswith(ROOT + 'gbuffer_pass.ps/'):
                key = ('gbuffer_pass', path.split('/')[-1])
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
        'format_version': 1, 'id': 'specular-aa', 'version': '1', 'target_build': '0.26g',
        'description': 'Optional filtered G-buffer families built by srp-026g/shaders/specular_aa_pack.py. '
                       'SHA-256 of all 9118 resources in path order ' + digest.hexdigest(),
        'base_db_sha256': STOCK_DB, 'requires': LAYERS, 'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
