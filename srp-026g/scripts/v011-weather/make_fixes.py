#!/usr/bin/env python3
"""make_fixes.py: what the live Vostok Radar Station (v0.11-skhid) has over 0.11e's own map, on Vostok Radar
Station (v0.11)'s day, evening and rain, every mode's project, as content-edit/v011w-skhid-fixes-1.json.

usage: python3 -I make_fixes.py --live <folder> [--out <content-edit folder>]

--live    the files at their game paths as every list before this one leaves them (`srp-game-data get` of the
          stock db and every offered patch): projects/v011e_level_03/day_{2,4,5,8,ah}/client_project and the
          versions' 15 projects/v011w_level_03*/<weather>_{2,4,5,8,ah}/client_project.

The versions name the live port's models (pack v011e-radar-weather), so a fix made on a model reaches them
already (radar-v011e-seams, radar-v011e-textures, the materials). What the live day has in its projects over
0.11e's (pack maps-v011e, resource-porter's maps-v011e-13 and -14 plans; pack v011e-vostok-anomalies), read
from the live Team Deathmatch project, each version's projects take here:

- the antenna tree's walker collision: 0.11e ships an empty walker node for level/03/antenna_tree, so the
  tree stops bullets and nothing else; the live day walks on 0.26g's own (level/03/antenna_tree.model/
  walker_collision, the same tree, at the origin);
- the hangar's west-edge seam: render-only plywood_08 strips over the 1 cm slit between terrain_p_08 and the
  hangar floor (x 25.7, z -16.1 to 6.7), in the outdoor sector where the project has sectors;
- the electras (the owner, 2026-12-14: "all versions can have electra anomalies"): the main building's three
  from 0.26g's level_03 and the transformer field from the 0.21d port, with their damage zones, artefact
  containers (Onyx, Spring) and effects, as the live day has them (v011e-vostok-anomalies@1, the transformer
  field's box as vostok-transformer-field-1 widened it, the containers' search and cooldown as maps.tsv's
  v011e_level_03 row sets them). Not the rust area's gas: 0.11e has none there and nobody asked.

And the live day's layout (the owner, 2026-12-14: "spawns on our new 0.11 maps should be like in redux", "on tdm
current spawns are fine", "on batteries the redux ones are needed", "there is also refill ammo containers need to
be placed like in redux"), each version's project of a mode from the live day's project of the same mode:

- the spawns (0.26g's 28, 14 a team, of vostok-v011-spawns-1) in Protective device's (Blackout's too), Research's
  and Artifact Hunt's projects: 0.11e's records moved as the live day moved them (position, rotation, priority,
  point id), the 15 it dropped taken out, their zones where the live day's lie. Team Deathmatch's project
  (Freeze Tag's too) keeps 0.11e's 43; Free for All's (Catch the Artifact's, Arms Race's) has the live day's solo
  points already (make_modes.py), and no mode plays its team points;
- the batteries, in Protective device's: the live day's 45 spawners (0.26g's places, v011e-vostok-modes-1) for
  0.11e's 21, and its two collectors (0.26g's box_atlant12, two stacked a team, at 0.26g's places) for 0.11e's
  quest containers, with their use zones;
- the resupply crates (native level_03's container_closed with its zone and decal, at native level_03's places)
  in every project the live day has them in (all but Free for All's); 0.11e's props the live day does not have
  within CRATE_ROOM of a crate (team 1's: a crate box and two cans) go, as there.
"""
import argparse
import json
import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'research-mode'))
sys.path.insert(0, str(HERE))
import bcw  # noqa: E402
import make_pack as research  # noqa: E402
from make_modes import same  # noqa: E402

