#!/usr/bin/env python3
"""The parts guns wear, from the weapon-modules pack's record (docs/notes/weapon-parts.md).

usage: python3 -I parts.py <weapon-modules pack> <players' files> <0.69d0 texts> [--write]

<weapon-modules pack>  its folder, and its record beside it (<folder>.modules-069d.json: each gun's plan, whose `part` fits,
                  resource-porter feat/parts-069's, are what it may wear: a forend, a pistol grip, a
                  charging handle, a magazine, a stock of 0.69d0's links, of another model than the
                  gun's own) and its modules table (the parts' models)
<players' files>  a folder with the players' gameplay/db_static_dictionaries (the dict ids in use)
<0.69d0 texts>    a folder of 0.69d0's localization as leaves, <language>.leaves (english, russian,
                  ukrainian, german, polish: `vostok-port dump-db-config --leaves --path
                  localization/<language>/localization`)

Every weapon gets its set of compatible parts. The released config edit list
is also the registry of stable modification ids and the frozen v101 conversion
rows. Regeneration keeps both and allocates an id only for a new gun/part pair.

Writes, with --write:
- ../content-edit/weapon-parts-items-1.json, each shop attachment, before items.tsv
- ../content-edit/weapon-parts-config-1.json, the part sets, their modification ids,
  magazine capacities, reload rule and the PPSh drum's clips
- ../content-edit/items.tsv, a row per part
- the twelve localization tables: each part's name (0.69d0's own where it has the language, else its
  English one) and description (its kind), the slots' labels.
"""
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
SCRIPTS = HERE.parent
sys.path.insert(0, str(SCRIPTS / 'weapon-modules'))
sys.path.insert(0, str(HERE))
import ids as module_ids  # noqa: E402
import srpm  # noqa: E402

ITEMS_EDIT = SCRIPTS / 'content-edit/weapon-parts-items-1.json'
CONFIG_EDIT = SCRIPTS / 'content-edit/weapon-parts-config-1.json'
ITEMS_TSV = SCRIPTS / 'content-edit/items.tsv'
TABLES = SCRIPTS.parent / 'client-patches/localization'
DICTIONARY = 'gameplay/db_static_dictionaries'
# The AK-74 and RPD have 9990..9994. The remainder are assigned once in the config list.
MOD_FIRST = 10000
PRICE = 6000
# The owner's pick unless 0.69d0 has its own numbers (it has none: its magazines roll nothing and say
# nothing): reload_time and reload_empty_time x (1 + RELOAD_BY_SIZE x (size / the gun's size - 1)).
RELOAD_BY_SIZE = 0.5
# A magazine the gun's own reload clips cannot handle brings its own (0.69d0 reloads the PPSh's drum with
# reload_tactic_drum_magazine and reload_drum_magazine; pack ppsh-reload-069 has them in the part's
# folder). The part supplies both the tactical and the empty reload.
OWN_CLIPS = {'ppsh_762x25_71_round_mag': ('animations/single/weapons/ppsh_762x25_71_round_mag',
                                          'reload_tactic_drum_magazine', 'reload_drum_magazine')}
HANDS, ITEM = 'player/stand/3rd_view/on_site/hands_only', 'item/stand/3rd_view'
# The part the template is (the AK-74's paired magazine: an attachment item of no stat).
TEMPLATE_ID = 2682
TEMPLATE = 'gameplay/items/attachments/parts/srp_paired_mag.options'
TEMPLATE_MODEL = 'weapons/modules_069/stk2/shop_paired_mag'
TEMPLATE_ICON = [11, 8]
# The new parts' icons in LobbyMenu_AmmoIcons: these columns, rows 1 to 22 (icons.py draws them).
ICON_COLUMNS = (9, 10)
ICON_ROWS = 22
# kind: its window slot, the slot's label key
KINDS = {
    'forend': (11, 'st_srp_part_forend'),
    'pistol_grip': (12, 'st_srp_part_pistol_grip'),
    'handle': (13, 'st_srp_part_handle'),
    'magazine': (7, 'st_srp_part_magazine'),
    'stock': (10, 'st_srp_part_stock'),
}
LANGUAGES = ('english', 'ukrainian', 'russian', 'german', 'polish', 'serbian', 'czech', 'hungarian',
             'finnish', 'belarusian', 'croatian', 'portuguese')
