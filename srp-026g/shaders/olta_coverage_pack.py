#!/usr/bin/env python3
"""Write a glass coverage marker only where the G-buffer uses the two-row pattern.

    olta_coverage_pack.py <stock resources.db> <content packs folder> <new pack folder>

Patch 426 starts the frame with opaque albedo alpha. Use the same
comparison for the surviving glass fragments as for their discarded
partners. Keep the 0.26g, ported, London and baked weapon code in place.
"""
import argparse
import functools
import json
from pathlib import Path
import sys

from gbuffer_inputs import MATERIAL_PACKS, installed, sha
from post_blend_pack import HERE, STOCK_DB, dxbc_at
from recover import Db, Dxbc, Fxc

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import OUTPUT, Program, dest, float_bits, ins, scalar, store, uint, value  # noqa: E402

FALLBACK = 'gbuffer_nomaterial_pass.ps'
EXPECTED = {'gbuffer_pass.ps': 9058, FALLBACK: 30}
INPUTS = '6bff6933933662d1c7a8f2050c20be7be3f2158ee5d56a471c2a03001c6909e9'


def condition(dst):
    for lane in range(4):
        if dst == dest(dst[1], 1 << lane):
            return scalar(dst[1], lane)
    raise ValueError('expected one temporary component')


@functools.cache
def coverage(dx):
    p = Program(bytes(4) + dx)
    # gbuffer_pass.ps, CONFIG_USE_OLTA. The first AND makes the range
    # test. The next steps combine that result with the row parity.
    upper_at, = [i for i, op in enumerate(p.ops) if float_bits(0.975) in op]
    lo, hi, both = p.ops[upper_at-1:upper_at+2]
    alpha = hi[3:5]
    low, high, pair = (condition(op[1:3]) for op in (lo, hi, both))
    if (lo != ins(49, lo[1:3], value(float_bits(0.025)), alpha) or
            hi != ins(49, hi[1:3], alpha, value(float_bits(0.975))) or
            both not in (ins(1, both[1:3], low, high), ins(1, both[1:3], high, low))):
        raise ValueError('unexpected glass coverage test')
    dst = dest(1, 8, OUTPUT)
    write, = [i for i, op in enumerate(p.ops) if op[1:3] == dst]
    if write <= upper_at + 1 or p.ops[write] != ins(54, dst, alpha):
        raise ValueError('unexpected glass alpha write')
    # While the condition is live, write "pair ? alpha : 1". The
    # discard still kills all outputs on the even half of each pair.
    del p.ops[write]
    p.ops.insert(upper_at + 2, ins(55, dst, pair, alpha, value(float_bits(1))))
    stats = p.chunks[b'STAT']
    store(stats, 19 * 4, uint(stats, 19 * 4) - 1)  # MOV
    store(stats, 20 * 4, uint(stats, 20 * 4) + 1)  # MOVC
    return p.finish()[4:]


def fallbacks(db, files):
    paths = [path for path in files if path.split('/')[2] == FALLBACK]
    jobs = []
    for path in paths:
        defines = db.registry.defines(FALLBACK, path.split('/')[-1]) + [('SRP_OLTA_COVERAGE', '1')]
        jobs.append((HERE / 'stock/sm_4_0' / FALLBACK, 'ps_4_0', defines))
    for path, (program, error) in zip(paths, Fxc(4).map(jobs), strict=True):
        if error:
            raise ValueError(f'{path}: {error}')
        previous = Dxbc(files[path][dxbc_at(files[path]):])
        if any(previous.chunks[tag] != program.chunks[tag] for tag in ('ISGN', 'OSGN', 'RDEF')):
            raise ValueError(f'{path}: changed shader interface')
        yield path, program.data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('packs', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    db = Db(args.stock)
    files = installed(db, args.packs, EXPECTED, MATERIAL_PACKS, INPUTS)
    fallback = dict(fallbacks(db, files))
    outputs, operations = {}, []
    for path, base in files.items():
        at = dxbc_at(base)
        dx = base[at:]
        if path not in fallback and b't_transparency\0' not in dx:
            continue
        try:
            outputs[path] = base[:at] + (fallback[path] if path in fallback else coverage(dx))
        except ValueError as exc:
            parser.error(f'{path}: {exc}')
        operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    if len(outputs) != 498 + EXPECTED[FALLBACK]:
        parser.error('unexpected number of OLTA keys')
    pack = {
        'format_version': 1, 'id': 'olta-coverage', 'version': '1', 'target_build': '0.26g',
        'description': 'Carry alpha for paired OLTA rows only. Built by olta_coverage_pack.py. '
                       'SHA-256 of all 528 resources in path order ' + sha(b''.join(outputs.values())),
        'base_db_sha256': STOCK_DB, 'requires': MATERIAL_PACKS, 'operations': operations,
    }
    for path, data in outputs.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {sha(manifest.read_bytes())}')


if __name__ == '__main__':
    main()
