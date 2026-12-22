#!/usr/bin/env python3
"""Try the 0.26g forward path on tiled/window/glass_tile alone (#4297).

Run under tools/dev with the stock resources.db and a new pack directory.
The stock glass_tile_forward is a test of distortion as well as lighting.
Keep its pass layout for transparent lighting, with the tile's own optics.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'scripts/content-edit'))
from content_edit import remove_key, set_bool, set_number, set_string, subtree

STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
TILE = 'material_instances/tiled/window/glass_tile.material'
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
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock_db', type=Path)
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
    data = forward(sources[TILE], sources[TEMPLATE])
    pack = {
        'format_version': 1, 'id': 'forward-glass', 'version': '1', 'target_build': '0.26g',
        'description': 'One 0.26g glass tile lit in forward. Built by srp-026g/shaders/forward_glass_pack.py. '
                       'Material SHA-256 ' + sha(data),
        'base_db_sha256': STOCK_DB,
        'operations': [{'op': 'replace_file', 'path': TILE, 'base_sha256': SOURCES[TILE]}],
    }
    out = args.out / 'files' / TILE
    out.parent.mkdir(parents=True)
    out.write_bytes(data)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {sha(manifest.read_bytes())}')


if __name__ == '__main__':
    main()
