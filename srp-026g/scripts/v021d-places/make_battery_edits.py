#!/usr/bin/env python3
"""The v0.21 ports' batteries on their floors: content-edit/v021d-battery-lift-1.json.

usage: python3 -I make_battery_edits.py <live folder> <places.tsv> <out.json>

<live folder> holds the 18 battery projects (projects/v021d_level_0N/<weather>_2/client_project, N 1-6) at
their game paths, as players have them. <places.tsv> is what `check_places` (crates/mapdata/examples) prints
for those projects from the same files: each battery's `floor`, how far the place is above the collision
under it.

0.26g keeps a battery's place apart from its spawner's: `spawned_item/position` is the spawner's position
plus LIFT along the spawner's up (`up`: all 253 spawners of native levels 1-6 within 0.5 mm), the model's
origin being that far above its base; the spawner stands on the floor, turned as the floor slopes. 0.21d has no `spawned_item`: its
battery lies at the spawner. The ports' packs wrote the spawner's position there, so every battery of the six
maps lay LIFT lower than 0.26g draws one standing on that floor, and deeper where 0.21d's spawner is itself
under the collision (37 of a weather's 228 by 3 cm or more, up to 0.21 m).

Each battery goes where 0.26g has one: LIFT along its spawner's up, and as far higher as the collision is
over the spawner where there is some within check_places' reach. The spawners themselves stay 0.21d's.
"""
import json
import math
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'content-edit'))
import content_edit as ce  # noqa: E402

LIFT = 0.12
PROJECTS = ['v021d_level_0%d/%s_2' % (n, w) for n in range(1, 7) for w in ('day', 'evening', 'rain')]
LIST = 'server_objects/victory_item_spawners'


def spawners(path):
    b = bytearray(open(path, 'rb').read())
    return [{k: ce.value_of(b, ce.find(b, k, e)) for k in ('point_id', 'position', 'rotation', 'spawned_item/position')}
            for e in ce.children(b, ce.find(b, LIST))]


def up(rotation):
    """The spawner's up in the world: the row (0, 1, 0) through Rx Ry Rz of the object's angles, which is where
    0.26g's own batteries are over their spawners."""
    (cx, sx), (cy, sy), (cz, sz) = ((math.cos(a), math.sin(a)) for a in rotation)
    rx = [[1, 0, 0], [0, cx, -sx], [0, sx, cx]]
    ry = [[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]]
    rz = [[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]]
    mul = lambda m, n: [[sum(m[i][k] * n[k][j] for k in range(3)) for j in range(3)] for i in range(3)]
    return mul(mul(rx, ry), rz)[1]


def floors(path):
    """{project: [each battery's floor, in the project's order, with its place]}"""
    out = {}
    with open(path) as f:
        names = f.readline().rstrip('\n').split('\t')
        for line in f:
            row = dict(zip(names, line.rstrip('\n').split('\t')))
            if row['kind'] == 'battery':
                out.setdefault(row['project'], []).append(row)
    return out


def main():
    live, places, out = sys.argv[1:4]
    floor = floors(places)
    edits, overs = [], []
    for project in PROJECTS:
        have = spawners(os.path.join(live, 'projects', project, 'client_project'))
        rows = floor[project]
        if len(rows) != len(have) or len({s['point_id'] for s in have}) != len(have):
            sys.exit(f'{project}: {len(have)} spawners, {len(rows)} places')
        for s, row in zip(have, rows):
            item = s['spawned_item/position']
            if any(abs(a - float(row[k])) > 0.001 for a, k in zip(item, 'xyz')) or list(item) != list(s['position']):
                sys.exit(f'{project}: battery {row["name"]} is not the place checked, or not at its spawner')
            over = max(0.0, -float(row['floor']))
            overs.append(over)
            to = [v + LIFT * u for v, u in zip(item, up(s['rotation']))]
            to[1] += over
            edits.append({'file': f'projects/{project}/client_project', 'list': LIST, 'where': {'point_id': s['point_id']},
                          'from': {'spawned_item/position': [round(v, 6) for v in item]},
                          'to': {'spawned_item/position': [round(v, 6) for v in to]}})
    about = ('The batteries of the six v0.21 ports (Rudnya, School, Vostok Radar Station, Chemical Plant, Tarakanovsky Fort, '
             'Mamayev Kurgan; day, evening and rain, Blackout on the same projects) lie on their floors (the owner, 2026-12-13, '
             'of the Fort: "batteries spawn there some are broken and are under textures"). 0.26g puts a battery '
             f'(spawned_item/position) {LIFT} m above its spawner, which stands on the floor: the model\'s origin is that far above '
             'its base. 0.21d has no spawned_item (its battery lies at the spawner), and the packs wrote the spawner\'s position '
             f'there: every battery lay {LIFT} m into the floor, and deeper where 0.21d\'s spawner is under the collision. Each '
             f'spawned_item/position goes {LIFT} m along its spawner\'s up, as 0.26g\'s own, and as far higher as the collision is over '
             f'the spawner ({sum(o >= 0.03 for o in overs)} of {len(edits)} by 3 cm or more, at most {max(overs):.2f} m); the spawners stay '
             '0.21d\'s. Made by '
             'scripts/v021d-places/make_battery_edits.py.')
    with open(out, 'w') as f:
        f.write('{\n "_about": %s,\n "set_entry": [\n' % json.dumps(about, ensure_ascii=False))
        f.write(',\n'.join('  ' + json.dumps(e) for e in edits))
        f.write('\n ]\n}\n')
    print(f'{out}: {len(edits)} batteries, {sum(o >= 0.03 for o in overs)} of them 3 cm or more under the collision')


if __name__ == '__main__':
    main()
