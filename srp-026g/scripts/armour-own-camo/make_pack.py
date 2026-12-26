#!/usr/bin/env python3
"""make_pack.py: the content pack of the armour pieces' own camouflages (docs/notes/premium_armour.md,
"Looks") and the edit list of their pairs.

usage: python3 make_pack.py --data <folder> --icons <folder> --site <web-server wiki/icons>
                            --out <packs folder>/armour-own-camo-<version>
       (Pillow: nix-shell -p 'python3.withPackages(p: [p.pillow])')

--data   the live files of revision 100 or before (the copies' dictionary rows are gone since,
         content-edit/retired-items-1.json), at their paths under it: gameplay/db_static_dictionaries,
         each piece's and each copy's config (the dictionary's cfg_name), and the stock
         gameplay/items/upgrades/camouflages/premium/camo_new_year.options (its sha256 is checked),
         the item config every camouflage is made of.
--icons  the copies' lobby icons, <copy's dict id>.png (171 x 83, the equipment atlas's: the packs
         equipment-029, equipment-046 and equipment-069 have them).
--site   the site's icons (srp-026g/servers/web-server/wiki/icons): paints/<camouflage>.webp is
         written there, the copy's items/<copy>.webp as it is, for the wiki's own block.

camouflages.tsv is the source: a row an item, the live piece it goes on and the retired copy whose
look it is. A copy is its piece in a texture of its own, drawn by models of its own (`<model>_prem`,
the plain mesh with its own material), which players have since the packs equipment-029 and
equipment-046, or equipment-069 for Snow-20. The item's modification sets each block's `base_model` of the piece's config
(`data`, `data_full`, `data_long`, `data_short`, `data_medium`) to the copy's, so the game draws the
piece as the copy, with no bake: the player cook asks for a worn item's config with its upgrades'
modifications (0x2042a0, make_item_config_request 0x2F14C0) and
profile_skin_visual_cook::on_configs_loaded reads the model keys from that config, as it reads
`data/camouflage`. A modifier's path is texts alone, as 0.26g's (release/build-content holds new
keys to 0.26g's types), so `additional_models` are not reached; they draw a part the copy's model
has as the piece's (NOT_LOOK). Nothing else of the piece changes: the copy differs from it by its models alone (checked:
every other key the same, but those of a copy: drop weight, rarity, name, icon, srp_premium, and
the plain Bandit's jacket's clothes affinities).

The pack holds the item configs (0.26g's New Year camouflage with the id, the modification, the
copy's own name key, the icon cell and the drop of an atlas camouflage: drp_camo, weight 160,
1 silver), the dictionary rows and the icons: the copy's lobby icon across the middle 140 x 76 of
the camouflage atlas's 140 px cell, the band the lobby's lists show of an item's own camouflage
(LobbyMenu's "camo_paint"), and across the 72 px cell. ../content-edit/armour-own-camo-1.json,
written beside, pairs each with its piece in items_compatibility: the pair is what makes it that
piece's own, for srp (survarium::v026g::dictionary::OwnCamouflages) and for the lobby
(UpgradeWindow.ownCamouflages).
"""
import argparse
import csv
import hashlib
import json
import re
import shutil
import sys
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'content-edit'))
import content_edit as ce  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

PACK_ID = 'armour-own-camo'
VERSION = '3'
# After the weapons' own (3260..3399): the icon's cell follows from the id by the camouflage atlas's
# rule (camo-atlas/icons.py), so no two items share one.
ATLAS_FIRST = 2800
FIRST_ITEM, LAST_ITEM = 3400, 3459
# After the weapons' own (132000..132139).
FIRST_MOD = 132140
PRICE = 1
CONFIGS = 'gameplay/items/upgrades/camouflages/own/'
DICTIONARY = 'gameplay/db_static_dictionaries'
TEMPLATE = dict(path='gameplay/items/upgrades/camouflages/premium/camo_new_year.options',
                sha256='6f4c32c193669ffb97c3b1ddaaf0bf260df5dfbb0463033ba46bb238b935c86c', modification=130015,
                key='st_camo_new_year', icon=(1, 7), texture='character/human/camo/premium/new_year')
