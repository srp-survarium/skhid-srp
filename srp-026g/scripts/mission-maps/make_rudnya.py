#!/usr/bin/env python3
"""Rudnya for the missions: a part of Batteries' day, a config and a maps_dict row (content-edit/mission-rudnya-1.json).

    python3 -I make_rudnya.py --live <folder>

<folder> holds, at their game paths, the files of LIVE as the rows of release/content.tsv above the
list leave them (`srp-game-data get`).

A mission plays Batteries' day (its camp has the radio lorry, the generators and the transmitters,
which no other layout has). What differs is the project's part `srp_parts/mission`, which the game and
the server compose into the project for a mission's match alone (docs/notes/mission_maps.md); the
day's own lists are not touched. What a mission has no use for, the part drops:

- the battery search: the containers, their use shapes and the batteries' places. The containers'
  boxes stay, as scenery.
- the two bases: their protection (a body of the base's team cannot be hurt inside, and for 2 s after).
- team 0's respawn points, but the four that become the players' start. Team 1's stay, in the depot's
  back rooms and on its upper floor.

What the part adds:

- the two stairs of boxes up to the depot's upper floor, taken from Team Deathmatch, which has them
  where Batteries has only a drop down;
- the two ammo crates, moved to the depot's back room and the church's side room, and a third at the middle camp.
  They serve both teams (team 2);
- the camp's fire, laid and not lit: the logs of Training Camp's first fire, without their glow. The
  mission lights it and puts it out (patch 619): its flame and crackle, which hurt nobody, and the light of
  that first fire, which the game draws only while the mission's fire burns;
- the wall and the door of the courier's room, seats by the fire and four lanterns (depot.py);
- a box for the lantern at the wreck by the start, and the middle camp with its fire in a barrel (outside.py);
- the church without the old open leaf of its porch, and the two leaves that shut that doorway (church.py; pack
  church-door);
- the solid bodies of the three sets that fire can hurt, the two camps' radios and the relay in the church's
  nave, and on the middle camp's crate. The sets themselves are shown by the game, whole or wrecked (exe patch 619; pack mission-radios). The lorry's
  own radio leaves: the camp's stands in its place.

The skeleton that sits in the wreck by the players' start is not in a mission's map. A breakable names its visual of
the day by its index, and the day has some after that skeleton: so all the day's visuals from there on leave and come
again in their order, with a new one in the skeleton's place (in_their_places).

The config is Team Deathmatch's with Batteries' day for its map, the missions' mode and its names, and in the place of Team
Deathmatch's rule, for a mission ends by its own verdict, the rule that makes the one battery a mission carries.
The time is what the clock on the screen shows.
"""
import argparse
import importlib.util
import json
import math
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'ffa-mode')]
import make_edits as base  # noqa: E402
import make_no_crates_edits as crates_rule  # noqa: E402
import church  # noqa: E402
import depot  # noqa: E402
import outside  # noqa: E402

# research-layouts has the piece that is moved and turned as one (its file is called make.py, as others are).
_spec = importlib.util.spec_from_file_location('research_layouts', HERE.parent / 'research-layouts' / 'make.py')
layouts = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(layouts)

OUTPUT = HERE.parent / 'content-edit/mission-rudnya-1.json'
# What of the day the committed list is checked against where the game's files are not: its visuals and lamps' indices.
DAY = HERE / 'day_visuals.json'
DICTIONARY = 'gameplay/db_static_dictionaries'
BATTERIES = 'projects/level_01/day_2/client_project'
TEAM_DEATHMATCH = 'projects/level_01/day_4/client_project'
TRAINING_CAMP = 'projects/v010b_cs_training_camp/day_tdm/client_project'
CHEMICAL_PLANT = 'projects/level_04/day_4/client_project'  # has the one lit lantern that stands
PART = 'srp_parts'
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
# The crate that stands upright: all are set up as its pieces stand to one another.
UPRIGHT = 'logic/vip/team1/resupply'
# The crates the day does not have, copies of the upright one with the folder of their own objects: the middle
# camp's, on open ground by the fire.
MORE_CRATES = {
    'logic/srp/mission/middle_camp/resupply': ((31.1, 20.965, -72.3), 135),
}