LIVE = 'projects/v011e_level_03/day_{}/client_project'
VERSIONS = (('v011w_level_03', 'day'), ('v011w_level_03_evn', 'evening'), ('v011w_level_03_rain', 'rain'))
MODES = ('2', '4', '5', '8', 'ah')
TREE = 'resources/models/level/03/antenna_tree.model/walker_collision'
STRIP = 'props/cover/plywood_08'
ELECTRAS = ('logic/anomaly/random_anomalies/antena/', 'anomaly/electro/')
SPAWN_MODES = ('2', '5', 'ah')
RESPAWNS = 'server_objects/respawn_points'
MOVED = ('position', 'rotation', 'priority', 'point_id')
SPAWNERS = 'server_objects/victory_item_spawners'
COLLECTORS = 'server_objects/victory_items_containers'
FILL = 'logic/fill/'
CRATE = 'item/quest/container_closed'
CRATE_ROOM = 1.5  # m from a crate's origin: what stands in its place (the farthest of the three, a can, 1.19 m)
OUT = 'v011w-skhid-fixes-1.json'
ABOUT = (
    'What the live Vostok Radar Station (v0.11-skhid) has over 0.11e\'s own map, on Vostok Radar Station (v0.11)\'s '
    'day, evening and rain, every mode\'s project (the owner, 2026-12-14: "we fixed all of them in skhid", "so can be '
    'taken from that version too"; "all versions can have electra anomalies"): the antenna tree\'s walker collision '
    '(0.26g\'s own, as the live day walks on it; 0.11e ships none), the render-only plywood strips over the hangar\'s '
    'west-edge seam, and the electras (the main building\'s three from 0.26g and the transformer field from the 0.21d '
    'port, with their artefact containers), each read from the live day\'s Team Deathmatch project. The versions name '
    'the live port\'s models, so its model fixes reach them already. And the live day\'s layout, each mode\'s from the '
    'live day\'s project of that mode (the owner, 2026-12-14: "spawns on our new 0.11 maps should be like in redux", '
    '"on tdm current spawns are fine", "on batteries the redux ones are needed", "there is also refill ammo containers '
    'need to be placed like in redux"): 0.26g\'s 28 spawns in Protective device\'s, Research\'s and Artifact Hunt\'s '
    'projects (0.11e\'s records moved as the live day moved them, the rest taken out; Team Deathmatch\'s keeps 0.11e\'s, '
    'Free for All\'s has the live solo points already); Protective device\'s 45 battery spawners and two box_atlant12 '
    'collectors with their use zones for 0.11e\'s; the two resupply crates wherever the live day has them (all but Free '
    'for All), 0.11e\'s crate box and two cans in team 1\'s crate\'s place taken out as there; the breakable lamps\' '
    'bindings of the models past those taken out moved down with them. Generated by '
    'scripts/v011-weather/make_fixes.py; after every list that makes their modes.')


def near(a, b):
    return math.dist(a['position'], b['position']) <= CRATE_ROOM


def placement(entry):
    """A placement's key in a version's project and the live day's: the versions name 22 of the live port's
    models by their own copies (ported/v011w), which differ only in their decal materials."""
    entry = dict(entry)
    for key in ('visual_name', 'lib_name'):
        if isinstance(entry.get(key), str):
            entry[key] = entry[key].replace('ported/v011w/', 'ported/v011e/')
    return research.entry_key(entry)


def by_name(objects):
    return {o['full_name']: o for o in objects}


def of_model(lst, model, entry):
    """Whether a render visual or a collision object (`lst`) places `model`."""
    if lst == 'render_visuals':
        return entry['visual_name'] == model
    return entry['lib_name'].startswith(f'resources/models/{model}.model/')


class Project:
    """One version's project and what the list does to it: an append counts on those before it."""

    def __init__(self, edits, path, own):
        self.edits, self.path, self.own, self.counts = edits, path, own, {}
        self.gone_visuals = []  # render_visuals indexes taken out (content_edit applies remove_entry last)

    def append(self, lst, value, unique_key=None, counted=True):
        entry = {'file': self.path, 'list': lst}
        if counted:
            table = self.own
            for part in lst.split('/'):
                table = table[part]
            entry['expected_count'] = self.counts.setdefault(lst, len(table))
            self.counts[lst] += 1
        self.edits['append_entry'].append({**entry, 'unique_key': unique_key, 'vectors': True, 'value': value})

    def remove(self, lst, where):
        self.edits['remove_entry'].append({'file': self.path, 'list': lst, 'where': where})

    def remove_placement(self, lst, entry):
        name = 'visual_name' if lst == 'render_visuals' else 'lib_name'
        where = {name: entry[name], 'position': entry['position']}
        hits = [i for i, e in enumerate(self.own[lst]) if all(same(e.get(k), v) for k, v in where.items())]
        assert len(hits) == 1, (self.path, where)
        if lst == 'render_visuals':
            self.gone_visuals.append(hits[0])
        self.remove(lst, where)

    def lamp_moves(self):
        """The breakable lamps' bindings (srp_lamps, scripts/breakable-lamps) name their models by their place in
        render_visuals: each one past a model this list takes out moves down with it (a `set` edit), as
        v021d-weather/make_geometry.py moves them; a binding of a model taken out is refused."""
        gone = sorted(self.gone_visuals)
        for name, row in self.own.get('srp_lamps', {}).get('lamps', {}).items():
            for table in ('visuals', 'loose'):
                for key, binding in row.get(table, {}).items():
                    before = binding['index']
                    assert before not in gone, (self.path, name, table, key, before)
                    after = before - sum(i < before for i in gone)
                    if after != before:
                        self.edits['set'].append({'file': self.path, 'path': f'srp_lamps/lamps/{name}/{table}/{key}/index',
                                                  'from': before, 'to': after})

    def move(self, lst, theirs, mine, keys):
        """set_entry of `mine` (by full_name) to `theirs` in `keys` (paths into the entry), those that differ at
        all (a turn of 0.0004 too, which content_edit's match calls the same)."""
        def at(entry, key):
            for part in key.split('/'):
                name, _, index = part.partition('[')
                entry = entry[name] if not index else entry[name][int(index.rstrip(']'))]
            return entry
        moved = [k for k in keys if at(theirs, k) != at(mine, k)]
        if moved:
            self.edits['set_entry'].append({'file': self.path, 'list': lst, 'where': {'full_name': mine['full_name']},
                                            'from': {k: at(mine, k) for k in moved},
                                            'to': {k: at(theirs, k) for k in moved}})


