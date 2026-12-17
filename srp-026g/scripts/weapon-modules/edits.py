#!/usr/bin/env python3
"""The guns' edit lists: ../content-edit/remodel-069-1.json, weapon-modules-1.json and
weapon-modules-fits-1.json.

usage: python3 -I edits.py <players' files> [<modules-069d.json>]
       python3 -I edits.py --check [<modules-069d.json>]

<players' files>     the players' gameplay/db_static_dictionaries and gameplay/items/weapons/*
<modules-069d.json>  the record of the full weapon-modules build (in the pack's folder): every gun's
                     fits; weapon-modules-fits-1.json is written only with it
For each row of ../remodel-069/items.tsv (a live gun item, its config, its live model, its remodel):
- remodel-069-1.json: the config's object/model becomes its remodel (the whole body), that key alone
  (set_string: the skeleton keeps the live one, which half the guns name with the same path);
- weapon-modules-1.json: data/srp_gun, the item's own dict id: the gun's record in the modules table
  (docs/notes/attachments.md, "What the core needs of the content", 5). A config without a data
  table gets one.
- weapon-modules-fits-1.json: in the dictionary an items_compatibility row (weapon, item) for every
  muzzle device and grip the gun takes in the built table (the record's fits; a premium item's are
  its own rows): what the lobby's Attachments window lists by, as for scopes (weapon_scopes.md). A
  row's name is its own, compatibility_<item><weapon, five digits>, as the scope rows'. The scope
  rows are the scopes lane's (../scope-fits). srp reads compatibility only for a kit's ammo slots.
  An id of ids.tsv that fits no gun gets no row and no item (the VSSK's barrels 2652-2655, the own
  foregrips 2667, 2669, 2670). Made again whenever the table's fits change (a pack version).
"""
import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent


def module_ids(kinds):
    modules = {}
    for line in (HERE / 'ids.tsv').read_text().splitlines():
        if line and not line.startswith('#'):
            module, dict_id, kind, _ = line.split('\t')
            if kind in kinds:
                modules[module] = int(dict_id)
    return modules


def compatible(record, items, ids, taken):
    """The items_compatibility rows: (weapon dict id, item dict id) of every muzzle and grip fit."""
    modules = module_ids(('muzzle', 'grip'))
    assert set(items) == set(record['items']), 'the record is not of every gun of items.tsv (a quick build?)'
    pairs = set()
    for item, (_, donor) in record['items'].items():
        gun = record['guns'][donor]
        for fit in gun['plan']['fits']:
            if fit['kind'] in ('muzzle', 'grip'):
                pairs.add((ids[item], modules[fit['module']]))
    rows = [{'files': ['gameplay/db_static_dictionaries'], 'table': 'items_compatibility',
             'key': f'compatibility_{module}{weapon:05d}', 'value': {'first_item': weapon, 'second_item': module}}
            for weapon, module in sorted(pairs, key=lambda p: (p[1], p[0]))]
    assert not {r['key'] for r in rows} & taken, 'a compatibility row is there already'
    unused = sorted(set(modules.values()) - {module for _, module in pairs})
    return rows, unused


def listed_record():
    """The record beside the weapon-modules pack release/content.tsv lists (the main checkout's
    private/content-packs), as scope-fits/modules_edit.py finds it."""
    root = HERE.parents[2]
    (version,) = re.findall(r'^pack	weapon-modules@([^	]+)	', (root / 'release/content.tsv').read_text(), re.M)
    common = subprocess.run(['git', '-C', str(root), 'rev-parse', '--path-format=absolute', '--git-common-dir'],
                            check=True, capture_output=True, text=True).stdout.strip()
    return Path(common).parent / 'private/content-packs' / f'weapon-modules-{version}.modules-069d.json'


def tactical_models(ak74):
    """The pack's sixteen AK-74 bodies, keyed in the original v101 order."""
    suffixes = ('_pair', '_long', '_bipod', '_stock')
    assert ak74['base'] == 2296
    assert [(s['slot'], s['parts']) for s in ak74['slots']] == [(7, [2682]), (8, [2683]), (9, [2685]), (10, [2686])]
    models, combinations = [], {}
    for bits, gun in enumerate([*range(2296, 2300), *range(2301, 2313)]):
        chosen = [i for i in range(len(suffixes)) if bits & 1 << i]
        models.append('ak74_tactical' + ''.join(suffixes[i] for i in (1, 0, 2, 3) if i in chosen))
        if chosen:
            combinations[gun] = [ak74['slots'][i]['parts'][0] for i in chosen]
    assert len(ak74['bodies']) == len(ak74['legacy']) == len(combinations)
    assert {row['gun']: row['parts'] for row in ak74['bodies']} == combinations
    assert {row['id']: row['parts'] for row in ak74['legacy']} == combinations
    return models


