#!/usr/bin/env python3
"""Verify the finished candidate against released maps and the current Radar repairs.

The reference/composed folders are srp-game-data get outputs from all released
archives, and those same archives plus the candidate, respectively. No patch
is built here. See README.md for the paths to extract.
"""
import argparse
import copy
import json
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import make_pack as pack


def replace_child(node, name, value):
    return node[0], [(key, value if key == name.encode() else child) for key, child in node[1]], node[2]


def change_path(node, path, change):
    if not path:
        return change(node)
    key, *rest = path
    return replace_child(node, key, change_path(pack.child(node, key), rest, change))




def without_set_values(root, released, project):
    """Verify the values ported-maps-ao-1 sets on the map's objects, then give those objects the released
    values (the edit's `from` before its release, its `to` after), so the comparison sees the rest."""
    path = f'projects/{project}/client_project'
    recipe = json.loads((pack.HERE.parent / 'content-edit/ported-maps-ao-1.json').read_text())
    table = pack.child(root, 'client_objects')
    objects, before = list(table[1]), pack.child(released, 'client_objects')[1]
    for row in (row for row in recipe['set'] if row['file'] == path):
        head, *keys = row['path'].split('/')
        index = int(head.removeprefix('client_objects[').removesuffix(']'))
        made, kept = pack.bcw.to_py(objects[index]), pack.bcw.to_py(before[index])
        leaf = made
        for key in keys[:-1]:
            leaf, kept = leaf[key], kept[key]
        assert leaf[keys[-1]] == row['to'], f'{project}: {row["path"]} is not the edit list\'s value'
        assert kept[keys[-1]] in (row['from'], row['to']), f'{project}: {row["path"]} released as neither value'
        leaf[keys[-1]] = kept[keys[-1]]
        assert made == pack.bcw.to_py(before[index]), f'{project}: {row["path"]}\'s object changed beyond it'
        objects[index] = before[index]
    return replace_child(root, 'client_objects', (table[0], objects, table[2]))


def released_with_keeper(reference, path):
    """The shared Keeper edit appends to the released pool on both Radar maps.
    Expect exactly its current list, retaining the rest of the released object.
    """
    recipe = json.loads((pack.HERE.parent / 'content-edit/artefact-keeper-1.json').read_text())
    keeper, = (row['value'] for row in recipe['append_entry'] if str(path) in row['files'])
    root = pack.bcw.read((reference / path).read_bytes())
    table = pack.child(root, 'client_objects')
    objects = list(table[1])
    index, = (i for i, obj in enumerate(objects)
              if pack.bcw.to_py(pack.child(obj, 'full_name')) == keeper['full_name'])
    released = pack.bcw.to_py(pack.child(objects[index], 'artefacts'))
    assert released == keeper['artefacts'][:len(released)], f'{path}: released Keeper entries changed'
    objects[index] = replace_child(objects[index], 'artefacts', pack.bcw.from_py(keeper['artefacts']))
    return replace_child(root, 'client_objects', (table[0], objects, table[2]))


# The terrain seams and vehicle textures have shipped. Keep the nine repaired files as players have them.
REPAIRS = (
    *(f'models/ported/v011e/level/03/terrain_p_{piece}.model/render/{mesh}/converted_model'
      for piece in ('01', '08') for mesh in ('l3terr_', 'l3terr_lod_1')),
    *(f'models/ported/v011e/level/03/terrain_p_08.model/{mesh}/vertices'
      for mesh in ('collision', 'hq_collision')),
    *(f'textures/ported/v011e/vehicle/common/vehicles{suffix}.dds'
      for suffix in ('', '_nmap', '_fmap')),
)


