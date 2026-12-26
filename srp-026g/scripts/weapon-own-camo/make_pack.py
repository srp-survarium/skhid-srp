#!/usr/bin/env python3
"""make_pack.py: the content pack of the weapons' own camouflages (docs/notes/weapon-camo.md, "A
weapon's own camouflage") and the edit list of their pairs.

usage: python3 make_pack.py --template <stock camo_new_year.options> --icons <render_paints.py --lobby folder>
                            --record <weapon-modules build record> --out <packs folder>/weapon-own-camo-<version>
       (Pillow: nix-shell -p 'python3.withPackages(p: [p.numpy p.pillow])')

--template  gameplay/items/upgrades/camouflages/premium/camo_new_year.options of the stock
            resources.db (its sha256 is checked): the item config every camouflage is made of.
--icons     the lobby icons ../wiki/render_paints.py --lobby draws, <name>.<side>.png for each of
            SHEETS: the weapon in its paint as the site draws it, across the cell, centred.
--record    the weapon-modules pack's build record (<pack>.modules-069d.json): each gun's body and
            the gun whose fits it takes, and each paint's record (its `paints`).

camouflages.tsv is the source: a row an item, but for the rows of held.tsv (no item for now). Its
`weapon` is the live gun it goes on, its `body` the model that is that weapon in this paint, a
gun of the weapon-modules pack (its sidecar's, or sidecar.py's paints-069d.json): 0.69d0's own model
of the paint, with the weapon's fits; or a hand-painted body (a folder here, painted.py: the
weapon's own model in other maps). The
table (gameplay/weapon_modules.srpm) has a record for each camouflage, keyed by its own dict id
(resource-porter's port-modules --paints). The item's modification sets two keys of the weapon
wearing it, and nothing else is read:

    object/model   the body's whole model (drawn with nothing fitted)
    data/srp_gun   the camouflage's record of the table (the body's bare model, its own parts in
                   the paint, the weapon's fits)

so the game draws the weapon as that body, fitted or not, with no bake and no code of its own. The
pack holds the item configs (0.26g's New Year camouflage with the id, the modification, the name
key, the icon cell and the drop of an atlas camouflage: drp_camo, weight 160, 1 silver), the
dictionary rows and the icons (the camouflage atlas's 140 px cells, as every camouflage's: the weapon
in the paint, the site's picture; @10 and before, a disc and a square of the paint's texture). ../content-edit/weapon-own-camo-1.json, written beside, pairs each with its weapon in
items_compatibility: the pair is what makes it that weapon's own, for srp (survarium::v026g::dictionary::OwnCamouflages) and for the lobby (UpgradeWindow.ownCamouflages).

A body must take every fit of its weapon (takes_weapon_fits): srp accepts
a fit by the weapon, the game resolves it by the body's record.
"""
import argparse
import csv
import hashlib
import json
import sys
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'content-edit'))
import content_edit as ce  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

PACK_ID = 'weapon-own-camo'
VERSION = '31'
# The ids are the camouflage atlas's after its own (2800..3259 are its to grow into): the icon's
# cell follows from the id by the atlas's rule (camo-atlas/icons.py), so no two items share one.
ATLAS_FIRST = 2800
# 3400..3459 are the armour paints. Weapon part forms start at 3501.
FIRST_ITEM = 3260
WEAPON_IDS = (range(FIRST_ITEM, 3400), range(3460, 3500))
FIRST_MOD = 132000
PRICE = 1
CONFIGS = 'gameplay/items/upgrades/camouflages/own/'
TEMPLATE = dict(sha256='6f4c32c193669ffb97c3b1ddaaf0bf260df5dfbb0463033ba46bb238b935c86c', modification=130015,
                key='st_camo_new_year', icon=(1, 7), texture='character/human/camo/premium/new_year')
MOVIE = 'flash_movies/lobby_menu.swf'
# (atlas, its cell's side): the 140 px cells, which the lobby's lists show the middle of (140 x 76,
# LobbyMenu's "camo") and the window's slot whole; the 72 px ones, which the lobby reads no more,
# for the site's cut of every camouflage's cell (../wiki/build_icons.py).
SHEETS = (('LobbyMenu_CamoIcons', 72), ('LobbyMenu_CamoIconsBig', 140))
EDIT_LIST = HERE.parent / 'content-edit' / 'weapon-own-camo-1.json'


def held():
    """{id: why} of held.tsv: the camouflages made no item of for now."""
    out = {}
    for line in (HERE / 'held.tsv').read_text(encoding='utf-8').splitlines():
        if line and not line.startswith('#'):
            dict_id, _, why = line.split('\t')
            out[int(dict_id)] = why
    return out