def zone_keys(theirs, mine):
    """The paths in which a zone (a collision_geometry client object) lies otherwise: its place, turn and shapes."""
    shape = ('position', 'rotation', 'scale')
    assert {k for k in set(theirs) | set(mine) if theirs.get(k) != mine.get(k)} <= {'position', 'rotation', 'meshes'}
    assert [{k: v for k, v in m.items() if k not in shape} for m in theirs['meshes']] == \
        [{k: v for k, v in m.items() if k not in shape} for m in mine['meshes']]
    return ['position', 'rotation'] + [f'meshes[{i}]/{k}' for i in range(len(theirs['meshes'])) for k in shape]


def spawns(project, live):
    theirs = live['server_objects']['respawn_points']
    mine = by_name(project.own['server_objects']['respawn_points'])
    names = [p['full_name'] for p in theirs]
    assert [n for n in mine if n in set(names)] == names, project.path  # the live day's are 0.11e's, moved
    for point in theirs:
        own = mine[point['full_name']]
        assert all(same(point.get(k), own.get(k)) for k in set(point) | set(own) if k not in MOVED), point['full_name']
        project.move(RESPAWNS, point, own, MOVED)
    for name in mine:
        if name not in set(names):
            project.remove(RESPAWNS, {'full_name': name})
    zones = {z['name'] for p in theirs for side in ('ally_zones', 'enemy_zones')
             for z in p.get(side, {}).get('collision_geometries', ())}
    live_objects, own_objects = by_name(live['client_objects']), by_name(project.own['client_objects'])
    for zone in sorted(zones):
        project.move('client_objects', live_objects[zone], own_objects[zone],
                     zone_keys(live_objects[zone], own_objects[zone]))
    return len(theirs), len(mine) - len(theirs)


def batteries(project, live):
    theirs, mine = live['server_objects'], project.own['server_objects']
    for spawner in theirs['victory_item_spawners']:
        project.append(SPAWNERS, spawner, unique_key='full_name', counted=False)
    for spawner in mine['victory_item_spawners']:
        project.remove(SPAWNERS, {'full_name': spawner['full_name']})
    collectors, own_collectors = theirs['victory_items_containers'], mine['victory_items_containers']
    assert [c['full_name'] for c in collectors] == [c['full_name'] for c in own_collectors]
    for collector in collectors:
        project.append(COLLECTORS, collector)
    for collector in own_collectors:
        project.remove(COLLECTORS, {'full_name': collector['full_name'],
                                    'visual_geometry/model_name': collector['visual_geometry']['model_name']})
    live_objects, own_objects = by_name(live['client_objects']), by_name(project.own['client_objects'])
    for collector, own in zip(collectors, own_collectors):
        assert collector['collision_geometries'] == own['collision_geometries']
        for zone in (g['name'] for g in collector['collision_geometries']):
            project.move('client_objects', live_objects[zone], own_objects[zone],
                         zone_keys(live_objects[zone], own_objects[zone]))
    model, = {c['visual_geometry']['model_name'] for c in collectors}
    own_model, = {c['visual_geometry']['model_name'] for c in own_collectors}
    for lst in ('render_visuals', 'collision_objects'):
        assert not any(of_model(lst, model, e) for e in project.own[lst]), project.path
        for entry in (e for e in project.own[lst] if of_model(lst, own_model, e)):
            project.remove_placement(lst, entry)
        for entry in (e for e in live[lst] if of_model(lst, model, e)):
            project.append(lst, entry)
    return len(theirs['victory_item_spawners']), len(mine['victory_item_spawners'])


