#!/usr/bin/env python3
"""Evaluate the stock exposure on the 1x1 luminance writers.

    exposure_pack.py <stock db> <three-maps-021-lighting> <post-blend> <out>

The 0.11 weather bloom reads all three luminance channels. Only alpha is
free. The stock and 0.21 tone curves use the same exposure and different
curve coefficients. Move the former and keep the latter. The six other
exposure profiles (different clamp and power) keep their own arithmetic.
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

from post_blend_pack import FAMILY, HERE, LIGHTING, STOCK_DB, compiled, listed_pack

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import (OUTPUT, Program, dest, float_bits, ins, resources, scalar,  # noqa: E402
                     store, swizzled, value, vector)

EYE = 'shaders/sm_4_0/eye_adaptation.ps/' + '_' * 67
COPY = 'shaders/sm_4_0/eye_adaptation_copy.ps/' + '_' * 67
POST = 'post-blend'
KEY = '__3' + '_' * 20 + '10' + '_' * 42
MAX, MOV, MUL, SAMPLE, SAMPLE_L, RET, TEMPS = 52, 54, 56, 69, 72, 62, 104
WHITE = ins(MOV, dest(0, 8, OUTPUT), value(float_bits(1)))
USE = ins(MUL, dest(0, 7), swizzled(0, 'xyzx'), swizzled(0, 'wwww'))


def sha(blob):
    return hashlib.sha256(blob).hexdigest()


def finish(p):
    # The joined input programs still report the much shorter stock STAT.
    # Count the actual executable instructions before Program.finish applies
    # its delta. Leave the unrelated debug fields of the input alone.
    code = Counter(op[0] & 2047 for op in p.ops if op[0] & 2047 < 88)
    stats = p.chunks[b'STAT']
    store(stats, 0, code.total() + p.original_ops - len(p.ops))
    store(stats, 16, sum(code[x] for x in (0, 14, 15, 16, 24, 25, 47, 49, 50, 51, 52, 56)))
    for field, op in [(8, 31), (14, SAMPLE), (15, SAMPLE_L), (19, MOV), (20, 55)]:
        store(stats, field * 4, code[op])
    return p.finish()


def lookups(p):
    slot, = [slot for name, _, kind, slot, _ in resources(p.chunks[b'RDEF'])
             if (name, kind) == ('t_frame_luminance', 2)]
    sampler, = [slot for name, _, kind, slot, _ in resources(p.chunks[b'RDEF'])
                if (name, kind) == ('s_accumulator', 3)]
    tap = ins(SAMPLE, dest(1, 15), vector(0.5, 0.5, 0, 0), [0x107e46, slot], [0x106000, sampler])
    return [i for i, op in enumerate(p.ops) if op == tap]


def exposure(folder):
    # The bokeh shader has the eleven scalar ops together. Require the exact
    # register allocation used in calc_exposed_color. Its only input is r1.x
    # (luminance clamped to 0.001), its scratch and result r0.w.
    source = Program(bytes(4) + compiled(folder / 'post.dxbc', KEY))
    i, = lookups(source)
    ops = source.ops[i+2:i+13]
    if ([op[0] & 2047 for op in ops] != [0, 47, 50, 56, 14, 0, 14, 52, 47, 56, 25]
            or any(op[1:3] != dest(0, 8) for op in ops)
            or source.ops[i+13] != USE):
        raise ValueError('unexpected compiled exposure')
    return ops


def writer(resource, path, steps):
    p = Program(resource)
    if path == COPY:
        # Either copies the previous result, or draws the metered luminance
        # directly when adaptation is disabled. Calculate alpha in both cases.
        if (sha(resource) != '1a552196c0e6d17eca9583c00e0ca9719c49912bfabc27547e5e1eaaa5954e20'
                or p.ops[-2][0] & 2047 != SAMPLE_L):
            raise ValueError('unexpected copy')
        p.ops.insert(-2, [0x02000000 | TEMPS, 2])
        p.ops[-2][1:3] = dest(0, 15)
    else:
        if sha(resource) != 'fd13f7fe10dba74ae3533434ead5e201474b3cf38877dd1af66b8638d8bd173c':
            raise ValueError('the eye adaptation program changed')
        # Keep the final RGB in r0. This includes all six conditional
        # overwrites of X. The other components stay live across them.
        p.ops.remove(WHITE)
        for op in p.ops:
            if op[0] & 2047 in (MAX, MOV) and op[1:3] in (dest(0, 7, OUTPUT), dest(0, 1, OUTPUT)):
                op[1:3] = dest(0, 7 if op[0] & 2047 == MAX else 1)
    if p.ops[-1] != ins(RET):
        raise ValueError('expected a single final return')
    final = list(steps[-1])
    final[1:3] = dest(0, 8, OUTPUT)
    p.ops[-1:-1] = [ins(MOV, dest(0, 7, OUTPUT), swizzled(0, 'xyzx')),
                    ins(MAX, dest(1, 1), scalar(0, 0), value(float_bits(0.001))),
                    *steps[:-1], final]
    return finish(p)


def reader(resource, steps):
    p = Program(resource)
    sites = lookups(p)
    moved = 0
    for i in reversed(sites):
        # The lighting pack scheduled the three curve instructions inside
        # the exposure. They use r1.y and r1.x only and stay here.
        clamp = p.ops[i+1]
        if (clamp[:6] != [0x0a000034, *dest(1, 3), *swizzled(1, 'xxxx'), 0x4002]
                or clamp[6] != float_bits(0.001)):
            raise ValueError('unexpected input clamp')
        tail = i + 13
        curve = []
        if p.ops[tail] != USE:
            tail += 3
            curve = p.ops[i+9:i+12]
            if p.ops[tail] != USE:
                raise ValueError('unexpected exposure consumer')
        if p.ops[i+2:i+9] + p.ops[i+9+len(curve):tail] != steps:
            # The six reciprocal exposure profiles cap luminance before the
            # divide and use 1/6 instead of 1/5. Keep their entire block.
            continue
        if curve and (curve[0][:5] != [0x07000033, *dest(1, 1), *scalar(1, 1)]
                      or curve[1][:5] != [0x09000032, *dest(1, 1), *scalar(1, 0)]
                      or curve[2][:3] != [0x0700000e, *dest(1, 1)] or curve[2][-2:] != scalar(1, 0)):
            raise ValueError('unexpected curve')
        p.ops[i+2:tail+1] = [*curve, ins(MUL, dest(0, 7), swizzled(0, 'xyzx'), swizzled(1, 'wwww'))]
        moved += 1
    if (len(sites), moved) not in ((1, 1), (7, 1), (28, 22)):
        raise ValueError(f'unexpected post blend, {moved} of {len(sites)} matching exposures')
    return finish(p), moved


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('stock_db', 'lighting', 'post', 'out'):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    inputs = {}
    for folder, pack in [(args.lighting, LIGHTING), (args.post, POST)]:
        listed = listed_pack(folder, pack)
        for op in listed['operations']:
            if op['op'] == 'replace_file' and (op['path'] == EYE or op['path'].startswith(FAMILY)):
                path = op['path']
                if path in inputs and sha(inputs[path]) != op['base_sha256']:
                    parser.error(f'unexpected input for {path}')
                inputs[path] = (folder / 'files' / path).read_bytes()
    if len(inputs) != 13 or EYE not in inputs:
        parser.error('expected the eye pass and all twelve post programs')
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        subprocess.run([dbgrab, args.stock_db, 'get', COPY, tmp], check=True, stdout=subprocess.DEVNULL)
        inputs[COPY] = (tmp / COPY.replace('/', '__')).read_bytes()
        steps = exposure(tmp)
    made, operations, total = {}, [], 0
    for path, resource in sorted(inputs.items()):
        if path in (EYE, COPY):
            blob = writer(resource, path, steps)
        else:
            blob, moved = reader(resource, steps)
            total += moved
        made[path] = blob
        operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(resource)})
    if total != 96:
        parser.error(f'{total} exposure blocks changed, expected 96')
    pack = {
        'format_version': 1, 'id': 'exposure', 'version': '1', 'target_build': '0.26g',
        'description': 'Evaluate stock exposure on the 1x1 eye pass. Built by srp-026g/shaders/exposure_pack.py. '
                       'SHA-256 of the fourteen blobs in order ' + sha(b''.join(made.values())),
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