# The sets that fire can hurt: each one's model, the middle of its foot, and the way its front faces in degrees from
# +z towards +x, as the missions' points say it. A mission shows each at a point of the same place and heading.
RADIO, RELAY = 'props/mission/radio', 'props/mission/relay'
SETS = [
    (RADIO, (-31.62, 23.774, -78.159), 48),  # in the place of the lorry's own radio, facing as it did
    (RADIO, (35.95, 21.5, -71.7), 0),  # the middle camp's, on its crate
    (RELAY, (-48.1, 21.9, 18.6), 0),  # on the nave's floor beside the table: under its top no hand reaches it
]
LORRY_RADIO = 'props/electric/radio_b'

FIRE = (-26.1, 22.55, -87.9)  # the depot's yard, in the corner between the wall and the fence
TRAINING_FIRE = 'srp/campfires/cs_training_camp_00/'
HEARTH, MIDDLE_HEARTH = 'camp_fire', 'stop_fire'
LIT_LOGS, LOGS = 'props/light/bonefire_01_on', 'props/light/bonefire_01'
# The day's environment, and what a night adds to it: the moon's disc and the stars (textures/sky of the stock game;
# by day neither is drawn) and a cloud layer of its own in the place of the day's (pack night-sky).
ENVIRONMENT = 'environment_and_lights/env/environment_day'
NIGHT_SKY = {'sun_moon_texture': 'sky/moon_full', 'stratosphere_texture': 'sky/sky_stars_s',
             'sky_clouds_texture': 'sky/night_clouds'}


def model_files(model):
    return f'resources/models/{model}.model/'


def one(entries, what):
    if len(entries) != 1:
        raise ValueError(f'{what}: {len(entries)}, not 1')
    return entries[0]


def shortest(number):
    """The shortest decimal that reads back as the same float of 32 bits."""
    single = layouts.f32(number)
    return next(short for digits in range(1, 10)
                if layouts.f32(short := float(f'{single:.{digits}g}')) == single)


def placed(entry):
    """What tells an entry of a list of models from the others. Its position is the day's to the bit: a drop matches
    by equal floats, so a rounded one names nothing."""
    return {'lib_name': entry['lib_name'], 'position': [shortest(x) for x in entry['position']]}


def alike(value, other):
    """Whether two values of a config are the same, as `map-part` compares them: of one type, floats as numbers of
    32 bits."""
    if type(value) is not type(other):
        return False
    if isinstance(value, list):
        return len(value) == len(other) and all(map(alike, value, other))
    return layouts.f32(value) == layouts.f32(other) if isinstance(value, float) else value == other


def check_drops(project, dropped):
    """Every matcher of the part drops what it was made of and no more: as many items of its list as there are matchers
    that say the same. A matcher that drops nothing would leave its thing in the map without a word."""
    wrong = []
    for path, matchers in dropped.items():
        items = project
        for key in path:
            items = items[key]

        def matches(item, matcher):
            return all(key in item and alike(item[key], value) for key, value in matcher.items())

        for matcher in matchers:
            found, asked = sum(matches(item, matcher) for item in items), matchers.count(matcher)
            if found != asked:
                wrong.append(f'{"/".join(path)} {matcher}: {found} items for {asked} matchers')
    if wrong:
        raise ValueError(f'drops that do not match: {len(wrong)}, the first: {wrong[0]}')


def stairs(team_deathmatch):
    """The boxes of the two stairs, each model with its collision: {the project's list: its new entries}."""
    (west, east), (south, north) = DEPOT

    def is_of_the_stairs(entry):
        x, _, z = entry['position']
        model = entry['lib_name'].removeprefix('resources/models/').split('.model/')[0]
        return model in STAIR_BOXES and west < x < east and south < z < north

    return {section: [e for e in team_deathmatch[section] if is_of_the_stairs(e)]
            for section in ('render_visuals', 'collision_objects')}


def gone(batteries):
    """What leaves with the bases and the battery search: {the list's path: its matchers}."""
    protections = [o for o in batteries['client_objects'] if o['game_object_type'] == 'effect_zone']
    searched = {name: batteries['server_objects'][name]
                for name in ('victory_items_containers', 'victory_item_spawners')}
    containers = searched['victory_items_containers']
    shapes = [g['name'] for o in protections + containers for g in o['collision_geometries']]
    return {('client_objects',): [{'full_name': name} for name in [o['full_name'] for o in protections] + shapes],
            **{('server_objects', name): [{'full_name': o['full_name']} for o in entries]
               for name, entries in searched.items()}}


