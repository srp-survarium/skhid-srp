#!/usr/bin/env python3
"""Rudnya for the missions: its own project, config and maps_dict row (content-edit/mission-rudnya-1.json).

    python3 -I make_rudnya.py --live <folder>

<folder> holds, at their game paths, the files of LIVE as the rows of release/content.tsv above the
list leave them (`srp-game-data get`).

The project is a copy of Batteries' day (its camp has the radio lorry, the generators and the
transmitters, which no other layout has), and what a mission has no use for goes:

- the battery search: the containers, their use shapes and the batteries' places. The containers'
  boxes stay, as scenery.
- the two bases: their protection (a body of the base's team cannot be hurt inside, and for 2 s after).
- team 0's respawn points, but the four that become the players' start. Team 1's stay, in the depot's
  back rooms and on its upper floor.

What a mission adds:

- the two stairs of boxes up to the depot's upper floor, taken from Team Deathmatch, which has them
  where Batteries has only a drop down;
- the two ammo crates, moved to the depot's back room and the church's side room. They serve both
  teams (team 2);
- the camp's fire, made as Training Camp's: the bonfire, its flame, sound and light, and the zone
  that burns whoever stands in it;
- the wall and the door of the courier's room, seats by the fire and two lanterns (depot.py).

The config is Team Deathmatch's with this project, the missions' mode and its names, and in the place of Team
Deathmatch's rule, for a mission ends by its own verdict, the rule that makes the one battery a mission carries.
The time is what the clock on the screen shows.
"""
import argparse
import importlib.util
import math
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'ffa-mode')]
import make_edits as base  # noqa: E402
import make_no_crates_edits as crates_rule  # noqa: E402
import depot  # noqa: E402

# research-layouts has the piece that is moved and turned as one (its file is called make.py, as others are).
_spec = importlib.util.spec_from_file_location('research_layouts', HERE.parent / 'research-layouts' / 'make.py')
layouts = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(layouts)

OUTPUT = HERE.parent / 'content-edit/mission-rudnya-1.json'
DICTIONARY = 'gameplay/db_static_dictionaries'
BATTERIES = 'projects/level_01/day_2/client_project'
TEAM_DEATHMATCH = 'projects/level_01/day_4/client_project'
TRAINING_CAMP = 'projects/v010b_cs_training_camp/day_tdm/client_project'
CHEMICAL_PLANT = 'projects/level_04/day_4/client_project'  # has the one lit lantern that stands
PROJECT = 'projects/level_01/day_mission/client_project'
CONFIG_FROM = 'gameplay/game_modes/level_01_day_4.options'
CONFIG = 'gameplay/game_modes/mission/level_01_day.options'
LIVE = [DICTIONARY, BATTERIES, TEAM_DEATHMATCH, TRAINING_CAMP, CHEMICAL_PLANT, CONFIG_FROM]

# The missions' ids start here, past every mode's (scripts/mode-maps/ids.tsv).
MAP_ID = 800
TDM_MODE = 4
TDM_RULE = 90
# The rule that makes the batteries (exe patch 270's class): a mission's one battery is the thing that is carried.
THING_RULE = 482
MISSION_MODE = 200
MATCH_TIME = 3600   # seconds; the longest a mission may take with its restarts
# The share of the match's 20 places that must have entered before play begins. Most of a mission's places are bodies
# that come in later or never, so the first one who enters is enough.
WAIT_FOR = 0.0

STAIR_BOXES = ('props/box/half_cover_square', 'props/box/low_cover_rect')
# The depot, x and z: the stairs stand inside it, Team Deathmatch's other boxes do not.
DEPOT = ((-62.0, -41.0), (-107.0, -76.0))

# The players' start, the south yard of the culture centre: x, y, z.
STARTS = [(62.7, 18.4, 24.4), (60.2, 18.4, 26.1), (65.2, 18.4, 27.1), (58.7, 18.5, 23.6)]
START_YAW = 190  # degrees, from +z towards +x: south, down the east road

