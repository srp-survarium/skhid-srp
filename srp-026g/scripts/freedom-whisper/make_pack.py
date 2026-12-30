#!/usr/bin/env python3
"""Build freedom-whisper@1 from the approved Freedom 01 Right fitting.

--source is the private freedom-game folder. Only the outfit draws, their
materials and maps, seven gear configs and their 171 x 83 icons are inputs.
The items table supplies the hood's form link. The composer generates the
dictionary, set, translations and movie over the player's existing content.
The fitting's starting kits, full dictionary and movie must stay local.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'research-mode'))
import bcw  # noqa: E402

PACK = 'freedom-whisper'
SLOTS = ('helmet', 'mask', 'torso', 'back', 'legs', 'gloves', 'boots')
# Dictionary ID, name, equipped slot, icon row in column 11.
PIECES = (
    (1941, 'fr06_field', 'torso', 3),
    (1942, 'fr06_raised', 'helmet', 1),
    (1943, 'fr06_covered', 'helmet', 2),
    (1944, 'fr06_cape', 'back', 4),
    (1945, 'fr06_trousers', 'legs', 5),
    (1946, 'fr06_hands', 'gloves', 6),
    (1947, 'fr06_boots', 'boots', 7),
)
PREFIXES = tuple(key + '/ported/fr01r06/' for key in ('models', 'material_instances', 'textures'))


def verified(path, want):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != want:
        raise ValueError(f'File differs from the accepted fitting: {path}')
    return data


def hood_stats(item, state):
    """Remove only the labels, atlas position and selected cloth model, including on alternate heads."""
    ui = item['ui_desc']
    del ui['icon'], ui['text_descriptions']
    for index in range(10):
        data = item['data' if index == 0 else f'data_head_{index}']
        if data['additional_model_slots'] != ['mask']:
            raise ValueError(f'{state}: the respirator must occupy the mask slot on head {index}')
        cloth = {'base_model': 'ported/fr01r06/fr06_' + state, 'part_name': 'fr06_' + state + '_s'}
        data['additional_models'].remove(cloth)
    return item


def write_pack(source, out):
    mounted = json.loads((source / 'stage/verified.json').read_text())['source']
    prices = {i['id']: i['base_cost'] for i in json.loads((source / 'stage/equipment.json').read_text())['items']}
    cards = json.loads((source / 'prerenders/manifest.json').read_text())
    root = source / 'packs/freedom-fitting-1/files'
    assets = {path: root / path for path in mounted if path.startswith(PREFIXES)}
    if len(assets) != 217 or any('..' in Path(path).parts for path in assets):
        raise ValueError('Expected the 217 fitted assets, including wrist and leg cuts')
    badge = 'models/ported/fr01r06/fr06_badge.skinned_model/settings'
    material = bcw.load(assets[badge])['material_settings']['fr06_badge_s']['material_name']
    if material != 'ported/freedom_026/torso':
        raise ValueError('The shield must use the Freedom exoskeleton material')

    entries, icons, images, hoods = [], [], {}, []
    for ident, name, slot, row in PIECES:
        path = f'gameplay/items/armour/{slot}/{name}.options'
        assets[path] = source / 'local/inputs' / path
        item = bcw.loads(verified(assets[path], mounted[path]))
        if item['ui_desc']['icon'] != [row, 11] or item['ui_desc']['text_descriptions']['name'] != f'st_srp_{name}_name':
            raise ValueError(f'{name}: wrong icon or text key')
        if name == 'fr06_field':
            props = {p['prop_id']: p['prop_value'] for p in item['ui_desc']['props_list']}
            if props != {194: '84', 195: '77', 196: '72', 8: '30', 15: '8.5'}:
                raise ValueError('The jacket card must show front, back and arm protection separately')
        if slot == 'gloves' and item['default_modifications'] != [1472]:
            raise ValueError('The gloves keep +8% chambering speed')
        if slot == 'helmet':
            hoods.append(hood_stats(item, name.removeprefix('fr06_')))
        icon = f'icons/{ident}.png'
        images[icon] = verified(source / f'prerenders/{ident}.png', cards[str(ident)]['sha256'])
        if images[icon][:8] != b'\x89PNG\r\n\x1a\n' or struct.unpack_from('>II', images[icon], 16) != (171, 83):
            raise ValueError(f'{name}: expected a 171 x 83 inventory PNG')
        icons.append({'row': row, 'col': 11, 'source': icon})
        entries.append({'cfg_name': path, 'is_stack': False, 'name': name, 'item_category': SLOTS.index(slot) + 1,
                        'dict_id': ident, 'base_cost': prices[ident], 'is_premium': False})
    if hoods[0] != hoods[1] or prices[1942] != prices[1943] or images['icons/1942.png'] == images['icons/1943.png']:
        raise ValueError('The hood must have identical stats and two different portraits')

    # Pin every file the private pack contains through the manifest in release/content.tsv.
    digest = hashlib.sha256()
    out.mkdir(parents=True)
    for path in sorted(assets):
        data = verified(assets[path], mounted[path])
        dest = out / 'files' / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
        digest.update(('files/' + path).encode() + b'\0' + hashlib.sha256(data).digest())
    (out / 'icons').mkdir()
    for path, data in sorted(images.items()):
        (out / path).write_bytes(data)
        digest.update(path.encode() + b'\0' + hashlib.sha256(data).digest())
    operations = [{'op': 'add_file', 'path': path} for path in sorted(assets)]
    operations.append({'op': 'dictionary_add', 'table': 'items_dict', 'entries': entries})
    operations.append({'op': 'atlas_icons_add', 'icons': icons})
    manifest = {'format_version': 1, 'id': PACK, 'version': '1', 'target_build': '0.26g',
                'operations': operations,
                'notes': ['Whisper of Freedom. Six pieces, two cosmetic hood positions.',
                          'Source files SHA-256 ' + digest.hexdigest()]}
    raw = (json.dumps(manifest, ensure_ascii=False, indent=2) + '\n').encode()
    (out / 'pack.json').write_bytes(raw)
    print(f'{PACK}@1  {len(operations)} operations  pack.json {hashlib.sha256(raw).hexdigest()}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    write_pack(args.source, args.out)