DONOR_LANGUAGES = ('english', 'russian', 'ukrainian', 'german', 'polish')
# A slot's label and a part's description (a magazine's with its rounds), by language.
WORDS = {
    'english': ('Forend', 'Pistol grip', 'Charging handle', 'Magazine', 'Stock', 'Magazine, {} rounds'),
    'russian': ('Цевьё', 'Пистолетная рукоятка', 'Рукоятка затвора', 'Магазин', 'Приклад', 'Магазин, {} патр.'),
    'ukrainian': ('Цівка', 'Пістолетне руків\'я', 'Рукоятка затвора', 'Магазин', 'Приклад', 'Магазин, {} наб.'),
    'belarusian': ('Цаўё', 'Пісталетная рукаяць', 'Рукаяць затвора', 'Магазін', 'Прыклад', 'Магазін, {} патр.'),
    'german': ('Handschutz', 'Pistolengriff', 'Spannhebel', 'Magazin', 'Schaft', 'Magazin, {} Schuss'),
    'polish': ('Łoże', 'Chwyt pistoletowy', 'Rączka zamka', 'Magazynek', 'Kolba', 'Magazynek, {} naboi'),
    'serbian': ('Obloga cevi', 'Pištoljski rukohvat', 'Ručica zatvarača', 'Okvir', 'Kundak', 'Okvir, {} metaka'),
    'croatian': ('Obloga cijevi', 'Pištoljski rukohvat', 'Ručica zatvarača', 'Spremnik', 'Kundak',
                 'Spremnik, {} metaka'),
    'czech': ('Předpažbí', 'Pistolová rukojeť', 'Napínací páka', 'Zásobník', 'Pažba', 'Zásobník, {} nábojů'),
    'hungarian': ('Előagy', 'Pisztolymarkolat', 'Felhúzókar', 'Tár', 'Tus', 'Tár, {} töltény'),
    'finnish': ('Etutukki', 'Pistoolikahva', 'Virityskahva', 'Lipas', 'Perä', 'Lipas, {} patruunaa'),
    'portuguese': ('Guarda-mão', 'Empunhadura de pistola', 'Alavanca de manejo', 'Carregador', 'Coronha',
                   'Carregador, {} munições'),
}
KIND_ORDER = list(KINDS)
CYRILLIC = ('russian', 'ukrainian', 'belarusian')
# 0.69d0's English names write some Latin letters in their Cyrillic look-alikes ("5.45х39", "АК"),
# which a Latin table refuses (check_localization_026g.py): the Latin letter.
LOOK_ALIKES = str.maketrans('хХаАсСеЕоОрРкКмМнНтТвВ', 'xXaAcCeEoOpPkKmMHHTTBB')


def read_tsv(path):
    return [line.split('\t') for line in path.read_text(encoding='utf-8').splitlines()
            if line and not line.startswith('#')]


def size_of(module):
    """A magazine's rounds, its 0.69d0 module id's (`rpk_74m_545x39_45_round_mag`, `mauser_m712_20round_mag`)."""
    found = re.findall(r'(\d+)_?round', module)
    if len(found) != 1:
        sys.exit(f'{module}: no size in its id')
    return int(found[0])


def donor_text(text):
    """A text of a `dump-db-config` leaves file: the porter prints a config's UTF-8 bytes as Windows-1251."""
    return bytes(0x98 if c == '\x98' else c.encode('cp1251')[0] for c in text).decode('utf-8')


def leaves(path):
    out = {}
    for line in path.read_text(encoding='utf-8', errors='replace').splitlines():
        key, _, value = line.partition('\t')
        kind, _, text = value.partition(':')
        if kind == 'string':
            out[key] = donor_text(text[1:-1])
    return out


def sets(record, items, parts_of_module):
    """[(base dict id, base name, [(kind, [part ids])])] of the live guns."""
    made = []
    for name, (dict_id, gun) in sorted(record['items'].items(), key=lambda kv: kv[1][0]):
        row = items.get(dict_id)
        if row is None:
            continue
        plan = record['guns'].get(gun, {}).get('plan', {})
        kinds = {}
        for fit in plan.get('fits', []):
            if isinstance(fit['kind'], dict) and 'part' in fit['kind']:
                kinds.setdefault(fit['kind']['part'], set()).add(parts_of_module[fit['module']])
        if not kinds:
            continue
        slots = [(kind, sorted(kinds[kind])) for kind in KIND_ORDER if kind in kinds]
        made.append((dict_id, name, slots))
    return made