BOTH_TEAMS = 2
# Where each crate goes: the middle of its foot, and the turn of its long side from +x towards +z in degrees.
# Each stands with its back to a wall, on level floor, clear of the places where bodies appear.
CRATES = {
    'logic/vip/team2/resupply': ((-45.0, 22.34, -99.8), 210),   # the depot's back room
    'logic/vip/team1/resupply': ((-47.3, 21.72, 23.72), 37),    # the church's side room
}
# The crate that stands upright: both are set up as its pieces stand to one another.
UPRIGHT = 'logic/vip/team1/resupply'

FIRE = (-26.1, 22.55, -87.9)  # the depot's yard, in the corner between the wall and the fence
TRAINING_FIRE = 'srp/campfires/cs_training_camp_00/'
BONFIRE = 'props/light/bonefire_01_on'
FIRE_NAME = 'srp/mission/campfire/'
FIRE_ZONE = ('logic/fire_damage/fire_collision', 'logic/fire_damage/fire_damage_zone')


def model_files(model):
    return f'resources/models/{model}.model/'


def one(entries, what):
    if len(entries) != 1:
        raise ValueError(f'{what}: {len(entries)}, not 1')
    return entries[0]


def placed(entry):
    """What tells an entry of a list of models from the others."""
    return {'lib_name': entry['lib_name'], 'position': crates_rule.at(entry['position'])}


def stairs(team_deathmatch):
    """The boxes of the two stairs, each model with its collision."""
    (west, east), (south, north) = DEPOT
    out = []
    for section in ('render_visuals', 'collision_objects'):
        for entry in team_deathmatch[section]:
            x, _, z = entry['position']
            model = entry['lib_name'].removeprefix('resources/models/').split('.model/')[0]
            if model in STAIR_BOXES and west < x < east and south < z < north:
                out.append({'files': [PROJECT], 'source': TEAM_DEATHMATCH, 'list': section, 'where': placed(entry),
                            'expected_count': 1, 'action': 'append'})
    return out


def gone(batteries):
    """The client objects of the bases and the battery search: the protection and the shapes both name."""
    protections = [o for o in batteries['client_objects'] if o['game_object_type'] == 'effect_zone']
    containers = batteries['server_objects']['victory_items_containers']
    shapes = [g['name'] for o in protections + containers for g in o['collision_geometries']]
    return [{'file': PROJECT, 'list': 'client_objects', 'where': {'full_name': name}}
            for name in [o['full_name'] for o in protections] + shapes]


def starts(batteries):
    """Team 0's respawn points: the first ones moved to the players' start, the others gone."""
    points = [p for p in batteries['server_objects']['respawn_points'] if p['team'] == 0]
    turn = layouts.f32(math.remainder(-math.radians(START_YAW), 2 * math.pi))
    moved = [{'file': PROJECT, 'list': 'server_objects/respawn_points', 'where': {'point_id': point['point_id']},
              'from': {'team': 0}, 'to': {'position': list(at), 'rotation': [0.0, turn, 0.0]}}
             for point, at in zip(points, STARTS)]
    removed = [{'file': PROJECT, 'list': 'server_objects/respawn_points', 'where': {'point_id': point['point_id']}}
               for point in points[len(STARTS):]]
    return moved, removed


def crate_pieces(batteries):
    """{the crate's folder: its pieces}: the model and its collision, the zone, the zone's shape, the decal."""
    folders, models = crates_rule.crates(batteries, BATTERIES)
    out = {}
    for folder, objects in folders:
        of = {o['game_object_type']: o for o in objects}
        near = [v for _, v in models if math.dist(v['position'], of['resupply_zone']['position']) < crates_rule.RADIUS]
        model = one(near, f'models of {folder}')
        solid = [c for c in batteries['collision_objects']
                 if c['lib_name'].startswith(model_files(model['lib_name'])) and c['position'] == model['position']]
        out[folder] = {'model': model, 'collision': one(solid, f'collisions of {folder}'),
                       'zone': of['resupply_zone'], 'shape': of['collision_geometry'], 'decal': of['decal']}
    return out


