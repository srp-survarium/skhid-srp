#!/usr/bin/env python3
"""Local lights use the radiance and reciprocal squared range supplied by patch 434.

    light_products_pack.py <stock resources.db> <three-maps-021-lighting> <light-skip> <out>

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
from shaders import OUTPUT, Program, dest, ins, scalar, store, string, uint  # noqa: E402

FAMILIES = {'point': 16, 'spot': 16, 'obb': 8, 'plane_spot': 8, 'capsule': 1}
SKIP = 'light-skip'


def sha(data):
    return hashlib.sha256(data).hexdigest()


# cb0[0].xyz is light_color * light_intensity. W is the reciprocal
# of the square of the *bound* range, after the cone correction.
HOST = b'srp_light_energy'
MUL, RET = 56, 62
RANGE = [0x20800a, 2, 1]
ENERGY = [0x208246, 0, 0]
INVERSE = [0x20803a, 0, 0]


def energy_host(p):
    """Replace the two active fields of the first row by one active float4.

    Keep all other reflection offsets and buffer sizes. Skipping the first
    descriptor leaves its bytes outside the field list. The second can use
    screen_res's float4 type without changing any shared type descriptor.
    """
    r = p.chunks[b'RDEF']
    globals_at = uint(r, 4)
    if string(r, uint(r, globals_at)) != '$Globals':
        raise ValueError('expected globals first')
    fields, first = uint(r, globals_at+4), uint(r, globals_at+8)

    def field(at):
        name, start, size, flags, kind, default = struct.unpack_from('<6I', r, at)
        return (string(r, name), start, size, flags, struct.unpack_from('<4H', r, kind), default)

    if (field(first) != ('light_color', 0, 12, 2, (1, 3, 1, 3), 0)
            or field(first+24) != ('light_intensity', 12, 4, 2, (0, 3, 1, 1), 0)):
        raise ValueError('unexpected light inputs')
    vector, = (uint(r, at+16)
               for buffer in range(globals_at, globals_at+24*uint(r, 0), 24)
               for at in (uint(r, buffer+8)+24*j for j in range(uint(r, buffer+4)))
               if field(at)[0] == 'screen_res')
    if struct.unpack_from('<4H', r, vector) != (1, 3, 1, 4):
        raise ValueError('expected float4 screen_res')
    store(r, globals_at+4, fields-1)
    store(r, globals_at+8, first+24)
    struct.pack_into('<6I', r, first+24, len(r), 0, 16, 2, vector, 0)
    r.extend(HOST + b'\0')
    r.extend(bytes(-len(r) % 4))


def change(base, shape):
    p = Program(base)
    energy_host(p)
    ops = p.ops
    erase = set()
    ranges = colors = 0
    for i, op in enumerate(ops):
        if op[0] != 0x09000038:  # mul with two constant inputs
            continue
        if op[3:] == RANGE + RANGE:
            # r = range * range, distance_squared / r. The divide is
            # scalar. Keep its exact numerator and destination.
            lane, = (c for c in range(4) if op[1:3] == dest(op[2], 1 << c))
            div = ops[i+1]
            if div[0] != 0x0700000e or div[5:] != scalar(op[2], lane):
                raise ValueError('unexpected attenuation')
            ops[i+1] = ins(MUL, div[1:5], INVERSE)
            erase.add(i)
            ranges += 1
        elif op[3:6] == [0x208ff6, 0, 0]:
            # Both BRDF outputs multiply by this product. In one of
            # the earlier profiles it occupies yzw, leaving x live.
            mask, source = {0x208246: (7, 0x100246), 0x208906: (14, 0x100796)}[op[6]]
            if op[1:3] != dest(op[2], mask) or op[7:] != [0, 0]:
                raise ValueError('unexpected color multiply')
            targets = []
            for j in range(i+1, len(ops)):
                use = ops[j]
                if use[0] & 2047 == RET:
                    break
                if use[0] == 0x07000038 and use[5:] == [source, op[2]]:
                    if use[1:3] != dest(len(targets), 7, OUTPUT):
                        raise ValueError('unexpected radiance consumer')
                    targets.append(j)
            if len(targets) != 2:
                raise ValueError('expected diffuse and specular')
            for j in targets:
                ops[j] = ins(MUL, ops[j][1:5], ENERGY)
            erase.add(i)
            colors += 1
    expected = 19 if shape in ('point', 'spot') else 1
    if ranges != expected or colors != expected:
        raise ValueError(f'{ranges} range and {colors} color products, expected {expected} each')
    p.ops = [op for i, op in enumerate(ops) if i not in erase]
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
    if installed or counts != FAMILIES or sources != {LIGHTING: 8, SKIP: 32, 'stock': 9} or len(outputs) != 49:
        parser.error(f'unexpected lighting coverage {counts} {sources}, {len(outputs)} changed')
    pack = {
        'format_version': 1, 'id': 'light-products', 'version': '1', 'target_build': '0.26g',
        'description': 'Local lights use the radiance and reciprocal squared range supplied by patch 434. Built by srp-026g/shaders/light_products_pack.py. '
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
