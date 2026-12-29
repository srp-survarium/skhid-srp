#!/usr/bin/env python3
"""Share each identical weather body in the installed 0.26g forward fog and local lights.

    weather_share_pack.py <pack folders in PACKS order> <out>

All inputs are pack folders. The input order is the order in release/content.tsv:
the programs as every pack before this one that changes them leaves them.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import struct
import sys

from post_blend_pack import HERE, LIGHTING, STOCK_DB, dxbc_at, listed_pack

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import Program, store  # noqa: E402

PACKS = (LIGHTING, 'v021d-forward-fog', 'forward-shadow', 'forward-alpha', 'forward-effects', 'point-light-faces',
         'light-skip', 'light-direction', 'light-range', 'shadow-steps', 'light-products', 'normal-decode')
FOG = {'forward_base.ps', 'forward_lighting.ps', 'forward_probe_lighting.ps'}
LIGHTS = {'point_light_accumulator.ps', 'spot_light_accumulator.ps'}
ELSE, END, RET = (0x01000012,), (0x01000015,), (0x0100003e,)
IF_NZ, IF_Z = 0x0304001f, 0x0300001f


def links(ops):
    """Match the ladder and the if statements inside individual bodies separately."""
    stack, blocks = [], {}
    for i, op in enumerate(ops):
        if op[0] & 2047 == 31:
            stack.append((i, None))
        elif op == ELSE:
            start, other = stack.pop()
            if other is not None:
                raise ValueError('duplicate else')
            stack.append((start, i))
        elif op == END:
            start, other = stack.pop()
            blocks[start] = other, i
    if stack:
        raise ValueError('unmatched if')
    return blocks


def literal(bits):
    return struct.unpack('<f', struct.pack('<I', bits))[0]


def selection(profiles, branch):
    """Keep the original first choice cheap. Split the other 17 sorted
    profiles at their median. A leaf still tests exact equality.
    """
    def tree(rows):
        if len(rows) == 1:
            eq, colour = rows[0]
            return [eq, branch, colour, END] if colour else [eq]
        mid = len(rows) // 2
        lt = (0x08000031, *rows[mid][0][1:])
        return [lt, branch, *tree(rows[:mid]), ELSE, *tree(rows[mid:]), END]

    eq, colour = profiles[0]
    rest = tree(sorted(profiles[1:], key=lambda row: literal(row[0][-1])))
    first = [eq, branch, colour, ELSE] if colour else [eq, (IF_Z, *branch[1:])]
    # All markers are below -32000. An ordinary scene takes the short
    # path and leaves zero in the same lane as the original failed tests.
    cutoff, = struct.unpack('<I', struct.pack('<f', -32000.0))
    return [(0x08000031, *eq[1:-1], cutoff), branch, *first, *rest, END, END]


def verify(rows, profiles, branch):
    """Interpret just the emitted selector. Test every comparison boundary,
    every open interval between boundaries, both exterior intervals and NaN.
    Only the tested lane and (on a hit) the original colour may be written.
    """
    blocks = links(rows)
    expected = {literal(eq[-1]): colour for eq, colour in profiles}
    tests = profiles[0][0][1:-1]
    limits = sorted({literal(op[-1]) for op in rows if op[0] in (0x08000018, 0x08000031)})
    if len(expected) != 18 or limits != sorted([*expected, -32000.0]):
        raise ValueError('unexpected selector thresholds')
    markers = limits + [(a + b)/2 for a, b in zip(limits, limits[1:])]
    markers.extend([float('-inf'), float('inf'), float('nan')])
    exits = {other: end + 1 for other, end in blocks.values() if other is not None}
    for marker in markers:
        value = colour = None
        i = 0
        while i < len(rows):
            op = rows[i]
            if op[0] in (0x08000018, 0x08000031) and op[1:-1] == tests:
                ref = literal(op[-1])
                value = marker == ref if op[0] == 0x08000018 else marker < ref
            elif op in (branch, (IF_Z, *branch[1:])) and value is not None:
                if value != (op[0] == IF_NZ):
                    other, end = blocks[i]
                    i = (other if other is not None else end) + 1
                    continue
            elif op == ELSE:
                i = exits[i]
                continue
            elif op in expected.values():
                colour = op
                value = bool(colour[-1])
            elif op != END:
                raise ValueError('unrecognized selection instruction')
            i += 1
        if value != (marker in expected) or colour != expected.get(marker):
            raise ValueError(f'wrong profile for marker {marker}')


def compact(ops, fog):
    starts = [i for i, op in enumerate(ops) if len(op) == 8 and op[0] == 0x08000018
              and op[3] == 0x0020803a and op[5:7] == (18, 0x4001)
              and float('-inf') < literal(op[-1]) < -32000]
    if not starts:
        return None
    tests = {ops[i] for i in starts}
    if len(starts) != 18 or len(tests) != 18 or len({t[:-1] for t in tests}) != 1:
        raise ValueError('expected 18 different marker comparisons')
    test = ops[starts[0]]
    scratch = test[2]
    if test[1] != (0x00100082 if fog else 0x00100012):
        raise ValueError('unexpected marker destination')
    branch = (IF_NZ, 0x0010003a if fog else 0x0010000a, scratch)
    blocks = links(ops)
    profiles, arms = [], []
    for n, pos in enumerate(starts):
        other, end = blocks[pos + 1]
        if ops[pos + 1] != branch or (other is not None) != fog:
            raise ValueError('unexpected profile branch')
        stop = other if fog else end
        if n < 17 and starts[n + 1] != stop + 1:
            raise ValueError('unexpected instructions between profiles')
        if fog:
            colour = ops[pos + 2]
            if colour[:4] != (0x08000036, 0x001000f2, scratch, 0x4002) or colour[-1] != 0x7f800000:
                raise ValueError('expected profile colour and infinite height multiplier')
            profiles.append((ops[pos], colour))
        else:
            if ops[stop - 1] != RET:
                raise ValueError('light profile must return')
            profiles.append((ops[pos], None))
        arms.append(ops[pos + 2 + int(fog):stop])
    if not all(arm == arms[0] for arm in arms):
        raise ValueError('profile bodies differ')
    # A match leaves +inf in profile.w for fog or true in scratch.x for lights.
    # A miss leaves zero from the last test. Use the same scratch lane.
    rows = selection(profiles, branch)
    verify(rows, profiles, branch)
    if fog:
        if any(blocks[pos + 1][1] != end + 17 - i for i, pos in enumerate(starts)):
            raise ValueError('unexpected end of profile ladder')
        native = [ELSE, *ops[other + 1:end]]
        end += 17
    else:
        native = []
    replacement = rows + [branch] + arms[0] + native + [END]
    return ops[:starts[0]] + replacement + ops[end + 1:]


def shared(code, fog):
    p = Program(bytes(4) + code)
    ops = [tuple(op) for op in p.ops]
    new = compact(ops, fog)
    if new is None:
        return None
    # The input's STAT predates the adapters. Refresh instruction, temp
    # and texture counts from the resulting program. Preserve the compiler's
    # other estimates, which cannot all be recovered from the token stream.
    counts = Counter(op[0] & 2047 for op in new if op[0] & 2047 < 88)
    stats = p.chunks[b'STAT']
    store(stats, 0, counts.total() + len(ops) - len(new))  # finish adds the difference
    for field, op in [(14, 69), (15, 72), (16, 71)]:
        store(stats, field * 4, counts[op])
    p.ops = new
    return p.finish()[4:]


def sha(blob):
    return hashlib.sha256(blob).hexdigest()


def installed(folders):
    programs = {}
    for folder, name in zip(folders, PACKS, strict=True):
        for op in listed_pack(folder, name)['operations']:
            path = op.get('path', '')
            if not path.startswith('shaders/sm_4_0/') or path.split('/')[2] not in FOG | LIGHTS:
                continue
            if op['op'] not in ('add_file', 'replace_file'):
                raise ValueError(f'unexpected operation on {path}')
            if path in programs and sha(programs[path].read_bytes()) != op.get('base_sha256'):
                raise ValueError(f'unexpected base for {path}')
            programs[path] = folder / 'files' / path
    return programs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('inputs', nargs=len(PACKS), type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    programs = installed(args.inputs)
    cache, operations = {}, []
    sizes, keys, distinct = Counter(), Counter(), Counter()
    digest = hashlib.sha256()
    for path, file in sorted(programs.items()):
        blob = file.read_bytes()
        at = dxbc_at(blob)
        code = blob[at:]
        fog = path.split('/')[2] in FOG
        key = fog, sha(code)
        if key not in cache:
            cache[key] = result = shared(code, fog)
            if result is not None:
                sizes[fog] += len(code) - len(result)
                distinct[fog] += 1
        if cache[key] is None:
            continue
        keys[fog] += 1
        operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(blob)})
        output = args.out / 'files' / path
        output.parent.mkdir(parents=True, exist_ok=True)
        data = blob[:at] + cache[key]
        digest.update(data)
        output.write_bytes(data)
    for fog, name in [(True, 'forward fog'), (False, 'local lights')]:
        print(f'{name}: {keys[fog]} keys, {distinct[fog]} programs, {sizes[fog]} distinct bytes removed')
    if keys != {True: 2338, False: 32} or distinct != {True: 814, False: 12}:
        parser.error('unexpected weather shader coverage')
    pack = {
        'format_version': 1, 'id': 'weather-share', 'version': '2', 'target_build': '0.26g',
        'description': 'One body for 18 profiles in the installed forward fog and local lights. '
                       'Built by srp-026g/shaders/weather_share_pack.py. SHA-256 in path order '
                       + digest.hexdigest(),
        'base_db_sha256': STOCK_DB, 'requires': list(PACKS), 'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {sha(manifest.read_bytes())}')


if __name__ == '__main__':
    main()
