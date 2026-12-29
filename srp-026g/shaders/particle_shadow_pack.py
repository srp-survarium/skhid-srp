#!/usr/bin/env python3
"""Steady the sun shadow on lit particles at Shadows High and Ultra.

    particle_shadow_pack.py <forward-effects folder> <lit-subuv folder> <out>

Only the installed programs matter: forward-effects', and lit-subuv's where
it replaces them (its sub-UV blend is under this change, as installed). The extended mask has 17,280 keys.
Some use a different light loop from the native program with the same
material. Locate both rotated discs in each actual sun branch.
"""
import argparse
from collections import Counter
import functools
import hashlib
import json
from pathlib import Path
import sys

from post_blend_pack import HERE, dxbc_at, listed_pack

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import Program, dest, float_bits, ins, store, uint, value, vector  # noqa: E402

PREFIX = 'shaders/sm_4_0/offscreen_particle_lighting.ps/'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def opcode(op):
    return op[0] & 2047


def stable_filter(block, size, count):
    """The projected coordinate and z are in place. Keep the four
    comparisons and their sum in the compiler's registers, with the
    four offsets of the lower-quality filter on the current map.
    """
    codes = [opcode(op) for op in block]
    angle = [56, 29, 26, 55, 50, 56, 25, 56, 26, 0, 77, 77, 54, 54]
    tap = [15, 15, 50, 50, 71]
    if codes != angle + tap + (tap + [0]) * (count - 1) + [56]:
        raise ValueError('unexpected particle disc')
    if block[-1][-2:] != value(float_bits(1.0 / count)):
        raise ValueError('unexpected particle shadow divisor')
    radius = (1.44 if count == 16 else 2.88) / size
    # Keep the last comparison and add. As the projected coordinate
    # dies, fxc sometimes places the final sum in a different register.
    # The first three taps must leave it where the penultimate tap did.
    if block[30][1:3] != block[-8][1:3]:
        raise ValueError('unexpected particle shadow accumulator')
    result = []
    taps = [(18, -1, -1), (23, 1, -1), (29, -1, 1), (len(block) - 3, 1, 1)]
    for index, x, y in taps:
        offset, sample = block[index - 1:index + 1]
        # The original mad puts the scaled disc offset plus the
        # projected xy in two lanes. The sample tells us which two.
        if (offset[0] != 0x0c000032 or sample[0] != 0x0b000047
                or offset[2] != sample[4] or sample[3] not in (0x100046, 0x100086, 0x100596, 0x100ae6)):
            raise ValueError('unexpected particle comparison')
        lo, hi = (sample[3] >> 4) & 3, (sample[3] >> 6) & 3
        if offset[1:3] != dest(sample[4], (1 << lo) | (1 << hi)):
            raise ValueError('unexpected comparison coordinates')
        step = [0.] * 4
        step[lo], step[hi] = x * radius, y * radius
        result += [ins(0, offset[1:3], offset[-2:], vector(*step)), sample]
        if index != 18:
            result.append(block[index + 1])
    result.append(block[-1][:-1] + [float_bits(.25)])
    return result


def change(program, size):
    code = program.ops
    kinds = [opcode(op) for op in code]
    starts = [i for i in range(len(code)) if kinds[i:i + 2] == [77, 77]]
    if not starts:
        return None
    if len(starts) not in (2, 4, 6):
        raise ValueError('unexpected number of particle cascades')
    for n in reversed(range(len(starts))):
        i = starts[n]
        count = 4 if n % 2 else 16
        end = kinds.index(18, i)  # else
        if kinds[i - 11] != 14:
            raise ValueError('missing particle projection')
        code[i - 10:end] = stable_filter(code[i - 10:end], size, count)
        if n % 2:
            continue
        # Before the cascade tests the sun path adds 0.02 * size *
        # jitter to the position. Read the unshifted position instead.
        j = i - 20
        if (kinds[j:j + 5] != [50, 65, 24, 31, 54] or code[j][0] != 0x09000032
                or code[j + 1][3:] != [0x10103a, 8]  # floor(v8.w)
                or not any(float_bits(.02) in op for op in code[j - 28:j])
                or code[j][1:3] != dest(code[j][2], 7) or code[j][-2] != 0x100246):
            raise ValueError('unexpected particle position')
        code[j] = ins(54, code[j][1:3], code[j][-2:])
    if sum(opcode(op) == 71 for op in code) != 9 * (len(starts) // 2):
        raise ValueError('unexpected number of particle shadow reads')
    stats = program.chunks[b'STAT']
    store(stats, 16 * 4, uint(stats, 16 * 4) - 12 * (len(starts) // 2))
    return program.finish()


@functools.cache
def stable(dx, size):
    program = Program(bytes(4) + dx)
    result = change(program, size)
    if result is None:
        return None
    rebuilt = Program(result)
    if any(opcode(op) == 77 for op in rebuilt.ops):
        raise ValueError('remaining angle calculation')
    return result[4:]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('effects', type=Path)
    parser.add_argument('subuv', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    effects = listed_pack(args.effects, 'forward-effects')
    subuv = {}
    for op in listed_pack(args.subuv, 'lit-subuv')['operations']:
        if op['op'] != 'replace_file' or sha((args.effects / 'files' / op['path']).read_bytes()) != op['base_sha256']:
            parser.error(f'{op["path"]}: lit-subuv is not over forward-effects')
        subuv[op['path']] = args.subuv / 'files' / op['path']
    paths = sorted(op['path'] for op in effects['operations'] if op['path'].startswith(PREFIX))
    if len(set(paths)) != 17280 or len(paths) != 17280:
        parser.error('unexpected particle coverage')
    operations, outputs, counts = [], {}, Counter()
    for path in paths:
        key = path[len(PREFIX):]
        if key[4] not in '23':
            continue
        base = subuv.get(path, args.effects / 'files' / path).read_bytes()
        start = dxbc_at(base)
        try:
            new = stable(base[start:], 1024 if key[4] == '2' else 2048)
        except ValueError as exc:
            parser.error(f'{path}: {exc}')
        if new is None:
            continue
        counts[key[4]] += 1
        outputs[path] = base[:start] + new
        operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    if counts != {'2': 270, '3': 270}:
        parser.error(f'unexpected shadow coverage {counts}')
    pack = {
        'format_version': 1, 'id': 'particle-shadow', 'version': '2', 'target_build': '0.26g',
        'description': 'Four fixed sun comparisons in the first two particle cascades. Built by '
                       'srp-026g/shaders/particle_shadow_pack.py. SHA-256 of all 540 resources in path order '
                       + sha(b''.join(outputs.values())),
        'base_db_sha256': effects['base_db_sha256'], 'requires': [effects['id'], 'lit-subuv'], 'operations': operations,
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
