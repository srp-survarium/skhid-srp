#!/usr/bin/env python3
"""make_edit.py: write an edit list that gives every map that lacks it the hidden Keeper anomaly, or its missing
artefact kinds.

usage: python3 -I make_edit.py <live folder> <new edit list>

<live folder>  every map's live client_project, flattened as `dbgrab <db> get /client_project <dir>`
               writes them (projects__level_02__day_4__client_project), the stock resources.db's
               with every offered patch's over them in order.

Keeper of the Artifacts (docs/notes/artefact-skills.md) gives a Keeper player a dormant artefact
of the match's kind from a pool no anomaly of the map spawns from: one generic_anomaly_core
appended to each project's client_objects (every project but the lobby's), with

- a pool of 20 dormant artefacts of each kind (crates/artefact-carry/src/keeper.rs, KINDS and POOL;
  crates/mapdata/tests/artefact_keeper.rs checks the list against them): its own cook makes them
  with the map's own cook chain, its tick ticks them and its save writes them in every world;
- no artefact container: it never spawns one (spawn_artefact 0x31B6C0 returns without a free
  container), and a chance of 0 besides;
- energy off and one state at threshold 0 with no groups: no zone, nothing drawn, heard or hit (the
  tick runs the selected state without a null check 0x31BCB0, so the state is there);
- every key a real anomaly has (level_02's stalactite anomaly): the game's config lookup has no end
  check, so the load must find each key it reads.

The entry pins each project's client_objects count: a map change in between is refused, run again.

content-edit/artefact-keeper-1.json (made by an earlier form of this) gave it to every map but the evenings and
rains of the v0.21 maps: their packs, and the Artifact Hunt and Free for All maps copied of them, have the pool of
the time, of three kinds. artefact-keeper-2.json completes them. A new map needs a list of its own (or its pack has
the anomaly): release/build stops at a map without the whole pool.
"""
import json
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'content-edit'))
from content_edit import children, entry_value, find, matches  # noqa: E402

FULL_NAME = 'srp/artefact_keeper/pool'
# keeper.rs's KINDS in draw order: Larkspur (artefact_lifebone), Onyx, Spring, Sponge, Rattle, Coil; POOL of each.
KINDS = [54, 76, 74, 758, 759, 760]
POOL = 20

ANOMALY = {
    'game_object_type': 'generic_anomaly_core',
    'type': 'object',
    'tool_name': 'misc',
    'lib_name': 'generic_anomaly',
    'lib_guid': '5c1f6e0a-7d43-4b8e-9a2f-a7e1c0de2b19',
    'name': 'artefact_keeper',
    'full_name': FULL_NAME,
    'layer': 'default',
    'is_temporary': False,
    'position': [0.0, -1000.0, 0.0],
    'rotation': [0.0, 0.0, 0.0],
    'pivot': [0.0, 0.0, 0.0],
    'scale': [1.0, 1.0, 1.0],
    'energy_enabled': False,
    'energy_initial': 0,
    'energy_maximum': 0,
    'energy_decrease_speed': 0,
    'energy_on_walk': 0,
    'energy_on_run': 0,
    'energy_on_sprint': 0,
    'energy_on_jump': 0,
    'energy_on_shoot': 0,
    'energy_on_explosion': 0,
    'energy_on_character_hit': 0,
    'energy_on_character_kill': 0,
    'energy_af_container_use': 0,
    'artefacts_enabled': True,
    'artefacts_first_spawn_time_sec': 60,
    'artefacts_respawn_time_sec': 60,
    'artefacts_respawn_variation_sec': 0,
    'artefacts_respawn_chance': 0,
    'max_artefacts_count': 0,
    'artefacts': [{'dict_id': kind, 'count': POOL} for kind in KINDS],
    'artefact_containers': [],
    'states': [{
        'enabled': True,
        'energy_threshold': 0,
        'active_time_sec': 0,
        'energy_on_exit': 0,
        'select_priority': 0,
        'shoot_trigger': False,
        'zone_activity_trigger': False,
        'groups': [],
    }],
}


def completed(path, held):
    """The set_entry that gives a project's pool every kind; `held`: the kinds it has."""
    have = {f'artefacts[{at}]/{key}': value for at, kind in enumerate(held) for key, value in (('dict_id', kind), ('count', POOL))}
    return {'file': path, 'list': 'client_objects', 'where': {'full_name': FULL_NAME}, 'from': have,
            'to': {'artefacts': ANOMALY['artefacts']}}


def main(folder, out):
    files, counts, short = [], [], []
    for f in sorted(os.listdir(folder)):
        path = f.replace('__', '/')
        if not path.startswith('projects/') or path.startswith('projects/lobby_scene/') or not path.endswith('/client_project'):
            continue
        with open(os.path.join(folder, f), 'rb') as project:
            buf = project.read()
        objects = children(buf, find(buf, 'client_objects'))
        pool = next((o for o in objects if matches(buf, o, {'full_name': FULL_NAME})), None)
        if pool is None:
            files.append(path)
            counts.append(len(objects))
        elif (held := [entry_value(buf, a, 'dict_id') for a in children(buf, find(buf, 'artefacts', pool))]) != KINDS:
            short.append(completed(path, held))
    edits = {'_about': "Keeper of the Artifacts' hidden pool (docs/notes/artefact-skills.md; made by "
                       f'scripts/artefact-keeper/make_edit.py): {POOL} dormant artefacts of every kind Keeper gives, on the '
                       f'maps that lacked the pool ({len(files)}) or some kinds of it ({len(short)}).'}
    if files:
        edits['append_entry'] = [{'files': files, 'expected_counts': counts, 'list': 'client_objects',
                                  'unique_key': 'full_name', 'vectors': True, 'value': ANOMALY}]
    if short:
        edits['set_entry'] = short
    with open(out, 'w') as made:
        json.dump(edits, made, indent=1)
        made.write('\n')
    print(f'{len(files)} maps without the pool, {len(short)} without every kind -> {out}')


if __name__ == '__main__':
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    main(*sys.argv[1:])