def starts(batteries):
    """Team 0's respawn points: all of them leave, and the first ones come back at the players' start."""
    points = [p for p in batteries['server_objects']['respawn_points'] if p['team'] == 0]
    turn = layouts.f32(math.remainder(-math.radians(START_YAW), 2 * math.pi))
    moved = [dict(point, position=list(at), rotation=[0.0, turn, 0.0]) for point, at in zip(points, STARTS)]
    path = ('server_objects', 'respawn_points')
    return {path: [{'point_id': point['point_id']} for point in points]}, {path: moved}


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


def rename(entry, old, new):
    """Names a copy's object, and the shape that its zone names, by the copy's folder."""
    def named(name):
        return new + name.removeprefix(old)

    if 'full_name' in entry:
        entry['full_name'] = named(entry['full_name'])
    if 'collision_geometries' in entry:
        entry['collision_geometries'] = [dict(g, name=named(g['name'])) for g in entry['collision_geometries']]


def crates(batteries):
    """Each crate at its new place, its pieces as the upright one's stand: what leaves ({the list's path:
    matchers}) and what comes ({the list's path: entries, in the day's order})."""
    pieces = crate_pieces(batteries)
    upright = pieces[UPRIGHT]
    sections = {'model': 'render_visuals', 'collision': 'collision_objects'}
    old, new = {}, {}
    for folder, (place, turn) in (CRATES | MORE_CRATES).items():
        move = layouts.Move(upright['model']['position'], place, turn)
        is_copy = folder in MORE_CRATES
        for piece, was in (upright if is_copy else pieces[folder]).items():
            now = dict(was, position=move.place(upright[piece]['position']))
            if piece == 'zone':
                now['team'] = BOTH_TEAMS
            elif piece == 'shape':
                # The shape keeps its own rotation: the box inside it is turned, as the map's own crates have it.
                mesh = one(upright['shape']['meshes'], 'boxes of a crate')
                box = layouts.Move((0, 0, 0), (0, 0, 0), turn)
                now['meshes'] = [dict(one(was['meshes'], 'boxes of a crate'), position=box.place(mesh['position']),
                                      scale=list(mesh['scale']), rotation=box.rotation(mesh['rotation']))]
            else:
                now['rotation'] = move.rotation(upright[piece]['rotation'])
            path = (sections.get(piece, 'client_objects'),)
            if is_copy:
                rename(now, UPRIGHT, folder)
            else:
                old.setdefault(path, []).append(placed(was) if piece in sections else {'full_name': was['full_name']})
            new.setdefault(path, []).append((batteries[path[0]].index(was), now))
    return old, {path: [entry for _, entry in sorted(found, key=lambda f: f[0])] for path, found in new.items()}


def lorry_radio_gone(batteries):
    """The lorry's own radio and its body: {the list's path: matchers}."""
    radio = one([v for v in batteries['render_visuals']
                 if v['lib_name'] == LORRY_RADIO and math.dist(v['position'], SETS[0][1]) < 0.1],
                'radios on the lorry')
    body = one([c for c in batteries['collision_objects']
                if c['lib_name'].startswith(model_files(LORRY_RADIO)) and c['position'] == radio['position']],
               "bodies of the lorry's radio")
    return {('render_visuals',): [placed(radio)], ('collision_objects',): [placed(body)]}


def open_church(batteries):
    """The church without its old porch leaf in the church's place, with the bodies of the two leaves that shut the
    porch: what leaves ({the list's path: matchers}) and what comes ({the list's path: entries})."""
    seen = one([v for v in batteries['render_visuals'] if v['lib_name'] == church.CHURCH], 'churches')
    old_model, new_model = model_files(church.CHURCH), model_files(church.OPEN_CHURCH)
    solid = [c for c in batteries['collision_objects'] if c['lib_name'].startswith(old_model)]
    if len(solid) != len(depot.SOLID):
        raise ValueError(f'bodies of the church: {len(solid)}')
    old = {('render_visuals',): [placed(seen)], ('collision_objects',): [placed(body) for body in solid]}
    copied = [dict(body, lib_name=body['lib_name'].replace(old_model, new_model)) for body in solid]
    new = {
        ('render_visuals',): [dict(seen, lib_name=church.OPEN_CHURCH, visual_name=church.OPEN_CHURCH)],
        ('collision_objects',): copied + [part for leaf in church.leaves() for part in leaf.solid()],
    }
    return old, new


