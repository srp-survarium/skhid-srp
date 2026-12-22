#!/usr/bin/env python3
"""vostok_glass_pack.py DB PORT FORWARD_GLASS OUT builds vostok-glass@4 (#4472).

DB is the stock resources.db, PORT the port's tile as maps-v011e ships it (PORT_SHA), FORWARD_GLASS the
forward-glass pack folder (release/content.tsv's).
Needs Wine and fxc (fxc.sh) and dbgrab (tools/re-kit/common/dbgrab, or DBGRAB). Run under tools/dev.

The 0.11 weathers' glass bricks (both window LODs of ported/v011w/level/03/antenna/antenna_base) were
one-layer glass (use_olta, ported/v011e/tiled/window/glass_tile): the G-buffer kept them on odd rows and
what is behind them on even rows, and every pass that reads a pixel with its neighbours or its depth
mixed the two layers row by row, the lines across the bricks. @3 resolved the colour at every row and
left the G-buffer's rows. Here the weathers' bricks leave the G-buffer: their material is one of their
own, ported/v011w/tiled/window/glass_tile (the edit list v011w-glass-1.json gives it to the weathers'
model), forward-glass's forward tile with the port's texture, drawn over the lit frame on every row
and lit there as those scenes light a G-buffer surface (sm_4_0/vostok_glass.h): two programs in its
lighting effect's passes, the probe pass (drawn for every probe the ambient stage blends there, exe
patch 445) and the light pass, through material_shaders' srp_pixel_shaders. The base pass stays
forward-glass's pane_base, so exe patch 433 counts the bricks among its four layers of panes.

The live day (v0.11-skhid, 0.26g's own lighting) keeps the port's tile, and every one-layer glass
keeps @3's resolve: olta_pack.py builds the two olta_blend programs.
"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'scripts/content-edit'))
from content_edit import set_string, subtree  # noqa: E402
from forward_glass_pack import compile_tail, layer_shader  # noqa: E402
from olta_pack import STOCK_DB_SHA, olta_programs  # noqa: E402
from point_light_pack import listed_pack  # noqa: E402
from recover import Db, Fxc  # noqa: E402

STOCK = 'material_instances/tiled/window/glass_tile.material'
WEATHER = 'material_instances/ported/v011w/tiled/window/glass_tile.material'
PORT_SHA = 'ec692020ad2b89abb99e00523fce31454d1974b9ffdb797b7b7e711026ef60d4'   # maps-v011e's (patch 22)
FORWARD_SHA = '712aeec47cb2c9e1325e0c1167808d65a0d5f3edbcbcbd153607b4dbf56961d9'  # forward-glass@3's tile
WINDOW = 'tiled/window/window'
TEXTURE = 'ported/v011e/' + WINDOW
FAMILIES = {'forward_lighting': 'vostok_glass_light', 'forward_probe_lighting': 'vostok_glass_probe'}
ROOT = 'shaders/sm_4_0/'
SINGLE = '_' * 67
# The brick's permutations of the two stock families (a static mesh, diffuse, normal and gloss maps):
# the programs take their defines, and the stock program's include records as their header.
KEYS = {
    'vostok_glass_probe': ('forward_probe_lighting.ps', '_____11_0___001__00___1________0_0______________0__0_0__________0__'),
    'vostok_glass_light': ('forward_lighting.ps', '____011_0___001_000___1___0____0_0______________0__0_0__________0__'),
}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def material(port, forward):
    """forward-glass's forward tile with the port's own texture and these lighting programs: the port's
    tile is read to check that the two agree, and stays as it is."""
    if sha(port) != PORT_SHA:
        raise ValueError('unexpected port material')
    if sha(forward) != FORWARD_SHA:
        raise ValueError('unexpected forward-glass material')
    original = subtree(port, 0)['material']['g_stage']['effect']
    stock = subtree(forward, 0)['material']
    if not original['use_olta']['value'] or original['use_alpha_test']['value']:
        raise ValueError('expected the one-layer port tile without cutouts')
    for name in ('texture_normal', 'texture_roughness', 'use_nmap', 'use_troughness', 'use_tfresnel',
                 'constant_fresnel', 'constant_roughness_min', 'constant_roughness_max', 'constant_diffuse',
                 'constant_specular_color_multiplier'):
        if stock['lighting']['effect'][name]['value'] != original[name]['value']:
            raise ValueError(f'the port tile differs from the stock one in {name}')
    if [round(x, 6) for x in original['constant_diffuse']['value']] != [1, 1, 1, 1]:
        raise ValueError('the programs take the tile\'s colour as 1')
    if original['texture_diffuse']['value'] != TEXTURE or original['texture_transparency']['value'] != TEXTURE:
        raise ValueError('expected the port tile to read its own window texture')
    result = bytearray(forward)
    expected = subtree(forward, 0)
    for stage, slot in [('forward', 'texture_transparency'), ('lighting', 'texture_diffuse')]:
        set_string(result, f'material/{stage}/effect/{slot}/value', WINDOW, TEXTURE)
        expected['material'][stage]['effect'][slot]['value'] = TEXTURE
    shaders = 'material/lighting/effect/srp_pixel_shaders/'
    panes = {'forward_lighting': 'pane_light', 'forward_probe_lighting': 'pane_probe'}
    for family, to in FAMILIES.items():
        set_string(result, shaders + family, panes[family], to)
        expected['material']['lighting']['effect']['srp_pixel_shaders'][family] = to
    if subtree(result, 0) != expected:
        raise ValueError('unexpected change outside the textures and the programs')
    return bytes(result)


def programs(db_path, work):
    """{path: resource} of the two lighting programs, each with forward-glass's layer tail."""
    db, compiler = Db(db_path), Fxc(2)
    tree = work / 'tree'
    shutil.copytree(HERE / 'stock/sm_4_0', tree)
    for name in ('vostok_glass.h', 'vostok_glass_light.ps', 'vostok_glass_probe.ps'):
        shutil.copy(HERE / 'sm_4_0' / name, tree / name)
    tail = compile_tail(work, False)
    out = {}
    for family, (stock, key) in KEYS.items():
        defines = [(name, value) for name, value in db.registry.defines(stock, key)
                   if name != 'GLOBAL_SHADOWMAP_QUALITY']
        compiled, error = compiler.compile(tree / f'{family}.ps', 'ps_4_0', defines)
        if error:
            sys.exit(f'{family}: {error}')
        subprocess.run([db.dbgrab, db_path, 'get', ROOT + stock + '/' + key, work / 'stock'],
                       check=True, stdout=subprocess.DEVNULL)
        original = (work / 'stock' / (ROOT + stock + '/' + key).replace('/', '__')).read_bytes()
        header = original[:4 + 264 * struct.unpack_from('<I', original)[0]]
        out[ROOT + family + '.ps/' + SINGLE] = layer_shader(header + compiled.data, tail, False)
    return out


