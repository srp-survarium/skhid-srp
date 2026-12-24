#!/usr/bin/env python3
"""The guns' first-person projection: ../content-edit/weapon-view-069.json.

usage: python3 -I view_profiles.py                      check the edit list against view_factors_069.tsv
                                                        and iron-sights-1.json, and every row of every edit list
                                                        as the game takes one
       python3 -I view_profiles.py --write              make the edit list from them
       python3 -I view_profiles.py --retail <leaves>    make view_factors_069.tsv from 0.69d0's game.options

<leaves>  0.69d0's game.options as `vostok-port dump-config --leaves` prints it (`weapons.<item>.parameters.
          weapon_fov_factor<TAB>float:1.0`)

0.69d0's first-person camera (update_camera 0x2002C2D70) draws the held gun with 65 degrees times its
item's weapon_fov_factor at the hip, its aimed_weapon_fov_factor fully aimed, between them by the aim.
view_factors_069.tsv holds the two of every 0.69d0 item ../remodel-069/items.tsv makes a gun of, as
0.69d0 has them; the edit list puts them in the dictionary's srp_weapon_views under each gun's dict id
(weapon-modules-1.json's data/srp_gun), which patch 161 reads.

Each gun whose iron sights ../content-edit/iron-sights-1.json moves to 0.69d0's eye also gets
`aim_offset_026g`: its parameters/aim_offset before that edit (the edit's `from`; 0 for a gun that had
none, which the edit adds), the iron sights' eye of revision 73. The player's sight distance (patch 219,
docs/notes/weapon-view-settings.md) moves the eye toward it. The guns with an optic of their own, which
the edit leaves out, have none.

Each pistol 0.69d0 holds on its own pistol stance also gets `hip_move` (a float3) and `hip_turn` (a
float4): the rigid move of the eye's space, hip_places_069.tsv's (made by hip_places.py), that takes the
gun from where 0.26g holds it at the hip to where 0.69d0 does; patch 161 gives it to the gun's `Weapon`
bone in the first person, whole at the hip and none fully aimed.
"""
import json
import math
import re
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCRIPTS = HERE.parent
FACTORS = HERE / 'view_factors_069.tsv'
EDIT = SCRIPTS / 'content-edit/weapon-view-069.json'
ABOUT = ("The 0.69d0 first-person weapon projection (patch 161): under each gun's dict id (weapon-modules-1.json), "
         "its 0.69d0 item's parameters/weapon_fov_factor and aimed_weapon_fov_factor (view_factors_069.tsv), and for "
         "each pistol 0.69d0 holds on its pistol stance its place at the hip, hip_move and hip_turn "
         "(hip_places_069.tsv); made by scripts/weapon-modules/view_profiles.py.")
KEYS = ('weapon_fov_factor', 'aimed_weapon_fov_factor')
IRON = SCRIPTS / 'content-edit/iron-sights-1.json'
PLACES = HERE / 'hip_places_069.tsv'


def row_problems(rows):
    """Why the game leaves out rows of srp_weapon_views ({name: {key: value}}), a gun's whole view with it: the rules
    of its reader (client-patches/rust/patches/src/vostok/weapon_view.rs, `row`)."""
    def floats(value, count):
        return isinstance(value, list) and len(value) == count and all(
            isinstance(v, (int, float)) and math.isfinite(v) for v in value)

    problems, guns = [], {}
    for name, row in rows.items():
        def bad(why):
            problems.append(f'{name}: {why}')
        gun = row.get('gun')
        if type(gun) is not int or not 0 < gun < 1 << 16:
            bad(f'gun {gun} is no dict id')
        elif guns.setdefault(gun, name) != name:
            bad(f'gun {gun} is {guns[gun]}\'s already')
        if not floats(row.get('fov'), 2) or not all(0 < factor <= 1 for factor in row['fov']):
            bad(f'fov {row.get("fov")} is no two factors in (0, 1]')
        offset = row.get('aim_offset_026g', 0.0)
        if type(offset) not in (int, float) or not abs(offset) <= 1:
            bad(f'aim_offset_026g {offset} is no number of a metre or less')
        move, turn = row.get('hip_move'), row.get('hip_turn')
        if (move is None) != (turn is None):
            bad('hip_move and hip_turn go together, and it has one of them')
        elif move is not None:
            if not floats(move, 3) or math.hypot(*move) > 1:
                bad(f'hip_move {move} is no move of a metre or less')
            if not floats(turn, 4) or abs(sum(v * v for v in turn) - 1) >= 1e-3:
                bad(f'hip_turn {turn} is no unit turn')
    return problems


def listed_rows():
    """{name: row} of srp_weapon_views as the edit lists add them."""
    rows = {}
    for path in sorted(EDIT.parent.glob('*.json')):
        text = path.read_text(encoding='utf-8')
        for add in json.loads(text).get('add_value', []) if 'srp_weapon_views' in text else []:
            if (add['table'], add['key']) == ('', 'srp_weapon_views'):
                rows.update(add['value'])
            elif add['table'] == 'srp_weapon_views':
                rows[add['key']] = add['value']
    return rows


