#!/usr/bin/env python3
"""Try the 0.26g forward path on tiled/window/glass_tile alone (#4297).

Run under tools/dev with the stock resources.db, the pack folders of LAYERS
(release/content.tsv's order) and a new pack directory. The panes start from
the forward programs as those packs leave them.
The stock glass_tile_forward is a test of distortion as well as lighting.
Keep its pass layout for transparent lighting, with the tile's own optics.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'scripts/content-edit'))
from content_edit import add_value, remove_key, set_bool, set_number, set_string, subtree
from point_light_pack import listed_pack, windows

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import Program, string, uint  # noqa: E402

STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
TILE = 'material_instances/tiled/window/glass_tile.material'
LAYERS = ['v021d-forward-fog', 'forward-shadow', 'forward-alpha', 'forward-effects', 'weather-share']
TEMPLATE = 'material_instances/tiled/window/glass_tile_forward.material'
SOURCES = {
    TILE: 'da7689787851aaee2c4c8b996b8c8cf193d6c0f9cd1e4e24fd6dac4f31724d89',
    TEMPLATE: '771b765c60bcf3b099251055bdfb950d5e66cdbbf450e272b9c73a91d090a8da',
}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def forward(tile, template):
    original = subtree(tile, 0)['material']['g_stage']['effect']
    # The other glass has cutouts. Neither forward lighting program clips them.
    if not original['use_olta']['value'] or original['use_alpha_test']['value']:
        raise ValueError('expected an OLTA tile without cutouts')
    result = bytearray(template)
    for path in ('material/distortion', 'material/common/stages/distortion'):
        if not remove_key(result, path):
            raise ValueError(f'missing {path}')
    set_string(result, 'material/common/description', 'Forward test material', 'Glass tile')
    for stage in ('forward', 'lighting'):
        set_bool(result, f'material/{stage}/two_sided/value', True, original['two_sided']['value'])
    effect = 'material/lighting/effect/'
    set_string(result, effect + 'texture_roughness/value', 'tiled/window/window',
               original['texture_roughness']['value'])
    for name in ('constant_fresnel', 'constant_roughness_max'):
        old = subtree(template, 0)['material']['lighting']['effect'][name]['value']
        set_number(result, effect + name + '/value', old, original[name]['value'], as_float=True)

    # Read back the live tables. The base pass attenuates the background. Both
    # additive passes already multiply diffuse light by t_base.a, so sampling
    # this same alpha again as t_transparency there would square the coverage.
    m = subtree(result, 0)['material']
    base, light = (m[stage]['effect'] for stage in ('forward', 'lighting'))
    assert m['common']['stages'] == {'forward': 1, 'lighting': 1}
    assert set(m) == {'instance', 'common', 'forward', 'lighting'}
    assert m['forward']['two_sided'] == m['lighting']['two_sided'] == original['two_sided']
    assert not m['forward']['draw_to_gbuffer']['value']
    assert not m['forward']['force_pre_distortion']['value']
    assert base['effect_id'] == 'forward_default' and base['blend_mode']['value'] == 1
    assert light['effect_id'] == 'lighting_default' and light['blend_mode']['value'] == 2
    assert base['use_ttransparency']['value'] and not light['use_ttransparency']['value']
    assert base['constant_transparency']['value'] == light['constant_transparency']['value'] == 1
    assert base['texture_transparency'] == light['texture_diffuse'] == original['texture_transparency']
    assert not base['use_temissive']['value'] and not base['use_uv_distortion']['value']
    assert base['constant_emissive_multiplier']['value'] == 0
    for name in ('texture_diffuse', 'texture_normal', 'texture_roughness', 'use_tdiffuse', 'use_nmap',
                 'use_troughness', 'use_tfresnel', 'constant_fresnel', 'constant_roughness_min',
                 'constant_roughness_max', 'constant_diffuse', 'constant_specular_color_multiplier'):
        assert light[name]['value'] == original[name]['value'], name
    # The tile is the only consumer of these families. Its base and probe
    # have a single permutation. Direct light keeps all four shadow qualities.
    add_value(result, 'material/forward/effect', 'srp_pixel_shader',
              {'from': 'forward_base', 'to': 'pane_base'})
    add_value(result, 'material/lighting/effect', 'srp_pixel_shaders',
              {'forward_lighting': 'pane_light', 'forward_probe_lighting': 'pane_probe'})
    marked = subtree(result, 0)['material']
    assert marked['forward']['effect']['srp_pixel_shader']['to'] == 'pane_base'
    assert marked['lighting']['effect']['srp_pixel_shaders'] == {
        'forward_lighting': 'pane_light', 'forward_probe_lighting': 'pane_probe'}
    return result


def layer_shader(resource, compiled, collect):
    """Add the matching HLSL tail after the complete live weather branch."""
    p = Program(resource)
    tail = Program(bytes(4) + compiled)
    # Both programs receive SV_Position in v0, unused on the original.
    signature = p.chunks[b'ISGN']
    if (p.version != 0x40 or tail.version != 0x40 or
            string(signature, uint(signature, 8)) != 'SV_Position' or
            struct.unpack_from('<4IBB', signature, 12) != (0, 1, 3, 0, 15, 0)):
        raise ValueError('expected ps_4_0 and an unused v0 position')
    ret = [0x0100003e]
    if p.ops[-1] != ret or sum(op[0] & 2047 == 62 for op in p.ops) != 1:
        raise ValueError('expected a single exit')
    at = next(i for i, op in enumerate(tail.ops) if op[0] == 0x02000068)
    declarations = tail.ops[:at]
    reads = [126] if collect else [126, 127]
    if declarations != ([[0x04001858, 0x107000, slot, 0x5555] for slot in reads] +
                        [[0x04002064, 0x101032, 0, 1], [0x03001062, 0x1010f2, 1],
                         [0x03001062, 0x101042, 2], [0x03000065, 0x1020f2, 0]]):
        raise ValueError('unexpected glass_layers.ps bindings')
    if any(op[2] >= 126 for op in p.ops if op[0] & 2047 == 88):
        raise ValueError('occupied texture slots')
    signature[29] = tail.chunks[b'ISGN'][29]
    # The renderer binds the two textures directly. Keep the engine's
    # reflection table for material textures and constant buffers unchanged.
    pos = next(i for i, op in enumerate(p.ops) if op[0] & 2047 == 98)
    p.ops[pos:pos] = declarations[:len(reads) + 1]
    # The static mesh VS computes view Z once (TEXCOORD4, v5.z).
    view = 8 + 5 * 24
    if (string(signature, uint(signature, view)) != 'TEXCOORD' or
            struct.unpack_from('<4IB', signature, view+4) != (4, 0, 3, 5, 15)):
        raise ValueError('expected full static mesh TEXCOORD4')
    if not signature[view+21] & 4:
        if signature[view+21]:
            raise ValueError('unexpected partial TEXCOORD4')
        signature[view+21] = 4
        slot = next(i for i, op in enumerate(p.ops) if op[0] & 2047 == 98 and op[2] > 5)
        p.ops.insert(slot, [0x03001062, 0x101042, 5])
    saved = p.temp()
    if saved < tail.ops[at][1]:
        raise ValueError('not enough temporary registers')
    body = next(i for i, op in enumerate(p.ops) if op[0] == 0x02000068) + 1
    stores = []
    for op in p.ops[body:]:
        if len(op) > 2 and op[1] & 0xfffff00f == 0x102002 and op[2] == 0:
            stores.append((op[1] >> 4) & 15)
            op[1] &= ~0xff000
            op[2] = saved
    if not stores or sorted(stores) != [7] * (len(stores) // 2) + [8] * (len(stores) // 2):
        raise ValueError('expected paired colour and opacity writes')
    # The helper receives the old o0 as TEXCOORD0. Read it from saved
    # instead of v1, which remains a real interpolator in the material.
    epilogue = tail.ops[at + 1:]
    operands = []
    depths = 0
    for op in epilogue:
        for i in range(1, len(op) - 1):
            if op[i:i+2] == [0x10102a, 2]:
                depths += 1
                op[i+1] = 5
            if op[i] & 0xfffff000 == 0x101000 and op[i + 1] == 1:
                operands.append(op[i])
                op[i] &= ~0xff000
                op[i + 1] = saved
    if depths != 1 or operands != ([0x10103a, 0x101e46] if collect else [0x101246, 0x10103a]):
        raise ValueError(f'unexpected colour reads: {list(map(hex, operands))}')
    p.ops[-1:] = epilogue
    return p.finish()


def compile_tail(work, collect):
    path = work / 'pane.dxbc'
    subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/E', 'main', '/T', 'ps_4_0',
                    '/D', f'COLLECT={int(collect)}', '/Fo', windows(path),
                    windows(HERE / 'sm_4_0/glass_layers.ps')], check=True)
    return path.read_bytes()


def installed(folders):
    """{path: file} of the forward programs as the packs leave them, each replace checked."""
    files = {}
    for folder, name in zip(folders, LAYERS, strict=True):
        for op in listed_pack(folder, name)['operations']:
            path = op.get('path', '')
            parts = path.split('/')
            if len(parts) != 4 or parts[2] not in ('forward_base.ps', 'forward_lighting.ps', 'forward_probe_lighting.ps'):
                continue
            if path in files and (op['op'] != 'replace_file' or op['base_sha256'] != sha(files[path].read_bytes())):
                raise ValueError(f'{name}: {path} is not over the program under it')
            files[path] = folder / 'files' / path
    return files


def shaders(work, folders):
    base = lights = installed(folders)
    root = 'shaders/sm_4_0/'
    single = '_' * 67
    capture = compile_tail(work, True)
    attenuate = compile_tail(work, False)
    base_key = '______0________1_010__1________0_0__________0_0_0__000_0________0__'
    probe_key = '_____11_0___001__00___1________0_0______________0__0_0__________0__'
    yield root + 'pane_base.ps/' + single, layer_shader(
        base[root + 'forward_base.ps/' + base_key].read_bytes(), capture, True)
    yield root + 'pane_probe.ps/' + single, layer_shader(
        lights[root + 'forward_probe_lighting.ps/' + probe_key].read_bytes(), attenuate, False)
    for quality in range(4):
        key = f'____{quality}11_0___001_000___1___0____0_0______________0__0_0__________0__'
        program = lights[root + 'forward_lighting.ps/' + key].read_bytes()
        yield root + 'pane_light.ps/____' + str(quality) + '_' * 62, layer_shader(program, attenuate, False)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock_db', type=Path)
    parser.add_argument('folders', type=Path, nargs=len(LAYERS), help=', '.join(LAYERS))
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    with tempfile.TemporaryDirectory() as work:
        sources = {}
        for path, digest in SOURCES.items():
            subprocess.run([dbgrab, args.stock_db, 'get', path, work], check=True, stdout=subprocess.DEVNULL)
            data = (Path(work) / path.replace('/', '__')).read_bytes()
            if sha(data) != digest:
                parser.error(f'unexpected 0.26g {path}')
            sources[path] = data
        programs = dict(shaders(Path(work), args.folders))
    data = forward(sources[TILE], sources[TEMPLATE])
    pack = {
        'format_version': 1, 'id': 'forward-glass', 'version': '3', 'target_build': '0.26g',
        'description': '0.26g forward glass with two pairs of layers. Built by '
                       'srp-026g/shaders/forward_glass_pack.py. Material and shaders SHA-256 '
                       + sha(data + b''.join(programs.values())),
        'requires': LAYERS,
        'base_db_sha256': STOCK_DB,
        'operations': [
            {'op': 'replace_file', 'path': TILE, 'base_sha256': SOURCES[TILE]},
            {'op': 'config_set', 'path': 'shaders/masks',
             'values': {'pane_light': {'table': {'ps': ['GLOBAL_SHADOWMAP_QUALITY']}}}},
            *({'op': 'add_file', 'path': path} for path in programs),
        ],
    }
    for name, blob in {TILE: data, **programs}.items():
        out = args.out / 'files' / name
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_bytes(blob)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {sha(manifest.read_bytes())}')


if __name__ == '__main__':
    main()
