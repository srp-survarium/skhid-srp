#!/usr/bin/env python3
"""Build the standalone Bundeswehr 35 L pack from the pinned fitted mesh and Novice rig."""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'equipment-069'))
from common import bcw, equipment046, sha  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

NAME = 'srp_mountain_rucksack'
VERSION = '4'
ITEM = 1877
CELL = (17, 9)
MODEL = 'ported/bw_35l/gebirgsrucksack'
TEMPLATE = 'gameplay/items/armour/back/stk2_novice_026_back.options'
SLOT = 'models/ported/stk2_novice_026/back.skinned_model/'
CONFIG = f'gameplay/items/armour/back/{NAME}.options'
KEYS = {'name': f'st_{NAME}_name', 'description': f'st_{NAME}_desc'}


def assets(preview, novice):
    """The fitting preview supplied the skin and maps. Its skeleton and bind pose came
    from the wearer. Install all six model files under the new model's own name."""
    files = {}
    for line in (HERE / 'inputs.sha256').read_text().splitlines():
        digest, path = line.split('  ', 1)
        source = novice if path in (TEMPLATE, SLOT + 'skeleton', SLOT + 'render/bind_pose') else preview
        raw = (source / 'files' / path).read_bytes()
        if sha(raw) != digest:
            raise ValueError(f'changed input: {path}')
        if path.startswith(SLOT):
            path = f'models/{MODEL}.skinned_model/{path.removeprefix(SLOT)}'
        files[path] = raw
    settings = bcw.loads(files[f'models/{MODEL}.skinned_model/settings'])
    if settings['lod_hierrarchy']['LOD0']['surfaces'] != ['attach']:
        raise ValueError('the backpack must draw its attach surface')
    material = settings['material_settings']['attach']['material_name']
    if f'material_instances/{material}.material' not in files:
        raise ValueError(f'missing backpack material: {material}')

    config = bcw.loads(files.pop(TEMPLATE))
    config['parameters'].update(weight=0.5, faction=0, item_level=10, match_making_level=10, drop_weight=60)
    config['default_modifications'] = [1030, 1170]  # one more item slot, one more use per pocket
    config['data']['base_model'] = MODEL
    config['ui_desc'].update(icon=list(CELL), text_descriptions=KEYS,
                             props_list=[{'prop_id': 15, 'prop_value': '0.5'}])
    files[CONFIG] = bcw.dump(config)
    return files


def write_pack(preview, novice, out):
    files = assets(preview, novice)
    operations = [{'op': 'add_file', 'path': path} for path in sorted(files)]
    entry = {'cfg_name': CONFIG, 'is_stack': False, 'name': NAME, 'item_category': 4,
             'dict_id': ITEM, 'base_cost': 35000, 'is_premium': False}
    operations.append({'op': 'dictionary_add', 'table': 'items_dict', 'entries': [entry]})
    equipment = equipment046()
    for lang, source in equipment.LANGUAGES.items():
        table = equipment.catalog(source)
        strings = {key: equipment.e029.porter_text(table[key]) for key in KEYS.values()}
        operations.append({'op': 'localization_add', 'languages': [lang], 'strings': strings})
    icon = f'icons/{ITEM}.png'
    operations.append({'op': 'atlas_icons_add', 'icons': [{'row': CELL[0], 'col': CELL[1], 'source': icon}]})
    manifest = {'format_version': 1, 'id': 'mountain-rucksack', 'version': VERSION,
                'target_build': '0.26g', 'operations': operations,
                'notes': ['Bundeswehr 35 L backpack, fitted mesh v7. See scripts/mountain-rucksack.']}
    raw = (json.dumps(manifest, ensure_ascii=False, indent=2) + '\n').encode()
    out.mkdir(parents=True, exist_ok=False)
    for path, data in files.items():
        dest = out / 'files' / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    (out / 'icons').mkdir()
    (out / icon).write_bytes((HERE / f'{ITEM}.png').read_bytes())
    (out / 'pack.json').write_bytes(raw)
    raw = pack_manifest.seal(out)
    print(f'mountain-rucksack@{VERSION}: {len(files)} new files, pack.json {sha(raw)}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--preview', type=Path, required=True, help='bw35-preview-7 folder')
    parser.add_argument('--novice', type=Path, required=True, help='stk2-novice-16 folder')
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    write_pack(args.preview, args.novice, args.out)