def items():
    """{config stem: (gun dict id, 0.69d0 item)} of every gun of remodel-069/items.tsv."""
    rows = [line.split('\t') for line in (SCRIPTS / 'remodel-069/items.tsv').read_text().splitlines()
            if line and not line.startswith('#')]
    donors = {config: donor for _, config, _, donor, _ in rows}
    lists = json.loads((SCRIPTS / 'content-edit/weapon-modules-1.json').read_text())['add_value']
    ids = {path: edit['value'] for edit in lists if edit['key'] == 'srp_gun' for path in edit['files']}
    if donors.keys() != ids.keys():
        sys.exit('remodel-069/items.tsv and weapon-modules-1.json are not of the same guns')
    return {Path(config).stem: (ids[config], donor) for config, donor in donors.items()}


def factors():
    """{0.69d0 item: [hip, aimed]} of view_factors_069.tsv."""
    rows = [line.split('\t') for line in FACTORS.read_text().splitlines() if not line.startswith('#')]
    return {donor: [float(hip), float(aimed)] for donor, hip, aimed in rows}


def iron_026g():
    """{config stem: its aim_offset before iron-sights-1.json} of every gun that edit moves."""
    edits = json.loads(IRON.read_text())
    out = {Path(e['file']).stem: float(e['from']) for e in edits['set'] if e['path'] == 'parameters/aim_offset'}
    for e in edits['add_value']:
        if (e['table'], e['key']) == ('parameters', 'aim_offset'):
            out.update({Path(path).stem: 0.0 for path in e['files']})
    return out


def places():
    """{config stem: {'hip_move': [x, y, z], 'hip_turn': [x, y, z, w]}} of hip_places_069.tsv."""
    rows = [line.split('\t') for line in PLACES.read_text().splitlines() if not line.startswith('#')]
    return {stem: {'hip_move': [float(v) for v in row[:3]], 'hip_turn': [float(v) for v in row[3:7]]}
            for stem, _, *row in rows}


def edit():
    """The edit list, as view_factors_069.tsv, iron-sights-1.json and hip_places_069.tsv make it."""
    have, iron, hip = factors(), iron_026g(), places()
    if not hip.keys() <= items().keys():
        sys.exit(f'{PLACES.name} names a gun remodel-069/items.tsv has not')
    value = {stem: {'gun': gun, 'fov': have[donor]} | ({'aim_offset_026g': iron[stem]} if stem in iron else {})
             | hip.get(stem, {}) for stem, (gun, donor) in sorted(items().items())}
    return {'_about': ABOUT, 'add_value': [{'files': ['gameplay/db_static_dictionaries'], 'table': '',
                                            'key': 'srp_weapon_views', 'value': value}]}


def retail(leaves):
    """view_factors_069.tsv from 0.69d0's leaves: every donor's two factors, as its float32."""
    found = {(item, key): float(number) for item, key, number in re.findall(
        r'^weapons\.(\w+)\.parameters\.(\w+)\t(?:float|int):(\S+)$', leaves.read_text(), re.M) if key in KEYS}
    donors = sorted({donor for _, donor in items().values()})
    shortest = lambda v: float(f'{struct.unpack("<f", struct.pack("<f", v))[0]:.7g}')
    lines = [f'# 0.69d0 item\t{KEYS[0]}\t{KEYS[1]} (its parameters in 0.69d0 game.options; view_profiles.py --retail)']
    lines += [f'{donor}\t' + '\t'.join(repr(shortest(found[donor, key])) for key in KEYS) for donor in donors]
    FACTORS.write_text('\n'.join(lines) + '\n')
    print(f'{FACTORS.name}: {len(donors)} items')


def main():
    args = sys.argv[1:]
    if args[:1] == ['--retail'] and len(args) == 2:
        return retail(Path(args[1]))
    if args == ['--write']:
        EDIT.write_text(json.dumps(edit(), indent=1) + '\n')
        return print(f'{EDIT.name} written')
    if args:
        sys.exit(__doc__)
    want = edit()
    if json.loads(EDIT.read_text()) != want:
        sys.exit(f'{EDIT.name} is not view_factors_069.tsv\'s (python3 -I view_profiles.py --write)')
    rows = want['add_value'][0]['value']
    listed = listed_rows()
    if problems := row_problems(listed):
        sys.exit('\n'.join(problems))
    irons = sum('aim_offset_026g' in row for row in rows.values())
    hips = sum('hip_move' in row for row in rows.values())
    print(f'{EDIT.name}: the {len(rows)} guns at their 0.69d0 items\' factors, {irons} with their iron sights\' '
          f'revision 73 aim_offset, {hips} pistols at 0.69d0\'s place at the hip; '
          f'the game takes each of the {len(listed)} rows of all the edit lists')


if __name__ == '__main__':
    main()
