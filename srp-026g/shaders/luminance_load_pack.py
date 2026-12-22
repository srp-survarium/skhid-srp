#!/usr/bin/env python3
"""Read the 1x1 luminance once before selecting a post curve.

    luminance_load_pack.py <three-maps-021-lighting> <post-blend> <out>

The 0.26g renderer creates target 60 as a single RGBA32F texel at
0x163AD7..0x163AE8. A load at (0,0,0) gives the same value as the filtered
sample at its centre. No profile, curve or constant changes.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import sys

from post_blend_pack import FAMILY, HERE, LIGHTING, STOCK_DB, listed_pack

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import Program, dest, ins, resources, scalar, store, vector  # noqa: E402

POST = 'post-blend'
ELSE, ENDIF, EQ, IF_NZ, LOAD, SAMPLE = 18, 21, 24, 31 | (1 << 18), 45, 69


def sha(blob):
    return hashlib.sha256(blob).hexdigest()


def move_load(resource):
    p = Program(resource)
    slots = {name: index for name, _, _, index, _ in resources(p.chunks[b'RDEF'])}
    texture = [0x107e46, slots['t_frame_luminance']]
    sampler = [0x106000, slots['s_accumulator']]
    result = dest(1, 15)
    tap = ins(SAMPLE, result, vector(0.5, 0.5, 0, 0), texture, sampler)
    sites = [i for i, op in enumerate(p.ops) if op == tap]
    if len(sites) not in (1, 7, 28):
        raise ValueError(f'unexpected number of luminance samples: {len(sites)}')
    at = sites[0]
    if len(sites) > 1:
        # Each arm consumes only r1.x from the sample. In four arms a
        # seven-instruction vignette comes first, writing r1.zw and r0.xyz.
        # Check that all paths to the old samples preserve the moved value.
        at -= 2
        cursor = at
        for arm, start in enumerate(sites):
            if arm < len(sites) - 1:
                eq = p.ops[cursor]
                if (eq != ins(EQ, dest(2, 1), [0x20803a, 1, 18], [0x4001, eq[-1]])
                        or p.ops[cursor + 1] != ins(IF_NZ, scalar(2, 0))):
                    raise ValueError('unexpected marker dispatch')
                cursor += 2
            prefix = [(op[0] & 2047, op[1:3]) for op in p.ops[cursor:start]]
            if prefix and prefix != [(0, dest(1, 12)), (56, dest(1, 12)),
                                     (15, dest(1, 4)), (0, dest(1, 4)), (14, dest(1, 4)),
                                     (56, dest(1, 4)), (56, dest(0, 7))]:
                raise ValueError('unexpected vignette before a luminance sample')
            if p.ops[start + 1][:5] != [0x0a000034, *dest(1, 3), 0x100006, 1]:
                raise ValueError('expected max r1.xy, r1.xxxx after the luminance sample')
            end = next(i for i in range(start + 1, len(p.ops))
                       if p.ops[i][0] & 2047 in (ELSE, ENDIF, 31, 62))
            if arm < len(sites) - 1 and p.ops[end] != ins(ELSE):
                raise ValueError('unexpected control flow in tone block')
            cursor = end + 1
        count = len(sites) - 1
        if p.ops[end:end + count] != [ins(ENDIF)] * count:
            raise ValueError('unexpected end of marker dispatch')
    for i in reversed(sites):
        del p.ops[i]
    p.ops.insert(at, ins(LOAD, result, vector(0, 0, 0, 0), texture))
    # The lighting pack's STAT describes the stock program, before joining
    # the marker blocks. Count the installed instructions and texture reads.
    counts = Counter(op[0] & 2047 for op in p.ops if op[0] & 2047 < 88)
    stats = p.chunks[b'STAT']
    store(stats, 0, counts.total() + p.original_ops - len(p.ops))  # finish applies the delta
    # FXC 9.29 counts sample in TextureNormal, and ld in none of the
    # five texture counters. Keep unrelated compiler statistics intact.
    store(stats, 14 * 4, counts[SAMPLE])
    if len(sites) > 1:
        store(stats, 8 * 4, counts[31])  # ladder and optional vignette
    return p.finish(), len(sites)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('lighting', 'post', 'out'):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    programs = {}
    for folder, pack in [(args.lighting, LIGHTING), (args.post, POST)]:
        listed = listed_pack(folder, pack)
        for op in listed['operations']:
            if op['op'] == 'replace_file' and op['path'].startswith(FAMILY):
                path = op['path']
                if path in programs and sha(programs[path]) != op['base_sha256']:
                    parser.error(f'unexpected base for {path}')
                programs[path] = (folder / 'files' / path).read_bytes()
    made, operations, copies = {}, [], Counter()
    for path, resource in sorted(programs.items()):
        blob, count = move_load(resource)
        made[path] = blob
        copies[count] += 1
        operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(resource)})
    if copies != {1: 2, 7: 6, 28: 4}:
        parser.error(f'unexpected post programs: {copies}')
    pack = {
        'format_version': 1, 'id': 'luminance-load', 'version': '1', 'target_build': '0.26g',
        'description': 'One frame luminance load before the post curve. Built by '
                       'srp-026g/shaders/luminance_load_pack.py. SHA-256 of the twelve blobs in order '
                       + sha(b''.join(made.values())),
        'base_db_sha256': STOCK_DB, 'requires': [LIGHTING, POST], 'operations': operations,
    }
    for path, blob in made.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {sha(manifest.read_bytes())}')


if __name__ == '__main__':
    main()
