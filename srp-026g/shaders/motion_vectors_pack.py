#!/usr/bin/env python3
"""Build motion-vectors: what exe patch 450's motion pass draws with (renderer-026g.md 10.1, "The
motion data"), as a resource-porter pack. Run under tools/dev.

    motion_vectors_pack.py <stock resources.db> <v021d-renderer pack folder> <london-v042 pack folder> <new pack folder>

The sources are the game's own, stock/sm_4_0 (and stock-021d's grass over them), with
/D SRP_MOTION_DATA=1. Compiled without it every program here must be the installed bytecode, or
nothing is built.

- vertex_base.vs, in place: the programs that move a mesh by the time (grass; statics with
  wind_motion 1 or 2 or a displacement sequence), and vertex_base_v021d.vs, the 0.21 maps' grass.
  Each gives one more output, its position at the frame before's time and wind, in the frame
  before's view. The G-buffer and the motion pass draw with the same program, so the motion pass's
  depth is the frame's bit for bit: the programs of one material's levels of detail must be the same
  bytecode, or nothing is built.
- London's 0.42 vertex programs (the pack london-v042: wind_motion 3, grass and coloured statics;
  bytecode with no source here) get the same output by motion_vectors_042.py: their own position
  instructions appended a second time on the frame before's wind and time, proved there to give the
  program's own position when that frame is this one. The instanced one is left as it is.
- motion_vectors_accumulation.ps: every shipped program of a mesh vertex type in place (null,
  static, coloured static, skinned 1 to 4 bones, grass, wires, user), and the programs of the
  statics' wind and displacement switches, which the game never compiled, added. Each writes the
  change of uv, the surface's class and its view depth in the frame before.
"""
import argparse
import hashlib
import itertools
import json
from pathlib import Path
import subprocess
import sys
import tempfile

import motion_vectors_042
from post_blend_pack import HERE, STOCK_DB, dxbc_at, listed_pack
from recover import Db, Fxc, layered

VERSION = '2'
STOCK = HERE / 'stock/sm_4_0'
V021D = HERE / 'stock-021d/sm_4_0'
SWITCH = ('SRP_MOTION_DATA', '1')
VERTEX_FAMILY = 'vertex_base.vs'
PIXEL_FAMILY = 'motion_vectors_accumulation.ps'
V021D_ID = 'v021d-renderer'
LONDON_ID = 'london-v042'
V021D_PATH = 'shaders/sm_4_0/vertex_base_v021d.vs/' + '_' * 67
# null, static, coloured static, skinned 4..1 bones, grass, wires, user
MESH_TYPES = {'0', '1', '2', '3', '4', '5', '6', '11', '13', '14'}
# The classes of renderer-026g.md 10.1 a vertex program's own motion is: grass, a static the wind
# or a displacement sequence moves.
GRASS, WIND = '4', '5'


def sways(macros):
    """Whether a vertex_base.vs program moves its mesh by the time (wind.h, the displacement sequence):
    London's wind_motion 3 programs are 0.42's, of another pack, and have no source here."""
    kind = macros['CONFIG_VERTEX_INPUT_TYPE']
    return kind == '11' or (kind in ('1', '2') and (macros['CONFIG_WIND_MOTION'] in ('1', '2') or macros['CONFIG_USE_DISPLACEMENT'] == '1'))


def sha(data):
    return hashlib.sha256(data).hexdigest()