def crates(batteries):
    """Each crate at its new place, its pieces as the upright one's stand."""
    pieces = crate_pieces(batteries)
    upright = pieces[UPRIGHT]
    sections = {'model': 'render_visuals', 'collision': 'collision_objects'}
    out = []
    for folder, (place, turn) in CRATES.items():
        move = layouts.Move(upright['model']['position'], place, turn)
        for piece, old in pieces[folder].items():
            to = {'position': move.place(upright[piece]['position'])}
            if piece == 'zone':
                to['team'] = BOTH_TEAMS
            elif piece == 'shape':
                # The shape keeps its own rotation: the box inside it is turned, as the map's own crates have it.
                mesh = one(upright['shape']['meshes'], 'boxes of a crate')
                box = layouts.Move((0, 0, 0), (0, 0, 0), turn)
                to |= {'meshes[0]/position': box.place(mesh['position']), 'meshes[0]/scale': list(mesh['scale']),
                       'meshes[0]/rotation': box.rotation(mesh['rotation'])}
            else:
                to['rotation'] = move.rotation(upright[piece]['rotation'])
            section = sections.get(piece, 'client_objects')
            out.append({'file': PROJECT, 'list': section, 'from': {'position': crates_rule.at(old['position'])},
                        'where': placed(old) if piece in sections else {'full_name': old['full_name']}, 'to': to})
    return out


def campfire(training_camp):
    """The fire's pieces, Training Camp's first fire moved: {the project's list: its new entries}."""
    objects = {o['full_name']: o for o in training_camp['client_objects']}
    flame = objects[f'{TRAINING_FIRE}bonfire']
    shape, zone = (objects[name] for name in FIRE_ZONE)
    # Training Camp's shape has a ball for each of its fires, the first at its own place.
    shape = dict(shape, meshes=shape['meshes'][:1])
    move = layouts.Move(flame['position'], FIRE, 0)

    def at_the_camp(entry, name=None):
        named = {'name': name, 'full_name': FIRE_NAME + name} if name else {}
        return dict(entry, position=move.place(entry['position']), **named)

    return {
        'render_visuals': [at_the_camp(v) for v in training_camp['render_visuals']
                           if v['lib_name'] == BONFIRE and v['position'] == flame['position']],
        'collision_objects': [at_the_camp(c) for c in training_camp['collision_objects']
                              if c['lib_name'].startswith(model_files(BONFIRE)) and c['position'] == flame['position']],
        'client_objects': [
            *(at_the_camp(o, o['name']) for name, o in objects.items() if name.startswith(TRAINING_FIRE)),
            at_the_camp(shape, 'fire_collision'),
            dict(at_the_camp(zone, 'fire_damage_zone'), collision_geometries=[{'name': f'{FIRE_NAME}fire_collision'}]),
        ],
    }


def at_the_depot(chemical_plant, first):
    """What depot.py adds: {the project's list: its new entries}, and the lanterns' rows by name. `first` is the index
    that the first new visual will have."""
    pieces = depot.wall() + depot.seats()
    added = {'render_visuals': [piece.seen() for piece in pieces],
             'collision_objects': [part for piece in pieces for part in piece.solid()], 'client_objects': []}
    rows = {}
    for name, place in depot.LANTERNS.items():
        lantern = depot.lantern(chemical_plant, name, place)
        glass = one([k for k, v in enumerate(lantern.seen) if v['lib_name'] != depot.LANTERN], f'glass of {name}')
        index = first + len(added['render_visuals']) + glass
        rows[name] = lantern.row | {'visuals': {'intact0': {'index': index, 'state': 0}}}
        added['render_visuals'] += lantern.seen
        added['collision_objects'] += lantern.solid
        added['client_objects'].append(lantern.flame)
    return added, rows


