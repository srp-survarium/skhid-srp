#!/usr/bin/env python3
"""Build terrain-detail, removing the second detail lookup on the 0.26g terrain.

    terrain_detail_pack.py <stock resources.db> <new pack folder>

The effect compiler sets textures by name. With texture_detail_1 gone,
height textures move down one slot and only parallax still needs s_base.
Check that exact reflection change and one fewer sample on every program.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import tempfile

from post_blend_pack import HERE, STOCK_DB, dxbc_at
from recover import Db, Dxbc, Fxc

FAMILY = 'terrain_gbuffer_pass.ps'
PREFIX = f'shaders/sm_4_0/{FAMILY}/'
SOURCE = HERE / 'stock/sm_4_0' / FAMILY


def sha(data):
    return hashlib.sha256(data).hexdigest()


def bindings(program):
    data = program.chunks['RDEF']
    count, start = struct.unpack_from('<II', data, 8)
    result = {}
    for i in range(count):
        name, *fields = struct.unpack_from('<8I', data, start + 32 * i)
        result[data[name:data.index(0, name)].decode()] = fields
    return result


def check(stock, trial):
    if any(stock.chunks[k] != trial.chunks[k] for k in ('ISGN', 'OSGN')):
        raise ValueError('changed shader signature')
    expected = bindings(stock)
    _, _, _, _, detail, _, _ = expected.pop('texture_detail_1')
    heights = [v for k, v in expected.items() if k.startswith('texture_height_')]
    for fields in heights:
        if fields[4] <= detail:
            raise ValueError('unexpected height register')
        fields[4] -= 1
    if not heights:
        del expected['s_base']
    if bindings(trial) != expected:
        raise ValueError('unexpected terrain resource bindings')

    def samples(dx):
        return sum(op[0] & 0x7ff == 0x45 for op in dx.instructions()[1])

    if samples(stock) != samples(trial) + 1:
        raise ValueError('expected to drop one sample')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    db = Db(args.stock)
    keys = db.families[FAMILY]
    if len(keys) != 60:
        parser.error('expected 60 terrain programs')
    jobs = []
    for key in keys:
        defines = db.registry.defines(FAMILY, key)
        jobs.append((SOURCE, 'ps_4_0', defines + [('SRP_TERRAIN_SINGLE_DETAIL', '1')]))
    operations, outputs = [], {}
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run([db.dbgrab, args.stock, 'get', PREFIX, tmp], check=True, stdout=subprocess.DEVNULL)
        for key, (trial, error) in zip(keys, Fxc(4).map(jobs), strict=True):
            if error:
                parser.error(f'{key}: {error}')
            path = PREFIX + key
            resource = (Path(tmp) / path.replace('/', '__')).read_bytes()
            offset = dxbc_at(resource)
            try:
                check(Dxbc(resource[offset:]), trial)
            except ValueError as exc:
                parser.error(f'{key}: {exc}')
            outputs[path] = resource[:offset] + trial.data
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(resource)})
    pack = {
        'format_version': 1, 'id': 'terrain-detail', 'version': '1', 'target_build': '0.26g',
        'description': 'Omit the secondary terrain detail term. Built by srp-026g/shaders/terrain_detail_pack.py. '
                       'SHA-256 of all 60 resources in path order ' + sha(b''.join(outputs.values())),
        'base_db_sha256': STOCK_DB, 'requires': [], 'operations': operations,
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
