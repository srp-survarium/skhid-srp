#!/usr/bin/env python3
"""make_edits.py: write content-edit/range-069-1.json, the shooting range's respawn points and patrol graphs.

usage: python3 -I make_edits.py [--check]

--check  says whether the edit list in the tree is what this makes (exit status 1 if not).

donor.json is what the converter reads of 0.69d's project (projects/shooting_range/test/client_project,
the donor_project of port.json), its server_objects: the nine respawn points (only the keys this
reads) and the eight patrol graphs whole, every number as the donor's type (an int, or a float with a
point). The pack (port.json) makes the scene and the nine points; this list makes them a range:

- every point: no spawn protection (maps.tsv's row, 0 s), no enemy radius (the donor's 0 kept);
- the six posts (each a patrol vertex with an endless wait): the stock 0.8 m ally radius and priority
  2, above the two loop starts (the game takes the free point of the highest priority first:
  select_respawn_points 0x3171D0, rules_and_score.md);
- the two loop starts: priority 1, the 0.8 m radius, and an ally zone over their loop's path (a
  collision_geometry box, as the v0.11 ports' points have theirs), so a start is free only while its
  loop has no walker. Loop B's box is straight; loop A's is turned along the loop (a straight one
  would hold post v1 and its point);
- server_objects/patrol_graphs: the donor's eight graphs, in the donor's shape (the range's
  stations: the match server reads them; the game reads only the server_objects tables its rules
  look up by name);
- Keeper of the Artifacts' hidden anomaly, as artefact-keeper-1.json gives every other map
  (scripts/artefact-keeper/make_edit.py's ANOMALY), appended here because that list pins each
  project's count of client objects, which only the pack's build gives.

The converter writes the donor's points in the donor's order (its index is its point_id, checked
here), each on the template's point, so a point is addressed by its full_name and its index.
"""
import importlib.util
import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', 'content-edit', 'range-069-1.json')
PROJECT = 'projects/v069d_shooting_range/day_4/client_project'
FOLDER = 'logic/respawn_point/'
ZONES = 'logic/srp_range/'

# The stations: patrol vertex -> the point that stands on it (the donor's names under FOLDER).
POSTS = {0: 'team_2/respawn_point(4)', 1: 'team_2/respawn_point(5)', 2: 'team_2/respawn_point(3)',
         3: 'team_2/respawn_point(1)', 4: 'team_2/respawn_point', 5: 'team_2/respawn_point(7)'}
LOOPS = {'a': ([6, 8, 9, 7], 'team_2/respawn_point(6)'), 'b': ([10, 11, 12, 13], 'team_2/respawn_point(2)')}
POST_PRIORITY, LOOP_PRIORITY, ALLY_RADIUS = 2, 1, 0.8
# A zone's margin round its loop's vertices, and its height: the walkers' feet are at 1.07 to 1.09 m.
MARGIN, ZONE_FLOOR, ZONE_HALF_HEIGHT = 1.5, 0.07, 2.0
# The least distance on the ground from a zone to a point or vertex of another station.
CLEARANCE = 1.8
# Loop A's box is turned about the up axis by this angle: the engine's rotation_y turns +z to
# (-sin a, 0, cos a) (mapdata::math::heading), so its long side (local z) runs along the loop.
TURN = {'a': 0.5847, 'b': 0.0}

# A collision_geometry as the v0.11 ports' respawn zones are (v011e_level_03's logic/team2/respawn_colision(3)).
GEOMETRY = {
    'game_object_type': 'collision_geometry', 'type': 'object', 'tool_name': 'misc', 'lib_name': 'collision_geometry',
    'lib_guid': '001d0277-a08c-4fda-9d97-bfd650381e60', 'layer': 'default', 'is_temporary': False, 'mode': 0,
    'filter_group': 1, 'filter_mask': 32, 'collision_filter_group': 1, 'collision_filter_mask': 1,
    'pivot': [0.0, 0.0, 0.0], 'scale': [1.0, 1.0, 1.0],
}


