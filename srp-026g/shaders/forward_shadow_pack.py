#!/usr/bin/env python3
"""Four fixed sun comparisons on forward-lit surfaces at High and Ultra.

    forward_shadow_pack.py <stock resources.db> <v021d-forward-fog folder> <out>

The HLSL switch must give exactly the native program with the matching
fixed filter. Use that key's installed fog adapter too. This avoids
guessing where to join a new fog block after register allocation.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from post_blend_pack import HERE, STOCK_DB, dxbc_at, listed_pack
from recover import Db, Dxbc, Fxc

FAMILY = 'forward_lighting.ps'
SOURCE = HERE / 'stock/sm_4_0' / FAMILY
PREFIX = f'shaders/sm_4_0/{FAMILY}/'
FOG = 'v021d-forward-fog'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def fixed_key(key):
    return key[:4] + {'2': '0', '3': '1'}[key[4]] + key[5:]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('fog', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    fog = listed_pack(args.fog, FOG)
    installed = {op['path']: op['base_sha256'] for op in fog['operations']
                 if op['op'] == 'replace_file' and op['path'].startswith(PREFIX)}
    db, compiler = Db(args.stock), Fxc(4)
    keys = sorted(k for k in db.families[FAMILY] if k[4] in '23')
    if len(keys) != 450 or len(installed) != 840:
        parser.error('unexpected forward-lighting coverage')
    operations, outputs = [], {}
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run([db.dbgrab, args.stock, 'get', PREFIX, tmp], check=True, stdout=subprocess.DEVNULL)

        def read(path):
            data = (Path(tmp) / path.replace('/', '__')).read_bytes()
            if path not in installed:
                return data, data
            if sha(data) != installed.pop(path):
                parser.error(f'{path}: wrong base in the forward fog pack')
            return data, (args.fog / 'files' / path).read_bytes()

        jobs = []
        for key in keys:
            defines = db.registry.defines(FAMILY, key)
            jobs.extend([(SOURCE, 'ps_4_0', defines),
                         (SOURCE, 'ps_4_0', defines + [('SRP_STATIC_FORWARD_PCF', '1')])])
        programs = iter(compiler.map(jobs))
        for key in keys:
            path, other = PREFIX + key, PREFIX + fixed_key(key)
            if (path in installed) != (other in installed):
                parser.error(f'{path}: fog coverage changes')
            original, base = read(path)
            fixed, replacement = read(other)
            for reference in (original, fixed):
                compiled, error = next(programs)
                if error or compiled.data != reference[dxbc_at(reference):]:
                    parser.error(f'{path}: {error or "source mismatch"}')
            old = Dxbc(base[dxbc_at(base):])
            new = Dxbc(replacement[dxbc_at(replacement):])
            if any(old.chunks[k] != new.chunks[k] for k in ('RDEF', 'ISGN', 'OSGN')):
                parser.error(f'{path}: interface change')
            if old.data == new.data:
                parser.error(f'{path}: unchanged')
            outputs[path] = base[:dxbc_at(base)] + new.data
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    if installed:
        parser.error('unhandled forward fog program')
    pack = {
        'format_version': 1, 'id': 'forward-shadow', 'version': '1', 'target_build': '0.26g',
        'description': 'Fixed forward sun comparisons at High and Ultra. Built by '
                       'srp-026g/shaders/forward_shadow_pack.py. SHA-256 of all 450 resources in path order '
                       + sha(b''.join(outputs.values())),
        'base_db_sha256': STOCK_DB, 'requires': [FOG], 'operations': operations,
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
