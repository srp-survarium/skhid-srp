#!/usr/bin/env python3
"""artefacts.py: write content-edit/range-artefacts-1.json, every artefact lying at the shooting range.

usage: python3 -I artefacts.py [--check | --prove MAPDATA]

--check  says whether the edit list in the tree is what this makes (exit status 1 if not).
--prove  each spot against the range's collision (MAPDATA: mapdata-dump's v069d_shooting_range_day_4.mapdata,
         read by artefact-hunt/floors.py): the floor at the spot, no face within 10 cm of the artefact,
         and a floor near it from whose eye the take's ray reaches the use sphere with a clear line
         (mode-maps/pickup.py's test; its 2 m are the use ray's, detect_usable_object 0x2D84C0).

Each artefact kind of the game data (the dictionary's category 12: Keeper's six, artefact-keeper/
make_edit.py's KINDS) gets an anomaly of its own on map 251, appended to the project's client_objects:

- a generic_anomaly_core as Keeper's hidden one (energy off, one empty state, no zone, under the map),
  but with one artefact container and a pool of POOL of its kind: spawn_artefact (0x31B6C0) draws the
  artefact from the anomaly's dormant pool and the place from its free containers, so one kind and one
  container an anomaly is what keeps each kind at its own spot;
- the first spawn at 0 s; max_artefacts_count 1: the spawn that fills the container stops the
  anomaly's spawns (+138h) until a take (on_artefact_container_use 0x33BCD0), which schedules the next
  one RESPAWN_S later (0x31BA00: the respawn time and a uniform draw within +-variation, 0 here; chance
  1 never skips). The container's cooldown is 0, so the anomaly's time alone decides. The artefact then
  appears for its item's spawn_sec (1 s; Larkspur and Sponge 2 s) and can be taken;
- the container: the stock one (the keys of level_02's fruit containers), the stock 6 s search; its
  collision geometry the stock use shape (group 80h), a sphere of RADIUS over the spot. The game draws
  the artefact at that geometry's transform (update_client_state 0x25EC1B), so it stands on the floor,
  as the stock ones do (within 5 cm of level_02's).

SPOTS: a row 2 m behind the player's respawn point (the targets' lanes and stations are all in front
of him, x below -42), 1.2 m apart, each y the range's collision floor under it (--prove).
"""
import importlib.util
import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', 'content-edit', 'range-artefacts-1.json')
FOLDER = 'logic/srp_range/artefacts/'


def module(name, *path):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, *path))
    loaded = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(loaded)
    return loaded


range_edits = module('range_make_edits', 'make_edits.py')
keeper = module('keeper_make_edit', '..', 'artefact-keeper', 'make_edit.py')

# The items_dict names (artefact_<name>) of Keeper's kinds.
NAMES = {54: 'lifebone', 76: 'onyx', 74: 'spring', 758: 'sponge', 759: 'rattle', 760: 'coil'}
# A copy dropped from the hand (H) lies on the ground for the rest of the match, out of its pool: 20 a kind
# leave room for that (240 artefacts with Keeper's 120; the registry holds 255).
POOL = 20
RESPAWN_S = 4
RADIUS, SPHERE_UP = 0.4, 0.15
# Keeper's kinds in its order along +z, at x -35.4 (the respawn point: -37.41, 1.13, 0.44, facing -x).
SPOTS = [(-35.4, 1.153, -2.56), (-35.4, 1.146, -1.36), (-35.4, 1.138, -0.16),
         (-35.4, 1.134, 1.04), (-35.4, 1.133, 2.24), (-35.4, 1.133, 3.44)]
# The least plan distance from a spot to a respawn point of the range (donor.json's nine).
POINT_CLEARANCE = 1.5

# As level_02's fruit_artefact_collision_1, the use shape of a stock container.
GEOMETRY = {
    'game_object_type': 'collision_geometry', 'type': 'object', 'tool_name': 'misc', 'lib_name': 'collision_geometry',
    'lib_guid': '001d0277-a08c-4fda-9d97-bfd650381e60', 'layer': 'default', 'is_temporary': False, 'mode': 0,
    'filter_group': 128, 'filter_mask': 256, 'collision_filter_group': 0, 'collision_filter_mask': 1,
    'rotation': [0.0, 0.0, 0.0], 'pivot': [0.0, 0.0, 0.0], 'scale': [1.0, 1.0, 1.0],
}
# As level_02's fruit_artefact_container_1 but for its cooldown (80 s there).
CONTAINER = {
    'game_object_type': 'artefact_container', 'type': 'object', 'tool_name': 'misc', 'lib_name': 'artefact_container',
    'lib_guid': 'ae8ba1eb-fc39-4f3b-803e-f8e5e4a82108', 'layer': 'default', 'is_temporary': False,
    'rotation': [0.0, 0.0, 0.0], 'pivot': [0.0, 0.0, 0.0], 'scale': [1.0, 1.0, 1.0],
    'artefacts_search_time_sec': 6, 'artefacts_cooldown_time_sec': 0,
}


