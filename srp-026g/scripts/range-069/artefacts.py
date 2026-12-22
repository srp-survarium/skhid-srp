#!/usr/bin/env python3
"""artefacts.py: write content-edit/range-artefacts-1.json, every artefact lying at the shooting range.

usage: python3 -I artefacts.py [--check | --prove MAPDATA]

--check  says whether the edit list in the tree is what this makes (exit status 1 if not).
--prove  each spot against the range's collision (MAPDATA: mapdata-dump's v069d_shooting_range_day_4.mapdata,
         read by artefact-hunt/floors.py): the tabletop at the spot, no face within 10 cm of the artefact,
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
  the artefact at that geometry's transform (update_client_state 0x25EC1B), on the tabletop.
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
RADIUS, SPHERE_UP = 0.24, 0.15
# The two office tables either side of the weapon desk, render_visuals[231] and [232]. Their
# pivots and yaw (the second's rotation also has half turns about X and Z). The top spans
# local x +/-0.8125, z -0.275..0.700 at y 0.9625. Put each row a little towards the spawn.
TABLES = [(-42.335, 0.909, -3.269, -1.345), (-42.220, 0.954, 2.434, 1.292 - math.pi)]
SPOTS = [(round(x - 0.34 * math.sin(yaw) - along * math.cos(yaw), 3), round(y + 0.963, 3),
          round(z + 0.34 * math.cos(yaw) - along * math.sin(yaw), 3))
         for x, y, z, yaw in TABLES for along in (-0.54, 0.0, 0.54)]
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


# The port batches four boxes in one world-space mesh. Its last 420 vertices at both
# detail levels are the steel crate around Coil. Keep the other 420 + 520 + 520 vertices
# as their stock models at the donor placements (the corresponding collision objects).
# The two usable resupply boxes are separate objects.
BOX_CLUSTER = 'v069d_shooting_range/srp_cluster/alike21_-2_0'


def other_boxes():
    boxes = [
        ('steel_box', [-44.644, 1.768, 14.670], [0.317, -0.34800002, 0.201], [0.99999994, 1.0, 1.0]),
        ('military_woodbox', [-43.958, 1.743, 14.899], [0.331, -0.786, 0.35999998], [1.0, 1.0, 1.0]),
        ('military_woodbox', [-41.098, 1.486, 9.289], [-0.496, -0.690, -0.604], [1.0, 1.0, 1.0]),
    ]
    return {'file': range_edits.PROJECT, 'list': 'render_visuals', 'expected_count': 322,
            'unique_key': None, 'vectors': True, 'values': [
                {'lib_name': 'v069d_shooting_range/props/box/' + name,
                 'position': position, 'rotation': rotation, 'scale': scale}
                for name, position, rotation, scale in boxes]}


def clear_tables():
    """Only these instances: leave the furniture, the resupply boxes and the rest of the map alone."""
    wood = [-42.312, 1.872, -3.084]
    steel = [-41.858, 1.916, 2.856]  # the tabletop instance in BOX_CLUSTER
    removals = []

    def remove(table, name, position):
        removals.append({'file': range_edits.PROJECT, 'list': table,
                         'where': {'lib_name': name, 'position': position}})

    base = 'v069d_shooting_range/'
    remove('render_visuals', BOX_CLUSTER, [0.0, 0.0, 0.0])
    remove('render_visuals', base + 'props/box/military_woodbox', wood)
    for ammo, position in [('p9x18', [-42.197, 2.114, -2.836]), ('p9x19', [-42.165, 2.114, -2.997]),
                           ('p7_62x51', [-41.504, 2.302, 2.744])]:
        remove('render_visuals', base + 'item/ammo/' + ammo, position)
    for box, position in [('military_woodbox', wood), ('steel_box', steel)]:
        for mesh in ('collision', 'walker_collision'):
            remove('collision_objects', f'resources/models/{base}props/box/{box}.model/{mesh}', position)
    return removals


def make():
    donor = json.load(open(os.path.join(HERE, 'donor.json'), encoding='utf-8'))
    for index, spot in enumerate(SPOTS):
        assert all(math.dist(spot, other) > 2 * RADIUS for other in SPOTS[:index]), spot
        nearest = min(math.dist((spot[0], spot[2]), (p['position'][0], p['position'][2])) for p in donor['respawn_points'])
        assert nearest >= POINT_CLEARANCE, (spot, nearest)
    return {'_about': (
        "Every artefact lying at the 0.69d shooting range (map 251, project v069d_shooting_range/day_4; "
        "scripts/range-069/artefacts.py made this list): Larkspur, Onyx, Spring, Sponge, Rattle and Coil, each at a "
        "spot of its own on the two tables flanking the weapon desk, from the match's start; a take brings the "
        "next one %d s later. One anomaly a kind, as Keeper's hidden one (energy off, one empty state, no zone), with "
        "one stock artefact container and its use sphere, one lying at a time, a pool of %d." % (RESPAWN_S, POOL)),
        'append_entry': [{'file': range_edits.PROJECT, 'list': 'client_objects', 'unique_key': 'full_name',
                          'vectors': True, 'values': objects(kind, spot)}
                         for kind, spot in zip(keeper.KINDS, SPOTS, strict=True)] + [other_boxes()],
        'remove_entry': clear_tables()}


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
            why = 'NOT ON THE TABLE: %s' % at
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
            print('%-8s (%.2f, %.3f, %.2f): %s' % (name, *spot, why or 'on the table, taken from a stand near it'))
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