def main():
    args = [a for a in sys.argv[1:] if not a.startswith('--')]
    write = '--write' in sys.argv
    if len(args) != 3:
        sys.exit(__doc__)
    pack = Path(args[0])
    record = json.loads((pack.parent / f'{pack.name}.modules-069d.json').read_text())
    table = srpm.Table((pack / 'files/gameplay/weapon_modules.srpm').read_bytes())
    look_models = {}
    for index in range(table.count(srpm.MODULE)):
        row = table.row(srpm.MODULE, index)
        if row[2] == srpm.ROLE_LOOK:
            look_models[srpm.u16(row)] = table.text(row[3:9])
    players, donor = Path(args[1]), Path(args[2])
    sys.path.insert(0, str(SCRIPTS / 'research-mode'))
    import bcw
    dictionary = bcw.loads((players / DICTIONARY).read_bytes())
    table = read_tsv(ITEMS_TSV)
    columns = table[0][1:]
    items = {int(row[0]): dict(zip(columns, row[1:])) for row in table[1:]}
    item_row = lambda dict_id, values: [str(dict_id)] + [str(values.get(column, '')) for column in columns]
    rows = module_ids.read_rows()
    part_rows = {row[0]: row for row in rows if row[2] == 'part'}
    parts_of_module = {module: int(row[1]) for module, row in part_rows.items()}
    out_sets = sets(record, items, parts_of_module)
    previous = json.loads(CONFIG_EDIT.read_text())['part_sets']
    existing = {e['base']: e for e in previous}
    mod_ids = {(e['base'], m['part']): m['id'] for e in previous for m in e['modifications']}
    if len(set(mod_ids.values())) != len(mod_ids):
        sys.exit('duplicate issued part modification id')
    next_id = max(mod_ids.values(), default=MOD_FIRST - 1) + 1
    fitted = {(gun, part) for gun, _, slots in out_sets for _, parts in slots for part in parts}
    if set(mod_ids) - fitted:
        sys.exit(f'cannot retire part modifications without migration: {set(mod_ids) - fitted}')
    for link in sorted(fitted - set(mod_ids)):
        mod_ids[link] = next_id
        next_id += 1

    # the parts a set names: their items
    worn = sorted({part for _, _, slots in out_sets for _, parts in slots for part in parts})
    module_of = {int(row[1]): row[0] for row in part_rows.values()}
    kind_of = {part: kind for _, _, slots in out_sets for kind, parts in slots for part in parts}
    cells = [[row, column] for column in ICON_COLUMNS for row in range(1, ICON_ROWS + 1)]
    if len(worn) > len(cells):
        sys.exit(f'{len(worn)} parts, {len(cells)} icon cells')
    items_edit = {'_about': 'The 0.69d0 part items before items.tsv (scripts/weapon-parts/parts.py).',
                  'copy': [], 'add_entry': [], 'set_string': [], 'set': []}
    after = 2686
    for part, cell in zip(worn, cells):
        module = module_of[part]
        item = part_rows[module][3]
        cfg = f'gameplay/items/attachments/parts/{item}.options'
        model = look_models[part]
        items_edit['copy'].append({'files': TEMPLATE, 'from': TEMPLATE, 'to': cfg})
        items_edit['add_entry'].append({'files': DICTIONARY, 'list': 'items_dict', 'after': {'dict_id': after},
                                        'like': {'dict_id': TEMPLATE_ID},
                                        'values': {'dict_id': part, 'name': item, 'cfg_name': cfg}})
        after = part
        for path, frm, to in (('ui_desc/text_descriptions/name', 'st_srp_paired_mag', name_key(module)),
                              ('ui_desc/text_descriptions/description', 'st_srp_paired_mag_desc', desc_key(module)),
                              ('data/idle_model', TEMPLATE_MODEL, model), ('data/aimed_model', TEMPLATE_MODEL, model)):
            items_edit['set_string'].append({'file': cfg, 'path': path, 'from': frm, 'to': to})
        for path, frm, to in (('parameters/modification', 995000 + TEMPLATE_ID, 995000 + part),
                              ('modifications[0]/id', 995000 + TEMPLATE_ID, 995000 + part),
                              ('ui_desc/icon[0]', TEMPLATE_ICON[0], cell[0]), ('ui_desc/icon[1]', TEMPLATE_ICON[1], cell[1])):
            items_edit['set'].append({'file': cfg, 'path': path, 'from': frm, 'to': to})
    config_edit = {
        '_about': "One hidden modification per gun and compatible part. Keep issued ids and v101 legacy rows on regeneration.",
        'add_entry': [{'files': 'gameplay/static_game_parameters.options', 'list': 'ui_properties',
                       'after': {'prop_id': 202}, 'like': {'prop_id': 186},
                       'values': {'prop_id': 203, 'prop_name': 'st_srp_attachments', 'max_value': '65535'}}],
        '_inputs': [], 'part_sets': []}
    reads = {'gameplay/items/modifications/modifications.options'}
    for dict_id, name, slots in out_sets:
        reads.add(dictionary_cfg(dictionary, dict_id))
        mods = []
        for kind, parts in slots:
            for part in parts:
                link = {'part': part, 'id': mod_ids[dict_id, part]}
                if kind == 'magazine':
                    module = module_of[part]
                    link['capacity'] = size_of(module)
                    if module in OWN_CLIPS:
                        folder, *pair = OWN_CLIPS[module]
                        link['retime'] = {'hands': [f'{folder}/{HANDS}/{clip}' for clip in pair],
                                          'item': [f'{folder}/{ITEM}/{clip}' for clip in pair]}
                        reads.add(f'{folder}/*')
                mods.append(link)
        config_edit['part_sets'].append({
            'file': DICTIONARY, 'key': name, 'base': dict_id,
            'slots': [{'slot': KINDS[kind][0], 'label': KINDS[kind][1], 'parts': parts} for kind, parts in slots],
            'modifications': mods, 'reload_by_size': RELOAD_BY_SIZE,
            'legacy': existing.get(dict_id, {}).get('legacy', []),
        })
    config_edit['_inputs'] = [{'files': path} for path in sorted(reads)]

    items_rows = {part: item_row(part, {'name': part_rows[module_of[part]][3], 'base_cost': PRICE, 'premium': 'false'})
                  for part in worn}
    print(f'{len(out_sets)} sets, {len(mod_ids)} compatible pairs, {len(worn)} parts')
    if not write:
        return
    ITEMS_EDIT.write_text(json.dumps(items_edit, indent=1, ensure_ascii=False) + '\n', encoding='utf-8')
    CONFIG_EDIT.write_text(json.dumps(config_edit, indent=1, ensure_ascii=False) + '\n', encoding='utf-8')
    write_items(items_rows)
    write_texts(donor, worn, module_of, kind_of)