def set_bodies():
    """The solid bodies of the sets: {the project's list: its new entries}."""
    pieces = [depot.Piece(model, place, -math.radians(heading)) for model, place, heading in SETS]
    return {'collision_objects': [part for piece in pieces for part in piece.solid()]}


def training_fire(training_camp):
    """The flame of Training Camp's first fire, and how its pieces move to the depot's yard."""
    flame = one([o for o in training_camp['client_objects'] if o['full_name'] == f'{TRAINING_FIRE}bonfire'], 'flame')
    return flame, layouts.Move(flame['position'], FIRE, 0)


def hearths(training_camp):
    """The light of each fire that a mission burns, as Training Camp's first fire has it, and the rows in the table of
    hearths: a mission's match draws one only while a mission's fire burns by it (docs/notes/breakable_lamps.md). Gives
    the lights and the rows by name."""
    _, move = training_fire(training_camp)
    light = one([o for o in training_camp['client_objects'] if o['full_name'] == f'{TRAINING_FIRE}fire_light'], 'light')
    places = {HEARTH: move.place(light['position']), MIDDLE_HEARTH: list(outside.FIRE)}
    lights = [dict(light, position=at, full_name=f'srp/mission/{name}/fire_light') for name, at in places.items()]
    return lights, {name: {'lights': {'light0': dict(zip('xyz', at))}} for name, at in places.items()}


def campfire(training_camp):
    """The logs of Training Camp's first fire moved, cold: {the project's list: its new entries}."""
    flame, move = training_fire(training_camp)

    def cold(entry):
        """The lit logs' entry at the camp, of the unlit logs, whose solid parts have the same names."""
        names = {key: entry[key].replace(LIT_LOGS, LOGS) for key in ('lib_name', 'visual_name') if key in entry}
        return dict(entry, position=move.place(entry['position']), **names)

    return {
        'render_visuals': [cold(v) for v in training_camp['render_visuals']
                           if v['lib_name'] == LIT_LOGS and v['position'] == flame['position']],
        'collision_objects': [cold(c) for c in training_camp['collision_objects']
                              if c['lib_name'].startswith(model_files(LIT_LOGS)) and c['position'] == flame['position']],
    }


def outdoors():
    """What outside.py adds: {the project's list: its new entries}."""
    pieces = [outside.wreck_box(), *outside.bank_stack(), *outside.middle_camp()]
    return {'render_visuals': [piece.seen() for piece in pieces],
            'collision_objects': [part for piece in pieces for part in piece.solid()]}


def skeleton_gone(batteries):
    """The skeleton in the wreck by the start and its bodies: {the list's path: matchers}."""
    def sits(entry, name):
        return entry['lib_name'].startswith(name) and math.dist(entry['position'], outside.SKELETON_AT) < 0.1

    seen = one([v for v in batteries['render_visuals'] if sits(v, outside.SKELETON)], 'skeletons in the wreck')
    solid = [c for c in batteries['collision_objects'] if sits(c, model_files(outside.SKELETON))]
    if len(solid) != len(depot.SOLID):
        raise ValueError(f'bodies of the skeleton in the wreck: {len(solid)}, not {len(depot.SOLID)}')
    return {('render_visuals',): [placed(seen)], ('collision_objects',): [placed(body) for body in solid]}


def at_the_depot(chemical_plant, first):
    """What depot.py adds: {the project's list: its new entries}, and the lanterns' + electric lamps' rows by name.
    `first` is the index that the first new visual will have."""
    pieces = depot.wall() + depot.seats()
    leaves = [depot.courier_leaf(), depot.dog_leaf()]
    added = {'render_visuals': [piece.seen() for piece in pieces],
             'collision_objects': [part for piece in pieces + leaves for part in piece.solid()],
             'client_objects': []}
    rows = {}
    for name, place in depot.LANTERNS.items():
        lantern = depot.lantern(chemical_plant, name, place)
        start = first + len(added['render_visuals'])
        glass = lantern.seen.index(depot.one_glass(lantern.seen))
        rows[name] = lantern.row | {'visuals': {'intact0': {'index': start + glass, 'state': 0}},
                                    'unlit': {'unlit0': {'index': start + len(lantern.seen)}}}
        added['render_visuals'] += lantern.seen + [lantern.unlit]
        added['collision_objects'] += lantern.solid
        added['client_objects'].append(lantern.flame)
    for name, spec in depot.ELECTRIC_LAMPS.items():
        lamp = depot.electric_lamp(chemical_plant, name, spec)
        start = first + len(added['render_visuals'])
        visuals = {f'intact{i}': {'index': start + i, 'state': 0} for i in range(lamp.intact_count)}
        visuals['broken0'] = {'index': start + lamp.intact_count, 'state': 1}
        rows[name] = lamp.row | {'visuals': visuals,
                                 'unlit': {'unlit0': {'index': start + len(lamp.seen)}}}
        added['render_visuals'] += lamp.seen + [lamp.unlit]
        added['client_objects'].append(lamp.light)
    return added, rows


