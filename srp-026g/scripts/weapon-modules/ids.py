#!/usr/bin/env python3
"""The fitted modules' dict ids: ids.tsv (docs/notes/attachments.md, the table's `fits`).

usage: python3 -I ids.py <plan> <players' files> [--write]

<plan>            the output of resource-porter's `plan-modules-069d <game.options> <sidecar>`: each
                  gun's fits as 0.69d0's data gives them
<players' files>  the players' gameplay/db_static_dictionaries (the dict ids in use)

A module a player fits needs an item, and an item a dict id. ids.tsv is append-only: a row is never
changed, a number never given to another module.
- A scope's id is its shop item's (../scope-fits/optics.tsv says which 0.69d0 module each sold scope
  is): ownership does not change.
- A muzzle device or grip 0.69d0 sells (it rolls stats on it) that fits a gun of ours takes the next
  number from 2601 that the dictionary and this table do not use, in the order of 0.69d0's ids,
  muzzle devices first. (2601-2635 are the parked muzzle port's, kept for the same modules.)
- A part a weapon wears for its look (the plan's `Part(...)` fits: a forend, a pistol grip, a
  charging handle, a magazine, a stock; ../weapon-parts) takes the next number from 2701 the same
  way, kind `part`.
Without --write it only says what it would add.

usage: python3 -I ids.py ModuleKinds | AttachmentStats

The lobby movie knows a muzzle device's and a grip's slot by a table made of ids.tsv, the class
survarium.data.ModuleKinds, and what each device and grip changes on its weapon by AttachmentStats,
made of ../muzzle-devices/devices.tsv, effect_scale.tsv and ../weapon-grips/grips.tsv: the lobby's
build makes them with this at every build (flash/lobby_menu/movie.json `made`), which prints the
table named.
"""
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent

FIRST = 2601
PART_FIRST = 2701
HEAD = ('# The fitted modules\' dict ids (ids.py; append-only): 0.69d0 module, our dict id, its kind, our item.\n'
        '# No item is made for an id no gun takes in the built table; the id stays taken: 2652-2655 (the VSSK\'s\n'
        '# barrels, its suppressor in other shapes), 2667, 2669, 2670 (the OTs-14\'s and the SR-3M\'s own foregrips).\n'
        '# module\tdict id\tkind\titem\n')


TABLE = HERE / 'ids.tsv'
DEVICES = HERE.parent / 'muzzle-devices/devices.tsv'
GRIPS = HERE.parent / 'weapon-grips/grips.tsv'
EFFECTS = HERE.parent / 'muzzle-devices/effect_scale.tsv'
# A device whose shot effect has no light and no fire (effect_scale.tsv: no light's peak) hides the
# shot's flash: a line of its own, the barrel length roll's icon (2010..) and these words.
NO_FLASH = {'icon': 33, 'label': 'st_srp_no_muzzle_flash'}
# A stat a device or a grip changes (a share of the weapon's own value: modifier type 2), as the
# card shows the game's own weapon roll of the same key: that roll's line (its ui_desc prop_id: the
# value and its colour; Alt counts it as such a roll, UpgradeWindow.withFitted) and icon
# (gameplay/items/modifications: 2070.. aim time, 2080.. the six kick bounds, 2020.. barrel
# rifling); `words`, the line whose name says what the share is of: the weapon card's own "Aim
# time" (133) for aim time, as the roll's "Aiming speed" would read a longer aim as faster.
STAT_UI = {
    'parameters/aim_time': {'prop': 102, 'icon': 39, 'words': 133},
    'recoil': {'prop': 115, 'icon': 40, 'words': 115},
    'dispersion/base_dispersion': {'prop': 2, 'icon': 34, 'words': 2},
}


def read_rows():
    return [line.split('\t') for line in TABLE.read_text().splitlines()
            if line and not line.startswith('#')] if TABLE.exists() else []


def movie_table(rows):
    """The lobby's ModuleKinds of ids.tsv's rows: a list a kind the window has a slot for (scopes are
    the shop's own range), a dict id a row."""
    head = ('# The Attachments window\'s slot of a muzzle device or a grip, by its dict id.\n'
            'list\tdict:int\n')
    return head + ''.join(f'{kind}\t{row[1]}\n' for kind in ('muzzle', 'grip') for row in rows if row[2] == kind)