def check_tactical(record):
    """All prebuilt bodies must take the same attachments as the one shop weapon."""
    plan = json.loads((HERE.parent / 'content-edit/weapons-stk2-items-1.json').read_text())
    config = json.loads((HERE.parent / 'content-edit/weapons-stk2-config-1.json').read_text())
    sets = {entry['key']: entry for entry in config['part_sets']}
    names = tactical_models(sets['ak74'])
    item, = (op['values'] for op in plan['add_entry'])
    assert item['dict_id'] == sets['ak74']['base'] and item['name'] == names[0]
    assert item['cfg_name'] == config['copy'][0]['to']
    rpd = sets['rpd']
    assert rpd['base'] == 77 and rpd['bodies'] == [{'gun': 2300, 'parts': [2684]}]
    assert rpd['legacy'] == [{'id': 2300, 'parts': [2684]}]
    assert record['guns']['rpd']['plan']['fits'] == record['guns']['rpd_bipod']['plan']['fits']
    modules = module_ids(('scope', 'muzzle', 'grip'))
    def choices(name):
        return {modules[f['module']] for f in record['guns'][name]['plan']['fits']}
    allowed = choices(names[0])
    assert all(choices(name) == allowed for name in names)
    expected = {(item['dict_id'], choice) for choice in allowed | {217, 331}}
    actual = [(row['value']['first_item'], row['value']['second_item']) for row in plan['add_value']]
    if sorted(actual) != sorted(expected):
        sys.exit('weapons-stk2-items-1.json must include each module and both ammo items once for the AK-74')
    print(f'weapons-stk2-items-1.json: {len(actual)} compatibility rows')


def check(record_path):
    """weapon-modules-fits-1.json is the record's fits: its rows, weapon by the record's own dict ids."""
    record = json.loads(record_path.read_text())
    check_tactical(record)
    items = [line.split('	')[0] for line in (HERE.parent / 'remodel-069/items.tsv').read_text().splitlines()
             if line and not line.startswith('#')]
    ids = {item: dict_id for item, (dict_id, _) in record['items'].items()}
    want, _ = compatible(record, items, ids, set())
    have = json.loads((HERE.parent / 'content-edit/weapon-modules-fits-1.json').read_text())['add_value']
    if have != want:
        extra = {r['key'] for r in have} - {r['key'] for r in want}
        missing = {r['key'] for r in want} - {r['key'] for r in have}
        sys.exit(f'weapon-modules-fits-1.json is not the rows of the record {record_path.name}: {len(missing)} '
                 f'missing, {len(extra)} more (python3 -I edits.py <the players files> {record_path})')
    print(f'weapon-modules-fits-1.json: the {len(want)} rows of {record_path.name}')


def main():
    if '--check' in sys.argv:
        rest = [a for a in sys.argv[1:] if a != '--check']
        return check(Path(rest[0]) if rest else listed_record())
    sys.path.insert(0, str(HERE.parent / 'sight-alignment'))
    import model as cfgs  # the players' files (NumPy)
    live = Path(sys.argv[1])
    record = json.loads(Path(sys.argv[2]).read_text()) if len(sys.argv) > 2 else None
    dictionary = cfgs.config(live / 'gameplay/db_static_dictionaries')
    ids = {r['name']: r['dict_id'] for r in dictionary['items_dict']}
    rows = [line.split('\t') for line in (HERE.parent / 'remodel-069/items.tsv').read_text().splitlines()
            if line and not line.startswith('#')]
    models, guns = [], []
    for item, config, live_model, _, remodel in rows:
        cfg = cfgs.config(live / config)
        assert cfg['object']['model'] == live_model, (item, cfg['object']['model'])
        models.append({'file': config, 'path': 'object/model', 'from': live_model, 'to': remodel})
        if 'data' in cfg:
            assert 'srp_gun' not in cfg['data'], item
            guns.append({'files': [config], 'table': 'data', 'key': 'srp_gun', 'value': ids[item]})
        else:
            guns.append({'files': [config], 'table': '', 'key': 'data', 'value': {'srp_gun': ids[item]}})
    out = HERE.parent / 'content-edit'
    (out / 'remodel-069-1.json').write_text(json.dumps({
        '_about': "Every live gun on 0.69d0's model (pack weapon-modules, docs/notes/remodel-069.md): each weapon "
                  "config's object/model set to its remodel's whole body, weapons/remodel_069/<0.69d0 item>/<0.69d0 "
                  "item> (remodel-069/items.tsv; made by weapon-modules/edits.py). That key alone (set_string): the "
                  "configs keep everything else, the skeleton too, which 52 guns name with the same path as their "
                  "model and the remodel bodies keep bone for bone.",
        'set_string': models}, indent=1) + '\n')
    (out / 'weapon-modules-1.json').write_text(json.dumps({
        '_about': "Each gun names its record of the modules table (gameplay/weapon_modules.srpm, pack "
                  "weapon-modules): data/srp_gun, the weapon item's own dict id (docs/notes/attachments.md; made by "
                  "weapon-modules/edits.py; after the weapon-camo lists, which make data).",
        'add_value': guns}, indent=1) + '\n')
    print(f'{len(models)} guns')
    if record is None:
        return
    compat, unused = compatible(record, [r[0] for r in rows], ids, set(dictionary['items_compatibility']))
    (out / 'weapon-modules-fits-1.json').write_text(json.dumps({
        '_about': f"The {len(compat)} items_compatibility rows of the muzzle devices and grips with the guns that "
                  "take them in the modules table (the record of the weapon-modules pack's build), for the lobby's "
                  "Attachments window, as the scopes' rows (made by weapon-modules/edits.py).",
        'add_value': compat}, indent=1) + '\n')
    print(f'{len(compat)} compatibility rows; ids that fit no gun: {unused}')


if __name__ == '__main__':
    main()
