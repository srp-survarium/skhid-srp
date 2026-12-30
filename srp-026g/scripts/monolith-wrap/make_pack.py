#!/usr/bin/env python3
"""Build Monolith "Veil" from the private fitted head and the shipped Reliquary pack.

The fitting saves the three model draws, the two new materials and their maps under
files/ and renders the 171 by 83 shop icon at icons/1938.png. The hoses and canister
keep the existing mask material. The old pack supplies the player head choices and
the level-three Independent helmet template. Never copy the body into this pack.
"""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'research-mode'))
import bcw  # noqa: E402

NAME = 'm04l_helmet'
CONFIG = f'gameplay/items/armour/helmet/{NAME}.options'
ICON = 'icons/1938.png'
ROW, COL = 8, 10
PREFIX = 'ported/m04l/m04l_'
SURFACES = ('hood', 'face', 'service')
ROLES = ('diffuse', 'normal', 'roughness', 'fresnel')


def model(part):
    return {'base_model': PREFIX + part, 'part_name': f'm04l_{part}_s'}


def helmet(reliquary):
    """Keep the original slot, level and face options. Replace only the equipped helmet."""
    item = bcw.load(reliquary / 'files/gameplay/items/armour/helmet/m02l_helmet.options')
    item['parameters']['weight'] = 4.5
    for hit in ('brain', 'face'):
        for kind, protection in item['hit_params'][hit]['hit_types'].items():
            protection['armor'] = 0.72 if kind in ('slash', 'ranged', 'explosive') else 0.80
    for index in range(10):
        data = item['data' if index == 0 else f'data_head_{index}']
        if data['additional_model_slots'] != ['mask'] or bool(data.get('remove_head_model')) != bool(index):
            raise ValueError(f'Unexpected head {index} in the Reliquary template')
        extra = [model(part) for part in SURFACES[1:]]
        if index:
            face = data['additional_models'][-1]
            if not face['base_model'].startswith('ported/faces/'):
                raise ValueError(f'Expected a player face for head {index}')
            extra.append(face)
        data.update(model('hood'), additional_models=extra)
    ui = item['ui_desc']
    ui['text_descriptions'] = {'name': f'st_srp_{NAME}_name', 'description': f'st_srp_{NAME}_desc'}
    ui['icon'] = [ROW, COL]
    for prop in ui['props_list']:
        prop['prop_value'] = {6: '72', 8: '80', 15: '4.5'}[prop['prop_id']]
    return bcw.dump(item)


def assets(source, reliquary):
    for part in SURFACES:
        draw = model(part)
        folder = 'models/' + draw['base_model'] + '.skinned_model/'
        surface = draw['part_name']
        settings = bcw.load(source / 'files' / folder / 'settings')
        material = settings['material_settings'][surface]['material_name']
        expected = 'ported/m02f6/m02f6_mask' if part == 'service' else PREFIX + part
        if material != expected:
            raise ValueError(f'{surface} selects {material} instead of {expected}')
        for path in ('settings', 'skeleton', 'render/bind_pose', 'render/export_properties',
                     f'render/{surface}/export_properties', f'render/{surface}/converted_model'):
            yield folder + path
        root = reliquary if part == 'service' else source
        instance = f'material_instances/{material}.material'
        effect = bcw.load(root / 'files' / instance)['material']['g_stage']['effect']
        if root == source:
            yield instance
        for role in ROLES:
            name = material + '_' + role
            if effect['texture_' + role]['value'] != name:
                raise ValueError(f'Unexpected {role} on {surface}')
            for ext in ('.dds', '.options'):
                path = 'textures/' + name + ext
                if not (root / 'files' / path).is_file():
                    raise FileNotFoundError(path)
                if root == source:
                    yield path


def write_pack(source, reliquary, out):
    paths = sorted(assets(source, reliquary))
    icon = (source / ICON).read_bytes()
    if icon[:8] != b'\x89PNG\r\n\x1a\n' or struct.unpack_from('>II', icon, 16) != (171, 83):
        raise ValueError('Expected the 171 by 83 equipment icon')
    config = helmet(reliquary)
    out.mkdir(parents=True)
    for path in paths:
        (out / 'files' / path).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source / 'files' / path, out / 'files' / path)
    (out / 'files' / CONFIG).parent.mkdir(parents=True)
    (out / 'files' / CONFIG).write_bytes(config)
    (out / 'icons').mkdir()
    (out / ICON).write_bytes(icon)
    row = {'cfg_name': CONFIG, 'is_stack': False, 'name': NAME, 'item_category': 1,
           'dict_id': 1938, 'base_cost': 75000, 'is_premium': False}
    operations = [{'op': 'add_file', 'path': path} for path in [*paths, CONFIG]]
    operations.append({'op': 'dictionary_add', 'table': 'items_dict', 'entries': [row]})
    operations.append({'op': 'atlas_icons_add', 'icons': [{'row': ROW, 'col': COL, 'source': ICON}]})
    manifest = {'format_version': 1, 'id': 'monolith-wrap', 'version': '1', 'target_build': '0.26g',
                'operations': operations,
                'notes': ['Monolith "Veil" wrapped helmet. Uses the Reliquary body and mask material.']}
    raw = (json.dumps(manifest, ensure_ascii=False, indent=2) + '\n').encode()
    (out / 'pack.json').write_bytes(raw)
    print(f'monolith-wrap@1  {len(operations)} operations  pack.json {hashlib.sha256(raw).hexdigest()}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', required=True, type=Path)
    parser.add_argument('--reliquary', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    write_pack(args.source, args.reliquary, args.out)
