#!/usr/bin/env python3
"""Drop the extra Fresnel term in forward_lighting.ps opacity (#4323).

    forward_alpha_pack.py <v021d-forward-fog folder> <forward-shadow folder> <out>

The 840 programs with a varying term all come from the fog adapter, 420 of
them as forward-shadow changes them over it (installed before this pack).
In the remaining 60 (vertex input 12) the compiler already folded it.
"""
import argparse
from functools import lru_cache
import hashlib
import json
from pathlib import Path
import sys

from light_skip_proof import decode, run
from post_blend_pack import HERE, STOCK_DB, listed_pack

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import INPUT, Program, dest, float_bits, ins, scalar, value  # noqa: E402

FOG = 'v021d-forward-fog'
SHADOW = 'forward-shadow'
PREFIX = 'shaders/sm_4_0/forward_lighting.ps/'


def sha(data):
    return hashlib.sha256(data).hexdigest()


@lru_cache(maxsize=32)
def check_reads(available, tail):
    """Run the suffix with every component written by the removed block
    undefined. A use on any soft-edge or fog path before its next write
    would read a missing component in the symbolic interpreter.
    """
    initial = [ins(54, dest(reg, mask), [0x101e46, reg])  # mov from a symbolic input
               for reg, mask in enumerate(available) if mask]
    words = [0, 0] + [word for op in initial for word in op] + list(tail)
    try:
        paths = run(decode(words))
    except KeyError as exc:
        raise ValueError(f'live value in the Fresnel block: {exc}') from exc
    if len(paths) != 19 or any(len(outputs) != 4 for _, outputs in paths):
        raise ValueError('unexpected fog paths or outputs')


def change(base):
    program = Program(base)
    code = program.ops
    # mad_sat opacity, -fresnel, 1e-6, alpha. Other occurrences of
    # 1e-6 guard the actual lighting and must stay.
    i, = [n for n, op in enumerate(code)
          if op[0] == 0x0a002032 and op[6:8] == value(float_bits(1.e-6))]
    alpha = code[i][8:]
    if alpha != value(float_bits(1.0)) and alpha != scalar(alpha[1], 3, INPUT):
        raise ValueError('expected constant or vertex alpha')
    end = i
    if [op[0] & 2047 for op in code[i-4:i]] == [56, 72, 0, 56]:
        end -= 4  # leave depth lookup and soft edge in place

    # View direction, light direction, half vector and Schlick's fifth
    # power. Some programs also form 1 - F0 here, others have it already.
    block = [16, 75, 52, 14, 0, 16, 68, 50, 16, 68, 56, 16, 52, 0, 56, 56, 56, 50]
    if code[end - 5][0] & 2047 == 0 and code[end - 6][0] & 2047 == 0:
        block.insert(13, 0)
    start = end - len(block)
    if [op[0] & 2047 for op in code[start:end]] != block:
        raise ValueError('unexpected Fresnel expression')
    available = [15] * next(op[1] for op in code if op[0] == 0x02000068)
    for op in code[start:end]:
        mask = op[1] >> 4 & 15
        if not mask or op[1:3] != dest(op[2], mask):
            raise ValueError('unexpected write in the Fresnel block')
        available[op[2]] &= ~mask
    code[i] = ins(0x2036, code[i][1:3], alpha)  # mov_sat opacity, alpha
    check_reads(tuple(available), tuple(word for op in code[end:] for word in op))
    del code[start:end]
    return program.finish()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('fog', type=Path)
    parser.add_argument('shadow', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    fog = listed_pack(args.fog, FOG)
    paths = sorted(op['path'] for op in fog['operations']
                   if op['op'] == 'replace_file' and op['path'].startswith(PREFIX))
    if len(set(paths)) != 840 or len(paths) != 840:
        parser.error('unexpected forward-lighting coverage')
    shadow = {}
    for op in listed_pack(args.shadow, SHADOW)['operations']:
        if op['path'] not in paths:
            continue
        if op['op'] != 'replace_file' or sha((args.fog / 'files' / op['path']).read_bytes()) != op['base_sha256']:
            parser.error(f'{op["path"]}: {SHADOW} is not over {FOG}')
        shadow[op['path']] = args.shadow / 'files' / op['path']
    if len(shadow) != 420:
        parser.error(f'unexpected {SHADOW} coverage')
    operations, outputs = [], {}
    for path in paths:
        base = shadow.get(path, args.fog / 'files' / path).read_bytes()
        try:
            outputs[path] = change(base)
        except ValueError as exc:
            parser.error(f'{path}: {exc}')
        operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    pack = {
        'format_version': 1, 'id': 'forward-alpha', 'version': '2', 'target_build': '0.26g',
        'description': 'Forward opacity without the extra 1e-6 Fresnel term. Built by '
                       'srp-026g/shaders/forward_alpha_pack.py. SHA-256 of all 840 resources in path order '
                       + sha(b''.join(outputs.values())),
        'base_db_sha256': STOCK_DB, 'requires': [FOG, SHADOW], 'operations': operations,
    }
    for path, data in outputs.items():
        dest_path = args.out / 'files' / path
        dest_path.parent.mkdir(parents=True, exist_ok=True)
        dest_path.write_bytes(data)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {sha(manifest.read_bytes())}')


if __name__ == '__main__':
    main()
