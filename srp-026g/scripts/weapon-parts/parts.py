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

Each weapon item of items.tsv (the copies and retired items are out of it) whose gun takes parts gets a
set (a form is premium as its base is): its slots in the order forend, pistol
grip, charging handle, magazine, stock (the Attachments window's 11, 12, 13, 7, 10), each with the
parts of that kind in dict id order, and a form for every choice of a part a slot (dictionary.rs
PartSet). A gun of more than MAX_FORMS forms gets none, and is said. A form's dict id is forms.tsv's
(append-only: a set's base and the parts a form wears, sorted, keep their id for ever; new ones take
the next free number from FORM_FIRST).

Writes, with --write (else says what would change):
- forms.tsv;
- ../content-edit/weapon-parts-items-1.json: each part's item (a row like the AK-74's paired magazine,
  2682, its config a copy of that one's naming the part's model, texts and icon cell) and each set's
  forms' rows (part_forms); before items.tsv in release/content.tsv;
- ../content-edit/weapon-parts-config-1.json: each set (part_sets: the forms' configs, pairs, the
  set), a magazine's size by its 0.69d0 module id, the reload rule RELOAD_BY_SIZE, a magazine's own
  reload clips (OWN_CLIPS); at the manifest's end, after every edit of a gun's config;
- ../content-edit/items.tsv: a row of each part (PRICE) and form (its base's price);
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

FORMS = HERE / 'forms.tsv'
ITEMS_EDIT = SCRIPTS / 'content-edit/weapon-parts-items-1.json'
CONFIG_EDIT = SCRIPTS / 'content-edit/weapon-parts-config-1.json'
ITEMS_TSV = SCRIPTS / 'content-edit/items.tsv'
TABLES = SCRIPTS.parent / 'client-patches/localization'
DICTIONARY = 'gameplay/db_static_dictionaries'
# The owner's limit of forms a gun (the coordinator's brief, 2026-12-17): past it, a cut to propose.
MAX_FORMS = 64
FORM_FIRST = 3501
PRICE = 6000
# The owner's pick unless 0.69d0 has its own numbers (it has none: its magazines roll nothing and say
# nothing): reload_time and reload_empty_time x (1 + RELOAD_BY_SIZE x (size / the gun's size - 1)).
RELOAD_BY_SIZE = 0.5
# A magazine the gun's own reload clips cannot handle brings its own (0.69d0 reloads the PPSh's drum with
# reload_tactic_drum_magazine and reload_drum_magazine; pack ppsh-reload-069 has them in the part's
# folder): its clip folder and its tactical and empty clips, which a form wearing it plays, retimed by
# the size rule as every magazine's are.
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
    """[(base dict id, base name, [(kind, [part ids])])] of the live guns, and the cut ones."""
    made, cut = [], []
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
        count = 1
        for _, parts in slots:
            count *= len(parts) + 1
        (made if count <= MAX_FORMS else cut).append((dict_id, name, slots, count))
    return made, cut


def combinations(slots):
    """Each form's parts, sorted, in the set's order (dictionary.rs PartSet)."""
    out = [()]
    for _, parts in slots:
        out = [form + extra for extra in [()] + [(p,) for p in parts] for form in out]
    return [tuple(sorted(form)) for form in out]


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
    used = {row['dict_id'] for row in dictionary['items_dict']}
    table = read_tsv(ITEMS_TSV)
    columns = table[0][1:]
    items = {int(row[0]): dict(zip(columns, row[1:])) for row in table[1:]}
    item_row = lambda dict_id, values: [str(dict_id)] + [str(values.get(column, '')) for column in columns]
    rows = module_ids.read_rows()
    part_rows = {row[0]: row for row in rows if row[2] == 'part'}
    parts_of_module = {module: int(row[1]) for module, row in part_rows.items()}
    made, cut = sets(record, items, parts_of_module)
    for dict_id, name, slots, count in cut:
        print(f'{name} ({dict_id}): {count} forms, over {MAX_FORMS}: no set (' +
              ', '.join(f'{kind} {len(parts)}' for kind, parts in slots) + ')', file=sys.stderr)

    # forms.tsv: a form's id by its set and parts
    known = {(int(r[0]), r[1]): int(r[2]) for r in read_tsv(FORMS)}
    taken = used | set(known.values()) | {int(r[1]) for r in rows}
    next_id = FORM_FIRST
    new_forms = []
    out_sets = []
    for dict_id, name, slots, count in made:
        forms = [dict_id]
        for combo in combinations(slots)[1:]:
            key = (dict_id, ','.join(map(str, combo)))
            if key not in known:
                while next_id in taken:
                    next_id += 1
                taken.add(next_id)
                known[key] = next_id
                new_forms.append((*key, next_id))
            forms.append(known[key])
        out_sets.append((dict_id, name, slots, forms))
        print(f'{name} ({dict_id}): {count} forms: ' + ', '.join(f'{kind} {len(parts)}' for kind, parts in slots))

    # the parts a set names: their items
    worn = sorted({part for _, _, slots, _ in out_sets for _, parts in slots for part in parts})
    module_of = {int(row[1]): row[0] for row in part_rows.values()}
    kind_of = {part: kind for _, _, slots, _ in out_sets for kind, parts in slots for part in parts}
    cells = [[row, column] for column in ICON_COLUMNS for row in range(1, ICON_ROWS + 1)]
    if len(worn) > len(cells):
        sys.exit(f'{len(worn)} parts, {len(cells)} icon cells')
    items_edit = {'_about': 'The parts guns wear (scripts/weapon-parts/parts.py; docs/notes/weapon-parts.md): '
                            'each part\'s item, made like the AK-74\'s paired magazine (2682), and each set\'s '
                            'forms\' rows; before items.tsv.',
                  'copy': [], 'add_entry': [], 'set_string': [], 'set': [], 'part_forms': []}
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
    for dict_id, name, slots, forms in out_sets:
        items_edit['part_forms'].append({'file': DICTIONARY, 'base': dict_id, 'forms': forms[1:]})

    config_edit = {'_about': 'The parts guns wear (scripts/weapon-parts/parts.py; docs/notes/weapon-parts.md): each '
                             'set\'s forms\' configs, the base\'s as every row above leaves it with the parts it '
                             'wears (data/srp_parts), their items_compatibility pairs and the set '
                             '(srp_module_sets); a magazine of another size its size and reload.',
                   '_inputs': [], 'part_sets': []}
    # what part_sets reads besides the dictionary (build-content gives a list only what it declares):
    # each set's base's config, and the clips it retimes: the base's, a magazine's own
    reads, clips = set(), set()
    for dict_id, name, slots, forms in out_sets:
        magazines = {str(part): size_of(module_of[part]) for kind, parts in slots if kind == 'magazine' for part in parts}
        own = {part: OWN_CLIPS[module_of[int(part)]] for part in magazines if module_of[int(part)] in OWN_CLIPS}
        config_edit['part_sets'].append({
            'file': DICTIONARY, 'key': name,
            'slots': [{'slot': KINDS[kind][0], 'label': KINDS[kind][1], 'parts': parts} for kind, parts in slots],
            'forms': forms, 'magazines': magazines,
            **({'clips': {part: {'hands': [f'{folder}/{HANDS}/{clip}' for clip in pair],
                                 'item': [f'{folder}/{ITEM}/{clip}' for clip in pair]}
                          for part, (folder, *pair) in own.items()}} if own else {}),
            'reload_by_size': RELOAD_BY_SIZE,
        })
        reads.add(dictionary_cfg(dictionary, dict_id))
        for folder, *pair in own.values():
            clips.update(f'{folder}/{view}/{clip}.{ext}' for view in (HANDS, ITEM) for clip in pair
                         for ext in ('b-spline', 'bones_names'))
        stem = Path(dictionary_cfg(dictionary, dict_id)).stem
        # the base's clips, retimed for a form with a magazine of the size rule
        if any(set(map(int, set(magazines) - set(own))) & set(combo) for combo in combinations(slots)[1:]):
            clips.add(f'animations/single/weapons/srp_reload/{stem}/*')
    config_edit['_inputs'] = [{'files': path} for path in sorted(reads)] + [{'files': glob} for glob in sorted(clips)]

    items_rows = {part: item_row(part, {'name': part_rows[module_of[part]][3], 'base_cost': PRICE, 'premium': 'false'})
                  for part in worn}
    for dict_id, name, slots, forms in out_sets:
        price, premium = items[dict_id]['base_cost'], items[dict_id]['premium']
        for form in forms[1:]:
            items_rows[form] = item_row(form, {'name': f'{name}_parts_{form}', 'base_cost': price, 'premium': premium})
    print(f'{len(out_sets)} sets, {sum(len(f) - 1 for *_, f in out_sets)} forms ({len(new_forms)} new), '
          f'{len(worn)} parts, {len(cut)} guns cut')
    if not write:
        return
    with FORMS.open('a', encoding='utf-8') as out:
        out.write(''.join(f'{s}\t{p}\t{d}\n' for s, p, d in new_forms))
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