def dictionary_cfg(dictionary, dict_id):
    return next(row['cfg_name'] for row in dictionary['items_dict'] if row['dict_id'] == dict_id)


def name_key(module):
    return f'st_{module}_name'


def desc_key(module):
    return f'st_srp_part_{module}_desc'


def write_items(new):
    """items.tsv with `new` ({dict id: row}) in dict id order (a row it has is replaced)."""
    lines = ITEMS_TSV.read_text(encoding='utf-8').splitlines(keepends=True)
    head = [line for line in lines if line.startswith('#') or line.startswith('items\t')]
    rows = {int(line.split('\t')[0]): line for line in lines if line not in head and line.strip()}
    for dict_id, row in new.items():
        rows[dict_id] = '\t'.join(row) + '\n'
    ITEMS_TSV.write_text(''.join(head) + ''.join(rows[k] for k in sorted(rows)), encoding='utf-8')


def write_texts(donor, worn, module_of, kind_of):
    """Each table with the parts' names and descriptions and the slots' labels, in key order."""
    english = leaves(donor / 'english.leaves')
    for language in LANGUAGES:
        own = leaves(donor / f'{language}.leaves') if language in DONOR_LANGUAGES else {}
        words = WORDS[language]
        texts = {label: words[KIND_ORDER.index(kind)] for kind, (_, label) in KINDS.items()}
        for part in worn:
            module = module_of[part]
            name = own.get('strings.' + name_key(module)) or english.get('strings.' + name_key(module))
            if not name:
                sys.exit(f'{module}: no name in 0.69d0')
            texts[name_key(module)] = name.strip() if language in CYRILLIC else name.strip().translate(LOOK_ALIKES)
            kind = kind_of[part]
            texts[desc_key(module)] = (words[5].format(size_of(module)) if kind == 'magazine'
                                       else words[KIND_ORDER.index(kind)])
        path = TABLES / f'{language}.tsv'
        head, *lines = path.read_text(encoding='utf-8').splitlines()
        table = dict(line.split('\t', 1) for line in lines)
        table.update(texts)
        path.write_text('\n'.join([head] + [f'{k}\t{table[k]}' for k in sorted(table)]) + '\n', encoding='utf-8')


if __name__ == '__main__':
    main()
