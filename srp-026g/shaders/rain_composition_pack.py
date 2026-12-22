#!/usr/bin/env python3
"""Fold the zero wet-material factor in the rain resolve.

    rain_composition_pack.py <stock resources.db> <three-maps-021-lighting folder> <out>

Apply the same SM4 edit on the 60 native and four adapted composition
programs. Preserve all weather selectors and constants.
"""
import argparse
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

PREFIX = 'shaders/sm_4_0/composition.ps/'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def literal(x):
    return value(float_bits(x))


def change(base, key):
    """The two material channels are UNORM. The first saturate always
    sees 330*x - 500 <= -170, so the product is zero even at x == 1.
    Leave the final interpolation in its original operation order.
    """
    program = Program(base)
    code = program.ops
    at, = [i for i, op in enumerate(code) if op[0] == 0x09002032 and op[-4:] == literal(330.) + literal(-500.)]
    reg, source = code[at][2], code[at][4]
    dx, dy = dest(reg, 1), dest(reg, 2)
    x, y = scalar(reg, 0), scalar(reg, 1)
    expected = [
        ins(0x2032, dx, scalar(source, 0), literal(330.), literal(-500.)),
        ins(0, dy, scalar(source, 1), literal(-.5)),
        ins(0x2038, dy, y, literal(10.)),
        ins(56, dx, y, x),
        ins(50, dx, x, literal(.9), literal(.1)),
    ]
    if (reg, source) not in ((1, 1), (0, 3)) or code[at:at + len(expected)] != expected:
        raise ValueError('unexpected rain material expression')
    # The only surviving value is .x. The adapted programs select their
    # covered brightness after this point, including 0.70 for 32919.
    tail = code[at + len(expected):]
    if tail[0][0] == 0x08000018:
        if tail[0][-2:] != literal(32919.) or tail[2] != ins(50, dx, x, literal(5.), literal(-.7)):
            raise ValueError('unexpected rain profile')
        normal = tail[5]
    else:
        normal = tail[0]
    if normal != ins(50, dx, x, literal(5.), literal(-.85)):
        raise ValueError('unexpected rain blend')
    code[at:at + len(expected)] = [ins(54, dx, literal(.1))]
    return program.finish()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('lighting', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    pack = listed_pack(args.lighting, LIGHTING)
    installed = {op['path']: op['base_sha256'] for op in pack['operations']
                 if op['op'] == 'replace_file' and op['path'].startswith(PREFIX)}
    operations, outputs = [], {}
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run([dbgrab, args.stock, 'get', PREFIX, tmp], check=True, stdout=subprocess.DEVNULL)
        files = sorted(Path(tmp).iterdir())
        if len(files) != 64 or len(installed) != 4:
            parser.error('unexpected composition coverage')
        for file in files:
            key = file.name.split('__', 3)[-1]
            path = PREFIX + key
            base = file.read_bytes()
            if path in installed:
                if sha(base) != installed.pop(path):
                    parser.error(f'{path}: wrong lighting base')
                base = (args.lighting / 'files' / path).read_bytes()
            try:
                blob = change(base, key)
            except ValueError as exc:
                parser.error(f'{path}: {exc}')
            if blob != base:
                outputs[path] = blob
                operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    if installed or len(outputs) != 64:
        parser.error(f'unexpected composition coverage, {len(outputs)} changed')
    pack = {
        'format_version': 1, 'id': 'rain-composition', 'version': '1', 'target_build': '0.26g',
        'description': 'Fold the zero wet-material factor in the rain resolve. Built by srp-026g/shaders/rain_composition_pack.py. '
                       'SHA-256 of all 64 resources in path order ' + sha(b''.join(outputs.values())),
        'base_db_sha256': STOCK_DB, 'requires': [LIGHTING], 'operations': operations,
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