def keeper_anomaly():
    """artefact-keeper's hidden anomaly, as its make_edit.py writes it for every map."""
    path = os.path.join(HERE, '..', 'artefact-keeper', 'make_edit.py')
    spec = importlib.util.spec_from_file_location('keeper_make_edit', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.ANOMALY


def axes(turn):
    """The box's local x and z on the ground (x, z) after the engine's rotation_y by `turn`."""
    return (math.cos(turn), math.sin(turn)), (-math.sin(turn), math.cos(turn))


def box(points, turn):
    """(centre x, centre z, half x, half z) of the box turned by `turn` round `points` with MARGIN."""
    ax, az = axes(turn)
    us = [p[0] * ax[0] + p[2] * ax[1] for p in points]
    ws = [p[0] * az[0] + p[2] * az[1] for p in points]
    cu, cw = (min(us) + max(us)) / 2, (min(ws) + max(ws)) / 2
    return (cu * ax[0] + cw * az[0], cu * ax[1] + cw * az[1],
            (max(us) - min(us)) / 2 + MARGIN, (max(ws) - min(ws)) / 2 + MARGIN)


def outside(p, zone, turn):
    """How far `p` lies outside the zone on the ground, 0 inside."""
    cx, cz, hx, hz = zone
    ax, az = axes(turn)
    dx, dz = p[0] - cx, p[2] - cz
    u, w = dx * ax[0] + dz * ax[1], dx * az[0] + dz * az[1]
    return math.hypot(max(abs(u) - hx, 0.0), max(abs(w) - hz, 0.0))


def r(x):
    return round(x, 3)


def make():
    donor = json.load(open(os.path.join(HERE, 'donor.json'), encoding='utf-8'))
    points = {p['full_name']: p for p in donor['respawn_points']}
    for index, point in enumerate(donor['respawn_points']):
        assert point['point_id'] == index and point['full_name'].startswith(FOLDER), point['full_name']
    graphs = donor['patrol_graphs']
    assert len(graphs) == 8 and all(g['vertices'] == graphs[0]['vertices'] and g['edges'] == graphs[0]['edges']
                                    for g in graphs), 'the eight graphs share their vertices and edges'
    vertices = [v['position'] for v in graphs[0]['vertices']]
    edges = graphs[0]['edges']
    endless = {e['p0'] for e in edges if e['p0'] == e['p1'] and e['min_aim_time_in_ms'] >= 10 ** 9}
    assert endless == set(POSTS), endless
    for name, (loop, _) in LOOPS.items():
        ring = [(e['p0'], e['p1']) for e in edges if e['p0'] in loop]
        assert sorted(ring) == sorted(zip(loop, loop[1:] + loop[:1])), name
    team1 = [p for p in donor['respawn_points'] if p['team'] == 1]
    assert len(team1) == 8 and {FOLDER + n for n in POSTS.values()} | {FOLDER + s for _, s in LOOPS.values()} \
        == {p['full_name'] for p in team1}
    for vertex, name in POSTS.items():
        assert math.dist(points[FOLDER + name]['position'], vertices[vertex]) < 0.5, name
    for loop, name in LOOPS.values():
        assert math.dist(points[FOLDER + name]['position'], vertices[loop[0]]) < 0.5, name
    for p in donor['respawn_points']:
        assert p['invulnerability_time'] == 0 and p['enemy_check_radius'] == 0, p['full_name']

    edits = {'_about': (
        "The 0.69d shooting range's points and stations (map 251, project v069d_shooting_range/day_4 of pack "
        "range-069; scripts/range-069/make_edits.py made this list from the donor's server objects, donor.json). "
        "The six posts take the stock 0.8 m ally radius and priority 2, above the two loop starts (1); each loop "
        "start has an ally zone over its loop's path (loop A's turned along it), so it is free only while its "
        "loop has no walker; the donor's eight patrol graphs are the project's server_objects/patrol_graphs, "
        "where the match server finds the stations; and Keeper of the Artifacts' hidden anomaly as "
        "artefact-keeper-1 gives every other map (its make_edit.py's), which pins each project's count of "
        "client objects (only the pack's build gives the range's)."),
        'append_entry': [], 'set_value': [], 'set_entry': [], 'add_value': []}
    edits['append_entry'].append({'file': PROJECT, 'list': 'client_objects', 'unique_key': 'full_name',
                                  'vectors': True, 'value': keeper_anomaly()})
    zones = {}
    for name, (loop, start) in LOOPS.items():
        corners = [vertices[i] for i in loop]
        zone = box(corners, TURN[name])
        zones[name] = zone
        assert all(outside(p, zone, TURN[name]) == 0 for p in corners + [points[FOLDER + start]['position']]), name
        others = [vertices[v] for v in POSTS] + [points[FOLDER + n]['position'] for n in POSTS.values()]
        others += [vertices[i] for other, (l, _) in LOOPS.items() if other != name for i in l]
        others += [points[FOLDER + s]['position'] for other, (_, s) in LOOPS.items() if other != name]
        nearest = min(outside(p, zone, TURN[name]) for p in others)
        assert nearest >= CLEARANCE, (name, nearest)
        cx, cz, hx, hz = zone
        geometry = dict(GEOMETRY, name='loop_%s_zone' % name, full_name=ZONES + 'loop_%s_zone' % name,
                        position=[r(cx), r(ZONE_FLOOR + ZONE_HALF_HEIGHT), r(cz)],
                        rotation=[0.0, TURN[name], 0.0],
                        meshes=[{'type': 1, 'position': [0.0, 0.0, 0.0], 'rotation': [0.0, 0.0, 0.0],
                                 'scale': [r(hx), ZONE_HALF_HEIGHT, r(hz)]}])
        edits['append_entry'].append({'file': PROJECT, 'list': 'client_objects', 'unique_key': 'full_name',
                                      'vectors': True, 'value': geometry})
        point = points[FOLDER + start]
        edits['set_value'].append({'files': [PROJECT], 'path': 'server_objects/respawn_points[%d]/ally_zones' % point['point_id'],
                                   'value': {'collision_geometries': [{'name': ZONES + 'loop_%s_zone' % name}]}})
    for p in donor['respawn_points']:
        if p['team'] != 1:
            continue
        loop = p['full_name'][len(FOLDER):] in [s for _, s in LOOPS.values()]
        frm = {'point_id': p['point_id'], 'team': 1, 'priority': p['priority'],
               'ally_check_radius': float(p['ally_check_radius']), 'enemy_check_radius': 0.0}
        to = {'priority': LOOP_PRIORITY if loop else POST_PRIORITY, 'ally_check_radius': ALLY_RADIUS}
        edits['set_entry'].append({'file': PROJECT, 'list': 'server_objects/respawn_points',
                                   'where': {'full_name': p['full_name']}, 'from': frm, 'to': to})
    edits['add_value'].append({'files': [PROJECT], 'table': 'server_objects', 'key': 'patrol_graphs',
                               'vectors': True, 'value': graphs})
    return edits, zones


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
    edits, zones = make()
    made = text(edits)
    if sys.argv[1:] == ['--check']:
        with open(OUT, encoding='utf-8') as f:
            same = f.read() == made
        print('range-069-1.json: %s' % ('as make_edits.py makes it' if same else 'differs: run make_edits.py'))
        sys.exit(0 if same else 1)
    with open(OUT, 'w', encoding='utf-8', newline='\n') as f:
        f.write(made)
    for name, (cx, cz, hx, hz) in zones.items():
        print('loop %s zone: centre (%.3f, %.3f), half %.3f x %.3f, turned %.4f' % (name, cx, cz, hx, hz, TURN[name]))


if __name__ == '__main__':
    main()