MOVIE = 'flash_movies/lobby_menu.swf'
# (atlas, its cell's side, the box the copy's icon is drawn across, centred).
SHEETS = (('LobbyMenu_CamoIcons', 72, (72, 72)), ('LobbyMenu_CamoIconsBig', 140, (140, 76)))
ICON_SIZE = (171, 83)
EDIT_LIST = HERE.parent / 'content-edit' / 'armour-own-camo-1.json'
# The keys of a copy that are no look of it (above); any other key it holds otherwise than its piece
# stops the build.
# An additional model's record draws its own part (`part_name`: the Leshy MKII's net, the Guerrilla
# jacket's ghillie), which the copy's model has as the plain one's: the same mesh and material (checked
# in revision 89's files: edge_sniper_06_alpha_s, scavenger_05_sniper_ghillie_s), so it is no look and
# its base_model is left as the piece's (@1 set it too, with an index in the modifier's path, which
# release/build-content refuses: 0.26g's paths are texts).
NOT_LOOK = re.compile(r'^/(parameters/(drop_weight|base_rarity_level)|ui_desc/(icon\[\d\]|text_descriptions/.*)'
                      r'|srp_premium(/.*)?|clothes_affinities(\[\d+\](/.*)?)?'
                      r'|data(_full|_long|_short|_medium)?/additional_models\[\d+\]/base_model)$')
MODEL = re.compile(r'^/data(_full|_long|_short|_medium)?/base_model$')


def rows():
    """camouflages.tsv's rows."""
    out, seen = [], set()
    with (HERE / 'camouflages.tsv').open(encoding='utf-8', newline='') as stream:
        for row in csv.DictReader((line for line in stream if not line.startswith('#')), delimiter='\t'):
            row['id'] = int(row['id'])
            if not FIRST_ITEM <= row['id'] <= LAST_ITEM or {row['id'], row['name'], row['copy']} & seen:
                raise ValueError(f'{row["name"]}: id {row["id"]} out of {FIRST_ITEM}..{LAST_ITEM} or twice')
            seen.update((row['id'], row['name'], row['copy']))
            out.append(row)
    return sorted(out, key=lambda row: row['id'])


def dictionary(data):
    """{name: (dict_id, cfg_name)} of items_dict."""
    entries = {}
    for path, _, value in ce.walk(bytearray(data)):
        match = re.match(r'^/items_dict\[(\d+)\]/(name|dict_id|cfg_name)$', path)
        if match:
            entries.setdefault(int(match[1]), {})[match[2]] = value
    return {entry['name'].decode(): (entry['dict_id'], entry['cfg_name'].decode()) for entry in entries.values()}


def leaves(data):
    """{path: value} of a config's every leaf."""
    return {path: value for path, kind, value in ce.walk(bytearray(data)) if kind not in (ce.T_NAMED, ce.T_INDEXED)}


def path_of(leaf):
    """A leaf's path as a modifier names it: texts, and an index a whole number."""
    return [int(part[1:-1]) if part.startswith('[') else part
            for part in re.findall(r'[^/\[\]]+|\[\d+\]', leaf)]


def models(piece, copy, name):
    """The modifiers that make `piece` (its config's leaves) draw as `copy`: each model key the two
    hold otherwise, the copy's value at the piece's path. Every other difference is no look."""
    out = []
    for leaf in sorted(set(piece) | set(copy)):
        if piece.get(leaf) == copy.get(leaf) or NOT_LOOK.match(leaf):
            continue
        if not MODEL.match(leaf) or leaf not in piece or leaf not in copy:
            raise ValueError(f'{name}: {leaf} is {piece.get(leaf)!r} on the piece, {copy.get(leaf)!r} on the copy')
        out.append({'path': path_of(leaf), 'value': copy[leaf].decode(), 'type': 0})
    if not out:
        raise ValueError(f'{name}: the copy draws as its piece')
    return out


def icon_cell(dict_id):
    """One-based (row, column), the atlas's rule (camo-atlas/icons.py icon_cell)."""
    column, row = divmod(dict_id - ATLAS_FIRST, 15)
    return row + 1, column + 8