def corrected_probe(source, path):
    """Apply only the named room's edit. Once shipped the reference already has the new values."""
    changes = json.loads((pack.HERE.parent / 'content-edit/room-boxes-1.json').read_text())
    row, = (row for row in changes['set_entry'] if row['file'] == path)
    assert row['list'] == 'client_objects' and row['where']['game_object_type'] == 'environment_probe'
    probe, = (obj for obj in source['client_objects'] if row['where'].items() <= obj.items())
    assert set(row['from']) == set(row['to']) == {'position', 'scale', 'probe_side_width'}

    def as_stored(values):
        # The box's vectors and width are 32-bit floats in the project.
        return {key: pack.bcw.to_py(pack.bcw.from_py(tuple(v) if isinstance(v, list) else v))
                for key, v in values.items()}

    old, new = as_stored(row['from']), as_stored(row['to'])
    assert {key: probe[key] for key in new} in (old, new), f'{path}: unexpected released room probe'
    probe.update(new)


def check(reference, composed):
    prefixes = tuple(prefix for _, prefix, _ in pack.GROUPS)
    for mode in pack.MODES:
        path = pack.project('v011e_level_03', mode)
        before = released_with_keeper(reference, path)
        # Free for All is on its own projects (day_8, #1756): ffa-maps checks its spawns.
        after = without_set_values(pack.bcw.read((composed / path).read_bytes()), before, f'v011e_level_03/{mode}')
        original_objects = pack.child(before, 'client_objects')
        result_objects = pack.child(after, 'client_objects')
        imported, retained = [], []
        for node in result_objects[1]:
            (imported if pack.bcw.to_py(node)['full_name'].startswith(prefixes) else retained).append(node)
        # The imported groups are live since revision 57: the released map's other objects stay as they are.
        released = [node for node in original_objects[1]
                    if not pack.bcw.to_py(node)['full_name'].startswith(prefixes)]
        assert retained == released, f'{mode}: an existing object changed or disappeared'
        without_additions = (after[0], [(key, original_objects if key == b'client_objects' else value)
                                       for key, value in after[1]], after[2])
        if mode == 'day_2':
            donor = pack.bcw.read((reference / pack.project('level_03', mode)).read_bytes())
            server = pack.child(after, 'server_objects')
            spawners = pack.child(server, 'victory_item_spawners')
            excluded = {line.split('\t')[0] for line in
                        (pack.HERE / 'battery-exclusions.tsv').read_text().splitlines()[1:]}
            expected = [entry for entry in pack.bcw.to_py(donor)['server_objects']['victory_item_spawners']
                        if entry['full_name'] not in excluded]
            for i, entry in enumerate(expected):
                entry['point_id'] = i
            assert pack.bcw.to_py(spawners) == expected
            original_spawners = pack.child(pack.child(before, 'server_objects'), 'victory_item_spawners')
            restored = replace_child(server, 'victory_item_spawners', original_spawners)
            without_additions = replace_child(without_additions, 'server_objects', restored)
        assert without_additions == before, f'{mode}: existing geometry, lighting, spawns or settings changed'
        parsed = pack.bcw.to_py(after)
        assert any(o['full_name'] == 'srp/artefact_keeper/pool' for o in parsed['client_objects'])
        for donor, prefix, _ in pack.GROUPS:
            if donor == 'v021d_level_03':
                source = pack.bcw.to_py(released_with_keeper(reference, pack.project(donor, mode)))
                corrected_probe(source, pack.project(donor, mode))
                # Both ports already have the same pulse and the widened hit field. Recover the old
                # western edge from the edit so an incorrect width in both ports cannot pass.
                raw = pack.bcw.to_py(before)
                shape = next(o for o in raw['client_objects']
                             if o['full_name'] == 'anomaly/electro/electric_hit_shape')
                xs = [o['position'][0] for o in source['render_visuals']
                      if o['lib_name'].endswith('/transformator_big')]
                assert len(xs) == 3
                edit = json.loads((pack.HERE.parent / 'content-edit/vostok-transformer-field-1.json').read_text())
                original, = (row['from'] for row in edit['set_entry'] if row['file'] == path)
                mesh = shape['meshes'][0]
                left = shape['position'][0] + original['meshes[0]/position'][0] - original['meshes[0]/scale'][0]
                right = max(xs) + min(xs) - left
                f32 = lambda v: struct.unpack('<f', struct.pack('<f', v))[0]
                assert mesh['position'][0] == f32(round((left + right) / 2 - shape['position'][0], 3))
                assert mesh['scale'][0] == f32(round((right - left) / 2, 3))
                actual_donor = pack.bcw.load(composed / pack.project(donor, mode))
                assert actual_donor == source, f'{mode}: 0.21d changed beyond its room probe correction'
            else:
                source = pack.bcw.load(reference / pack.project(donor, mode))
            expected = [copy.deepcopy(o) for o in source['client_objects'] if o['full_name'].startswith(prefix)]
            # maps.tsv gives v0.11 a six-second search; v0.21 uses five.
            for obj in expected:
                # radar-coil-1 changed the playable maps (v011w, v021d and native).
                # The older v011e projects retain Spring at the transformers.
                if obj['full_name'] == 'anomaly/electro/electric_anomaly':
                    artefact, = obj['artefacts']
                    assert artefact['dict_id'] == 760, 'the current donor should give Coil'
                    artefact['dict_id'] = 74
                if obj['game_object_type'] == 'artefact_container':
                    obj['artefacts_search_time_sec'] = 6
                    assert obj['artefacts_cooldown_time_sec'] == 80
            actual = [pack.bcw.to_py(o) for o in imported if pack.bcw.to_py(o)['full_name'].startswith(prefix)]
            assert actual == expected, f'{mode}: group differs from the current donor and v0.11 rules: {prefix}'
            pack.validate_links(actual)
            if donor == 'v021d_level_03':
                center = [a + b for a, b in zip(shape['position'], mesh['position'])]
                inside = lambda p: all(abs(p[i] - center[i]) <= mesh['scale'][i] for i in range(3))
                particles = [o for o in actual if o['game_object_type'] == 'particle']
                assert len(particles) == 21 and all(inside(o['position']) for o in particles)
                assert all(left < x < right for x in xs), 'an electrified transformer is outside the hit field'
        print(f'{mode}: released map preserved except the requested battery layout; '
              '28 player spawns, protection, lamps and Keeper retained; 70 additions match current donors')
    check_research(reference, composed)
    for path in REPAIRS:
        assert (composed / path).read_bytes() == (reference / path).read_bytes(), path
    materials = list((composed / 'models/ported/v011e/level/03').glob('terrain_p_*.model/settings'))
    assert materials, 'no terrain materials extracted'
    # The repair (radar-v011e-render-1) is live: the candidate keeps it.
    for path in materials:
        expected = detailed_material(pack.bcw.load(reference / path.relative_to(composed)))
        assert pack.bcw.load(path) == expected, path
    print(f'{len(REPAIRS)} seam/texture files match the released repairs, '
          f'{len(materials)} terrain model settings retain the corrected materials')


