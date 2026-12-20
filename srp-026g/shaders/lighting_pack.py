#!/usr/bin/env python3
"""Finish the resource-porter lighting adapter as one pack for 0.26g.

    tools/dev python3 srp-026g/shaders/lighting_pack.py <stock.db> <adapter folder> <new directory>

The adapter can be rebuilt with lighting_inputs.py and lighting-021-pack.
Its manifest records the original replacement digests but does not fingerprint
the output programs. Check both before using it. The final manifest keeps a
single operation per path, always relative to the original input.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

import light_skip_pack
import point_light_pack
import post_blend_pack

HERE = Path(__file__).resolve().parent
VERSION = '30'
# The intermediate output of resource-porter's lighting-021-pack, profiles @29.
ADAPTER_MANIFEST = '8a146ba646dbd370ccc0eb532013178c7b235b9a8796934c15c85653b530a292'
ADAPTER_PROGRAMS = 'a9d8aed1491af1a41d8c5fadcf6071eab1b92e66e809188e0a47e8e32189dcf6'


def digest(programs):
    """Commit to the paths as well as the bytes, including include records."""
    h = hashlib.sha256()
    for path, data in sorted(programs.items()):
        h.update(path.encode() + b'\0' + hashlib.sha256(data).digest())
    return h.hexdigest()


def adapter(folder):
    data = (folder / 'pack.json').read_bytes()
    if hashlib.sha256(data).hexdigest() != ADAPTER_MANIFEST:
        raise ValueError(f'{folder}: unexpected lighting adapter manifest')
    pack = json.loads(data)
    programs = {}
    for op in pack['operations']:
        if op['op'] in ('replace_file', 'add_file'):
            path = op['path']
            programs[path] = (folder / 'files' / path).read_bytes()
    if digest(programs) != ADAPTER_PROGRAMS:
        raise ValueError(f'{folder}: unexpected lighting adapter programs')
    return pack, programs


def stock_programs(db, work):
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    stock = {}
    for name in ('light_accumulator.ps', 'complex_post_process_blend.ps'):
        folder = work / name
        subprocess.run([dbgrab, db, 'get', name + '/', folder], check=True, stdout=subprocess.DEVNULL)
        for file in sorted(folder.glob('shaders__sm_4_0__*')):
            # Only the first three separators are path components. The
            # 67-character permutation itself contains pairs of underscores.
            stock[file.name.replace('__', '/', 3)] = file.read_bytes()
    return stock


def finish(pack, programs, stock, work):
    paths = set(programs)
    # The point guard must precede the read skip. Its code stays
    # outside every marker block, including the native fallback.
    point_light_pack.update(work, programs)
    light_skip_pack.update(work, stock, programs)
    post_blend_pack.update(work, stock, programs)

    # Existing paths retain their original base_sha256. The only paths
    # lacking an operation are the newly covered stock variants.
    for path in sorted(programs.keys() - paths):
        pack['operations'].append({'op': 'replace_file', 'path': path,
                                   'base_sha256': hashlib.sha256(stock[path]).hexdigest()})
    pack['version'] = VERSION
    pack['description'] += '. Guard shadowed point faces, skip unlit reads and skip zero-power vignettes.'
    pack['notes'].append(f'Finished by srp-026g/shaders/lighting_pack.py. '
                         f'SHA-256 of {len(programs)} paths and program digests: {digest(programs)}')


def build(db, folder, out):
    if out.exists():
        raise ValueError(f'{out} already exists')
    pack, programs = adapter(folder)
    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        finish(pack, programs, stock_programs(db, work), work)
    out.mkdir(parents=True)
    for path, data in programs.items():
        dest = out / 'files' / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    manifest = out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(pack['notes'][-1])
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('stock_db', type=Path)
    parser.add_argument('adapter', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    try:
        build(args.stock_db, args.adapter, args.out)
    except ValueError as error:
        parser.error(str(error))


if __name__ == '__main__':
    main()