def appended(added, counts):
    """The new entries of each list in one batch; `counts` has each list's length before them."""
    return [{'file': PROJECT, 'list': section, 'expected_count': counts[section], 'vectors': True, 'values': entries,
             'unique_key': 'full_name' if section == 'client_objects' else None}
            for section, entries in added.items()]


def edits(live):
    trees = {path: base.tree((live / path).read_bytes()) for path in LIVE}
    batteries = trees[BATTERIES]
    boxes = stairs(trees[TEAM_DEATHMATCH])
    moved, removed = starts(batteries)
    counts = {section: len(batteries[section]) + sum(b['list'] == section for b in boxes)
              for section in ('render_visuals', 'collision_objects', 'client_objects')}
    fire = campfire(trees[TRAINING_CAMP])
    first = counts['render_visuals'] + len(fire['render_visuals'])
    depots, lanterns = at_the_depot(trees[CHEMICAL_PLANT], first)
    last = trees[DICTIONARY]['maps_dict'][-1]['id']
    parameters = trees[CONFIG_FROM]['mode']['parameters']
    return {
        '_about': (
            "Rudnya for the missions (map 800, project level_01/day_mission): a copy of Batteries' day without the battery "
            "search and the bases' protection, with four respawn points of team 0 at the players' start, Team Deathmatch's "
            "two stairs of boxes to the depot's upper floor, the two ammo crates in the depot's back room and the church's "
            "side room for both teams, a burning campfire in the depot's yard with boxes to sit on, the "
            "courier's room over the depot's north end shut by a wall with a door that stands open (pack courier-door), and "
            "two lanterns that a bullet breaks. Its config is Team Deathmatch's with "
            f"the missions' mode {MISSION_MODE} and its names, rule {THING_RULE} with its one battery in the place of rule "
            f"{TDM_RULE}, an hour of match time and no wait "
            "for a share of its places. "
            'Generated by scripts/mission-maps/make_rudnya.py.'),
        'copy': [{'files': source, 'from': source, 'to': copy}
                 for source, copy in ((BATTERIES, PROJECT), (CONFIG_FROM, CONFIG))],
        'copy_entries': boxes,
        'set': [{'file': CONFIG, 'path': 'mode/mode', 'from': TDM_MODE, 'to': MISSION_MODE}]
               + [{'file': CONFIG, 'path': f'mode/parameters/{key}', 'from': parameters[key], 'to': value}
                  for key, value in (('match_time', MATCH_TIME), ('wait_player_percent', WAIT_FOR))]
               + [{'file': CONFIG, 'path': 'mode/rules[2]', 'from': TDM_RULE, 'to': THING_RULE}],
        'set_entry': moved + crates(batteries),
        'replace_string': [{'files': CONFIG, 'from': old, 'to': new}
                           for old, new in (('level_01/day_4', 'level_01/day_mission'),
                                            ('level_01_4', 'level_01_mission'),
                                            ('st_mode_04_name', f'st_mode_{MISSION_MODE}_name'),
                                            ('st_mode_04_description', f'st_mode_{MISSION_MODE}_description'))],
        'remove_key': [{'files': PROJECT, 'keys': ['server_objects/victory_items_containers',
                                                   'server_objects/victory_item_spawners']}],
        'add_entry': [{'files': DICTIONARY, 'list': 'maps_dict', 'after': {'id': last}, 'like': {'id': last},
                       'expected_files': 1,
                       'values': {'id': MAP_ID, 'cfg_mode_name': CONFIG.removeprefix('gameplay/game_modes/')}}],
        'append_entry': appended({section: fire[section] + depots[section] for section in fire}, counts),
        'add_value': [{'files': [CONFIG], 'table': 'mode/parameters', 'key': 'victory_items_count', 'value': 1}]
                     + [{'files': [PROJECT], 'table': 'srp_lamps/lamps', 'key': name, 'value': row}
                        for name, row in lanterns.items()],
        'remove_entry': gone(batteries) + removed,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--live', type=Path, required=True)
    base.write(edits(parser.parse_args().live), OUTPUT)
    print(OUTPUT)


if __name__ == '__main__':
    main()
