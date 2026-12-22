#!/usr/bin/env python3
"""make_desk.py: write content-edit/range-desk-1.json, the shooting range's weapon desk.

usage: python3 -I make_desk.py [--check]

--check  says whether the edit list in the tree is what this makes (exit status 1 if not).

The desk (docs/notes/shooting-range-desk.md, 2.10) is the range's middle office table in front of the
player's spawn: render_visuals[229], v069d_shooting_range/props/furniture/office_table_01, its pivot
(-42.701, 1.004, -0.293) turned a pure yaw (its local +z to world (1.000, 0, -0.014), toward the
spawn), its collision collision_objects[361] and [362]. In the model its top is at y 0.9625, x within
+-0.8125, z -0.275 to 0.700; in the world the top's centre is (-42.489, 1.966, -0.296), 0.8125 m half
across the range (world z) and 0.4875 m half deep (world x), the floor under it at y 1.113 (a ray down,
basement_terrain). The other two tables of the firing line (render_visuals[231], [232]) hold artefacts.
A player uses it from about (-41.35, 1.116, -0.30) facing -x, 4 m from the spawn (-37.41, 1.13, 0.44).

The list gives the range's project the root key srp_range_desk, which exe patch 85's desk reads at the
project's insert (range_desk.rs `place_of`): the box a player aims at, from the floor to the top over
the table's footprint (its 0.8 degree turn left out: the box is the world's axes), the two guns
the client shows across the top (just models, no pickup or collision of their own), and maps the
prompt's text into the hud's strings. built.py's rule (no srp_* root key) is the pack's project's,
before the edit lists: this key comes after it, and only the desk's reader takes it.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', 'content-edit', 'range-desk-1.json')
PROJECT = 'projects/v069d_shooting_range/day_4/client_project'

# The table's top centre, its half sizes along world x and z, and the floor under it.
TOP = (-42.489, 1.966, -0.296)
HALF_X, HALF_Z = 0.4875, 0.8125
FLOOR = 1.113
# The game's dict ids, each gun with one round it takes: AK-74M with 5.45x39, Remington 870 with buckshot.
DISPLAY = [{'gun': 3, 'round': 217}, {'gun': 15, 'round': 22}]


def make():
    half_y = round((TOP[1] - FLOOR) / 2, 4)
    centre = [TOP[0], round(FLOOR + half_y, 4), TOP[2]]
    desk = {'position': centre, 'half_sizes': [HALF_X, half_y, HALF_Z], 'rotation_y': 0.0, 'display': DISPLAY}
    return {
        '_about': 'The shooting range\'s weapon desk (docs/notes/shooting-range-desk.md 2.10; scripts/range-069/make_desk.py): '
                  'the middle table as the project\'s srp_range_desk (the box a player aims at, two display guns), '
                  'and its prompt "Change weapon (E)" in the hud\'s strings.',
        'add_value': [{'files': [PROJECT], 'table': '', 'key': 'srp_range_desk', 'vectors': True, 'value': desk}],
        'append_rows': [{'file': 'localization/flash_movies_localizations.options', 'path': 'hud_strings',
                         'rows': [[key, key] for key in ('st_srp_desk_change', 'st_srp_desk_refused')]}],
    }


def text(edits):
    lines = ['{', ' "_about": %s,' % json.dumps(edits['_about'], ensure_ascii=False)]
    keys = [k for k in edits if k != '_about']
    for n, key in enumerate(keys):
        lines.append(' %s: [' % json.dumps(key))
        rows = [json.dumps(e, ensure_ascii=False) for e in edits[key]]
        lines += ['  %s%s' % (row, ',' if i < len(rows) - 1 else '') for i, row in enumerate(rows)]
        lines.append(' ]%s' % (',' if n < len(keys) - 1 else ''))
    lines.append('}')
    return '\n'.join(lines) + '\n'


def main():
    made = text(make())
    if sys.argv[1:] == ['--check']:
        with open(OUT, encoding='utf-8') as f:
            same = f.read() == made
        print('range-desk-1.json: %s' % ('as make_desk.py makes it' if same else 'differs: run make_desk.py'))
        sys.exit(0 if same else 1)
    with open(OUT, 'w', encoding='utf-8', newline='\n') as f:
        f.write(made)


if __name__ == '__main__':
    main()
