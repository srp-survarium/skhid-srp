#!/usr/bin/env python3
"""Avoid normalizing Lambert normals inside the encoding disc (#4275).

    normal_decode_pack.py <stock resources.db> <pack folders in LAYERS order> <out>

Match the whole five-instruction normalize/clamp after the unpack, also
in the adapted map profiles. The shorter unclamped decodes and the SSDO
program that folds normalization into later products are left alone.
"""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from post_blend_pack import HERE, LIGHTING, STOCK_DB, listed_pack

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import Program, dest, float_bits, ins, scalar, swizzled, value, vector  # noqa: E402

ROOT = 'shaders/sm_4_0/'
LAYERS = [LIGHTING, 'london-probes', 'composition-v044a', 'v011e-radar-composition',
          'sun-shadow', 'light-skip']
STOCK = {
    'ambient_light': 24, 'capsule_light_accumulator': 1, 'composition': 64,
    'environment_probe_lighting': 32, 'obb_light_accumulator': 8,
    'plane_spot_light_accumulator': 8, 'point_light_accumulator': 16,
    'probe_brdf': 2, 'sky_ambient_occlusion': 1, 'spot_light_accumulator': 16,
    'ssao_downsample_depth_and_normals': 1, 'ssao_hemisphere_optimized': 1,
    'ssao_hemisphere_stable_radius': 1, 'ssr_mask': 1, 'ssr_mirror_reflection': 1,
    'subsurface_scattering': 34, 'sun_shadow': 32, 'wet_surface': 1,
}
CHANGED = {**STOCK, 'ambient_light': 16, 'composition_v011w': 48, 'composition_v044a': 64,
           'environment_probe_tier_falloff_light': 8, 'environment_probe_tier_light': 8}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def guarded(ops):
    """For f = dot(e,e), |n|² = f * abs(1-f/4) + (f/2-1)² = 1 for f <= 4.
    A half-float pair rounded outside the disc, or a cleared (0,0), still
    needs the original correction. n.z = f/2-1 is ready in the raw vector.
    Use the original length scratch to select the path. The correction's
    multiply gives both the output mask and the permutation of the raw xyz.
    The test is 1 >= z with the correction where it fails, so a NaN normal
    (a NaN fails every comparison) keeps the original path too, whose clamps
    turn it into -1s, as the stock programs draw it.
    """
    dot, rsq, mul, lo, hi = ops
    raw = dot[4]
    xyz = swizzled(raw, 'xyzx')
    scratch = dot[1:3]
    dst = mul[1:3]
    mask = (dst[0] >> 4) & 15
    components = [i for i in range(4) if mask & 1 << i]
    if len(components) != 3 or dst != dest(dst[1], mask):
        raise ValueError('unexpected normal destination')
    bit = (scratch[0] >> 4) & 15
    if bit not in (1, 2, 4, 8) or scratch != dest(scratch[1], bit) or (scratch[1] == raw and bit != 8):
        raise ValueError('unexpected length scratch')
    channel = bit.bit_length() - 1
    length = scalar(scratch[1], channel)
    src = mul[5:7]
    factor = swizzled(scratch[1], 'xyzw'[channel] * 4)
    if (dot != ins(16, scratch, xyz, xyz) or rsq != ins(68, scratch, length) or
            mul != ins(56, dst, factor, src) or src[1] != raw or
            src[0] & ~0xff0 != 0x100006 or
            [(src[0] >> (4 + 2*i)) & 3 for i in components] != [0, 1, 2]):
        raise ValueError('unexpected normal calculation')
    for op, opcode, sign in ((lo, 52, -1), (hi, 51, 1)):
        limit = vector(*(sign if i in components else 0 for i in range(4)))
        arg = op[3:5]
        if (op != ins(opcode, dst, arg, limit) or arg[1] != dst[1] or arg[0] & ~0xff0 != 0x100006
                or any((arg[0] >> (4 + 2*i)) & 3 != i for i in components)):
            raise ValueError('unexpected clamp')
    result = [ins(29, scratch, value(float_bits(1.)), scalar(raw, 2)), ins(0x1f, length), *ops]
    if dst != dest(raw, 7):
        result.extend((ins(18), ins(54, dst, src)))
    return result + [ins(21)]


def change(data):
    program = Program(data)
    ops = program.ops
    kinds = [op[0] & 2047 for op in ops]
    sites = 0
    for i in reversed(range(2, len(ops) - 7)):
        if kinds[i-2:i+1] != [15, 50, 75] or kinds[i+3:i+8] != [16, 68, 56, 52, 51]:
            continue
        if sorted(kinds[i+1:i+3]) != [54, 56]:
            raise ValueError('unexpected Lambert unpack')
        mad, root = ops[i-1:i+1]
        z = ops[i+1] if kinds[i+1] == 54 else ops[i+2]
        if (float_bits(.25) not in mad or float_bits(.5) not in mad or float_bits(1.) not in mad
                or root[4] != 0x81 or z[1:3] != dest(ops[i+3][4], 4) or z[4] != 0x41):
            raise ValueError('unexpected Lambert coefficients')
        ops[i+3:i+8] = guarded(ops[i+3:i+8])
        sites += 1
    return (program.finish() if sites else data), sites


def installed(stock, folders):
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    programs = {}
    with tempfile.TemporaryDirectory() as tmp:
        for name, count in STOCK.items():
            prefix = ROOT + name + '.ps/'
            subprocess.run([dbgrab, stock, 'get', prefix, tmp], check=True, stdout=subprocess.DEVNULL)
            files = sorted(Path(tmp).glob(prefix.replace('/', '__') + '*'))
            if len(files) != count:
                raise ValueError(f'{name}: expected {count} stock programs, got {len(files)}')
            for path in files:
                programs[prefix + path.name.split('__', 3)[-1]] = path.read_bytes()
    # light-skip supplies all of the point-light-faces keys already.
    prefixes = tuple(ROOT + name + '.ps/' for name in CHANGED)
    for folder, ident in zip(folders, LAYERS, strict=True):
        for op in listed_pack(folder, ident)['operations']:
            path = op.get('path', '')
            if path.startswith(prefixes):
                if op['op'] not in ('add_file', 'replace_file'):
                    raise ValueError(f'{path}: unexpected layer operation')
                programs[path] = (folder / 'files' / path).read_bytes()
    return programs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('folders', type=Path, nargs=len(LAYERS), help=', '.join(LAYERS))
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    outputs, operations, total, counts = {}, [], 0, Counter()
    for path, base in sorted(installed(args.stock, args.folders).items()):
        try:
            result, sites = change(base)
        except ValueError as exc:
            parser.error(f'{path}: {exc}')
        if sites:
            counts[path.split('/')[2].removesuffix('.ps')] += 1
            total += sites
            outputs[path] = result
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    if counts != CHANGED or total != 1050:
        parser.error(f'unexpected normal decode coverage, {counts}, {total} sites')
    pack = {
        'format_version': 1, 'id': 'normal-decode', 'version': '2', 'target_build': '0.26g',
        'description': 'Keep the Lambert normal inside its encoding disc. Built by '
                       'srp-026g/shaders/normal_decode_pack.py. SHA-256 of all 364 resources '
                       'in path order ' + sha(b''.join(outputs.values())),
        'base_db_sha256': STOCK_DB, 'requires': LAYERS, 'operations': operations,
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