def name(db, family, macros):
    """The permutation name of the family's program with these macros (0 for the rest)."""
    listed = set(db.masks[family])
    return ''.join(macros.get(macro, '0') if macro in listed else '_' for macro in db.registry.order)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('stock_db', type=Path)
    parser.add_argument('v021d', type=Path)
    parser.add_argument('london', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    v021d = listed_pack(args.v021d, V021D_ID)
    if not any(op.get('path') == V021D_PATH and op['op'] == 'add_file' for op in v021d['operations']):
        parser.error(f'{args.v021d} adds no {V021D_PATH}')
    london = listed_pack(args.london, LONDON_ID)
    db = Db(args.stock_db)
    fxc = Fxc(4)

    def build(tree, source, profile, defines):
        dxbc, error = fxc.compile(layered(*tree) / source, profile, defines)
        if error:
            sys.exit(f'{source} {defines}: {error}')
        return dxbc.data

    outputs, operations = {}, []
    with tempfile.TemporaryDirectory() as tmp:
        def installed(family):
            prefix = f'shaders/sm_4_0/{family}/'
            subprocess.run([db.dbgrab, args.stock_db, 'get', prefix, tmp], check=True, stdout=subprocess.DEVNULL)
            for key in db.families[family]:
                yield prefix + key, db.registry.defines(family, key), (Path(tmp) / (prefix + key).replace('/', '__')).read_bytes()

        def replace(path, stock, tree, source, profile, defines, extra):
            offset = dxbc_at(stock)
            if build(tree, source, profile, defines) != stock[offset:]:
                sys.exit(f'{path}: the source is not the installed program')
            outputs[path] = stock[:offset] + build(tree, source, profile, defines + [SWITCH] + extra)
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(stock)})

        # the vertex programs; the levels of detail of one program must stay one bytecode
        same = {}
        for path, defines, stock in installed(VERTEX_FAMILY):
            macros = dict(defines)
            if sways(macros):
                replace(path, stock, (STOCK,), VERTEX_FAMILY, 'vs_4_0', defines, [])
                group = tuple(sorted((k, v) for k, v in macros.items() if k != 'CONFIG_LOD_INDEX' and not (macros['CONFIG_VERTEX_INPUT_TYPE'] == '11' and k == 'CONFIG_WIND_MOTION')))
                same.setdefault(group, set()).add(sha(outputs[path][dxbc_at(stock):]))
        if any(len(programs) != 1 for programs in same.values()):
            sys.exit('a vertex program differs between its levels of detail: the motion pass would not draw the G-buffer\'s depth')
        vertex = len(operations)
        stock = (args.v021d / 'files' / V021D_PATH).read_bytes()
        _, defines, _ = next(row for row in installed(VERTEX_FAMILY) if dict(row[1]) == {**dict(row[1]), 'CONFIG_VERTEX_INPUT_TYPE': '11'}
                             and all(v == '0' for k, v in row[1] if k != 'CONFIG_VERTEX_INPUT_TYPE'))
        replace(V021D_PATH, stock, (V021D, STOCK), VERTEX_FAMILY, 'vs_4_0', defines, [])

        # London's 0.42 programs: the pack's own names of vertex_base.vs (wind_motion 3), but the instanced one
        prefix = f'shaders/sm_4_0/{VERTEX_FAMILY}/'
        listed = set(db.masks[VERTEX_FAMILY])
        order = [macro for macro in db.registry.order if macro in listed]
        for op in london['operations']:
            path = op.get('path', '')
            if not path.startswith(prefix) or path in outputs:
                continue
            if op['op'] != 'add_file':
                sys.exit(f'{path}: london-v042 replaces a shipped vertex program')
            # the pack's names have one digit a macro but the vertex type's
            digits = path[len(prefix):].replace('_', ' ').split()
            macros = dict(zip(order, digits))
            if len(digits) != len(order) or macros['CONFIG_WIND_MOTION'] != '3' or macros['CONFIG_VERTEX_INPUT_TYPE'] not in ('2', '11'):
                sys.exit(f'{path}: not a 0.42 wind program')
            if macros['CONFIG_USE_INSTANCING'] == '1':
                continue
            stock = (args.london / 'files' / path).read_bytes()
            grass = macros['CONFIG_VERTEX_INPUT_TYPE'] == '11'
            outputs[path], facts = motion_vectors_042.splice(stock, 6 if grass else 9)
            motion_vectors_042.proof(stock, outputs[path], facts)
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(stock)})
        spliced = len(operations) - vertex - 1

        # the pixel programs: the shipped ones in place
        headers = {}
        for path, defines, stock in installed(PIXEL_FAMILY):
            macros = dict(defines)
            headers[(macros['CONFIG_VERTEX_INPUT_TYPE'], macros['CONFIG_ALPHA_TEST'], macros['CONFIG_TDIFFUSE'])] = (stock[:dxbc_at(stock)], defines)
            if macros['CONFIG_VERTEX_INPUT_TYPE'] in MESH_TYPES:
                replace(path, stock, (STOCK,), PIXEL_FAMILY, 'ps_4_0', defines,
                        [('SRP_MOTION_VERTEX', GRASS)] if macros['CONFIG_VERTEX_INPUT_TYPE'] == '11' else [])
        replaced = len(operations)
        # and those of the wind and displacement switches, which the motion pass now compiles with: a static's,
        # and London's 0.42 grass and coloured statics (wind_motion 3)
        switches = [(kind, pair) for kind in ('1', '2') for pair in (('1', '0'), ('2', '0'), ('0', '1'), ('1', '1'), ('2', '1'))]
        switches += [('2', ('3', '0')), ('11', ('3', '0'))]
        for (kind, (wind, displaced)), alpha, diffuse in itertools.product(switches, ('0', '1'), ('0', '1')):
            header, defines = headers.get((kind, alpha, diffuse)) or headers[(kind, '0', '0')]
            macros = {**dict(defines), 'CONFIG_ALPHA_TEST': alpha, 'CONFIG_TDIFFUSE': diffuse,
                      'CONFIG_WIND_MOTION': wind, 'CONFIG_USE_DISPLACEMENT': displaced}
            path = f'shaders/sm_4_0/{PIXEL_FAMILY}/' + name(db, PIXEL_FAMILY, macros)
            if path in outputs:
                sys.exit(f'{path}: already a shipped program')
            outputs[path] = header + build((STOCK,), PIXEL_FAMILY, 'ps_4_0', [(k, macros[k]) for k, _ in defines]
                                           + [SWITCH, ('SRP_MOTION_VERTEX', GRASS if kind == '11' else WIND)])
            operations.append({'op': 'add_file', 'path': path})

    pack = {
        'format_version': 1, 'id': 'motion-vectors', 'version': VERSION, 'target_build': '0.26g',
        'description': 'What exe patch 450 draws the motion pass with. '
                       f'{vertex} programs of vertex_base.vs (grass, statics the wind or a displacement sequence moves) and the 0.21 maps\' '
                       'grass program give their position at the frame before\'s time as one more output; '
                       f'{spliced} of London\'s 0.42 programs get it by their own instructions run a second time; '
                       f'{replaced - vertex - 1 - spliced} programs of motion_vectors_accumulation.ps write the change of uv, the class and the previous view '
                       f'depth, and {len(operations) - replaced} are added for the wind and displacement switches. '
                       'Built by srp-026g/shaders/motion_vectors_pack.py. '
                       'SHA-256 of all resources in path order ' + sha(b''.join(outputs[p] for p in sorted(outputs))),
        'base_db_sha256': STOCK_DB, 'requires': [V021D_ID, LONDON_ID], 'operations': operations,
    }
    for path, data in outputs.items():
        dest = args.out / 'files' / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {sha(manifest.read_bytes())} ({vertex} + 1 + {spliced} vertex and {replaced - vertex - 1 - spliced} pixel programs replaced, {len(operations) - replaced} added)')


if __name__ == '__main__':
    main()