def rows():
    """camouflages.tsv's rows, less held.tsv's."""
    out, seen, skip = [], set(), held()
    with (HERE / 'camouflages.tsv').open(encoding='utf-8', newline='') as stream:
        for row in csv.DictReader((line for line in stream if not line.startswith('#')), delimiter='\t'):
            row['id'] = int(row['id'])
            if not any(row['id'] in block for block in WEAPON_IDS) or row['id'] in seen or row['name'] in seen:
                raise ValueError(f'{row["name"]}: id {row["id"]} outside {WEAPON_IDS} or twice')
            seen.update((row['id'], row['name']))
            if row['id'] not in skip:
                out.append(row)
    if not set(skip) <= {dict_id for dict_id in seen if isinstance(dict_id, int)}:
        raise ValueError(f'held.tsv names an id camouflages.tsv has not: {sorted(skip)}')
    return sorted(out, key=lambda row: row['id'])


def icon_cell(dict_id):
    """One-based (row, column), the atlas's rule (camo-atlas/icons.py icon_cell)."""
    column, row = divmod(dict_id - ATLAS_FIRST, 15)
    return row + 1, column + 8


def item_config(template, row, model, gun):
    buf = bytearray(template)
    modification = FIRST_MOD + row['id'] - FIRST_ITEM
    cell = icon_cell(row['id'])
    ce.set_number(buf, 'parameters/modification', TEMPLATE['modification'], modification)
    ce.set_number(buf, 'ui_desc/icon[0]', TEMPLATE['icon'][0], cell[0])
    ce.set_number(buf, 'ui_desc/icon[1]', TEMPLATE['icon'][1], cell[1])
    ce.set_string(buf, 'ui_desc/text_descriptions/name', TEMPLATE['key'], 'st_' + row['name'])
    # As the atlas's: a drop camouflage (stock ones have weight 160 within the category).
    ce.set_string(buf, 'parameters/type', 'prm_camo', 'drp_camo')
    ce.set_number(buf, 'parameters/drop_weight', 0, 160)
    ce.set_entry(buf, 'modifications', {'id': TEMPLATE['modification']},
                 {'id': TEMPLATE['modification'], 'modifiers[0]/path[0]': 'data',
                  'modifiers[0]/value[1]': TEMPLATE['texture'], 'modifiers[0]/type': 3},
                 {'id': modification, 'modifiers': [
                     {'path': ['object', 'model'], 'value': model, 'type': 0},
                     {'path': ['data', 'srp_gun'], 'value': gun, 'type': 0}]})
    got = {path: value for path, _, value in ce.walk(buf)}
    want = {'/parameters/modification': modification, '/modifications[0]/id': modification,
            '/modifications[0]/modifiers[0]/path[0]': b'object', '/modifications[0]/modifiers[0]/path[1]': b'model',
            '/modifications[0]/modifiers[0]/value': model.encode(), '/modifications[0]/modifiers[0]/type': 0,
            '/modifications[0]/modifiers[1]/path[0]': b'data', '/modifications[0]/modifiers[1]/path[1]': b'srp_gun',
            '/modifications[0]/modifiers[1]/value': gun, '/modifications[0]/modifiers[1]/type': 0,
            '/parameters/type': b'drp_camo', '/parameters/drop_weight': 160,
            '/ui_desc/text_descriptions/name': ('st_' + row['name']).encode(),
            '/ui_desc/icon[0]': cell[0], '/ui_desc/icon[1]': cell[1]}
    for path, value in want.items():
        if got.get(path) != value:
            raise ValueError(f'{row["name"]}: {path} is {got.get(path)!r}, not {value!r}')
    if any('camouflage' in str(value) or path.startswith('/modifications[1]') for path, value in got.items()):
        raise ValueError(f'{row["name"]}: the config still names a pattern')
    return bytes(buf)


class Bodies:
    """The files of the packs that hold the guns' bodies (weapon-modules, weapons-069), the first
    root's first (../wiki/render_paints.py's)."""

    def __init__(self, roots):
        self.roots = [Path(root) for root in roots]

    def file(self, relative):
        for root in self.roots:
            if (root / relative).is_file():
                return root / relative
        raise FileNotFoundError(relative)