def named_visuals(row):
    """The indices by which a lamp's row names visuals: its own, its unlit glass and the pieces that come off it."""
    for key in ('visuals', 'unlit', 'loose'):
        entries = row.get(key, {})
        for entry in entries.values() if isinstance(entries, dict) else entries:
            yield entry['index']


def check_rows(visuals, lamps, dropped, added):
    """Every index of a day's lamp names, among the visuals a mission composes, the visual it names in the day. The
    game tells them by nothing else: another at that place would break or vanish as the lamp's own."""
    composed = [v for v in visuals if not any(all(k in v and alike(v[k], x) for k, x in m.items()) for m in dropped)]
    composed += added
    wrong = [f'{name}: {index}' for name, row in lamps.items() for index in named_visuals(row)
             if index >= len(composed) or composed[index] != visuals[index]]
    if wrong:
        raise ValueError(f'lamp rows that name another visual: {len(wrong)}, the first: {wrong[0]}')


def day_of(batteries):
    """The day's visuals, each as a drop names it, and the indices each lamp's row names."""
    return {'visuals': [placed(v) for v in batteries['render_visuals']],
            'lamps': {name: list(named_visuals(row)) for name, row in batteries['srp_lamps']['lamps'].items()}}


def check_list(day, edits):
    """`check_rows` on a written edit list, which a hand or a merge may have touched since it was made."""
    part = one([e['value']['mission'] for e in edits['add_value'] if e['key'] == PART], 'the part in the list')
    lamps = {name: {'visuals': {str(i): {'index': i} for i in indices}} for name, indices in day['lamps'].items()}
    check_drops({'render_visuals': day['visuals']}, {('render_visuals',): part['drop']['render_visuals']})
    check_rows(day['visuals'], lamps, part['drop']['render_visuals'], [placed(v) for v in part['add']['render_visuals']])


def in_their_places(visuals, lamps, leaving, new):
    """Keeps every visual that a lamp of the day names at its index, which is how the lamp names it (`lamps` is the
    day's table of them, `leaving` the matchers of the day's visuals that a mission is without, `new` the visuals that
    it adds).

    Where a visual leaves before one that is named, all the day's from there on leave and come again in their order,
    behind those that stayed, and one new visual takes the place of each that left, up to the last named one. Gives
    the matchers of all that leaves and the visuals that come, in their order."""
    gone = {i for i, v in enumerate(visuals) if placed(v) in leaving}
    named = {index for row in lamps.values() for index in named_visuals(row)}
    first, last = min(gone, default=len(visuals)), max(named, default=-1)
    if gone & named:
        raise ValueError('a visual that a lamp names leaves')
    if first > last:
        return leaving, new
    again = [placed(v) for v in visuals[first:]]
    if any(placed(v) in again for v in visuals[:first]):
        raise ValueError('a visual that comes again cannot be told from one that stays')
    fillers = iter(new)
    block = []
    for index in range(first, len(visuals)):
        if index not in gone:
            block.append(visuals[index])
        elif index < last:
            filler = next(fillers, None)
            if filler is None:
                raise ValueError('more visuals leave before a named one than a mission adds')
            block.append(filler)
    matchers = [m for m in leaving if m not in again] + again
    return matchers, block + list(fillers)


def merged(*groups):
    """{path: entries} of all the groups, each path's in the groups' order."""
    out = {}
    for group in groups:
        for path, entries in group.items():
            out.setdefault(path, []).extend(entries)
    return out


