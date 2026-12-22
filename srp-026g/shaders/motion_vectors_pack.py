#!/usr/bin/env python3
"""Build motion-vectors: what exe patch 450's motion pass draws with (renderer-026g.md 10.1, "The
motion data"), as a resource-porter pack. Run under tools/dev.

    motion_vectors_pack.py <stock resources.db> <new pack folder>

The sources are the game's own, stock/sm_4_0 (and stock-021d's grass over them), with
/D SRP_MOTION_DATA=1. Compiled without it every program here must be the shipped bytecode, or
nothing is built.

- motion_vectors_accumulation.ps, in place: every shipped program of a mesh vertex type (null,
  static, coloured static, skinned 1 to 4 bones, grass, wires, user). It writes the change of uv,
  the surface's class and its view depth in the frame before, from the transform the patch uploads.
- New families (one program each, no configuration mask), which the patch names at the motion
  technique's compile for the surfaces whose vertex program moves them by the time:
  the vertex programs VERTEX (the same source as the G-buffer's, so the same position, with the
  position at the frame before's time and wind as one more output) and the pixel programs PIXEL
  that read it.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from post_blend_pack import HERE, STOCK_DB, dxbc_at
from recover import Db, Fxc, layered

VERSION = '1'
STOCK = HERE / 'stock/sm_4_0'
V021D = HERE / 'stock-021d/sm_4_0'
SWITCH = ('SRP_MOTION_DATA', '1')
PIXEL_FAMILY = 'motion_vectors_accumulation.ps'
# null, static, coloured static, skinned 4..1 bones, grass, wires, user
MESH_TYPES = {'0', '1', '2', '3', '4', '5', '6', '11', '13', '14'}
# The classes of renderer-026g.md 10.1 a vertex program's own motion is: grass, a static the wind
# or a displacement sequence moves.
GRASS, WIND = '4', '5'

# family: (source tree, the shipped vertex_base.vs program it is with one more output)
VERTEX = {
    'vertex_base_motion_grass': ((STOCK,), {'CONFIG_VERTEX_INPUT_TYPE': '11'}),
    'vertex_base_motion_grass_v021d': ((V021D, STOCK), {'CONFIG_VERTEX_INPUT_TYPE': '11'}),
    'vertex_base_motion_wind_1': ((STOCK,), {'CONFIG_VERTEX_INPUT_TYPE': '1', 'CONFIG_WIND_MOTION': '1'}),
    'vertex_base_motion_bend_2': ((STOCK,), {'CONFIG_VERTEX_INPUT_TYPE': '2', 'CONFIG_WIND_MOTION': '1'}),
    'vertex_base_motion_wind_2': ((STOCK,), {'CONFIG_VERTEX_INPUT_TYPE': '2', 'CONFIG_WIND_MOTION': '2'}),
    'vertex_base_motion_displaced_1': ((STOCK,), {'CONFIG_VERTEX_INPUT_TYPE': '1', 'CONFIG_USE_DISPLACEMENT': '1'}),
}
# family: the shipped motion_vectors_accumulation.ps program it is with the vertex program's input
PIXEL = {
    'motion_vectors_wind_1': {'CONFIG_VERTEX_INPUT_TYPE': '1'},
    'motion_vectors_wind_1_alpha': {'CONFIG_VERTEX_INPUT_TYPE': '1', 'CONFIG_ALPHA_TEST': '1', 'CONFIG_TDIFFUSE': '1'},
    'motion_vectors_wind_2': {'CONFIG_VERTEX_INPUT_TYPE': '2'},
    'motion_vectors_wind_2_alpha': {'CONFIG_VERTEX_INPUT_TYPE': '2', 'CONFIG_ALPHA_TEST': '1', 'CONFIG_TDIFFUSE': '1'},
}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def shipped(db, family, wanted):
    """The key and defines of the family's shipped program whose macros are `wanted`, the rest 0."""
    found = []
    for key in db.families[family]:
        defines = db.registry.defines(family, key)
        if all(value == wanted.get(name, '0') for name, value in defines):
            found.append((key, defines))
    if len(found) != 1:
        sys.exit(f'{family}: {len(found)} shipped programs with {wanted}')
    return found[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('stock_db', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    db = Db(args.stock_db)
    fxc = Fxc(4)

    def build(tree, source, profile, defines):
        dxbc, error = fxc.compile(layered(*tree) / source, profile, defines)
        if error:
            sys.exit(f'{source} {defines}: {error}')
        return dxbc.data

    outputs, operations = {}, []
    with tempfile.TemporaryDirectory() as tmp:
        prefix = f'shaders/sm_4_0/{PIXEL_FAMILY}/'
        subprocess.run([db.dbgrab, args.stock_db, 'get', prefix, tmp], check=True, stdout=subprocess.DEVNULL)
        for key in db.families[PIXEL_FAMILY]:
            defines = db.registry.defines(PIXEL_FAMILY, key)
            macros = dict(defines)
            if macros['CONFIG_VERTEX_INPUT_TYPE'] not in MESH_TYPES:
                continue
            path = prefix + key
            stock = (Path(tmp) / path.replace('/', '__')).read_bytes()
            offset = dxbc_at(stock)
            if build((STOCK,), PIXEL_FAMILY, 'ps_4_0', defines) != stock[offset:]:
                sys.exit(f'{key}: the source is not the shipped program')
            extra = [SWITCH]
            if macros['CONFIG_VERTEX_INPUT_TYPE'] == '11':
                extra.append(('SRP_MOTION_VERTEX', GRASS))
            outputs[path] = stock[:offset] + build((STOCK,), PIXEL_FAMILY, 'ps_4_0', defines + extra)
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(stock)})
    replaced = len(operations)

    for family, (tree, wanted) in VERTEX.items():
        # 0.21d's grass is its own source; the others must be the shipped program first
        _, defines = shipped(db, 'vertex_base.vs', wanted)
        outputs[f'shaders/sm_4_0/{family}.vs/' + '_' * 67] = bytes(4) + build(tree, 'vertex_base.vs', 'vs_4_0', defines + [SWITCH])
    for family, wanted in PIXEL.items():
        _, defines = shipped(db, PIXEL_FAMILY, wanted)
        extra = [SWITCH, ('SRP_MOTION_VERTEX', WIND)]
        outputs[f'shaders/sm_4_0/{family}.ps/' + '_' * 67] = bytes(4) + build((STOCK,), PIXEL_FAMILY, 'ps_4_0', defines + extra)
    operations += [{'op': 'add_file', 'path': path} for path in list(outputs)[replaced:]]

    pack = {
        'format_version': 1, 'id': 'motion-vectors', 'version': VERSION, 'target_build': '0.26g',
        'description': 'What exe patch 450 draws the motion pass with: every mesh program of motion_vectors_accumulation.ps '
                       f'({replaced}) writes the change of uv, the class and the previous view depth; '
                       f'{len(VERTEX)} vertex and {len(PIXEL)} pixel programs for grass and for statics the wind or a displacement '
                       'sequence moves, with the position at the frame before\'s time. Built by srp-026g/shaders/motion_vectors_pack.py. '
                       'SHA-256 of all resources in path order ' + sha(b''.join(outputs[p] for p in sorted(outputs))),
        'base_db_sha256': STOCK_DB, 'requires': [], 'operations': operations,
    }
    for path, data in outputs.items():
        dest = args.out / 'files' / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {sha(manifest.read_bytes())} ({replaced} replaced, {len(outputs) - replaced} added)')


if __name__ == '__main__':
    main()
