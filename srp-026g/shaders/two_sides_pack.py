#!/usr/bin/env python3
"""Build two-sides: two_sides.py's programs over the packs of release/content.tsv, as a resource-porter pack (patch
446, docs/notes/baked-ao.md 6.6). Run under tools/dev.

    two_sides_pack.py <stock resources.db> <content packs folder> <new pack folder> [--listings N]

two_sides.py says what changes in each program and edits what a game folder mounts, for a local overlay; this edits
the same 62 programs as the packs of LAYERS leave them. One refused, or programs that are not INPUTS', and nothing
is written. fxc reads every result (--listings of them, all by default).
"""
import argparse
import json
from pathlib import Path

from gbuffer_inputs import installed, sha
from post_blend_pack import STOCK_DB, dxbc_at
from recover import Db, Dxbc, Fxc
from two_sides import COUNTS, two_sides, wanted

VERSION = '2'
# The families' programs installed: of the ambient light's 24, the 12 that add their light are edited.
FAMILIES = {**COUNTS, 'ambient_light.ps': 24}
# Every pack of release/content.tsv that makes or replaces a program of the families, in its order.
LAYERS = ('three-maps-021-lighting', 'london-probes', 'normal-decode')
INPUTS = '38c7f8ab9a1f5a6aa12e01e51f9e2ffb86f52122e7ae113d208fa3da024c9aba'


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('stock', type=Path)
    parser.add_argument('packs', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--listings', type=int, default=sum(COUNTS.values()))
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    outputs, operations, refused = {}, [], []
    for path, base in installed(Db(args.stock), args.packs, FAMILIES, LAYERS, INPUTS).items():
        if not wanted(path):
            continue
        at = dxbc_at(base)
        try:
            outputs[path] = base[:at] + two_sides(path.split('/')[2], base[at:])
        except ValueError as error:
            refused.append(f'{path}: {error}')
            continue
        operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    fxc = Fxc(3) if args.listings else None
    for path in list(outputs)[:args.listings]:
        try:
            fxc.disassembly(Dxbc(outputs[path][dxbc_at(outputs[path]):]))
        except (RuntimeError, OSError) as error:
            refused.append(f'{path}: fxc: {error}')
    if refused or len(outputs) != sum(COUNTS.values()):
        parser.error(f'{len(outputs)} programs made, {len(refused)} refused, nothing written:\n' + '\n'.join(refused))
    pack = {
        'format_version': 1, 'id': 'two-sides', 'version': VERSION, 'target_build': '0.26g',
        'description': 'The probe and added ambient light programs give each side of a two-sided surface its own '
                       "occlusion and the bake's light (slots 51 and 52, exe patch 446). Built by "
                       'srp-026g/shaders/two_sides_pack.py. '
                       f'SHA-256 of all {len(outputs)} resources in path order ' + sha(b''.join(outputs.values())),
        'base_db_sha256': STOCK_DB, 'requires': LAYERS, 'operations': operations,
    }
    for path, data in outputs.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{len(outputs)} programs; {manifest}: {sha(manifest.read_bytes())}')


if __name__ == '__main__':
    main()
