#!/usr/bin/env python3
"""make_pack.py: the content pack of the weapons' own camouflages (docs/notes/weapon-camo.md, "A
weapon's own camouflage") and the edit list of their pairs.

usage: python3 make_pack.py --template <stock camo_new_year.options> --bodies <files folder>[:<more>...]
                            --record <weapon-modules build record> --out <packs folder>/weapon-own-camo-<version>
       (Pillow and NumPy: nix-shell -p 'python3.withPackages(p: [p.numpy p.pillow])')

--template  gameplay/items/upgrades/camouflages/premium/camo_new_year.options of the stock
            resources.db (its sha256 is checked): the item config every camouflage is made of.
--bodies    the files of the packs that hold the guns' bodies and their textures (weapon-modules,
            weapons-069): the icons are cut from the paint's own texture.
--record    the weapon-modules pack's build record (<pack>.modules-069d.json): each gun's body and
            the gun whose fits it takes, and each paint's record (its `paints`).

camouflages.tsv is the source: a row an item, but for the rows of held.tsv (no item for now). Its
`weapon` is the live gun it goes on, its `body` the 0.69d0 item that is that weapon in this paint, a
gun of the weapon-modules pack (its sidecar's, or sidecar.py's paints-069d.json): 0.69d0's own model
of the paint, with the weapon's fits. The
table (gameplay/weapon_modules.srpm) has a record for each camouflage, keyed by its own dict id
(resource-porter's port-modules --paints). The item's modification sets two keys of the weapon
wearing it, and nothing else is read:

    object/model   the body's whole model (drawn with nothing fitted)
    data/srp_gun   the camouflage's record of the table (the body's bare model, its own parts in
                   the paint, the weapon's fits)

so the game draws the weapon as that body, fitted or not, with no bake and no code of its own. The
pack holds the item configs (0.26g's New Year camouflage with the id, the modification, the name
key, the icon cell and the drop of an atlas camouflage: drp_camo, weight 160, 1 silver), the
dictionary rows and the icons (a 72 px disc and a 140 px square of the paint where it differs most
from the plain gun's texture). ../content-edit/weapon-own-camo-1.json, written beside, pairs each
with its weapon in items_compatibility: the pair is what makes it that weapon's own, for srp
(survarium::v026g::dictionary::OwnCamouflages) and for the lobby (UpgradeWindow.ownCamouflages).

A body must take its weapon's fits as they are (the record's fits_like, the weapon's own): srp accepts
a fit by the weapon, the game resolves it by the body's record.
"""
import argparse
import csv
import hashlib
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'content-edit'))
sys.path.insert(0, str(HERE.parent / 'weapon-icons'))
import content_edit as ce  # noqa: E402
import renderer  # noqa: E402

PACK_ID = 'weapon-own-camo'
VERSION = '10'
# The ids are the camouflage atlas's after its own (2800..3259 are its to grow into): the icon's
# cell follows from the id by the atlas's rule (camo-atlas/icons.py), so no two items share one.
ATLAS_FIRST = 2800
FIRST_ITEM, LAST_ITEM = 3260, 3399
FIRST_MOD = 132000
PRICE = 1
CONFIGS = 'gameplay/items/upgrades/camouflages/own/'
TEMPLATE = dict(sha256='6f4c32c193669ffb97c3b1ddaaf0bf260df5dfbb0463033ba46bb238b935c86c', modification=130015,
                key='st_camo_new_year', icon=(1, 7), texture='character/human/camo/premium/new_year')
MOVIE = 'flash_movies/lobby_menu.swf'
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
            if not FIRST_ITEM <= row['id'] <= LAST_ITEM or row['id'] in seen or row['name'] in seen:
                raise ValueError(f'{row["name"]}: id {row["id"]} out of {FIRST_ITEM}..{LAST_ITEM} or twice')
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
    def __init__(self, roots):
        self.roots = [Path(root) for root in roots]

    def file(self, relative):
        for root in self.roots:
            if (root / relative).is_file():
                return root / relative
        raise FileNotFoundError(relative)

    def textures(self, model):
        """{surface: its diffuse texture, RGB} of a body's first level of detail."""
        settings = renderer.config_strings(self.file(f'models/{model}.skinned_model/settings').read_bytes())
        out = {}
        for key, surface in settings.items():
            if not key.startswith('lod_hierrarchy.LOD0.surfaces.'):
                continue
            material = renderer.config_strings(self.file(
                f'material_instances/{settings[f"material_settings.{surface}.material_name"]}.material').read_bytes())
            name = material['material.g_stage.effect.texture_diffuse.value']
            out[surface] = np.asarray(Image.open(self.file(f'textures/{name}.dds')).convert('RGB'), float)
        return out


def swatch(paint, plain):
    """The square of the paint's textures that differs most from the plain gun's, a quarter of the
    texture's side: where the paint is, as a pattern's tile shows a pattern. A paint that is the
    plain gun's textures and a part of its own (the TOZ-122 "Hunter"'s decoration): the square of
    that part's texture that differs most from its own mean colour."""
    best = window(((texture, plain.get(surface)), surface) for surface, texture in paint.items())
    if best is None:
        best = window(((texture, texture.mean((0, 1))), surface) for surface, texture in paint.items()
                      if surface not in plain)
    if best is None:
        raise ValueError('the paint does not differ from the plain gun')
    _, surface, x, y, side = best
    return Image.fromarray(paint[surface][y:y + side, x:x + side].astype(np.uint8)), (surface, x, y, side)