def crates(project, live):
    objects = [o for o in live['client_objects'] if o['full_name'].startswith(FILL)]
    if not objects:
        return 0, 0
    visuals = [v for v in live['render_visuals'] if of_model('render_visuals', CRATE, v)]
    collisions = [c for c in live['collision_objects'] if of_model('collision_objects', CRATE, c)]
    assert len(visuals) == len(collisions) == 2 and sum(o['game_object_type'] == 'resupply_zone' for o in objects) == 2
    assert not any(o['full_name'].startswith(FILL) for o in project.own['client_objects']), project.path
    gone = 0
    for lst in ('render_visuals', 'collision_objects'):
        theirs = {placement(e) for e in live[lst]}
        for entry in project.own[lst]:
            if placement(entry) not in theirs and any(near(entry, crate) for crate in visuals):
                project.remove_placement(lst, entry)
                gone += lst == 'render_visuals'
    for lst, entries in (('render_visuals', visuals), ('collision_objects', collisions)):
        for entry in entries:
            project.append(lst, entry)
    for entry in objects:
        project.append('client_objects', entry, unique_key='full_name', counted=False)
    return len(visuals), gone


def build(live_folder):
    live = {mode: bcw.load(live_folder / LIVE.format(mode)) for mode in MODES}
    tdm = live['4']
    tree = [c for c in tdm['collision_objects'] if c['lib_name'] == TREE]
    strips = [v for v in tdm['render_visuals'] if v['visual_name'] == STRIP]
    electras = [o for o in tdm['client_objects'] if o['full_name'].startswith(ELECTRAS)]
    assert len(tree) == 1 and len(strips) == 16 and len(electras) == 70, (len(tree), len(strips), len(electras))
    edits = {'_about': ABOUT, 'set_entry': [], 'append_entry': [], 'remove_entry': [], 'set': []}
    files, projects = [], []
    for folder, weather in VERSIONS:
        for mode in MODES:
            path = f'projects/{folder}/{weather}_{mode}/client_project'
            project = Project(edits, path, bcw.load(live_folder / path))
            own = project.own
            assert not any(c['lib_name'] == TREE for c in own['collision_objects']), path
            assert not any(o['full_name'].startswith(ELECTRAS) for o in own['client_objects']), path
            sectors = any('sectors' in v for v in own['render_visuals'])
            project.append('collision_objects', tree[0])
            for strip in strips:
                project.append('render_visuals', strip if sectors else {k: v for k, v in strip.items() if k != 'sectors'})
            files.append(path)
            projects.append((mode, project))
    for entry in electras:
        edits['append_entry'].append({'files': files, 'list': 'client_objects', 'unique_key': 'full_name',
                                      'vectors': True, 'value': entry})
    report = [f'{len(files)} projects: the tree\'s walker collision, {len(strips)} strips, {len(electras)} electra objects']
    for mode, project in projects:
        done = []
        if mode in SPAWN_MODES:
            done.append('%d spawns moved, %d taken out' % spawns(project, live[mode]))
        if live[mode]['server_objects'].get('victory_item_spawners'):
            done.append('%d battery spawners for %d, the collectors' % batteries(project, live[mode]))
        added, gone = crates(project, live[mode])
        if added:
            done.append(f'{added} resupply crates, {gone} props in their place taken out')
        project.lamp_moves()
        report.append(f'{project.path}: {"; ".join(done) or "its layout as it is"}')
    return edits, report


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--live', type=Path, required=True)
    parser.add_argument('--out', type=Path, default=HERE.parent / 'content-edit')
    args = parser.parse_args()
    edits, report = build(args.live)
    lists = ',\n'.join(f'"{key}": [\n' + ',\n'.join(' ' + json.dumps(e, ensure_ascii=False) for e in edits[key]) + '\n]'
                       for key in ('set_entry', 'append_entry', 'remove_entry', 'set'))
    (args.out / OUT).write_text('{\n"_about": ' + json.dumps(edits['_about'], ensure_ascii=False) + ',\n' + lists + '\n}\n')
    print('\n'.join(report))


if __name__ == '__main__':
    main()