def objects(kind, spot):
    """The collision geometry, the container and the anomaly of one kind lying at `spot`."""
    name = FOLDER + NAMES[kind]
    geometry = dict(GEOMETRY, name=NAMES[kind] + '_collision', full_name=name + '_collision', position=list(spot),
                    meshes=[{'type': 0, 'position': [0.0, SPHERE_UP, 0.0], 'rotation': [0.0, 0.0, 0.0],
                             'scale': [RADIUS, RADIUS, RADIUS]}])
    container = dict(CONTAINER, name=NAMES[kind] + '_container', full_name=name + '_container', position=list(spot),
                     collision_geometries=[{'name': geometry['full_name']}])
    anomaly = dict(keeper.ANOMALY, name=NAMES[kind] + '_anomaly', full_name=name + '_anomaly',
                   artefacts_first_spawn_time_sec=0, artefacts_respawn_time_sec=RESPAWN_S,
                   artefacts_respawn_variation_sec=0, artefacts_respawn_chance=1, max_artefacts_count=1,
                   artefacts=[{'dict_id': kind, 'count': POOL}], artefact_containers=[container['full_name']])
    return [geometry, container, anomaly]


def make():
    donor = json.load(open(os.path.join(HERE, 'donor.json'), encoding='utf-8'))
    for spot in SPOTS:
        nearest = min(math.dist((spot[0], spot[2]), (p['position'][0], p['position'][2])) for p in donor['respawn_points'])
        assert nearest >= POINT_CLEARANCE, (spot, nearest)
    return {'_about': (
        "Every artefact lying at the 0.69d shooting range (map 251, project v069d_shooting_range/day_4; "
        "scripts/range-069/artefacts.py made this list): Larkspur, Onyx, Spring, Sponge, Rattle and Coil, each at a "
        "spot of its own in a row 2 m behind the player's respawn point, from the match's start; a take brings the "
        "next one %d s later. One anomaly a kind, as Keeper's hidden one (energy off, one empty state, no zone), with "
        "one stock artefact container and its use sphere, one lying at a time, a pool of %d." % (RESPAWN_S, POOL)),
        'append_entry': [{'file': range_edits.PROJECT, 'list': 'client_objects', 'unique_key': 'full_name',
                          'vectors': True, 'values': objects(kind, spot)}
                         for kind, spot in zip(keeper.KINDS, SPOTS, strict=True)]}


def prove(path):
    """(name, spot, why it is refused or None) of each spot against the map's collision."""
    sys.path[:0] = [os.path.join(HERE, '..', 'artefact-hunt'), os.path.join(HERE, '..', 'mode-maps')]
    import floors
    import pickup
    world = floors.World(floors.load(path), SPOTS)
    for kind, spot in zip(keeper.KINDS, SPOTS, strict=True):
        at = world.stand(spot, lying=True)
        ball = (spot[0], spot[1] + pickup.BALL_M, spot[2])
        if at['below'] is None or abs(at['drop']) > 0.02:
            why = 'NOT ON THE FLOOR: %s' % at
        elif pickup.nearest_face(world, ball, pickup.EMBED_M) < pickup.EMBED_M:
            why = 'EMBEDDED'
        elif pickup.stand_of(world, (spot[0], spot[1] + SPHERE_UP, spot[2]), RADIUS) is None:
            why = 'OUT OF REACH'
        else:
            why = None
        yield NAMES[kind], spot, why


def main():
    if sys.argv[1:2] == ['--prove'] and len(sys.argv) == 3:
        refused = 0
        for name, spot, why in prove(sys.argv[2]):
            print('%-8s (%.2f, %.3f, %.2f): %s' % (name, *spot, why or 'on the floor, taken from a stand near it'))
            refused += why is not None
        sys.exit(1 if refused else 0)
    made = range_edits.text(make())
    if sys.argv[1:] == ['--check']:
        with open(OUT, encoding='utf-8') as f:
            same = f.read() == made
        print('range-artefacts-1.json: %s' % ('as artefacts.py makes it' if same else 'differs: run artefacts.py'))
        sys.exit(0 if same else 1)
    with open(OUT, 'w', encoding='utf-8', newline='\n') as f:
        f.write(made)


if __name__ == '__main__':
    main()
