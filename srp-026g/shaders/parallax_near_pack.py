#!/usr/bin/env python3
"""March opaque height maps only inside 20 m.

    parallax_near_pack.py <stock resources.db> <v021d-vertex-blend-parallax> <out>

Only the 0.26g installation is read. Eight programs already have the
linear vertex-blend selector. Keep all programs with a discard untouched.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from post_blend_pack import HERE, STOCK_DB, dxbc_at, listed_pack
from recover import Db, Dxbc, Fxc

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import Program, float_bits  # noqa: E402

FAMILY = 'gbuffer_pass.ps'
PREFIX = f'shaders/sm_4_0/{FAMILY}/'
SOURCE = HERE / 'stock/sm_4_0' / FAMILY
BLEND_ID = 'v021d-vertex-blend-parallax'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def relevant(macros):
    # The post-process layout clears view position. Its z is always zero.
    return (macros['GLOBAL_SHADING_QUALITY'] == '3' and macros['CONFIG_PARALLAX'] == '1'
            and macros['CONFIG_VERTEX_INPUT_TYPE'] != '12'
            and macros['CONFIG_ALPHA_TEST'] == '0'
            and macros['CONFIG_VERTEX_BLENDED_TECHNIQUE'] != '2'
            and macros['CONFIG_USE_OLTA'] == '0')


def check_gradient(trial):
    """fxc can move the derivatives across the branch, even for SampleGrad."""
    code = [op[0] & 0x7ff for op in trial.instructions()[1]]
    if 13 in code:  # discard
        raise ValueError('cutouts must use the original march')
    branch, repeat, endloop = code.index(31), code.index(48), code.index(22)
    reads = [i for i, op in enumerate(code) if op == 73]  # sample_d
    derivatives = [(i, op) for i, op in enumerate(code) if op in (11, 12)]
    if derivatives and ([op for _, op in derivatives] != [11, 12] or derivatives[-1][0] >= branch):
        raise ValueError('UV derivatives must be outside the distance branch')
    if not (len(reads) == 2 and branch < repeat < reads[0] < endloop < reads[1] < code.index(18)):
        raise ValueError('height reads must be inside the near branch')


def replace(stock, base, trial):
    offset = dxbc_at(stock)
    old = Dxbc(stock[offset:])
    if any(old.chunks[k] != trial.chunks[k] for k in ('RDEF', 'ISGN', 'OSGN')):
        raise ValueError('changed reflection or signature')
    check_gradient(trial)
    output = stock[:offset] + trial.data
    if base == stock:
        return output

    original, installed, compiled = Program(stock), Program(base), Program(output)
    if any(installed.chunks[k] != original.chunks[k] for k in (b'RDEF', b'ISGN', b'OSGN')):
        raise ValueError('unexpected material pack interface')
    temps = next(i for i, op in enumerate(original.ops) if op[0] == 0x02000068)
    reserve = installed.ops[temps]
    if (original.ops[:temps] != installed.ops[:temps]
            or reserve != [0x02000068, original.ops[temps][1] + 1]
            or compiled.ops[temps][0] != reserve[0] or compiled.ops[temps][1] >= reserve[1]):
        raise ValueError('material scratch register conflict')
    compiled.ops[temps] = reserve
    compiled.header = installed.header

    # The adapter inserts a four-instruction override after the native
    # blend factor. Its input, destination and the entire tail are unchanged.
    a, b = original.ops, installed.ops
    start = next(i for i in range(temps + 1, len(a)) if a[i] != b[i])
    at = len(compiled.ops) - (len(a) - start)
    guard = b[start:start + 4]
    if (b[start + 4:] != a[start:] or guard[0][-1] != float_bits(-21021.)
            or a[start - 1][0] != 0x08002038 or a[start - 1][1:3] != guard[2][1:3]
            or compiled.ops[at - 1:] != a[start - 1:]):
        raise ValueError('unexpected linear vertex blend')
    compiled.ops[at:at] = guard
    return compiled.finish()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('blend', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    db = Db(args.stock)
    selected, jobs = {}, []
    for key in db.families[FAMILY]:
        defines = db.registry.defines(FAMILY, key)
        if not relevant(dict(defines)):
            continue
        selected[PREFIX + key] = key
        jobs.append((SOURCE, 'ps_4_0', defines + [('SRP_NEAR_PARALLAX', '1')]))
    pack = listed_pack(args.blend, BLEND_ID)
    installed = {op['path']: op['base_sha256'] for op in pack['operations']
                 if op['op'] == 'replace_file' and op['path'] in selected}
    if len(jobs) != 68 or len(installed) != 8:
        parser.error('unexpected G-buffer program coverage')

    operations, outputs = [], {}
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run([db.dbgrab, args.stock, 'get', PREFIX, tmp], check=True, stdout=subprocess.DEVNULL)
        for (path, key), (trial, error) in zip(selected.items(), Fxc(4).map(jobs), strict=True):
            if error:
                parser.error(f'{key}: {error}')
            stock = (Path(tmp) / path.replace('/', '__')).read_bytes()
            base = stock
            if path in installed:
                if sha(stock) != installed[path]:
                    parser.error(f'{key}: wrong base for {BLEND_ID}')
                base = (args.blend / 'files' / path).read_bytes()
            try:
                outputs[path] = replace(stock, base, trial)
            except ValueError as exc:
                parser.error(f'{key}: {exc}')
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    pack = {
        'format_version': 1, 'id': 'parallax-near', 'version': '1', 'target_build': '0.26g',
        'description': 'March opaque height maps only inside 20 m. Built by srp-026g/shaders/parallax_near_pack.py. '
                       'SHA-256 of all 68 resources in path order ' + sha(b''.join(outputs.values())),
        'base_db_sha256': STOCK_DB, 'requires': [BLEND_ID], 'operations': operations,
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