def check_research(reference, composed):
    day4 = pack.bcw.read((composed / pack.project('v011e_level_03', 'day_4')).read_bytes())
    day5 = pack.bcw.read((composed / pack.project('v011e_level_03', 'day_5')).read_bytes())
    expected_map = day4
    crate = 'ported/v011e/props/box/half_cover_rect'
    position = (45.14099884033203, 0.4169999957084656, -64.29199981689453)
    removed_visual = None
    for section, expected_count in (('render_visuals', 1), ('collision_objects', 2)):
        old = pack.child(expected_map, section)
        removed = [i for i, node in enumerate(old[1])
                   if crate in pack.bcw.to_py(node)['lib_name']
                   and pack.bcw.to_py(node)['position'] == position]
        assert len(removed) == expected_count
        if section == 'render_visuals':
            removed_visual = removed[0]
        new = old[0], [node for i, node in enumerate(old[1]) if i not in removed], old[2] - len(removed)
        expected_map = replace_child(expected_map, section, new)
    assert removed_visual is not None
    lamps = pack.bcw.to_py(day4)['srp_lamps']['lamps']
    # A lamp's visuals and loose pieces by their render_visuals index: one less past the crate, and
    # in Research past its own run of 55 (made below) as many more.
    research_at = len(pack.child(expected_map, 'render_visuals')[1])
    research_at = next((i for i, (m, o) in enumerate(zip(pack.child(day5, 'render_visuals')[1],
                                                          pack.child(expected_map, 'render_visuals')[1]))
                        if m != o), research_at)
    for name, lamp in lamps.items():
        for part in ('visuals', 'loose'):
            for ref, value in lamp.get(part, {}).items():
                index = value['index']
                assert index != removed_visual
                moved = index - (index > removed_visual)
                moved += 55 if moved >= research_at else 0
                if moved != index:
                    expected_map = change_path(expected_map, ['srp_lamps', 'lamps', name, part, ref, 'index'],
                                               lambda node, by=moved - index: (node[0], node[1] + by, node[2]))
    # The edit list carries pinned native station records. Check their exact
    # values and every existing typed node after normal content composition.
    edit = json.loads((pack.HERE.parent / 'content-edit/v011e-vostok-modes-1.json').read_text())
    restored = day5
    for section, count in (('render_visuals', 55), ('collision_objects', 88), ('client_objects', 12)):
        original = pack.child(expected_map, section)
        made = pack.child(day5, section)
        assert len(made[1]) == len(original[1]) + count
        # Research's entries one run where the edit list put them: the lists after it that both
        # projects take (the shot-off things of #2751) come after them.
        at = next((i for i, (m, o) in enumerate(zip(made[1], original[1])) if m != o), len(original[1]))
        assert made[1][:at] + made[1][at + count:] == original[1], f'Research changed existing {section}'
        operation = 'append_entry' if section == 'client_objects' else 'add_entry'
        value_key = 'value' if section == 'client_objects' else 'values'
        expected = [e[value_key] for e in edit[operation] if e['list'] == section]
        actual = [pack.bcw.to_py(node) for node in made[1][at:at + count]]
        assert json.loads(json.dumps(actual)) == expected
        restored = replace_child(restored, section, original)
    assert restored == expected_map, 'Research changed more than the station C crate and its lamp index shifts'
    cfg = 'gameplay/game_modes/v011e_level_03_day_5.options'
    actual = pack.bcw.load(composed / cfg)
    expected = pack.bcw.load(reference / 'gameplay/game_modes/level_03_day_5.options')
    expected['mode']['name'] = 'v011e_level_03_day_5'
    expected['mode']['match_making_params'].update(map_name='v011e_level_03/day_5', map_id=13)
    expected['mode']['ui'].update(map_name='st_level_13_name', loading_screen_id=29)
    assert actual == expected, 'Research rules differ from the current donor'
    assert [zone['cp_id'] for zone in actual['mode']['parameters']['capture_zones']] == [0, 1, 2]
    dictionary = pack.bcw.load(composed / 'gameplay/db_static_dictionaries')['maps_dict']
    # Keep checking the original Research project as a donor. The playable
    # choices now come from level 33, including its three Research weathers.
    retired = {208, 209, 247, 249, 168, 433, 334, 628, 678}
    assert not any(row['id'] in retired or 'v011e_level_03_' in row['cfg_mode_name'] for row in dictionary)
    for map_id, weather in enumerate(('day', 'evn', 'rain'), 704):
        assert [row for row in dictionary if row['id'] == map_id] == [
            {'cfg_mode_name': f'v011w_level_03_{weather}_5.options', 'id': map_id}]
    print('Research maps 704–706 registered. The donor retains three capture zones, 55 visuals, '
          '88 collisions and 12 effects with station C cleared and lamp bindings preserved.')


def detailed_material(value):
    if isinstance(value, dict):
        return {key: detailed_material(child) for key, child in value.items()}
    if isinstance(value, list):
        return [detailed_material(child) for child in value]
    if value == 'ported/v011e/terrain/03_base_final_lod':
        return 'ported/v011e/terrain/03_base_final'
    return value


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=Path, required=True)
    parser.add_argument('--composed', type=Path, required=True)
    args = parser.parse_args()
    check(args.reference, args.composed)