def main():
    db, port, forward, out = map(Path, sys.argv[1:5])
    if out.exists():
        sys.exit(f'{out} already exists')
    listed_pack(forward, 'forward-glass')
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        olta = olta_programs(db, dbgrab, work / 'olta')
        files = {path: blob for path, (blob, _) in olta.items()}
        operations = [{'op': 'replace_file', 'path': path, 'base_sha256': base} for path, (_, base) in olta.items()]
        files[WEATHER] = material(port.read_bytes(), (forward / 'files' / STOCK).read_bytes())
        operations.append({'op': 'add_file', 'path': WEATHER})
        for path, blob in programs(db, work).items():
            files[path] = blob
            operations.append({'op': 'add_file', 'path': path})
    for path, blob in files.items():
        target = out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
    pack = {
        'format_version': 1, 'id': 'vostok-glass', 'version': '4', 'target_build': '0.26g',
        'description': 'The 0.11 weathers\' glass bricks (ported/v011w/tiled/window/glass_tile) drawn forward over '
                       'the frame on every row and lit as those scenes light a G-buffer surface, with exe patch '
                       '445; every one-layer glass resolved at every row (#4472). Built by '
                       'srp-026g/shaders/vostok_glass_pack.py. Files SHA-256 '
                       + sha(b''.join(files[path] for path in sorted(files))),
        'requires': ['forward-glass'], 'base_db_sha256': STOCK_DB_SHA,
        'operations': operations,
    }
    manifest = out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(sha(manifest.read_bytes()), out)


if __name__ == '__main__':
    main()
