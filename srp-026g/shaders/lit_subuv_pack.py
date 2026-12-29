#!/usr/bin/env python3
"""Blend lit sprite animation frames in 0.26g.

    tools/dev python3 srp-026g/shaders/lit_subuv_pack.py <stock db> <forward-effects> <out>

The active mask includes CONFIG_USE_OLTA. Start with forward-effects' programs,
including the ones absent from stock. Keep their sampling, lighting and fog.
Only the original sample of a frame texture gains a partner. The second UV is
TEXCOORD8.yz plus the distortion already applied to the first UV, if any.
"""
import argparse
from collections import Counter
import functools
import hashlib
import json
from pathlib import Path
import sys

from point_light_pack import listed_pack
from recover import Db, Registry

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'scripts/weapon-decal-uv'))
from shaders import (INPUT, Program, dest, ins, pair, resources, scalar, store,
                     string, swizzled, uint)

FAMILY = 'offscreen_particle_lighting.ps'
PREFIX = 'shaders/sm_4_0/' + FAMILY + '/'
FRAMES = {'t_base', 't_transparency', 't_normal'}
ADD, DDX, DDY, ENDIF, IF_NZ, MAD = 0, 11, 12, 21, 31 | (1 << 18), 50
MOV_SAT, SAMPLE, SAMPLE_D, INPUT_LINEAR = 54 | (1 << 13), 69, 73, 98 | (2 << 11)
FIRST, SECOND = 6, 9


def negative(arg):
    return [arg[0] | 1 << 31, 1 | (1 << 6), *arg[1:]]


def consume_frame(program):
    # The vertex shader already writes TEXCOORD8.xyzw. Set the matching
    # read mask in ISGN and declare only the three components we consume.
    sig = program.chunks[b'ISGN']
    fields = {}
    for i in range(uint(sig, 0)):
        at = 8 + 24*i
        if string(sig, uint(sig, at)) == 'TEXCOORD':
            fields[uint(sig, at+4)] = at
    first, second = fields[3], fields[8]
    if (uint(sig, first+16), sig[first+20], sig[first+21]) != (FIRST, 3, 3):
        raise ValueError('unexpected first UV')
    if (uint(sig, second+16), sig[second+20], sig[second+21]) != (SECOND, 15, 0):
        raise ValueError('unexpected second frame')
    sig[second+21] = 7
    at = next(i for i, op in enumerate(program.ops) if op[0] & 2047 == 101)
    program.ops.insert(at, ins(INPUT_LINEAR, dest(SECOND, 7, INPUT)))
    # An input declaration is counted separately from executable instructions.
    program.original_ops += 1


def material_samples(program):
    bindings = {slot: name for name, _, kind, slot, _ in resources(program.chunks[b'RDEF'])
                if kind == 2 and name in FRAMES}
    found = {}
    for i, op in enumerate(program.ops):
        if op[0] & 2047 != SAMPLE:
            continue
        if len(op) != 9 or op[1:3] != dest(op[2], 15):
            raise ValueError('expected a plain four-channel sample')
        if op[6] in bindings:
            found[i] = bindings[op[6]]
    if sorted(found.values()) != sorted(bindings.values()):
        raise ValueError('expected one lookup per material texture')
    return found


def frame_uv(coords, frame, gradients):
    # One derivative pair outside all new branches. Both atlas cells share
    # the sprite's distortion. The second gradient is explicit so a
    # zero-weight sprite skips the entire second set of texture reads.
    uv = swizzled(SECOND, 'yzyy', INPUT)
    code = [ins(MOV_SAT, dest(frame, 8), scalar(SECOND, 0, INPUT))]
    if coords != pair(FIRST, INPUT):
        if coords not in (pair(coords[1]), swizzled(coords[1], 'zwzz')):
            raise ValueError('unexpected distorted UV')
        code += [ins(ADD, dest(frame, 3), coords, negative(pair(FIRST, INPUT))),
                 ins(ADD, dest(frame, 3), pair(frame), uv)]
        uv = pair(frame)
    code += [ins(DDX, dest(gradients, 3), uv),
             ins(DDY, dest(gradients, 12), swizzled(SECOND, 'yyyz', INPUT)
                 if coords == pair(FIRST, INPUT) else swizzled(frame, 'xxxy'))]
    return uv, code