def takes_weapon_fits(guns, weapon, body):
    """The server offers the plain gun's fits. Every one must work on the painted body.

    In v5 a donor paint can also take a part the plain gun already wears, e.g. the AK-74N's
    bakelite grip. This gives it a separate fit owner. The extra part is never offered.
    """
    if body['fits_like'] == weapon['fits_like']:
        return True
    plain = guns[weapon['fits_like']]['plan']
    paint = guns[body['fits_like']]['plan']
    if plain['slots'] != paint['slots'] or plain['carriers'] != paint['carriers']:
        return False
    if not all(fit in paint['fits'] for fit in plain['fits']):
        return False
    for extra in paint['fits']:
        if extra in plain['fits']:
            continue
        if not isinstance(extra['kind'], dict) or 'part' not in extra['kind']:
            return False
        if not any(r['module'] == extra['module'] and r['kind'] == extra['kind'] for r in plain['refused']):
            return False
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--template', required=True, type=Path)
    parser.add_argument('--icons', required=True, type=Path)
    parser.add_argument('--record', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    template = args.template.read_bytes()
    if hashlib.sha256(template).hexdigest() != TEMPLATE['sha256']:
        sys.exit(f'{args.template} is not the stock camo_new_year.options')
    record = json.loads(args.record.read_text())
    if args.out.exists():
        sys.exit(f'{args.out} is already there')
    donor_of = {live: donor for live, (_, donor) in record['items'].items()}
    dict_of = {live: dict_id for live, (dict_id, _) in record['items'].items()}
    paints = record.get('paints', {})
    ops, entries, pairs, notes = [], [], [], []
    icon_ops = [{'op': 'atlas_icons_add', 'swf': MOVIE, 'symbol': symbol, 'icons': []} for symbol, _ in SHEETS]
    for row in rows():
        if paints.get(row['name']) != [row['id'], row['body']]:
            sys.exit(f'{row["name"]}: the table\'s record is {paints.get(row["name"])}, not [{row["id"]}, {row["body"]}]')
        weapon, body = record['guns'][donor_of[row['weapon']]], record['guns'][row['body']]
        # The NeoStead 2000 takes the fits of its premium copy, 0.69d0's base gun: the body's.
        if not takes_weapon_fits(record['guns'], weapon, body):
            sys.exit(f'{row["name"]}: {row["body"]} takes the fits of {body["fits_like"]}, not of {row["weapon"]}')
        config = CONFIGS + row['name'] + '.options'
        # ppsh-069-1.json applies the box magazine after the pack. Preserve its input.
        model = body['model']
        if row['name'] == 'camo_own_ppsh_event_09_05_2017':
            model = model.removesuffix('_box')
        data = item_config(template, row, model, row['id'])
        (args.out / 'files' / config).parent.mkdir(parents=True, exist_ok=True)
        (args.out / 'files' / config).write_bytes(data)
        ops.append({'op': 'add_file', 'path': config})
        entries.append(dict(dict_id=row['id'], name=row['name'], cfg_name=config, item_category=25,
                            is_premium=False, is_stack=False, base_cost=PRICE))
        pairs.append((dict_of[row['weapon']], row['id']))
        cell = icon_cell(row['id'])
        for op, (symbol, size) in zip(icon_ops, SHEETS):
            icon = Image.open(args.icons / f'{row["name"]}.{size}.png')
            if icon.size != (size, size) or icon.mode != 'RGBA':
                sys.exit(f'{row["name"]}: {icon.size} {icon.mode} icon, not {size}x{size} RGBA')
            source = f'icons/{symbol}/r{cell[0]:02}c{cell[1]:02}.png'
            (args.out / source).parent.mkdir(parents=True, exist_ok=True)
            icon.save(args.out / source)
            op['icons'].append({'row': cell[0], 'col': cell[1], 'source': source})
        notes.append(f'{row["name"]}: {row["weapon"]} as {row["body"]} ({body["model"]})')
    ops.append({'op': 'dictionary_add', 'table': 'items_dict', 'entries': entries})
    ops.extend(icon_ops)
    manifest = dict(format_version=1, id=PACK_ID, version=VERSION, target_build='0.26g',
                    description="The weapons' own camouflages: 0.69d0's paints and the hand-painted ones",
                    operations=ops, server={'items': [{'dict_id': entry['dict_id']} for entry in entries]},
                    notes=notes)
    manifest_bytes = (json.dumps(manifest, indent=2, ensure_ascii=False) + '\n').encode()
    (args.out / 'pack.json').write_bytes(manifest_bytes)
    manifest_bytes = pack_manifest.seal(args.out)
    edits = {'_about': "A weapon's own camouflages (pack weapon-own-camo, docs/notes/weapon-camo.md): the "
                       "items_compatibility row of each with its weapon, which makes it that weapon's alone for srp "
                       "and the lobby (made by scripts/weapon-own-camo/make_pack.py from camouflages.tsv).",
             'add_value': [{'files': ['gameplay/db_static_dictionaries'], 'table': 'items_compatibility',
                            'key': f'compatibility_{camouflage:04}{weapon:05}',
                            'value': {'first_item': weapon, 'second_item': camouflage}} for weapon, camouflage in pairs]}
    EDIT_LIST.write_text(json.dumps(edits, indent=1) + '\n')
    print(f'{len(entries)} camouflages, pack.json sha256 {hashlib.sha256(manifest_bytes).hexdigest()}')


if __name__ == '__main__':
    main()