def nested(by_path):
    """{('a', 'b'): value} as {'a': {'b': value}}."""
    out = {}
    for path, value in by_path.items():
        table = out
        for key in path[:-1]:
            table = table.setdefault(key, {})
        table[path[-1]] = value
    return out


def night_sky(batteries):
    """The day's environment with the textures that a night draws with: the moon's disc, the stars, the clouds. The mission's
    light (exe patch 628) turns them on and off; the textures are bound only as the map is built. What leaves and what
    comes, as the other pieces say it."""
    day = one([o for o in batteries['client_objects'] if o['full_name'] == ENVIRONMENT], 'environment of the day')
    night = dict(day, properties=day['properties'] | NIGHT_SKY)
    return {('client_objects',): [{'full_name': ENVIRONMENT}]}, {('client_objects',): [night]}


# The day's beds of the map's rooms (exe patch 269 plays a room's bed) give way to a night's wind of the missions'
# own (pack mission-camp-sounds), a single take cut to loop without a seam.
DAY_BEDS = 'v069d/scapes/level_01/rudnya_day_'
SINGLE_SOUND = 256
NIGHT_BEDS = {'rudnya_outdoor': 'props/mission_camp_srp/wind_bed_outdoor'}
INDOOR_NIGHT_BED = 'props/mission_camp_srp/wind_bed_indoor'
# What is heard and seen by day alone: the sounds of the layer `day` (cicadas, insects), the flies and their buzz.
FLY_SOUND, FLIES = 'scapes/creatures/fly', 'fx/environment/fly'


def by_day_alone(entry):
    kind = entry.get('game_object_type')
    return (kind == 'object_sound' and (entry['layer'] == 'day' or entry['sound_name'] == FLY_SOUND)
            or kind == 'particle' and entry['lib_name'] == FLIES)


def night_quiet(batteries):
    """The day's sounds leave the map and its rooms get a night's beds. What leaves and what comes."""
    gone_by_night = [{'full_name': o['full_name']} for o in batteries['client_objects'] if by_day_alone(o)]
    beds = {}
    for name, room in batteries['srp_sound_environments']['environments'].items():
        if room.get('ambient_sound', '').startswith(DAY_BEDS):
            place = ('srp_sound_environments', 'environments', name)
            beds[(*place, 'ambient_sound')] = NIGHT_BEDS.get(name, INDOOR_NIGHT_BED)
            beds[(*place, 'ambient_sound_type')] = SINGLE_SOUND
    return {('client_objects',): gone_by_night}, beds


def mission_part(trees):
    """The mission's part of Batteries' day: what it drops and what it adds."""
    batteries = trees[BATTERIES]
    left, start = starts(batteries)
    crates_left, crates_new = crates(batteries)
    church_left, church_new = open_church(batteries)
    sky_left, sky_new = night_sky(batteries)
    day_left, night_beds = night_quiet(batteries)
    dropped = merged(gone(batteries), crates_left, left, lorry_radio_gone(batteries), church_left, sky_left,
                     skeleton_gone(batteries), day_left)

    def by_list(sections):
        return {(section,): entries for section, entries in sections.items()}

    stepped = merged(by_list(stairs(trees[TEAM_DEATHMATCH])), crates_new, by_list(campfire(trees[TRAINING_CAMP])),
                     church_new, sky_new, by_list(outdoors()))
    # As many visuals stand in the composed list before the depot's as if nothing had to come again.
    visuals = batteries['render_visuals']
    leaving = dropped[('render_visuals',)]
    first = len(visuals) - sum(placed(v) in leaving for v in visuals) + len(stepped[('render_visuals',)])
    depots, lanterns = at_the_depot(trees[CHEMICAL_PLANT], first)
    added = merged(stepped, by_list(depots), by_list(set_bodies()), start)
    added |= night_beds
    added |= {('srp_lamps', 'lamps', name): row for name, row in lanterns.items()}
    lights, rows = hearths(trees[TRAINING_CAMP])
    added[('client_objects',)] = added[('client_objects',)] + lights
    added |= {('srp_lamps', 'hearths', name): row for name, row in rows.items()}
    dropped[('render_visuals',)], added[('render_visuals',)] = in_their_places(
        visuals, batteries['srp_lamps']['lamps'], leaving, added[('render_visuals',)])
    check_drops(batteries, dropped)
    check_rows(visuals, batteries['srp_lamps']['lamps'], dropped[('render_visuals',)], added[('render_visuals',)])
    return {'drop': nested(dropped), 'add': nested(added)}


