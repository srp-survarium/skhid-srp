#!/usr/bin/env python3
"""Use the mesh coordinates for static detail and normal masks.

    static_detail_pack.py <stock resources.db> <v021d-vertex-blend> <v021d-vertex-alpha> <out>

Only the 0.26g installation is read. The two material packs have their
own selection logic in some of these same G-buffer programs.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

from post_blend_pack import HERE, STOCK_DB, dxbc_at, listed_pack
from recover import Db, Dxbc, Fxc

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import Program  # noqa: E402

FAMILY = 'gbuffer_pass.ps'
PREFIX = f'shaders/sm_4_0/{FAMILY}/'
SOURCE = HERE / 'stock/sm_4_0' / FAMILY
BLEND_ID = 'v021d-vertex-blend'
ALPHA_ID = 'v021d-vertex-alpha'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def relevant(macros):
    return (macros['CONFIG_VERTEX_INPUT_TYPE'] in ('1', '2')
            and (macros['CONFIG_TDETAIL'] == '1' or macros['CONFIG_TALPHABLENDED_NORMAL'] == '1'))


def tile_flag(data):
    """The one RDEF change is the used bit on ditail_texture_tile."""
    count, start = struct.unpack_from('<II', data)
    for i in range(count):
        _, n, fields = struct.unpack_from('<3I', data, start + 24 * i)
        for j in range(n):
            pos = fields + j * 24
            name, = struct.unpack_from('<I', data, pos)
            if data[name:data.index(0, name)] == b'ditail_texture_tile':
                return pos + 12
    raise ValueError('missing detail tile')


def replace(stock, base, trial):
    offset = dxbc_at(stock)
    old = Dxbc(stock[offset:])
    if any(old.chunks[k] != trial.chunks[k] for k in ('ISGN', 'OSGN')):
        raise ValueError('changed signature')
    rdef = bytearray(old.chunks['RDEF'])
    tiled = b't_detail\0' in rdef
    if tiled:
        rdef[tile_flag(rdef)] |= 2
    if rdef != trial.chunks['RDEF']:
        raise ValueError('unexpected reflection')
    zero_uv = [0x4002, 0, 0, 0, 0]
    if any(op[0] & 0x7ff == 69 and list(op[3:8]) == zero_uv for op in trial.instructions()[1]):
        raise ValueError('remaining zero-coordinate sample')
    if base == stock:
        return stock[:offset] + trial.data

    # fxc left everything else in the same registers on the adapted
    # permutations. Transfer just the changed sample (plus the tile
    # multiply, for t_detail) into the installed program. Keep all of
    # its vertex blend modes, cutoffs, declarations and scratch space.
    original = Program(stock)
    compiled = Program(stock[:offset] + trial.data)
    installed = Program(base)
    if installed.chunks[b'RDEF'] != original.chunks[b'RDEF']:
        raise ValueError('material adapter changed bindings')
    ops = original.ops
    indices = [i for i, op in enumerate(ops) if op[0] & 0x7ff == 69 and op[3:8] == zero_uv]
    if len(indices) != 1:
        raise ValueError('expected one zero-coordinate sample')
    i = indices[0]
    block = compiled.ops[i:i + (2 if tiled else 1)]
    if (compiled.ops != ops[:i] + block + ops[i + 1:]
            or block[0][3:5] != [0x00101046, 7]  # v7.xyxx, the mesh uv
            or (tiled and block[0][0] & 0x7ff != 56)
            or block[-1][0] & 0x7ff != 69 or block[-1][5:] != ops[i][8:]
            or block[-1][1:3] != ops[i][1:3] or installed.ops.count(ops[i]) != 1):
        raise ValueError('unexpected static detail replacement')
    at = installed.ops.index(ops[i])
    installed.ops[at:at + 1] = block
    installed.chunks[b'RDEF'] = rdef
    return installed.finish()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('blend', type=Path)
    parser.add_argument('alpha', type=Path)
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
        jobs.append((SOURCE, 'ps_4_0', defines + [('SRP_STATIC_DETAIL_UV', '1')]))
    installed = {}
    for folder, ident in ((args.blend, BLEND_ID), (args.alpha, ALPHA_ID)):
        for op in listed_pack(folder, ident)['operations']:
            if op.get('path') in selected:
                if op['op'] != 'replace_file' or op['path'] in installed:
                    parser.error(f'unexpected replacement in {ident}')
                installed[op['path']] = (folder, ident, op['base_sha256'])
    if len(jobs) != 60 or Counter(v[1] for v in installed.values()) != {BLEND_ID: 32, ALPHA_ID: 8}:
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
                folder, ident, expected = installed[path]
                if sha(stock) != expected:
                    parser.error(f'{key}: wrong base for {ident}')
                base = (folder / 'files' / path).read_bytes()
            try:
                outputs[path] = replace(stock, base, trial)
            except ValueError as exc:
                parser.error(f'{key}: {exc}')
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    pack = {
        'format_version': 1, 'id': 'static-detail', 'version': '1', 'target_build': '0.26g',
        'description': 'Use the mesh coordinates for static detail and normal masks. Built by srp-026g/shaders/static_detail_pack.py. '
                       'SHA-256 of all 60 resources in path order ' + sha(b''.join(outputs.values())),
        'base_db_sha256': STOCK_DB, 'requires': [BLEND_ID, ALPHA_ID], 'operations': operations,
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