def window(pairs):
    """(score, surface, x, y, side) of the window whose texture differs most from its reference and
    is most a pattern: its mean difference times std / (std + 16), std its colours' spread, so a
    flat or black patch that differs (a stock painted black) loses to the paint's pattern. None
    when no window differs by 8 on the mean."""
    best = None
    for (texture, base), surface in pairs:
        if base is None or base.shape not in (texture.shape, (3,)):
            continue
        difference = np.abs(texture - base).sum(2)
        grey = texture.sum(2)
        side = texture.shape[0] // 4
        step = side // 4
        # Each window's means, by summed tables.
        tables = [np.pad(a.cumsum(0).cumsum(1), ((1, 0), (1, 0))) for a in (difference, grey, grey * grey)]
        for y in range(0, texture.shape[0] - side + 1, step):
            for x in range(0, texture.shape[1] - side + 1, step):
                diff, mean, square = ((t[y + side, x + side] - t[y, x + side] - t[y + side, x] + t[y, x]) / side ** 2
                                      for t in tables)
                if diff < 8:
                    continue
                spread = max(square - mean * mean, 0) ** 0.5
                score = diff * spread / (spread + 16)
                if best is None or score > best[0]:
                    best = (score, surface, x, y, side)
    return best


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--template', required=True, type=Path)
    parser.add_argument('--bodies', required=True)
    parser.add_argument('--record', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    template = args.template.read_bytes()
    if hashlib.sha256(template).hexdigest() != TEMPLATE['sha256']:
        sys.exit(f'{args.template} is not the stock camo_new_year.options')
    record = json.loads(args.record.read_text())
    bodies = Bodies(args.bodies.split(':'))
    if args.out.exists():
        sys.exit(f'{args.out} is already there')
    donor_of = {live: donor for live, (_, donor) in record['items'].items()}
    dict_of = {live: dict_id for live, (dict_id, _) in record['items'].items()}
    paints = record.get('paints', {})

    circle = Image.new('L', (288, 288))
    ImageDraw.Draw(circle).ellipse((0, 0, 287, 287), fill=255)
    circle = circle.resize((72, 72), Image.Resampling.LANCZOS)
    ops, entries, pairs, notes = [], [], [], []
    icon_ops = [{'op': 'atlas_icons_add', 'swf': MOVIE, 'symbol': symbol, 'icons': []} for symbol, _ in SHEETS]
    for row in rows():
        if paints.get(row['name']) != [row['id'], row['body']]:
            sys.exit(f'{row["name"]}: the table\'s record is {paints.get(row["name"])}, not [{row["id"]}, {row["body"]}]')
        weapon, body = record['guns'][donor_of[row['weapon']]], record['guns'][row['body']]
        # The NeoStead 2000 takes the fits of its premium copy, 0.69d0's base gun: the body's.
        if body['fits_like'] != weapon['fits_like']:
            sys.exit(f'{row["name"]}: {row["body"]} takes the fits of {body["fits_like"]}, not of {row["weapon"]}')
        config = CONFIGS + row['name'] + '.options'
        data = item_config(template, row, body['model'], row['id'])
        (args.out / 'files' / config).parent.mkdir(parents=True, exist_ok=True)
        (args.out / 'files' / config).write_bytes(data)
        ops.append({'op': 'add_file', 'path': config})
        entries.append(dict(dict_id=row['id'], name=row['name'], cfg_name=config, item_category=25,
                            is_premium=False, is_stack=False, base_cost=PRICE))
        pairs.append((dict_of[row['weapon']], row['id']))
        tile, where = swatch(bodies.textures(body['model']), bodies.textures(weapon['model']))
        cell = icon_cell(row['id'])
        for op, (symbol, size) in zip(icon_ops, SHEETS):
            icon = tile.resize((size, size), Image.Resampling.LANCZOS)
            if size == 72:
                icon.putalpha(circle)
            source = f'icons/{symbol}/r{cell[0]:02}c{cell[1]:02}.png'
            (args.out / source).parent.mkdir(parents=True, exist_ok=True)
            icon.save(args.out / source)
            op['icons'].append({'row': cell[0], 'col': cell[1], 'source': source})
        notes.append(f'{row["name"]}: {row["weapon"]} as {row["body"]} ({body["model"]}); icon {where}')
    ops.append({'op': 'dictionary_add', 'table': 'items_dict', 'entries': entries})
    ops.extend(icon_ops)
    manifest = dict(format_version=1, id=PACK_ID, version=VERSION, target_build='0.26g',
                    description="The weapons' own camouflages: each a weapon in another paint of 0.69d0's",
                    operations=ops, server={'items': [{'dict_id': entry['dict_id']} for entry in entries]},
                    notes=notes)
    manifest_bytes = (json.dumps(manifest, indent=2, ensure_ascii=False) + '\n').encode()
    (args.out / 'pack.json').write_bytes(manifest_bytes)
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
