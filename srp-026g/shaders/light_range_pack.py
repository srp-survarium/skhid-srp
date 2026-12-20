#!/usr/bin/env python3
"""Fade radial light attenuation to zero at the light range.

    light_range_pack.py <stock resources.db> <three-maps-021-lighting> <light-skip> <out>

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
from pathlib import Path
import subprocess
import sys
import tempfile

from post_blend_pack import HERE, LIGHTING, STOCK_DB, listed_pack

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import Program, dest, float_bits, ins, scalar, value  # noqa: E402

FAMILIES = {'point': 16, 'spot': 16, 'obb': 8, 'plane_spot': 8, 'capsule': 1}
SKIP = 'light-skip'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def change(base, shape):
    """The base x = 1 - min(d² / R², 1) is nonnegative. Replace
    pow(max(x, .001), p) by x != 0 ? pow(x, p) : 0. Branch before
    log2 so even a zero power never multiplies a negative infinity.
    """
    program = Program(base)
    code = program.ops
    found = 0
    for i in reversed(range(2, len(code) - 3)):
        if code[i][0] != 0x07000034:
            continue
        for lane in (1, 2, 3):
            dst, src = dest(0, 1 << lane), scalar(0, lane)
            floor = ins(52, dst, src, value(float_bits(.001)))
            if code[i] != floor:
                continue
            one = value(float_bits(1.))
            # min r0.c, ratio, 1; add r0.c, -r0.c, 1
            previous = ins(0, dst, [src[0] | 0x80000000, 0x41, 0], one)
            power = [0x0020803a, 2, 0]  # cb2[0].w (light_attenuation_power)
            body = [ins(47, dst, src), ins(56, dst, src, power), ins(25, dst, src)]
            if (code[i - 2][:3] != [0x07000033, *dst] or code[i - 2][-2:] != one
                    or code[i - 1] != previous or code[i + 1:i + 4] != body):
                raise ValueError('unexpected attenuation expression')
            # At the boundary the subtraction has already left +0 in r0.c.
            code[i:i + 4] = [ins(0x4001f, src), *body, ins(21)]  # if_nz / endif
            found += 1
            break
    if found != (19 if shape in ('point', 'spot') else 1):
        raise ValueError(f'found {found} radial attenuation sites')
    return program.finish()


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
    if installed or counts != FAMILIES or sources != {LIGHTING: 8, SKIP: 32, 'stock': 9} or len(outputs) != 49:
        parser.error(f'unexpected lighting coverage {counts} {sources}, {len(outputs)} changed')
    pack = {
        'format_version': 1, 'id': 'light-range', 'version': '1', 'target_build': '0.26g',
        'description': 'Fade radial light attenuation to zero at the light range. Built by srp-026g/shaders/light_range_pack.py. '
                       'SHA-256 of all 49 resources in path order ' + sha(b''.join(outputs.values())),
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