def drawn(icon, side, box):
    """`icon` across `box`, centred in a transparent `side` x `side` cell."""
    scale = min(box[0] / icon.width, box[1] / icon.height)
    size = (round(icon.width * scale), round(icon.height * scale))
    cell = Image.new('RGBA', (side, side))
    cell.alpha_composite(icon.resize(size, Image.LANCZOS), ((side - size[0]) // 2, (side - size[1]) // 2))
    return cell


def item_config(template, row, name_key, modifiers):
    buf = bytearray(template)
    modification = FIRST_MOD + row['id'] - FIRST_ITEM
    cell = icon_cell(row['id'])
    ce.set_number(buf, 'parameters/modification', TEMPLATE['modification'], modification)
    ce.set_number(buf, 'ui_desc/icon[0]', TEMPLATE['icon'][0], cell[0])
    ce.set_number(buf, 'ui_desc/icon[1]', TEMPLATE['icon'][1], cell[1])
    ce.set_string(buf, 'ui_desc/text_descriptions/name', TEMPLATE['key'], name_key)
    # As the atlas's: a drop camouflage (stock ones have weight 160 within the category).
    ce.set_string(buf, 'parameters/type', 'prm_camo', 'drp_camo')
    ce.set_number(buf, 'parameters/drop_weight', 0, 160)
    ce.set_entry(buf, 'modifications', {'id': TEMPLATE['modification']},
                 {'id': TEMPLATE['modification'], 'modifiers[0]/path[0]': 'data',
                  'modifiers[0]/value[1]': TEMPLATE['texture'], 'modifiers[0]/type': 3},
                 {'id': modification, 'modifiers': modifiers})
    got = {path: value for path, _, value in ce.walk(buf)}
    want = {'/parameters/modification': modification, '/modifications[0]/id': modification,
            '/parameters/type': b'drp_camo', '/parameters/drop_weight': 160,
            '/ui_desc/text_descriptions/name': name_key.encode(),
            '/ui_desc/icon[0]': cell[0], '/ui_desc/icon[1]': cell[1]}
    for i, modifier in enumerate(modifiers):
        at = f'/modifications[0]/modifiers[{i}]'
        want[f'{at}/value'] = modifier['value'].encode()
        want[f'{at}/type'] = 0
        for j, part in enumerate(modifier['path']):
            want[f'{at}/path[{j}]'] = part if isinstance(part, int) else part.encode()
    for path, value in want.items():
        if got.get(path) != value:
            raise ValueError(f'{row["name"]}: {path} is {got.get(path)!r}, not {value!r}')
    if f'/modifications[0]/modifiers[{len(modifiers)}]' in got:
        raise ValueError(f'{row["name"]}: more modifiers than its models')
    if any('camouflage' in str(value) or path.startswith('/modifications[1]') for path, value in got.items()):
        raise ValueError(f'{row["name"]}: the config still names a pattern')
    return bytes(buf)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--data', required=True, type=Path)
    parser.add_argument('--icons', required=True, type=Path)
    parser.add_argument('--site', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    template = (args.data / TEMPLATE['path']).read_bytes()
    if hashlib.sha256(template).hexdigest() != TEMPLATE['sha256']:
        sys.exit(f'{TEMPLATE["path"]} is not the stock camo_new_year.options')
    if args.out.exists():
        sys.exit(f'{args.out} is already there')
    items = dictionary((args.data / DICTIONARY).read_bytes())
    # A non-premium copy (Snow-20) has no srp_premium block. srp's survarium::v026g::retired_items
    # pairs each copy with its piece and look; its start refuses a look that is not the piece's own.
    with (HERE.parent / 'content-edit' / 'items.tsv').open(encoding='utf-8', newline='') as stream:
        table = csv.DictReader((line for line in stream if not line.startswith('#')), delimiter='\t')
        by_name = {item['name']: item for item in table}
    ops, entries, pairs, notes = [], [], [], []
    icon_ops = [{'op': 'atlas_icons_add', 'swf': MOVIE, 'symbol': symbol, 'icons': []} for symbol, _, _ in SHEETS]
    for row in rows():
        config = CONFIGS + row['name'] + '.options'
        if row['name'] in items and items[row['name']] != (row['id'], config):
            sys.exit(f'{row["name"]}: the dictionary has a different item by that name')
        if int(by_name[row['name']]['items']) != row['id']:
            sys.exit(f'{row["name"]}: different id in items.tsv')
        (piece_id, piece_cfg), (copy_id, copy_cfg) = items[row['piece']], items[row['copy']]
        piece_buf, copy_buf = (args.data / piece_cfg).read_bytes(), (args.data / copy_cfg).read_bytes()
        copy = leaves(copy_buf)
        if '/srp_premium/plain_item' in copy and copy.get('/srp_premium/plain_item') != piece_id:
            sys.exit(f'{row["copy"]} is no copy of {row["piece"]}')
        modifiers = models(leaves(piece_buf), copy, row['name'])
        name_key = copy['/ui_desc/text_descriptions/name'].decode()
        (args.out / 'files' / config).parent.mkdir(parents=True, exist_ok=True)
        (args.out / 'files' / config).write_bytes(item_config(template, row, name_key, modifiers))
        ops.append({'op': 'add_file', 'path': config})
        entries.append(dict(dict_id=row['id'], name=row['name'], cfg_name=config, item_category=25,
                            is_premium=False, is_stack=False, base_cost=PRICE))
        pairs.append((piece_id, row['id']))
        icon = Image.open(args.icons / f'{copy_id}.png').convert('RGBA')
        if icon.size != ICON_SIZE:
            sys.exit(f'{row["copy"]}: a {icon.size} icon, not {ICON_SIZE}')
        cell = icon_cell(row['id'])
        for op, (symbol, side, box) in zip(icon_ops, SHEETS):
            source = f'icons/{symbol}/r{cell[0]:02}c{cell[1]:02}.png'
            (args.out / source).parent.mkdir(parents=True, exist_ok=True)
            drawn(icon, side, box).save(args.out / source)
            op['icons'].append({'row': cell[0], 'col': cell[1], 'source': source})
        site = args.site / 'items' / f'{row["copy"]}.webp'
        if not site.is_file():
            sys.exit(f'{site}: the site has no icon of {row["copy"]}')
        shutil.copyfile(site, args.site / 'paints' / f'{row["name"]}.webp')
        notes.append(f'{row["name"]}: {row["piece"]} as {row["copy"]} '
                     f'({", ".join(sorted({m["value"] for m in modifiers}))})')
    ops.append({'op': 'dictionary_add', 'table': 'items_dict', 'entries': entries})
    ops.extend(icon_ops)
    manifest = dict(format_version=1, id=PACK_ID, version=VERSION, target_build='0.26g',
                    description="The armour pieces' own camouflages: each a piece in the look of its retired copy",
                    operations=ops, server={'items': [{'dict_id': entry['dict_id']} for entry in entries]},
                    notes=notes)
    manifest_bytes = (json.dumps(manifest, indent=2, ensure_ascii=False) + '\n').encode()
    (args.out / 'pack.json').write_bytes(manifest_bytes)
    manifest_bytes = pack_manifest.seal(args.out)
    edits = {'_about': "An armour piece's own camouflages (pack armour-own-camo, docs/notes/premium_armour.md): the "
                       "items_compatibility row of each with its piece, which makes it that piece's alone for srp "
                       "and the lobby (made by scripts/armour-own-camo/make_pack.py from camouflages.tsv).",
             'add_value': [{'files': [DICTIONARY], 'table': 'items_compatibility',
                            'key': f'compatibility_{camouflage:04}{piece:05}',
                            'value': {'first_item': piece, 'second_item': camouflage}} for piece, camouflage in pairs]}
    EDIT_LIST.write_text(json.dumps(edits, indent=1) + '\n')
    print(f'{len(entries)} camouflages, pack.json sha256 {hashlib.sha256(manifest_bytes).hexdigest()}')


if __name__ == '__main__':
    main()