def edits(live):
    trees = {path: base.tree((live / path).read_bytes()) for path in LIVE}
    last = trees[DICTIONARY]['maps_dict'][-1]['id']
    parameters = trees[CONFIG_FROM]['mode']['parameters']
    return {
        '_about': (
            "Rudnya for the missions (map 800): the part srp_parts/mission of Batteries' day, which a mission's match "
            "alone composes into it. It drops the battery search and the bases' protection, moves four respawn points of "
            "team 0 to the players' start and the two ammo crates to the depot's back room and the church's side room for "
            "both teams with a third like them at the middle camp, and adds Team Deathmatch's two stairs of boxes to the depot's upper floor, the solid bodies of the "
            "radio on the camp's lorry (in the place of the lorry's own), of the middle camp's radio and of the relay in the "
            "church's nave (pack mission-radios), a campfire laid cold in the depot's yard with boxes to sit on, the "
            "courier's room over the depot's north end shut by a wall with a door whose leaf the mission's rule turns (pack "
            "courier-door), the two old leaves that shut the church's porch (pack church-door), a box "
            "by the wreck at the players' start, the middle camp's barrel, cover, crates and cart, four lanterns that a "
            "bullet breaks (unlit glass for one that is switched off, pack mission-lantern), and the light of the campfire "
            "and of the barrel's fire, each drawn only while the mission's fire burns. The wreck is without its skeleton: "
            "the day's visuals from there on leave and come again, so that each lamp of the day still names its own. The "
            "day's environment gets the textures of the moon, the stars and a cloud layer of its own (pack night-sky), for "
            "the mission's night. The sounds that are the day's (cicadas, insects, flies) leave and the rooms' beds "
            "are a night's wind (pack mission-camp-sounds). "
            "The mission's config is "
            f"Team Deathmatch's with that day for its map, the missions' mode {MISSION_MODE} and its names, rule "
            f"{THING_RULE} with its one battery in the place of rule {TDM_RULE}, an hour of match time and no wait "
            "for a share of its places. "
            'Generated by scripts/mission-maps/make_rudnya.py.'),
        'copy': [{'files': CONFIG_FROM, 'from': CONFIG_FROM, 'to': CONFIG}],
        'set': [{'file': CONFIG, 'path': 'mode/mode', 'from': TDM_MODE, 'to': MISSION_MODE}]
               + [{'file': CONFIG, 'path': f'mode/parameters/{key}', 'from': parameters[key], 'to': value}
                  for key, value in (('match_time', MATCH_TIME), ('wait_player_percent', WAIT_FOR))]
               + [{'file': CONFIG, 'path': 'mode/rules[2]', 'from': TDM_RULE, 'to': THING_RULE},
                  {'file': CONFIG, 'path': 'mode/match_making_params/map_weather_id', 'from': 1, 'to': 4},
                  {'file': CONFIG, 'path': 'mode/ui/loading_screen_id', 'from': 0, 'to': 45}],
        'add_value': [{'files': [CONFIG], 'table': 'mode/parameters', 'key': 'victory_items_count', 'value': 1},
                      {'files': [BATTERIES], 'table': '', 'key': PART, 'vectors': True,
                       'value': {'mission': mission_part(trees)}}],
        'replace_string': [{'files': CONFIG, 'from': old, 'to': new}
                           for old, new in (('level_01/day_4', 'level_01/day_2'),
                                            ('level_01_4', 'level_01_mission'),
                                            ('st_mode_04_name', f'st_mode_{MISSION_MODE}_name'),
                                            ('st_mode_04_description', f'st_mode_{MISSION_MODE}_description'))],
        'add_entry': [{'files': DICTIONARY, 'list': 'maps_dict', 'after': {'id': last}, 'like': {'id': last},
                       'expected_files': 1,
                       'values': {'id': MAP_ID, 'cfg_mode_name': CONFIG.removeprefix('gameplay/game_modes/')}}],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--live', type=Path, required=True)
    live = parser.parse_args().live
    base.write(edits(live), OUTPUT)
    day = day_of(base.tree((live / BATTERIES).read_bytes()))
    DAY.write_text(json.dumps(day, separators=(',', ':')).replace('},{', '},\n{') + '\n', encoding='utf-8', newline='\n')
    print(OUTPUT)


if __name__ == '__main__':
    main()