def blend(sample, uv, frame, gradients, other):
    # Sample the second frame with this lookup's own resource and sampler.
    # This includes the packed WY normal, before reconstructing Z.
    dst = sample[2]
    first = swizzled(dst, 'xyzw')
    second = swizzled(other, 'xyzw')
    return [ins(IF_NZ, scalar(frame, 3)),
            ins(SAMPLE_D, dest(other, 15), uv, sample[5:7], sample[7:9],
                pair(gradients), swizzled(gradients, 'zwzz')),
            ins(ADD, dest(other, 15), second, negative(first)),
            ins(MAD, dest(dst, 15), swizzled(frame, 'wwww'), second, first),
            ins(ENDIF)]


@functools.cache
def animated(code):
    # Include metadata differs between otherwise identical programs.
    # Cache only the DXBC. Supply the empty header Program expects.
    program = Program(bytes(4) + code)
    if program.version != 0x40:
        raise ValueError('expected ps_4_0')
    samples = material_samples(program)
    if not samples:
        return None  # No material map to animate in this permutation.
    coords = program.ops[min(samples)][3:5]
    if any(program.ops[i][3:5] != coords for i in samples):
        raise ValueError('material samples disagree on UV')
    frame, gradients, other = (program.temp() for _ in range(3))
    uv, setup = frame_uv(coords, frame, gradients)
    for i in reversed(samples):
        program.ops[i+1:i+1] = blend(program.ops[i], uv, frame, gradients, other)
    at = min(samples)
    program.ops[at:at] = setup
    consume_frame(program)
    # Program.finish counts instructions and temporaries. Also account for
    # the extra input, two derivatives and possible UV offset, then each
    # conditional, SampleGrad and lerp. The original bindings stay intact.
    stats = program.chunks[b'STAT']
    count = len(samples)
    for field, extra in ((3, 1), (4, len(setup)-1 + 2*count), (7, count),
                         (8, count), (18, count), (19, 1)):
        store(stats, 4*field, uint(stats, 4*field) + extra)
    result = program.finish()
    check = Program(result)
    if len([op for op in check.ops if op[0] & 2047 == SAMPLE_D]) != count:
        raise ValueError('unexpected gradient lookups')
    return result[4:]


def keys(db, pack):
    mask = list(db.masks[FAMILY])
    paths = {}
    for op in pack['operations']:
        if op['op'] == 'config_append' and op['path'] == 'shaders/masks' and op['array_path'] == FAMILY:
            mask.extend(op['values'])
        if op['path'].startswith(PREFIX):
            paths[op['path'][len(PREFIX):]] = op['path']
    registry = Registry({FAMILY: list(paths)}, {FAMILY: mask})
    if registry.order != db.registry.order or len(paths) != 17280:
        raise ValueError('unexpected forward effects mask')
    for key in sorted(paths):
        options = dict(registry.defines(FAMILY, key))
        if options['CONFIG_USE_SUBUV'] == '1':
            if options['CONFIG_VERTEX_INPUT_TYPE'] != '8':
                raise ValueError('sub-UV on a non-sprite')
            yield paths[key]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('db', type=Path)
    parser.add_argument('effects', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    effects = listed_pack(args.effects, 'forward-effects')
    operations, files, kinds = [], {}, Counter()
    for path in keys(Db(args.db), effects):
        data = (args.effects / 'files' / path).read_bytes()
        start = 4 + 264*uint(data, 0)
        new = animated(data[start:])
        if new is None:
            kinds['without material textures'] += 1
            continue
        kinds['animated'] += 1
        files[path] = data[:start] + new
        operations.append({'op': 'replace_file', 'path': path, 'base_sha256': hashlib.sha256(data).hexdigest()})
    if kinds != {'animated': 1088, 'without material textures': 64}:
        raise ValueError(f'unexpected coverage {kinds}')
    print(kinds, animated.cache_info())
    digest = hashlib.sha256(b''.join(files.values())).hexdigest()
    pack = {
        'format_version': 1, 'id': 'lit-subuv', 'version': '2', 'target_build': '0.26g',
        'description': 'Blend the two atlas frames of animated lit particles. '
                       'Built by srp-026g/shaders/lit_subuv_pack.py. SHA-256 ' + digest,
        # @2: vostok-port layers a replace only over a pack it requires.
        'base_db_sha256': effects['base_db_sha256'], 'requires': ['forward-effects'], 'operations': operations,
    }
    args.out.mkdir(parents=True)
    for path, data in files.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    (args.out / 'pack.json').write_text(json.dumps(pack, indent=2) + '\n')


if __name__ == '__main__':
    main()