def table_rows(path):
    return [line.split('\t') for line in path.read_text().splitlines() if line and not line.startswith('#')]


def stats_table():
    """The lobby's AttachmentStats: a row a stat of a device (devices.tsv's stats, `key share; ...`)
    or a grip (grips.tsv's recoil and aim_time), in dict id order."""
    found = []
    flashless = {row[1] for row in table_rows(EFFECTS) if row[0] == 'effect' and row[4] == row[5] == '-'}
    for row in table_rows(DEVICES):
        if row[5] in flashless:
            found.append((int(row[0]), None, 0.0))
        for stat in filter(None, (part.strip() for part in row[6].split(';'))):
            if stat == '-':
                continue
            key, share = stat.rsplit(' ', 1)
            found.append((int(row[0]), key, float(share)))
    for row in table_rows(GRIPS):
        for key, share in (('recoil', row[5]), ('parameters/aim_time', row[6])):
            if float(share):
                found.append((int(row[0]), key, float(share)))
    head = ('# What a muzzle device or a grip changes on its weapon: a row a stat, its share of the weapon\'s\n'
            '# own value (modifier type 2), the card line and icon of the game\'s weapon roll of that key; a\n'
            '# line with no stat (prop 0) its icon and its words (label).\n'
            'list\tdict:int\tshare:String\tprop:int\ticon:int\twords:int\tlabel:String\n')
    out = []
    for dict_id, key, share in sorted(found, key=lambda f: f[0]):
        if key is None:
            out.append(f"stats\t{dict_id}\t\t0\t{NO_FLASH['icon']}\t0\t{NO_FLASH['label']}\n")
            continue
        if key not in STAT_UI:
            sys.exit(f'{dict_id}: no card line for the stat {key} (ids.py STAT_UI)')
        ui = STAT_UI[key]
        out.append(f"stats\t{dict_id}\t{share:g}\t{ui['prop']}\t{ui['icon']}\t{ui['words']}\t\n")
    return head + ''.join(out)


def main():
    if sys.argv[1:] == ['ModuleKinds']:
        return sys.stdout.write(movie_table(read_rows()))
    if sys.argv[1:] == ['AttachmentStats']:
        return sys.stdout.write(stats_table())
    plan, live = Path(sys.argv[1]), Path(sys.argv[2])
    table = TABLE
    rows = read_rows()
    have = {r[0] for r in rows}
    sys.path.insert(0, str(HERE.parent / 'sight-alignment'))
    import model as cfgs  # the players' dictionary (NumPy)
    items = cfgs.config(live / 'gameplay/db_static_dictionaries')['items_dict']
    by_name = {r['name']: r['dict_id'] for r in items}
    used = set(by_name.values()) | {int(r[1]) for r in rows}
    fits = {'muzzle': set(), 'grip': set(), 'scope': set(), 'part': set()}
    for line in plan.read_text().splitlines():
        words = line.split()
        if words[:1] == ['fit'] and words[1] != 'SecondSight':
            fits[words[1].split('(')[0].lower()].add(words[2])
    new = []
    for line in (HERE.parent / 'scope-fits/optics.tsv').read_text().splitlines():
        if not line or line.startswith('#'):
            continue
        item, module = line.split('\t')[:2]
        if module not in have:
            if module not in fits['scope']:
                print(f'{module} ({item}): fits no gun of the plan', file=sys.stderr)
            new.append([module, str(by_name[item]), 'scope', item])
    next_id = FIRST
    for kind in ('muzzle', 'grip', 'part'):
        if kind == 'part':
            next_id = PART_FIRST
        for module in sorted(fits[kind] - have):
            while next_id in used:
                next_id += 1
            used.add(next_id)
            new.append([module, str(next_id), kind, f'srp_{kind}_{module}'])
    for row in new:
        print('\t'.join(row))
    print(f'{len(rows)} rows, {len(new)} new', file=sys.stderr)
    if '--write' in sys.argv and new:
        table.write_text(HEAD + ''.join('\t'.join(r) + '\n' for r in rows + new))


if __name__ == '__main__':
    main()
