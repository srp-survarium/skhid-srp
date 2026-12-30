"""Map-editor edits preserve neighboring entries and reject stale input.

Run with: python3 -m unittest discover -s srp-026g/scripts/content-edit
"""
import hashlib
import io
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
import unittest.mock
import zlib

import content_edit as ce


def config(value):
    """Encode a small independent binary-config fixture (tuples are vectors)."""
    data = bytearray(24)

    def put(raw):
        offset = len(data)
        data.extend(raw)
        return offset

    def record(name, value):
        name_offset = put(name.encode() + b'\0')
        crc = zlib.crc32(name.encode())
        count = 1
        if isinstance(value, dict):
            records = [record(k, v) for k, v in value.items()]
            records.sort(key=lambda row: struct.unpack_from('<I', row, 16)[0])
            offset, kind, count = put(b''.join(records)), 3, len(records)
        elif isinstance(value, list):
            records = [record('', v) for v in value]
            offset, kind, count = put(b''.join(records)), 4, len(records)
        elif isinstance(value, tuple):
            offset, kind = put(struct.pack('<%df' % len(value), *value)), 4 + len(value)
        elif isinstance(value, str):
            offset, kind, count = put(value.encode() + b'\0'), 5, len(value.encode()) + 1
        elif isinstance(value, int):
            offset, kind = value & 0xffffffff, 1
        else:
            offset, kind = struct.unpack('<I', struct.pack('<f', value))[0], 2
        return struct.pack('<QQIHH', offset, name_offset, crc, kind, count)

    data[:24] = record('', value)
    return data


def fixture():
    return config({'objects': [
        {'full_name': 'first', 'position': (1.0, 2.0, 3.0),
         'spawned_item': {'position': (4.0, 5.0, 6.0), 'count': 2},
         'geometries': [{'name': 'original'}], 'containers': ['a', 'b']},
        {'full_name': 'second', 'position': (7.0, 8.0, 9.0)},
    ]})


def value(data, path):
    return ce.value_of(data, ce.find(data, path))


class MapEditorEdits(unittest.TestCase):
    def test_walk_keeps_the_start_offset_paths_and_crc_checks(self):
        data = fixture()
        entries = ce.walk(data, ce.find(data, 'objects[0]'), '/objects[0]')
        self.assertEqual(entries, [e for e in ce.walk(bytes(data)) if e[0].startswith('/objects[0]')])
        first = ce.children(data, ce.find(data, 'objects[0]'))[0]
        data[first + 16] ^= 1
        with self.assertRaises(AssertionError):
            ce.walk(data)

    def test_readback_in_file_order_and_worker_error(self):
        buf = bytes(2 * 1024 * 1024)
        bufs = {'b': buf, 'a': buf}
        self.assertEqual(list(ce.verify_edited(bufs, lambda path: (path, len(bufs[path])))),
                         [('a', len(buf)), ('b', len(buf))])

        def broken(path):
            if path == 'b':
                raise ValueError('bad config')

        with self.assertRaisesRegex(ValueError, 'bad config'):
            list(ce.verify_edited(bufs, broken))

    def test_copy_entries_keeps_indices_and_types(self):
        source = config({'objects': [
            {'kind': 'probe', 'position': (1., 2., 3.), 'textures': {'default': 'sky'}},
            {'kind': 'lamp'},
            {'kind': 'probe', 'samples': [1, 2, 3], 'radius': 1.5},
            {'kind': 'sound', 'layer': 'rain'}, {'kind': 'sound', 'layer': 'day'}]})
        data = config({'objects': [{'kind': 'probe'}, {'kind': 'lamp', 'id': 42}, {'kind': 'probe'}]})
        original = bytes(source)
        lamp = ce.walk(data, ce.find(data, 'objects[1]'))
        ce.copy_entries(data, source, 'objects', {'kind': 'probe'}, 2, 'replace')
        ce.copy_entries(data, source, 'objects', {'kind': 'sound', 'layer': 'rain'}, 1, 'append')
        self.assertEqual(len(ce.children(data, ce.find(data, 'objects'))), 4)
        self.assertEqual(ce.walk(data, ce.find(data, 'objects[1]')), lamp)
        for i in (0, 2, 3):
            path = f'objects[{i}]'
            self.assertEqual(ce.walk(data, ce.find(data, path)), ce.walk(source, ce.find(source, path)))
        self.assertEqual(bytes(source), original)

    def test_copy_entries_refuses_stale_or_duplicate_groups_before_writing(self):
        source = config({'objects': [{'kind': 'probe'}]})
        for n, count, action in [(0, 1, 'replace'), (2, 1, 'replace'), (1, 2, 'replace'),
                                 (1, 1, 'append'), (0, 0, 'append'), (1, 1, 'unknown')]:
            data = config({'objects': [{'kind': 'probe'}] * n})
            before = bytes(data)
            with self.assertRaises(ValueError):
                ce.copy_entries(data, source, 'objects', {'kind': 'probe'}, count, action)
            self.assertEqual(bytes(data), before)

    def test_chemical_projects_pair_each_weather_with_its_own_donors(self):
        # Exercise the actual project edits through the command line and its difference check.
        recipe = json.loads(Path(ce.__file__).with_name('v011w-chemical-weathers-1.json').read_text())
        edits = {key: recipe[key] for key in ('copy_entries', 'add_value')}
        edits['copy'] = [row for row in recipe['copy'] if row['files'].startswith('projects/')]
        modes = ('2', '4', '8', 'ah')
        lamp = {'game_object_type': 'light', 'id': 42}
        factory = {'game_object_type': 'object_sound', 'layer': 'factory'}

        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)

            def project(path, objects, **other):
                file = root / 'live/projects' / path / 'client_project'
                file.parent.mkdir(parents=True)
                file.write_bytes(config(dict(client_objects=objects, **other)))

            day = [{'game_object_type': 'environment'}, lamp]
            day.extend([{'game_object_type': 'environment_probe', 'texture': 'day'}] * 16)
            for mode in modes:
                project(f'v011e_level_04/day_{mode}', [*day, factory], mode=mode)
            expected = {}
            for weather, suffix in [('evening', 'evn'), ('rain', 'rain')]:
                profile = {'sun_tint': (1., 2., 3.), 'name': weather}
                env = {'game_object_type': 'environment', 'sky': weather}
                probes = [{'game_object_type': 'environment_probe', 'texture': f'{weather}-{i}'}
                          for i in range(16)]
                sounds = [{'game_object_type': 'object_sound', 'layer': weather, 'id': i} for i in range(3)]
                project(f'v011w_level_03_{suffix}/{weather}_4', [env], srp_renderer_v011w=profile)
                project(f'v021d_level_04/{weather}_4', [factory, *probes, *sounds])
                for mode in modes:
                    expected[f'{weather}_{mode}'] = config({
                        'client_objects': [env, lamp, *probes, factory, *sounds],
                        'mode': mode, 'srp_renderer_v011w': profile})

            (root / 'edits.json').write_text(json.dumps(edits))
            result = subprocess.run([sys.executable, ce.__file__, root / 'edits.json', root / 'live', root / 'out'],
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
            for name, want in expected.items():
                actual = (root / 'out/projects/v011e_level_04' / name / 'client_project').read_bytes()
                self.assertEqual(ce.walk(actual), ce.walk(want), name)

    def test_chemical_side_buildings_have_local_spawn_checks(self):
        edits = Path(ce.__file__).with_name('v011w-chemical-spawns-1.json')
        origin = (0., 0., 0.)
        zone = {'collision_geometries': [{'name': 'old base'}]}
        points = [dict(point_id=i, team=i // 22, priority=2, invulnerability_time=6,
                       name=str(i), full_name=str(i), position=origin, rotation=origin,
                       ally_zones=zone, enemy_zones=zone) for i in range(44)]
        boxes = [dict(game_object_type='collision_geometry', name='old', position=origin,
                      full_name=f'logic/team{team}/respawn_collision({n})',
                      meshes=[dict(position=origin, scale=(.36, 1., .425))])
                 for team, n in [(1, 6), (2, 4)]]
        source = config(dict(server_objects=dict(respawn_points=points), client_objects=boxes))
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for mode in ('2', '4', '8', 'ah'):
                file = root / 'live/projects/v011e_level_04' / f'day_{mode}' / 'client_project'
                file.parent.mkdir(parents=True)
                file.write_bytes(source)
            result = subprocess.run([sys.executable, ce.__file__, edits, root / 'live', root / 'out'],
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
            out = root / 'out/projects/v011e_level_04'
            self.assertEqual({p.name for p in out.iterdir()}, {'day_2', 'day_4', 'day_ah'})
            for file in out.glob('*/client_project'):
                data = file.read_bytes()
                path = 'server_objects/respawn_points'
                self.assertEqual(len(ce.children(data, ce.find(data, path))), 52)
                added = {value(data, f'client_objects[{i}]/full_name'): value(data, f'client_objects[{i}]/position')
                         for i in range(2, 12)}
                self.assertEqual(len(added), 10)
                for i in range(44, 52):
                    point = f'{path}[{i}]'
                    self.assertEqual(value(data, point + '/point_id'), i)
                    self.assertEqual(value(data, point + '/team'), (i - 44) // 4)
                    self.assertEqual(value(data, point + '/invulnerability_time'), 6)
                    ally = value(data, point + '/ally_zones/collision_geometries[0]/name')
                    enemy = value(data, point + '/enemy_zones/collision_geometries[0]/name')
                    self.assertEqual(added[ally], value(data, point + '/position'))
                    self.assertIn(enemy, added)

    def test_set_string_changes_one_key_not_its_twin(self):
        # a gun whose skeleton names the same path as its model (the HK416's, 52 guns)
        data = config({'object': {'model': 'weapons/hk416/hk416', 'skeleton': 'weapons/hk416/hk416'}})
        ce.set_string(data, 'object/model', 'weapons/hk416/hk416', 'weapons/remodel_069/hk416/hk416')
        self.assertEqual(value(data, 'object/model'), 'weapons/remodel_069/hk416/hk416')
        self.assertEqual(value(data, 'object/skeleton'), 'weapons/hk416/hk416')
        before = bytes(data)
        with self.assertRaises(ValueError):
            ce.set_string(data, 'object/skeleton', 'weapons/other', 'x')
        self.assertEqual(data, before)

    def test_the_remodel_list_sets_each_guns_model_alone(self):
        # replace_string would also rename the skeleton of every gun that names it with its model's
        # path, to an animation skeleton no pack makes (the game fails the cook and crashes)
        edits = json.loads((Path(__file__).parent / 'remodel-069-1.json').read_text())
        self.assertEqual(set(edits) - {'_about'}, {'set_string'})
        self.assertEqual({row['path'] for row in edits['set_string']}, {'object/model'})

    def test_hud_string_rows_append_without_changing_neighbors(self):
        data = config({'hud_strings': [['existing', 'st_existing']], 'other': ['unchanged']})
        self.assertEqual(ce.append_rows(data, 'hud_strings', [['carry', 'st_carry']]), 1)
        self.assertEqual(value(data, 'hud_strings[0][0]'), 'existing')
        self.assertEqual(value(data, 'hud_strings[1][0]'), 'carry')
        self.assertEqual(value(data, 'hud_strings[1][1]'), 'st_carry')
        self.assertEqual(value(data, 'other[0]'), 'unchanged')

    def test_vectors_and_nested_keys_keep_other_values(self):
        data = fixture()
        before = dict((p, (t, v)) for p, t, v in ce.walk(data))
        changes = {'position': [3.5, 2.0, -1.0],
                   'spawned_item/position': [6.0, 5.0, 4.0],
                   'spawned_item/count': 3, 'geometries[0]/name': 'changed'}
        ce.set_entry(data, 'objects', {'full_name': 'first'},
                     {'position': [1.0001, 2, 3], 'spawned_item/count': 2}, changes)
        after = dict((p, (t, v)) for p, t, v in ce.walk(data))
        self.assertEqual({p for p in before if before[p] != after[p]},
                         {'/objects[0]/' + k for k in changes})
        for key, expected in changes.items():
            self.assertTrue(ce.same(value(data, 'objects[0]/' + key), expected))

    def test_stale_vector_and_wrong_dimensions_are_refused(self):
        for frm, to in [({'position': [9, 2, 3]}, {'position': [0, 0, 0]}),
                        ({}, {'position': [0, 0]})]:
            data = fixture()
            before = bytes(data)
            with self.assertRaises(ValueError):
                ce.set_entry(data, 'objects', {'full_name': 'first'}, frm, to)
            self.assertEqual(data, before)

    def test_set_vector_changes_one_float3_and_refuses_a_stale_one(self):
        data = config({'bounding_box': {'min': (-1.0, -1.0, -1.0), 'max': (1.0, 1.0, 1.0)}})
        ce.set_vector(data, 'bounding_box/min', [-1, -1, -1], [-0.5, -0.25, -0.125])
        self.assertTrue(ce.same(value(data, 'bounding_box/min'), [-0.5, -0.25, -0.125]))
        self.assertTrue(ce.same(value(data, 'bounding_box/max'), [1.0, 1.0, 1.0]))
        before = bytes(data)
        with self.assertRaises(ValueError):
            ce.set_vector(data, 'bounding_box/max', [2, 1, 1], [0, 0, 0])
        self.assertEqual(data, before)

    def test_vertex_box_unturns_a_turned_box_and_refuses_another(self):
        # a gun's barrel along +z in its vertices, its stored box turned behind the grip
        points = [(-0.02, -0.03, -0.04), (0.04, 0.09, 0.59)]
        mesh = struct.pack('<III', 3, 4 + 36 * len(points), len(points)) + b''.join(
            struct.pack('<3f', *p) + bytes(24) for p in points)
        data = config({'bounding_box': {'min': (-0.04, -0.03, -0.59), 'max': (0.02, 0.09, 0.04)}})
        ce.vertex_box(data, mesh)
        self.assertTrue(ce.same(value(data, 'bounding_box/min'), [-0.02, -0.03, -0.04]))
        self.assertTrue(ce.same(value(data, 'bounding_box/max'), [0.04, 0.09, 0.59]))
        with self.assertRaises(ValueError):
            ce.vertex_box(data, mesh)

    def test_set_vector_preserves_native_float2_and_float4(self):
        for original, target in [((1.0, 2.0), [3.0, 4.0]),
                                 ((0.25, 0.25, 0.25, 1.0), [1.0, 1.0, 1.0, 1.0])]:
            with self.subTest(dimensions=len(original)):
                data = config({'vector': original, 'neighbor': 'unchanged'})
                before_type = ce.rec(data, ce.find(data, 'vector'))[3]
                ce.set_vector(data, 'vector', list(original), target)
                at, _, _, kind, _ = ce.rec(data, ce.find(data, 'vector'))
                self.assertEqual(kind, before_type)
                self.assertEqual(struct.unpack_from('<%df' % len(target), data, at), tuple(target))
                self.assertEqual(value(data, 'neighbor'), 'unchanged')
                before = bytes(data)
                with self.assertRaises(ValueError):
                    ce.set_vector(data, 'vector', list(original), target)
                self.assertEqual(data, before)
                for frm, to in [(target[:-1], target), (target, target[:-1])]:
                    with self.assertRaises(TypeError):
                        ce.set_vector(data, 'vector', frm, to)
                    self.assertEqual(data, before)

    def test_nested_copy_does_not_change_the_model(self):
        data = fixture()
        ce.add_entry(data, 'objects', {'full_name': 'first'}, {'full_name': 'first'},
                     {'full_name': 'copy', 'spawned_item/position': [0, 1, 2],
                      'geometries[0]/name': 'copy-geometry'})
        self.assertEqual(value(data, 'objects[0]/spawned_item/position'), [4, 5, 6])
        self.assertEqual(value(data, 'objects[0]/geometries[0]/name'), 'original')
        self.assertEqual(value(data, 'objects[1]/spawned_item/position'), [0, 1, 2])
        self.assertEqual(value(data, 'objects[1]/geometries[0]/name'), 'copy-geometry')
        self.assertEqual(value(data, 'objects[2]/full_name'), 'second')
        ce.walk(data)  # Names, CRC ordering and every reachable value still parse.

    def test_copied_spawn_zones_survive_native_in_place_relocation(self):
        # FFA clones a point without editing these mandatory nested zones. The
        # native loader revisits shared records and adds its base address again.
        data = config({'points': [{'id': 0,
            'ally_zones': {'collision_geometries': {}},
            'enemy_zones': {'collision_geometries': [
                {'name': 'zone', 'position': (1.0, 2.0, 3.0)}]}}]})
        for index in range(1, 4):
            ce.add_entry(data, 'points', {'id': index - 1}, {'id': 0}, {'id': index})
        original = bytes(data)
        offsets = ce.value_offsets(original)
        self.assertEqual(len(offsets), len(set(offsets)), 'each record must have one owner')
        base = 0x31000000

        def relocate(offset):
            # Native 0xF6D00: adjust the name, then data for types > 2,
            # recursively visiting named/indexed table records, without a cache.
            d, name, _, kind, count = ce.rec(data, offset)
            if name:
                struct.pack_into('<I', data, offset + 8, (name + base) & 0xffffffff)
            if kind > 2:
                struct.pack_into('<I', data, offset, (d + base) & 0xffffffff)
                if kind <= 4:
                    for i in range(count):
                        relocate(d + i * 24)

        relocate(0)
        for offset in offsets:
            d, name, crc, kind, count = ce.rec(original, offset)
            self.assertEqual(ce.rec(data, offset),
                             (d + base if kind > 2 else d,
                              name + base if name else 0, crc, kind, count))
        for i in range(4):
            self.assertEqual(value(original, f'points[{i}]/enemy_zones/collision_geometries[0]/name'),
                             'zone')

    def test_add_value_takes_a_table_of_a_vector_and_a_float(self):
        """A lobby's srp_lobby (lobby-scenes-1): a named table at the root holding a float3 and a float."""
        data = fixture()
        ce.add_value(data, '', 'srp_lobby', {'weapon': [4.25, 1.3, 3], 'weapon_view': -1.5707964})
        rows = {p: (t, v) for p, t, v in ce.walk(data)}
        self.assertEqual(rows['/srp_lobby'], (3, 2))
        self.assertEqual(rows['/srp_lobby/weapon'], (7, struct.pack('<3f', 4.25, 1.3, 3.0)))
        self.assertEqual(ce.rec(data, ce.find(data, 'srp_lobby/weapon'))[4], 12)
        self.assertTrue(ce.same(value(data, 'srp_lobby/weapon_view'), -1.5707964))
        self.assertEqual(value(data, 'objects[1]/full_name'), 'second')
        for bad in ([1.0], [1, 2, 3, 4, 5], [1, True], ['a', 'b']):
            with self.assertRaises(ValueError):
                ce.add_value(fixture(), '', 'v', bad)

    def test_a_copied_value_keeps_its_tables_and_types(self):
        """add_value's copy_of (medkit-painkiller-1): a list of tables, an int, a float, a text."""
        source = config({'data': {'damage_protection': [{'body_part': 'pain', 'hit_coeff': 0.9, 'threshold': 0}],
                                  'activity_time_sec': 10}})
        data = fixture()
        for key in ('damage_protection', 'activity_time_sec'):
            ce.add_value(data, '', key, ce.subtree(source, ce.find(source, 'data/' + key)))
        was = {p[len('/data'):]: (t, v) for p, t, v in ce.walk(source) if p.startswith('/data/')}
        now = {p: (t, v) for p, t, v in ce.walk(data) if p.startswith(('/damage_protection', '/activity_time_sec'))}
        self.assertEqual(now, was)

    def test_add_value_indexed_takes_lists_as_indexed_tables(self):
        """A scope's data/srp_reticle (scope-reticles-1): with "indexed", a list is an indexed table (of
        named tables, of floats), including the colour triples."""
        data = fixture()
        reticle = {'patterns': [{'name': 'dot', 'model': 'weapons/reticles_069/dot'}], 'sizes': [1.0, 0.8, 0.6, 0.4],
                 'colours': [{'name': 'red', 'rgb': [1.0, 0.0, 0.0]}]}
        ce.add_value(data, '', 'srp_reticle', ce.as_table(reticle))
        rows = {p: (t, v) for p, t, v in ce.walk(data)}
        self.assertEqual(rows['/srp_reticle/sizes'][0], ce.T_INDEXED)
        self.assertEqual(ce.rec(data, ce.find(data, 'srp_reticle/sizes'))[4], 4)
        self.assertTrue(ce.same(value(data, 'srp_reticle/sizes[1]'), 0.8))
        self.assertEqual(value(data, 'srp_reticle/patterns[0]/model'), 'weapons/reticles_069/dot')
        self.assertEqual(rows['/srp_reticle/colours[0]/rgb'][0], ce.T_INDEXED)
        self.assertEqual(value(data, 'srp_reticle/colours[0]/rgb[0]'), 1.0)

    def test_modifier_retarget_by_its_path(self):
        """A modification's modifiers differ only in their `path`: `where` takes a path in the entry."""
        def modifier(key):
            return {'path': ['recoil', key], 'value': -0.02, 'type': 2}
        data = config({'modifications': [{'id': 2080, 'modifiers': [modifier('a'), modifier('b'), modifier('c')]}]})
        ce.set_entry(data, 'modifications', {'id': 2080}, {'modifiers[0]/path[1]': 'a'},
                     {'modifiers[0]/path[1]': 'max_top_recoil'})
        with self.assertRaises(ValueError):  # every modifier has this value and type
            ce.remove_entry(bytearray(data), 'modifications[0]/modifiers', {'type': 2})
        ce.remove_entry(data, 'modifications[0]/modifiers', {'path[1]': 'b'})
        with self.assertRaises(ValueError):  # gone: a second removal is refused
            ce.remove_entry(data, 'modifications[0]/modifiers', {'path[1]': 'b'})
        self.assertEqual([value(data, 'modifications[0]/modifiers[%d]/path[1]' % i) for i in range(2)],
                         ['max_top_recoil', 'c'])
        self.assertTrue(ce.same(value(data, 'modifications[0]/modifiers[1]/value'), -0.02))
        ce.walk(data)

    def test_append_item_to_a_root_list_of_numbers(self):
        """An item's default_modifications gains a value; a value it holds already is refused."""
        data = config({'default_modifications': [1030, 1050], 'other': 7})
        ce.append_item(data, 'default_modifications', 1103)
        self.assertEqual(ce.items_of(data, 'default_modifications'), [1030, 1050, 1103])
        with self.assertRaises(ValueError):
            ce.append_item(data, 'default_modifications', 1050)
        with self.assertRaises(ValueError):
            ce.append_item(data, 'default_modifications', 'text')
        self.assertEqual(value(data, 'other'), 7)
        ce.walk(data)

    def test_cli_checks_set_and_append_item_of_a_root_list(self):
        """The whole tool on a suit-like config: a default replaced by `set`, two appended; the check
        afterwards expects exactly those changes."""
        edits = {'set': [{'file': 'suit', 'path': 'default_modifications[1]', 'from': 1112, 'to': 1113}],
                 'append_item': [{'file': 'suit', 'path': 'default_modifications', 'value': 1103},
                                 {'file': 'suit', 'path': 'default_modifications', 'value': 1094}]}
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'live').mkdir()
            (root / 'live/suit').write_bytes(bytes(config({'default_modifications': [1030, 1112], 'weight': 3.5})))
            (root / 'edits.json').write_text(json.dumps(edits))
            result = subprocess.run([sys.executable, str(Path(ce.__file__).resolve()),
                                     str(root / 'edits.json'), str(root / 'live'), str(root / 'out')],
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn('0 unexpected differences', result.stdout)
            data = bytearray((root / 'out/suit').read_bytes())
            self.assertEqual(ce.items_of(data, 'default_modifications'), [1030, 1113, 1103, 1094])

    def test_cli_removes_keys_and_refuses_one_no_file_has(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'live/ammo').mkdir(parents=True)
            (root / 'live/ammo/a').write_bytes(bytes(config(
                {'parameters': {'arp': 1.2, 'damage': 1.1, 'weight': 0.3, 'item_level': 4}, 'data': {'k_arp': 1.2}})))
            (root / 'live/ammo/b').write_bytes(bytes(config({'parameters': {'weight': 0.2}})))

            def run(keys, out):
                (root / 'edits.json').write_text(json.dumps({'remove_key': [{'files': 'ammo/*', 'keys': keys}]}))
                return subprocess.run([sys.executable, str(Path(ce.__file__).resolve()),
                                       str(root / 'edits.json'), str(root / 'live'), str(root / out)],
                                      capture_output=True, text=True)
            result = run(['parameters/arp', 'parameters/damage'], 'out')
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn('1 files edited, 0 unexpected differences', result.stdout)
            data = bytearray((root / 'out/ammo/a').read_bytes())
            self.assertEqual({p for p, _, _ in ce.walk(data)},
                             {'', '/data', '/data/k_arp', '/parameters', '/parameters/weight', '/parameters/item_level'})
            self.assertEqual(value(data, 'parameters/item_level'), 4)
            self.assertNotEqual(run(['parameters/buckshot'], 'out2').returncode, 0)

    def test_cli_replaces_a_key_removed_and_added_again(self):
        # A table a pack carried from another file (the lamps' srp_lamps), made anew.
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'live').mkdir()
            (root / 'live/p').write_bytes(bytes(config({'t': {'a': 1, 'b': 2.0}, 'keep': 3})))
            (root / 'edits.json').write_text(json.dumps({
                'remove_key': [{'files': 'p', 'keys': ['t']}],
                'add_value': [{'files': ['p'], 'table': '', 'key': 't', 'value': {'a': 5, 'c': 'x'}}]}))
            result = subprocess.run([sys.executable, str(Path(ce.__file__).resolve()),
                                     str(root / 'edits.json'), str(root / 'live'), str(root / 'out')],
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn('0 unexpected differences', result.stdout)
            data = bytearray((root / 'out/p').read_bytes())
            self.assertEqual((value(data, 't/a'), value(data, 'keep')), (5, 3))
            self.assertEqual({q for q, _, _ in ce.walk(data)}, {'', '/t', '/t/a', '/t/c', '/keep'})

    def test_cli_promotes_rolled_defaults_of_equipment_only(self):
        """Built-in bonuses of a kind that rolls are raised to its second-strongest row, on equipment
        only; a stronger one and a kind that never rolls stay; the check afterwards expects exactly
        that."""
        def mask(kind):
            return '0' * kind + '1' + '0' * (40 - kind)
        def row(mid, kind, weight, path):
            return {'id': mid, 'type_mask': mask(kind), 'drop_weight': weight,
                    'modifiers': [{'path': path, 'value': 0.01, 'type': 2}]}
        speed = [row(1110 + i, 23, w, ['parameters', 'movement_speed_modifier'])
                 for i, w in enumerate([10.0, 8.0, 6.4, 5.12, 4.096])]
        slot = [row(1030, 15, 0.0, ['parameters', 'pocket_slots_modifier'])]
        live = {
            'gameplay/items/modifications/modifications.options': config({'modifications': speed + slot}),
            'gameplay/db_static_dictionaries': config({'items_dict': [
                {'cfg_name': 'gameplay/items/armour/torso/suit.options', 'item_category': 3},
                {'cfg_name': 'gameplay/items/armour/legs/fast.options', 'item_category': 5},
                {'cfg_name': 'gameplay/items/weapons/gun.options', 'item_category': 8}]}),
            'gameplay/items/armour/torso/suit.options': config({'default_modifications': [1030, 1110]}),
            'gameplay/items/armour/legs/fast.options': config({'default_modifications': [1114]}),
            'gameplay/items/weapons/gun.options': config({'default_modifications': [1112]}),
        }
        edits = {'promote_rolled_defaults': [{'categories': [1, 2, 3, 4, 5, 6, 7], 'from_top': 2}]}
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for path, data in live.items():
                (root / 'live' / path).parent.mkdir(parents=True, exist_ok=True)
                (root / 'live' / path).write_bytes(bytes(data))
            (root / 'edits.json').write_text(json.dumps(edits))
            result = subprocess.run([sys.executable, str(Path(ce.__file__).resolve()),
                                     str(root / 'edits.json'), str(root / 'live'), str(root / 'out')],
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn('0 unexpected differences', result.stdout)
            suit = bytearray((root / 'out/gameplay/items/armour/torso/suit.options').read_bytes())
            # +1 % -> the second strongest (1113); the item slot stays.
            self.assertEqual(ce.items_of(suit, 'default_modifications'), [1030, 1113])
            # It only raises: the top strength (+5 %, 1114) stays.
            fast = bytearray((root / 'out/gameplay/items/armour/legs/fast.options').read_bytes())
            self.assertEqual(ce.items_of(fast, 'default_modifications'), [1114])
            self.assertNotIn('legs/fast.options default_modifications', result.stdout)
            # A weapon is left alone (not written: unchanged).
            self.assertFalse((root / 'out/gameplay/items/weapons/gun.options').exists())

    def test_cli_checks_add_remove_and_entry_index_shifts(self):
        edits = {
            'add_entry': [{'files': 'project', 'list': 'objects',
                           'after': {'full_name': 'first'}, 'like': {'full_name': 'first'},
                           'values': {'full_name': 'copy', 'spawned_item/position': [0, 1, 2]}}],
            'add_item': [{'file': 'project', 'list': 'objects', 'where': {'full_name': 'copy'},
                          'key': 'containers', 'value': 'c'}],
            'remove_item': [{'file': 'project', 'path': 'objects[1]/containers', 'value': 'a'}],
            'remove_entry': [{'file': 'project', 'list': 'objects', 'where': {'full_name': 'first'}}],
        }
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'live').mkdir()
            (root / 'live/project').write_bytes(fixture())
            (root / 'edits.json').write_text(json.dumps(edits))
            result = subprocess.run([sys.executable, str(Path(ce.__file__).resolve()),
                                     str(root / 'edits.json'), str(root / 'live'), str(root / 'out')],
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            data = bytearray((root / 'out/project').read_bytes())
            self.assertEqual(ce.items_of(data, 'objects[0]/containers'), ['b', 'c'])
            self.assertEqual(value(data, 'objects[1]/full_name'), 'second')

    def test_cli_batches_grow_each_array_once_and_preserve_single_edits(self):
        template = dict(files='proj*', list='objects', at_end=True, like={'full_name': 'first'},
                        only_if='objects[0]/geometries', expected_files=1)
        copies = [{'full_name': 'third', 'spawned_item/count': 7},
                  {'full_name': '{objects[2]/spawned_item/count}', 'geometries[0]/name': 'new'}]
        # A later insertion and removal must shift every reported copy.
        between = dict(files='project', list='objects', after={'full_name': 'first'},
                       like={'full_name': 'second'}, values={'full_name': 'between'})
        append = dict(files=['project'], list='objects', unique_key='full_name', vectors=True)
        objects = [{'full_name': 'light', 'position': [1., 2., 3.]},
                   {'full_name': 'spark', 'containers': []}]
        remove = dict(file='project', list='objects', where={'full_name': 'first'})
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'live').mkdir()
            (root / 'live/project').write_bytes(fixture())
            (root / 'live/project_skip').write_bytes(config({'objects': [{'full_name': 'first'}]}))

            def run(out, clones, additions):
                edits = dict(add_entry=clones + [between], append_entry=additions, remove_entry=[remove])
                (root / 'edits.json').write_text(json.dumps(edits))
                result = subprocess.run([sys.executable, ce.__file__, str(root / 'edits.json'),
                                         str(root / 'live'), str(root / out)], capture_output=True, text=True)
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn('1 files edited, 0 unexpected differences', result.stdout)
                for i, name in enumerate(('third', '7', 'light', 'spark'), 2):
                    self.assertIn(f"project /objects[{i}]/full_name: None -> b'{name}'", result.stdout)
                return (root / out / 'project').read_bytes()

            singles = run('single', [dict(template, values=row) for row in copies],
                          [dict(append, value=row) for row in objects])
            # The pre-batch writer's bytes, including both unreferenced arrays.
            self.assertEqual(hashlib.sha256(singles).hexdigest(),
                             'b742743a6d77a8ac2d1cfb5ac169c096f624c95ceed5709371d6210760cde193')
            batch = run('batch', [dict(template, copies=copies)],
                        [dict(append, values=objects, expected_counts=[5])])
            self.assertEqual(ce.walk(batch), ce.walk(singles))
            self.assertEqual(len(singles) - len(batch), (3 + 6) * ce.REC.size)
            offsets = ce.value_offsets(batch)
            self.assertEqual(len(set(offsets)), len(offsets))

    def test_batches_refuse_malformed_actions_and_late_errors(self):
        for one, many in (('values', 'copies'), ('value', 'values')):
            for fields in ({}, {one: {}, many: [{}]}, {many: []}, {many: {}}, {many: [{}, 1]}):
                with self.assertRaises(ValueError):
                    ce.entry_rows(dict(fields, list='objects'), one, many)
        for last in ({'unknown': 1}, {'spawned_item/count': 1.5}, {'position': [0, 1]}):
            data = fixture()
            with self.assertRaises((AssertionError, ValueError)):
                ce.add_entries(data, 'objects', None, {'full_name': 'first'}, [{'full_name': 'new'}, last])
            self.assertEqual(data, fixture())
        with self.assertRaises(ValueError):
            ce.add_entries(fixture(), 'objects', {'full_name': 'first'}, {'full_name': 'first'}, [{}, {}])
        for last in ({}, {'full_name': 'new'}, {'full_name': 'first'}):
            data = fixture()
            with self.assertRaises(ValueError):
                ce.append_entries(data, 'objects', 2, 'full_name', [{'full_name': 'new'}, last])
            self.assertEqual(data, fixture())
        with self.assertRaisesRegex(ValueError, 'duplicate position'):
            ce.append_entries(fixture(), 'objects', None, 'position',
                              [{'position': [0., 1., 2.]}, {'position': [0., 1.0004, 2.]}], vectors=True)

    def test_append_checks_both_keys_at_packed_precision(self):
        for a, b in ((65536.001, 65536.003), ([1., 65536.001], [1., 65536.003]), (-1, 0xffffffff)):
            data = fixture()
            with self.assertRaisesRegex(ValueError, 'duplicate large'):
                ce.append_entries(data, 'objects', 2, 'large', [{'large': a}, {'large': b}], vectors=True)
            self.assertEqual(data, fixture())
            ce.append_entry(data, 'objects', 2, 'large', {'large': a}, vectors=True)
            before = bytes(data)
            with self.assertRaisesRegex(ValueError, 'duplicate large'):
                ce.append_entry(data, 'objects', 3, 'large', {'large': b}, vectors=True)
            self.assertEqual(data, before)

    def test_cli_sorts_a_list_by_its_key(self):
        """The items dictionary in ascending ids, ties in their order; the read-back follows each entry."""
        rows = [{'dict_id': 7, 'name': 'c', 'ids': [1]}, {'dict_id': 2, 'name': 'a'},
                {'dict_id': 7, 'name': 'd'}, {'dict_id': 5, 'name': 'b'}]
        edits = {'sort_entries': [{'file': 'dictionary', 'list': 'items_dict', 'key': 'dict_id'}]}
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'live').mkdir()
            (root / 'live/dictionary').write_bytes(config({'items_dict': rows}))
            (root / 'edits.json').write_text(json.dumps(edits))
            result = subprocess.run([sys.executable, str(Path(ce.__file__).resolve()),
                                     str(root / 'edits.json'), str(root / 'live'), str(root / 'out')],
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            data = bytearray((root / 'out/dictionary').read_bytes())
            self.assertEqual([value(data, 'items_dict[%d]/name' % i) for i in range(4)], ['a', 'b', 'c', 'd'])
            self.assertEqual(ce.items_of(data, 'items_dict[2]/ids'), [1])
        with self.assertRaises(ValueError):    # an entry without the key
            ce.sort_entries(config({'items_dict': [{'dict_id': 1}, {'name': 'x'}]}), 'items_dict', 'dict_id')

    def test_cli_add_entry_refuses_another_number_of_files_than_expected(self):
        """An entry a file must take (a project's object): a missing anchor is refused, not passed over."""
        def run(after, expected):
            edits = {'add_entry': [{'files': 'project', 'list': 'objects', 'after': {'full_name': after},
                                    'like': {'full_name': 'first'}, 'values': {'full_name': 'copy'},
                                    **expected}]}
            with tempfile.TemporaryDirectory() as folder:
                root = Path(folder)
                (root / 'live').mkdir()
                (root / 'live/project').write_bytes(fixture())
                (root / 'edits.json').write_text(json.dumps(edits))
                result = subprocess.run([sys.executable, str(Path(ce.__file__).resolve()),
                                         str(root / 'edits.json'), str(root / 'live'), str(root / 'out')],
                                        capture_output=True, text=True)
                return result, (root / 'out/project').exists()
        result, written = run('first', {'expected_files': 1})
        self.assertEqual((result.returncode, written), (0, True), result.stdout + result.stderr)
        result, written = run('gone', {'expected_files': 1})
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('0 files took it, not 1', result.stderr)
        self.assertFalse(written)
        # Without it, as before: the file is left alone.
        result, written = run('gone', {})
        self.assertEqual((result.returncode, written), (0, False), result.stdout + result.stderr)

    def test_cli_set_entry_remakes_an_indexed_table(self):
        """A skill from 5 ranks to 3 (skill-ranks-1): set_entry gives `modifiers` and the texts a
        shorter list, whose items may change type (here a text to an int), and the read-back takes
        it; the entry beside it stays."""
        def skill(sid):
            return {'id': sid, 'levels_amount': 5, 'modifiers': [{'m': 0.02}] * 5,
                    'ui': {'rows': [['+2', ' 0'], ['+2', ' +2'], ['<max> +10', ' 8']]}}
        edits = {'set_entry': [{
            'file': 'tree', 'list': 'skills', 'where': {'id': 1},
            'from': {'levels_amount': 5, 'modifiers[4]/m': 0.02},
            'to': {'levels_amount': 3, 'modifiers': [{'m': 0.04}] * 3,
                   'ui/rows': [['+4', ' 0'], ['<max> +12', 0]]}}]}
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'live').mkdir()
            (root / 'live/tree').write_bytes(config({'skills': [skill(1), skill(2)]}))
            (root / 'edits.json').write_text(json.dumps(edits))
            result = subprocess.run([sys.executable, str(Path(ce.__file__).resolve()),
                                     str(root / 'edits.json'), str(root / 'live'), str(root / 'out')],
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            data = bytearray((root / 'out/tree').read_bytes())
            self.assertEqual(ce.rec(data, ce.find(data, 'skills[0]/modifiers'))[4], 3)
            self.assertTrue(ce.same(value(data, 'skills[0]/modifiers[2]/m'), 0.04))
            self.assertEqual(value(data, 'skills[0]/ui/rows[1][1]'), 0)
            self.assertEqual(ce.rec(data, ce.find(data, 'skills[1]/modifiers'))[4], 5)
        with self.assertRaises(ValueError):  # an indexed table takes a list
            ce.set_entry(config({'skills': [skill(1)]}), 'skills', {'id': 1}, {}, {'modifiers': 3})


def weapon(damage, card_damage, rpm=600, chamber=None):
    """A weapon config with a card of three lines: damage x100, rate of fire, weight."""
    parameters = {'bullet_damage': damage, 'rounds_per_minute': rpm, 'weight': 3.0}
    if chamber is not None:
        parameters['chamber_a_round_time'] = chamber
    return config({'parameters': parameters, 'melee': {'data': {'k_damage': 2}},
                   'ui_desc': {'props_list': [{'prop_id': 1, 'prop_value': card_damage},
                                              {'prop_id': 4, 'prop_value': str(rpm)},
                                              {'prop_id': 15, 'prop_value': '3.0'}]}})


WEAPON = ce.STATS['weapon-stats']


def table(rows, columns=None):
    """weapon-stats.tsv of {weapon: {column: cell}}; other cells empty."""
    columns = columns or list(WEAPON['columns'])
    return '\t'.join(['weapon'] + columns) + '\n' + ''.join(
        '\t'.join([name] + [cells.get(c, '') for c in columns]) + '\n' for name, cells in rows.items())


def row_of(text, name):
    with tempfile.TemporaryDirectory() as folder:
        (Path(folder) / 'weapon-stats.tsv').write_text(text)
        return ce.read_stats(str(Path(folder) / 'weapon-stats.tsv'))[2][name]


def cells_of(damage, rpm=600, k_damage=2):
    return {'damage': damage, 'rpm': str(rpm), 'weight': '3', 'melee': str(k_damage)}


class CollisionMesh(unittest.TestCase):
    def test_remove_faces_drops_the_triangle_and_its_face_entry(self):
        chunk = lambda kind, body: struct.pack('<II', kind, len(body)) + body
        points = [(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)]
        vertices = chunk(0x19, b''.join(struct.pack('<3f', *p) for p in points))
        indices = chunk(0x1a, struct.pack('<6I', 0, 1, 2, 0, 2, 3))
        names = struct.pack('<H', 2) + b'a\0b\0'
        face_data = chunk(0x1b, names) + chunk(0x1c, struct.pack('<2H', 0, 1))
        new_indices, new_faces = ce.remove_faces(vertices, indices, face_data, [[(0, 0, 0), (0, 1, 0), (0, 0, 1)]])
        self.assertEqual(new_indices, chunk(0x1a, struct.pack('<3I', 0, 1, 2)))
        self.assertEqual(new_faces, chunk(0x1b, names) + chunk(0x1c, struct.pack('<H', 0)))
        with self.assertRaises(ValueError):
            ce.remove_faces(vertices, indices, face_data, [[(0, 0, 0), (0, 1, 0), (0, 0, 2)]])


class WeaponTable(unittest.TestCase):
    def run_table(self, text, weapons):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        root = Path(folder.name)
        for name, data in weapons.items():
            path = root / 'live' / ce.stats_config(WEAPON, name)
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(bytes(data))
        # the card properties' places: the medicines' last (137), the regeneration booster's (172, 171)
        path = root / 'live' / 'gameplay' / 'static_game_parameters.options'
        path.write_bytes(bytes(config({'ui_properties': [{'prop_id': p, 'comparable': True}
                                                         for p in (133, 137, 172, 171)]})))
        (root / 'weapon-stats.tsv').write_text(text)
        result = subprocess.run([sys.executable, str(Path(ce.__file__).resolve()), str(root / 'weapon-stats.tsv'),
                                 str(root / 'live'), str(root / 'out')], capture_output=True, text=True)
        return result, root / 'out'

    def out(self, out, name):
        return bytearray((out / ce.stats_config(WEAPON, name)).read_bytes())

    def test_a_row_the_recoil_parse_refuses_is_refused(self):
        # a growth's limit without its growth (recoil::Tuning::parse refuses it; the game would play stock)
        with self.assertRaisesRegex(ValueError, 'wpn_a: top_growth_limit without a top_growth'):
            row_of(table({'wpn_a': {'top_growth_limit': '3'}}), 'wpn_a')
        self.assertEqual(row_of(table({'wpn_a': {'top_growth': '0.1', 'top_growth_limit': '3'}}), 'wpn_a')['top_growth'],
                         '0.1')

    def test_each_cell_is_its_configs_value_and_every_card_follows(self):
        text = table({'wpn_a': cells_of('0.5', k_damage=1.5), 'wpn_b': cells_of('0.45'), 'wpn_c': cells_of('0.3')})
        result, out = self.run_table(text, {'wpn_a': weapon(0.55, '55'), 'wpn_b': weapon(0.45, '40'),
                                            'wpn_c': weapon(0.3, '30')})
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn('0 unexpected differences', result.stdout)
        a = self.out(out, 'wpn_a')
        self.assertTrue(ce.same(value(a, 'parameters/bullet_damage'), 0.5))
        self.assertEqual(ce.rec(a, ce.find(a, 'melee/data/k_damage'))[3], ce.T_FLOAT)
        self.assertEqual(value(a, 'melee/data/k_damage'), 1.5)
        self.assertEqual(ce.rec(a, ce.find(a, 'parameters/rounds_per_minute'))[3], ce.T_INT)
        self.assertEqual(value(a, 'ui_desc/props_list[0]/prop_value'), '50')
        self.assertEqual(value(self.out(out, 'wpn_b'), 'ui_desc/props_list[0]/prop_value'), '45')
        self.assertFalse((out / ce.stats_config(WEAPON, 'wpn_c')).exists())
        for name in ('wpn_a', 'wpn_b'):
            data = self.out(out, name)
            self.assertEqual(ce.card_differences(data, ce.weapon_card), [])
            self.assertEqual(ce.stats_differences(data, 0, WEAPON['columns'], row_of(text, name), name), [])

    def test_a_table_the_configs_cannot_take_is_refused(self):
        good = {'wpn_a': cells_of('0.55')}
        for text, weapons in (
                (table(good, list(WEAPON['columns']) + ['range']), {'wpn_a': weapon(0.55, '55')}),  # unknown
                (table(good, list(WEAPON['columns'])[1:]), {'wpn_a': weapon(0.55, '55')}),          # missing
                (table(good), {'wpn_a': weapon(0.55, '55'), 'wpn_b': weapon(0.4, '40')}),           # no row
                (table({'wpn_a': {**good['wpn_a'], 'melee': ''}}), {'wpn_a': weapon(0.55, '55')}),  # key kept
                (table({'wpn_a': {**good['wpn_a'], 'pierce': '0.3'}}), {'wpn_a': weapon(0.55, '55')})):  # none
            result, out = self.run_table(text, weapons)
            self.assertNotEqual(result.returncode, 0, text)
            self.assertFalse(out.exists())

    def test_the_dump_reads_back_as_its_configs(self):
        weapons = {'wpn_a': weapon(0.55, '55'), 'wpn_b': weapon(0.1 + 0.2, '30')}
        with tempfile.TemporaryDirectory() as folder:
            for name, data in weapons.items():
                path = Path(folder) / ce.stats_config(WEAPON, name)
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(bytes(data))
            text = subprocess.run([sys.executable, str(Path(ce.__file__).resolve()), '--dump-stats', 'weapon-stats',
                                   folder], capture_output=True, text=True, check=True).stdout
        for name, data in weapons.items():
            self.assertEqual(ce.stats_differences(data, 0, WEAPON['columns'], row_of(text, name), name), [])

    def card(self, data):
        return [tuple(value(data, 'ui_desc/props_list[%d]/%s' % (i, k)) for k in ('prop_id', 'prop_value'))
                for i in range(ce.rec(data, ce.find(data, 'ui_desc/props_list'))[4])]

    def test_the_card_is_the_tables_every_line_its_config_makes_in_its_order(self):
        # the M4A1's hip_spread, a key the table adds: its line 152 too
        gun = config({'parameters': {'bullet_damage': 0.5, 'rounds_per_minute': 600, 'weight': 3.0},
                      'melee': {'data': {'k_damage': 2}},
                      'dispersion': {'one_shoot_dispersion_amount': 0.5}, 'recoil': {'max_right_recoil': 1.5},
                      'ui_desc': {'props_list': [{'prop_id': p, 'prop_value': v} for p, v in
                                                 ((1, '50'), (4, '600'), (15, '3.0'), (153, '0.5'), (151, '1.2'))]}})
        # a line out of its place, one of no key (160, chambering) and the tactical ratio of no state-314 reload
        other = config({'parameters': {'bullet_damage': 0.5, 'rounds_per_minute': 600, 'weight': 3.0,
                                       'reload_time': 2.5},
                        'melee': {'data': {'k_damage': 2}},
                        'ui_desc': {'props_list': [{'prop_id': p, 'prop_value': v} for p, v in
                                                   ((1, '50'), (138, '2.5'), (4, '600'), (15, '3.0'), (160, '1'),
                                                    (162, '1.2'))]}})
        rows = {'wpn_a': {**cells_of('0.5'), 'shot_spread': '0.5', 'right_max': '1.5', 'hip_spread': '0.75'},
                'wpn_b': {**cells_of('0.5'), 'reload': '2.5'}}
        result, out = self.run_table(table(rows), {'wpn_a': gun, 'wpn_b': other})
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn('0 unexpected differences', result.stdout)
        a, b = self.out(out, 'wpn_a'), self.out(out, 'wpn_b')
        self.assertEqual(self.card(a), [(1, '50'), (4, '600'), (15, '3.0'), (153, '0.5'), (152, '0.75'), (151, '1.5')])
        self.assertEqual(self.card(b), [(1, '50'), (4, '600'), (15, '3.0'), (138, '2.5')])
        for data in (a, b):
            self.assertEqual(ce.card_differences(data, ce.weapon_card, ce.WEAPON_CARD_ORDER), [])
        self.assertEqual(ce.card_differences(gun, ce.weapon_card, ce.WEAPON_CARD_ORDER),
                         [(151, '1.2', '1.5')])
        gun_now = config({'parameters': {'bullet_damage': 0.5, 'rounds_per_minute': 600, 'weight': 3.0},
                          'dispersion': {'from_the_hip_multiplier': 0.75},
                          'ui_desc': {'props_list': [{'prop_id': p, 'prop_value': v} for p, v in
                                                     ((1, '50'), (4, '600'), (15, '3.0'), (160, '1'))]}})
        self.assertEqual(ce.card_differences(gun_now, ce.weapon_card, ce.WEAPON_CARD_ORDER),
                         [(152, None, '0.75'), (160, '1', None)])
        # the detail properties, each once, after the medicines' and around the regeneration booster's
        params = bytearray((out / 'gameplay' / 'static_game_parameters.options').read_bytes())
        self.assertEqual([value(params, 'ui_properties[%d]/prop_id' % i) for i in range(29)],
                         [133, 137, *range(138, 162), 172, 171, 162])
        self.assertEqual(value(params, 'ui_properties[2]/comparable'), False)

    def test_a_bolt_guns_rate_of_fire_counts_its_chambering(self):
        self.assertEqual(ce.weapon_card(weapon(1.1, '110', rpm=160, chamber=1.8))[4], '27')
        self.assertEqual(ce.weapon_card(weapon(1.2, '120', rpm=200, chamber=1.2))[4], '40')
        self.assertEqual(ce.card_differences(weapon(0.5, '50', rpm=160, chamber=1.8), ce.weapon_card),
                         [(4, '160', '27')])


LEVELS = {'configs': 'projects/*/*/client_project', 'match': {'protect'},
          'columns': {'protect': 'respawn_points[*]/time', 'zone': 'zones[kind=effect]/ms'}}
MODS = {'configs': 'mods.options#modifications[id]', 'match': {'value'},
        'columns': {'value': 'modifiers[0]/value', 'name': 'ui/name'}}
ROOMS = {'configs': 'srp/rooms.options', 'match': {'quick/wait'}}


def read_table(category, text):
    with tempfile.TemporaryDirectory() as folder, unittest.mock.patch.dict(ce.STATS, {'t': category}):
        (Path(folder) / 't.tsv').write_text(text)
        return ce.read_stats(str(Path(folder) / 't.tsv'))[1:]


def level(*times):
    return config({'respawn_points': [{'time': t} for t in times],
                   'zones': [{'kind': 'effect', 'ms': 1000}, {'kind': 'resupply', 'ms': 1000}]})


class OtherTables(unittest.TestCase):
    def test_a_row_is_every_file_of_its_level_and_every_entry_its_path_selects(self):
        files = {'projects/l2/day/client_project': level(6, 2), 'projects/l2/rain/client_project': level(6, 6),
                 'projects/l3/day/client_project': level(5)}
        players = {p: bytearray(b) for p, b in files.items()}
        self.assertEqual({row: [p for p, _ in places] for row, places in ce.stats_targets(LEVELS, files).items()},
                         {'l2': ['projects/l2/day/client_project', 'projects/l2/rain/client_project'],
                          'l3': ['projects/l3/day/client_project']})
        self.assertEqual(ce.stats_cells(files['projects/l2/day/client_project'], 0, LEVELS['columns'], 'l2'),
                         {'protect': '2|6', 'zone': '1000'})
        columns, rows = read_table(LEVELS, 'level\tprotect\tzone\nl2\t6\t2000\nl3\t5\t1000\n')
        written, made, _ = ce.stats_write(LEVELS, columns, rows, files, 't')
        self.assertEqual(written, {'projects/l2/day/client_project': ['/respawn_points[1]/time', '/zones[0]/ms'],
                                   'projects/l2/rain/client_project': ['/zones[0]/ms']})
        self.assertEqual(value(files['projects/l2/day/client_project'], 'zones[1]/ms'), 1000)
        self.assertEqual(ce.stats_problems(LEVELS, columns, rows, ce.stats_targets(LEVELS, files), files, 't'), [])
        self.assertEqual(ce.stats_moved(LEVELS, columns, players, files),
                         ['projects/l2/day/client_project respawn_points[*]/time'])

    def test_rows_of_list_entries_named_by_their_key(self):
        mods = config({'modifications': [{'id': 1030, 'modifiers': [{'value': 0.1}], 'ui': {'name': 'a'}},
                                         {'id': 1031, 'modifiers': [{'value': 0.2}], 'ui': {'name': 'b'}}]})
        files = {'mods.options': mods}
        players = {'mods.options': bytearray(mods)}
        columns, rows = read_table(MODS, 'id\tvalue\tname\n1030\t0.1\ta\n1031\t0.25\tc\n')
        self.assertEqual(ce.stats_write(MODS, columns, rows, files, 't')[0],
                         {'mods.options': ['/modifications[1]/modifiers[0]/value', '/modifications[1]/ui/name']})
        self.assertEqual((value(mods, 'modifications[1]/ui/name'), ce.cell_text(mods, ce.find(mods, 'modifications[1]/modifiers[0]/value'))),
                         ('c', '0.25'))
        self.assertEqual(ce.stats_moved(MODS, columns, players, files), ['mods.options#modifications[id=1031] modifiers[0]/value'])
        columns, rows = read_table(MODS, 'id\tvalue\tname\n1030\t0.1\ta\n')
        self.assertEqual(ce.stats_unmatched(MODS, rows, ce.stats_targets(MODS, files), 't'),
                         ['mods.options#modifications[id=1031]: no row in t'])

    def test_a_key_value_table_writes_its_config_or_makes_it(self):
        old = config({'quick': {'wait': 10.0, 'size': 6}, 'on': 0, 'name': 'x'})
        columns, rows = read_table(ROOMS, 'key\tvalue\nquick/wait\t12\nquick/size\t8\nname\ty\n')
        files = {'srp/rooms.options': old}
        written, made, _ = ce.stats_write(ROOMS, columns, rows, files, 't')
        self.assertEqual((made, ce.rec(old, ce.find(old, 'quick/wait'))[3], value(old, 'quick/wait'), value(old, 'name')),
                         (set(), ce.T_FLOAT, 12.0, 'y'))
        with self.assertRaises(ValueError):
            ce.stats_write(ROOMS, *read_table(ROOMS, 'key\tvalue\nquick/size\tsix\n'), files, 't')
        columns, rows = read_table(ROOMS, 'key\tvalue\nwaits[0]\t10\nwaits[1]\t20\nquick/wait\t0.5\non\ttrue\nname\tx\n')
        files = {}
        written, made, _ = ce.stats_write(ROOMS, columns, rows, files, 't')
        new = files['srp/rooms.options']
        self.assertEqual(made, {'srp/rooms.options'})
        self.assertEqual({q: t for q, t, _ in ce.walk(new)},
                         {'': ce.T_NAMED, '/waits': ce.T_INDEXED, '/waits[0]': ce.T_INT, '/waits[1]': ce.T_INT,
                          '/quick': ce.T_NAMED, '/quick/wait': ce.T_FLOAT, '/on': ce.T_BOOL, '/name': ce.T_STR})
        self.assertEqual(ce.stats_cells(new, 0, columns, ''), rows[''])

    def test_the_gate_sees_a_reordered_list_and_a_dropped_duplicate(self):
        columns = LEVELS['columns']
        for was, now in ((level(2, 6), level(6, 2)), (level(6, 6), level(6))):
            self.assertEqual(ce.stats_moved(LEVELS, columns, {'projects/l2/day/client_project': was},
                                            {'projects/l2/day/client_project': now}),
                             ['projects/l2/day/client_project respawn_points[*]/time'])

    def test_a_new_config_moves_each_of_its_match_values(self):
        columns, rows = read_table(ROOMS, 'key\tvalue\nquick/wait\t5\nname\tx\n')
        files = {}
        ce.stats_write(ROOMS, columns, rows, files, 't')
        self.assertEqual(ce.stats_moved(ROOMS, columns, {}, files), ['srp/rooms.options quick/wait'])

    def test_a_selector_that_selects_nothing_is_refused(self):
        files = {'projects/l2/day/client_project': config({'respawn_points': [],
                                                           'zones': [{'kind': 'resupply', 'ms': 1000}]})}
        columns, rows = read_table(LEVELS, 'level\tprotect\tzone\nl2\t\t\n')
        with self.assertRaisesRegex(ValueError, 'row l2: respawn_points\\[\\*\\]/time matches nothing'):
            ce.stats_write(LEVELS, columns, rows, files, 't')
        self.assertEqual(ce.stats_problems(LEVELS, columns, rows, ce.stats_targets(LEVELS, files), files, 't'),
                         ['projects/l2/day/client_project: row l2: respawn_points[*]/time matches nothing'])

    def test_the_dump_of_a_row_over_several_files_is_its_one_value_or_refused(self):
        with tempfile.TemporaryDirectory() as folder, unittest.mock.patch.dict(ce.STATS, {'t': LEVELS}):
            for weather, times in (('day', (6, 6)), ('rain', (6,))):
                path = Path(folder) / 'projects/l2' / weather / 'client_project'
                path.parent.mkdir(parents=True)
                path.write_bytes(bytes(level(*times)))
            with unittest.mock.patch('sys.stdout', new=io.StringIO()) as out:
                ce.dump_stats('t', folder)
            self.assertEqual(out.getvalue(), 't\tprotect\tzone\nl2\t6\t1000\n')
            (Path(folder) / 'projects/l2/rain/client_project').write_bytes(bytes(level(2)))
            with self.assertRaisesRegex(SystemExit, 'row l2 protect: 2 \\| 6'):
                ce.dump_stats('t', folder)


    def test_a_list_of_files_names_a_row_by_each_and_an_absent_list_is_no_such_key(self):
        category = {'configs': ['w/rgd-5.options', 'd/trap.options'], 'match': set(),
                    'columns': {'radius': 'data/splash_radius', 'damage': 'data/hits[*]/amount'}}
        files = {'w/rgd-5.options': config({'data': {'splash_radius': 10}}),
                 'd/trap.options': config({'data': {'hits': [{'amount': 0.6}, {'amount': 0.6}]}})}
        columns, rows = read_table(category, 'name\tradius\tdamage\nrgd-5\t10\t\ntrap\t\t0.6\n')
        self.assertEqual(ce.stats_problems(category, columns, rows, ce.stats_targets(category, files), files, 't'), [])
        self.assertEqual(ce.stats_label(category, 'gone'), 'gone')

    def test_an_ammo_card_counts_every_pellet(self):
        ammo = config({'data': {'k_damage': 0.2, 'buck_shot': 10, 'k_arp': 0.2, 'muzzle_speed': 250.0,
                                'k_max_damage_distance': 1.1, 'k_min_damage_distance': 1.1,
                                'k_min_damage_amount': 1.0},
                       'parameters': {'clip_size': 15, 'clip_weight': 0.45},
                       'ui_desc': {'props_list': [{'prop_id': 164, 'prop_value': '110'}]}})
        self.assertEqual(ce.ammo_card(ammo), {21: '200', 22: '20', 16: '15', 15: '0.5', 163: '250', 164: '110',
                                              165: '10', 176: '100'})

    def test_an_ammo_card_keeps_both_range_factors(self):
        def card(*ids):
            return ce.ammo_card(config({
                'data': {'k_damage': 1.2, 'buck_shot': 1, 'k_arp': 1.1, 'muzzle_speed': 430,
                         'k_max_damage_distance': 1.4, 'k_min_damage_distance': 1.12,
                         'k_min_damage_amount': 0.714285714},
                'parameters': {'clip_size': 15, 'clip_weight': 0.7},
                'ui_desc': {'props_list': [{'prop_id': n, 'prop_value': '0'} for n in (*ids, 176)]}}))

        slug = card(204, 205)
        self.assertNotIn(164, slug)
        self.assertEqual((slug[204], slug[205], slug[176]), ('140', '112', '71.4286'))
        for ids in [(), (164,), (204,), (205,), (164, 204, 205)]:
            with self.subTest(ids=ids), self.assertRaisesRegex(ValueError, '204 and 205'):
                card(*ids)

    def test_an_ammo_card_shows_the_rounds_own_bonuses(self):
        lines = [{'prop_id': 191, 'prop_value': '0'}, {'prop_id': 192, 'prop_value': '0'}]
        ammo = config({'data': {'k_damage': 1.0, 'buck_shot': 1, 'k_arp': 1.0, 'muzzle_speed': 480.0,
                                'k_max_damage_distance': 1.0, 'k_min_damage_distance': 1.0, 'k_min_damage_amount': 1.0,
                                'srp_wall_pierce': 0.4, 'srp_chamber_time_k': 0.75},
                       'parameters': {'clip_size': 10, 'clip_weight': 0.3}, 'ui_desc': {'props_list': lines}})
        card = ce.ammo_card(ammo)
        self.assertEqual((card[192], card[191]), ('0.4', '0.333333'))
        without = config({'data': {'k_damage': 1.0, 'buck_shot': 1, 'k_arp': 1.0, 'muzzle_speed': 480.0,
                                   'k_max_damage_distance': 1.0, 'k_min_damage_distance': 1.0, 'k_min_damage_amount': 1.0,
                                   'srp_wall_pierce': 0.4},
                          'parameters': {'clip_size': 10, 'clip_weight': 0.3}})
        with self.assertRaisesRegex(ValueError, 'card line 192'):
            ce.ammo_card(without)

    def test_a_throwable_card_shows_the_damage_on_one_body(self):
        grenade = config({'data': {'splash_max_damage': 1.3, 'splash_radius': 10, 'splash_affected_bodies': [6, 0, 1],
                                   'splash_pierce': 0.15, 'stopping_power': 0.1, 'stamina_damage': 10,
                                   'ttl_ms': 4000, 'throw_power': 17},
                          'parameters': {'weight': 0.35}})
        trap = config({'data': {'damage_parameters': [{'amount': 0.6, 'armor_piercing': 1},
                                                      {'amount': 0.6, 'armor_piercing': 1}], 'defuse_time': 5},
                       'parameters': {'weight': 0.8}})
        self.assertEqual(ce.throwable_card(grenade), {1: '130', 3: '15', 132: '10', 167: '10', 23: '10', 168: '4',
                                                      169: '17', 15: '0.4'})
        self.assertEqual(ce.throwable_card(trap), {1: '60', 3: '100', 170: '5', 15: '0.8'})

    def test_only_an_add_column_adds_a_key_the_config_lacks(self):
        category = {'configs': 'a/*.options', 'match': set(), 'add': {'aim'},
                    'columns': {'aim': 'data/active/aim_time_mod', 'speed': 'data/active/speed_mod'}}
        columns, rows = read_table(category, 'name\taim\tspeed\nspring\t-0.1\t\n')
        files = {'a/spring.options': config({'data': {'active': {'duration': 10}}})}
        self.assertEqual(ce.stats_write(category, columns, rows, files, 't')[0], {'a/spring.options': ['/data/active/aim_time_mod']})
        b = files['a/spring.options']
        self.assertEqual((ce.rec(b, ce.find(b, 'data/active/aim_time_mod'))[3], ce.cell_text(b, ce.find(b, 'data/active/aim_time_mod'))),
                         (ce.T_FLOAT, '-0.1'))
        columns, rows = read_table(category, 'name\taim\tspeed\nspring\t-0.1\t0.1\n')
        with self.assertRaisesRegex(ValueError, 'no such key'):
            ce.stats_write(category, columns, rows, files, 't')

    def test_a_key_value_dump_is_the_configs_numbers_and_a_prefix_gates_every_key_under_it(self):
        player = {'configs': 'player.options', 'match': {'player/fall'}}
        with tempfile.TemporaryDirectory() as folder, unittest.mock.patch.dict(ce.STATS, {'t': player}):
            (Path(folder) / 'player.options').write_bytes(bytes(config(
                {'player': {'fall': {'fatal': 1.5, 'height': 5}, 'hands': 'empty', 'bags': 3}})))
            with unittest.mock.patch('sys.stdout', new=io.StringIO()) as out:
                ce.dump_stats('t', folder)
        self.assertEqual(out.getvalue(), 'key\tvalue\nplayer/bags\t3\nplayer/fall/fatal\t1.5\nplayer/fall/height\t5\n')
        columns, rows = read_table(player, out.getvalue().replace('1.5', '1'))
        was = config({'player': {'fall': {'fatal': 1.5, 'height': 5}, 'bags': 3}})
        files = {'player.options': bytearray(was)}
        ce.stats_write(player, columns, rows, files, 't')
        self.assertEqual(ce.stats_moved(player, columns, {'player.options': was}, files),
                         ['player.options player/fall/fatal'])
        columns, rows = read_table(player, 'key\tvalue\nplayer/fall/new\t1\n')
        with self.assertRaisesRegex(ValueError, 'no such key'):
            ce.stats_write(player, columns, rows, files, 't')


    def test_a_modifications_kind_rewrites_its_modifiers_and_takes_the_rest_out(self):
        mods = config({'modifications': [
            {'id': 2070, 'modifiers': [{'path': ['parameters', 'aim_time_modifier'], 'type': 1, 'value': -0.02}]},
            {'id': 2010, 'modifiers': [{'path': ['parameters', 'a'], 'type': 2, 'value': 0.1},
                                       {'path': ['parameters', 'max_damage_distance'], 'type': 2, 'value': 0.1},
                                       {'path': ['parameters', 'b'], 'type': 2, 'value': 0.1}]}]})
        files = {'mods.options': mods}
        category = ce.STATS['modifications']
        self.assertEqual([ce.modifier_kind(mods, m) for _, m in ce.resolve(mods, 'modifications[*]/modifiers')],
                         ['parameters/aim_time_modifier', '(3 keys of no kind)'])
        columns, rows = read_table(category, 'id\tkind\tvalue\top\tdrop_weight\tstacks\n2070\tparameters/aim_time\t-0.02\t2\t\t\n'
                                             '2010\tdamage_distance\t0.1\t2\t\t\n')
        category = {**category, 'configs': 'mods.options#modifications[id]'}
        written, _, gone = ce.stats_write(category, columns, rows, files, 't')
        self.assertEqual(gone, {'mods.options': {'/modifications[0]/modifiers', '/modifications[1]/modifiers'}})
        self.assertEqual(ce.modifier_paths(mods, ce.find(mods, 'modifications[1]/modifiers')),
                         ['parameters/min_damage_distance', 'parameters/max_damage_distance'])
        self.assertEqual((value(mods, 'modifications[0]/modifiers[0]/path[1]'), value(mods, 'modifications[0]/modifiers[0]/type')),
                         ('aim_time', 2))
        with self.assertRaisesRegex(ValueError, 'more keys'):
            ce.set_modifier_kind(mods, ce.find(mods, 'modifications[0]/modifiers'), 'recoil')

    def test_a_row_of_several_files_writes_a_key_into_those_that_have_it(self):
        files = {'projects/l2/day_2/client_project': level(6),
                 'projects/l2/day_4/client_project': config({'respawn_points': [{'time': 2}], 'zones': []})}
        columns, rows = read_table(LEVELS, 'level\tprotect\tzone\nl2\t6\t2000\n')
        written, _, _ = ce.stats_write(LEVELS, columns, rows, files, 't')
        self.assertEqual(written, {'projects/l2/day_2/client_project': ['/zones[0]/ms'],
                                   'projects/l2/day_4/client_project': ['/respawn_points[0]/time']})
        self.assertEqual(ce.stats_problems(LEVELS, columns, rows, ce.stats_targets(LEVELS, files), files, 't'), [])
        files = {'projects/l2/day_4/client_project': config({'respawn_points': [{'time': 6}], 'zones': []})}
        self.assertEqual(ce.stats_problems(LEVELS, columns, rows, ce.stats_targets(LEVELS, files), files, 't'),
                         ['projects/l2/day_4/client_project: zone (zones[kind=effect]/ms) is absent, its row says 2000'])


    def test_an_armour_row_writes_its_hit_params_by_the_rule_and_its_bonuses_by_kind(self):
        part = lambda phys, ano: {'hit_types': {'ranged': {'armor': phys}, 'slash': {'armor': phys},
                                                'fire': {'armor': ano}}}
        torso = config({'hit_params': {'front': part(0.5, 0.2), 'back': part(0.4, 0.2), 'left_forearm': part(0.3, 0.2)},
                        'parameters': {'weight': 3.5}, 'default_modifications': [1030, 1240, 1112]})
        category = {'configs': 'a/(*/*).options', 'match': set(),
                    'columns': {'armor': ce.armour_values('armor'), 'back': ce.armour_values('back'),
                                'arms': ce.armour_values('arms'), 'ano': ce.armour_values('ano'),
                                'movement': ce.default_modification(111), 'experience': ce.default_modification(124),
                                'regen': ce.default_modification(109)}}
        files = {'a/torso/t.options': torso}
        columns, rows = read_table(category, 'armor\tarmor\tback\tarms\tano\tmovement\texperience\tregen\n'
                                             'torso/t\t0.55\t0.4\t0.3\t0.25\t1113\t\t1094\n')
        written, _, gone = ce.stats_write(category, columns, rows, files, 't')
        # in the columns' order; 1030 (pockets) has no column here, so it goes after them
        self.assertEqual(ce.items_of(torso, 'default_modifications'), [1113, 1094, 1030])
        self.assertEqual(gone, {'a/torso/t.options': {'/default_modifications'}})
        self.assertEqual((value(torso, 'hit_params/front/hit_types/slash/armor'), value(torso, 'hit_params/back/hit_types/ranged/armor')),
                         (value(torso, 'hit_params/front/hit_types/ranged/armor'), value(torso, 'hit_params/back/hit_types/slash/armor')))
        self.assertEqual(ce.stats_cells(torso, 0, columns, 'torso/t'),
                         {'armor': '0.55', 'back': '0.4', 'arms': '0.3', 'ano': '0.25', 'movement': '1113',
                          'experience': '', 'regen': '1094'})
        self.assertEqual({p: t for p, t in ce.armour_card(torso).items() if p != 15}, {194: '55', 195: '40', 196: '30', 8: '25'})

    def test_an_armour_card_shows_its_zones_where_they_differ(self):
        def torso(arms, lines):
            boxes = {'front': 0.6, 'back': 0.6, 'left_forearm': arms, 'right_forearm': arms}
            return config({'hit_params': {b: {'hit_types': {'ranged': {'armor': v}}} for b, v in boxes.items()},
                           'parameters': {'weight': 6.5},
                           'ui_desc': {'props_list': [{'prop_id': p, 'prop_value': '0'} for p in lines]}})
        self.assertEqual(ce.armour_card(torso(0.5, [194, 195, 196, 15])),
                         {194: '60', 195: '60', 196: '50', 15: '6.5'})
        self.assertEqual(ce.armour_card(torso(0.6, [6, 15])), {6: '60', 15: '6.5'})
        for arms, lines in ((0.5, [6, 15]), (0.6, [194, 195, 196, 15]), (0.5, [194, 196, 15])):
            with self.assertRaises(ValueError):
                ce.armour_card(torso(arms, lines))


    def test_vest_card_edits_cover_exactly_the_vests_with_distinct_zones(self):
        folder = Path(__file__).parent
        _, _, rows = ce.read_stats(str(folder / 'armor.tsv'))
        edits = json.loads((folder / 'armour-zones-1.json').read_text())
        vests = {f'gameplay/items/armour/{name}.options': row for name, row in rows.items()
                 if name.startswith('torso/') and len({row['armor'], row['back'], row['arms']}) > 1}
        # Whisper ships its own zoned card. The released edit converts only the older vests.
        whisper = vests.pop('gameplay/items/armour/torso/fr06_field.options')
        self.assertEqual([whisper[k] for k in ('armor', 'back', 'arms')], ['0.84', '0.77', '0.72'])
        self.assertCountEqual([e['file'] for e in edits['set_entry']], vests.keys())
        self.assertCountEqual([e['files'] for e in edits['add_entry']
                               if e['files'].startswith('gameplay/items/armour/torso/')],
                              list(vests) * 2)
        for edit in edits['set_entry']:
            path = edit['file']
            with self.subTest(path=path):
                row = vests[path]
                zones = {'front': row['armor'], 'back': row['back'],
                         'left_forearm': row['arms'], 'right_forearm': row['arms']}
                vest = config({'hit_params': {k: {'hit_types': {'ranged': {'armor': float(v)}}}
                                              for k, v in zones.items()},
                               'parameters': {'weight': float(row['weight'])},
                               'ui_desc': {'props_list': [{'prop_id': 6, 'prop_value': '0'}]}})
                ce.set_entry(vest, edit['list'], edit['where'], edit['from'], edit['to'])
                for add in edits['add_entry']:
                    if add['files'] == path:
                        ce.add_entry(vest, add['list'], add['after'], add['like'], add['values'])
                card = ce.armour_card(vest)
                self.assertEqual([card[p] for p in (194, 195, 196)],
                                 [str(round(100 * float(row[k]))) for k in ('armor', 'back', 'arms')])

    def test_an_armour_rows_built_ins_are_kept_in_the_columns_order(self):
        """The card lists them as the config does: ammo bags first, as every piece has them."""
        category = ce.STATS['armor']
        columns = {c: k for c, k in category['columns'].items() if c in ('pockets', 'ammo_bags', 'movement', 'weight')}
        category = dict(category, columns=columns, configs='a/(*/*).options')
        files = {'a/torso/t.options': config({'parameters': {'weight': 3.0},
                                               'default_modifications': [1113, 1030, 1220, 1051]})}
        columns, rows = read_table(category, 'armor\tweight\tpockets\tammo_bags\tmovement\n'
                                             'torso/t\t3\t1030\t1051\t1113\n')
        targets = ce.stats_targets(category, files)
        self.assertEqual(len(ce.stats_problems(category, columns, rows, targets, files, 't')), 1)
        written, _, _ = ce.stats_write(category, columns, rows, files, 't')
        self.assertEqual(ce.items_of(files['a/torso/t.options'], 'default_modifications'), [1051, 1030, 1113, 1220])
        self.assertEqual(ce.stats_problems(category, columns, rows, targets, files, 't'), [])

    def test_an_add_bonus_column_makes_the_built_in_list_a_config_lacks(self):
        category = {'configs': 'a/*.options', 'match': set(), 'add': {'aim', 'reload'},
                    'columns': {'aim': ce.default_modification(207), 'reload': ce.default_modification(204),
                                'chamber': ce.default_modification(205)}}
        files = {'a/gun.options': config({'parameters': {'weight': 7}})}
        columns, rows = read_table(category, 'name\taim\treload\tchamber\ngun\t2074\t2044\t\n')
        written, _, _ = ce.stats_write(category, columns, rows, files, 't')
        gun = files['a/gun.options']
        self.assertEqual(ce.items_of(gun, 'default_modifications'), [2074, 2044])
        self.assertEqual(written['a/gun.options'][:2], ['/default_modifications', '/default_modifications[0]'])
        files = {'a/gun.options': config({'parameters': {'weight': 7}})}
        columns, rows = read_table(category, 'name\taim\treload\tchamber\ngun\t\t\t2054\n')
        with self.assertRaisesRegex(ValueError, 'does not read back'):
            ce.stats_write(category, columns, rows, files, 't')

    def test_a_weight_bonus_cell_replaces_a_guns_aim_built_in(self):
        """docs/notes/vssk-built-ins.md: the Vychlop's 2074 (aim, decade 207) cleared, 2064 (weight, 206) set."""
        weapons = ce.STATS['weapon-stats']
        self.assertEqual(weapons['columns']['weight_bonus'], ce.default_modification(206))
        self.assertLessEqual({'weight_bonus', 'aim_bonus'}, weapons['add'] & weapons['match'])
        category = {'configs': 'a/*.options', 'match': set(), 'add': weapons['add'],
                    'columns': {c: weapons['columns'][c] for c in ('weight_bonus', 'aim_bonus')}}
        files = {'a/gun.options': config({'parameters': {'weight': 7}, 'default_modifications': [2074]})}
        columns, rows = read_table(category, 'name\tweight_bonus\taim_bonus\ngun\t2064\t\n')
        ce.stats_write(category, columns, rows, files, 't')
        self.assertEqual(ce.items_of(files['a/gun.options'], 'default_modifications'), [2064])
        files = {'a/gun.options': config({'parameters': {'weight': 7}})}
        ce.stats_write(category, columns, rows, files, 't')
        self.assertEqual(ce.items_of(files['a/gun.options'], 'default_modifications'), [2064])

    def test_two_bonuses_read_back_with_or_without_an_existing_list(self):
        columns = list(ce.STATS['armor']['columns'])
        cells = {'weight': '3', 'stamina_regen': '1103', 'experience': '1240'}
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            path = root / 'live/gameplay/items/armour/torso/t.options'
            path.parent.mkdir(parents=True)
            path.write_bytes(bytes(config({'parameters': {'weight': 3.0}, 'default_modifications': [1030]})))
            path.with_name('bare.options').write_bytes(bytes(config({'parameters': {'weight': 3.0}})))
            values = '\t'.join(cells.get(c, '') for c in columns)
            (root / 'armor.tsv').write_text('armor\t' + '\t'.join(columns) +
                                            f'\ntorso/t\t{values}\ntorso/bare\t{values}\n')
            result = subprocess.run([sys.executable, str(Path(ce.__file__).resolve()), str(root / 'armor.tsv'),
                                     str(root / 'live'), str(root / 'out')], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn('0 unexpected differences', result.stdout)
            for name in ('t', 'bare'):
                out = bytearray((root / f'out/gameplay/items/armour/torso/{name}.options').read_bytes())
                self.assertEqual(ce.items_of(out, 'default_modifications'), [1103, 1240])

    def test_masks_one_character_apart_differ(self):
        """A mask cell is text: a helmet's 40 characters with leading zeros fit a float, whose
        precision would call masks one character apart the same (and the table would not write it)."""
        old = '0000000000001111010000000001000110000000'
        new = old[:31] + '0' + old[32:]
        self.assertFalse(ce.same_cell(new, old))
        self.assertTrue(ce.same_cell(old, old))
        self.assertTrue(ce.same_cell('0.5', '0.50'))

    def test_whisper_is_six_pieces_with_one_interchangeable_hood(self):
        here = Path(ce.__file__).resolve().parent
        _, _, items = ce.read_stats(str(here / 'items.tsv'))
        _, _, armour = ce.read_stats(str(here / 'armor.tsv'))
        _, _, sets = ce.read_stats(str(here / 'sets.tsv'))
        self.assertEqual(items['1942']['name'], 'fr06_raised')
        self.assertEqual(items['1942']['form'], '')
        self.assertEqual(items['1943']['name'], 'fr06_covered')
        self.assertEqual(items['1943']['form'], items['1942']['name'])
        self.assertEqual(items['1943']['base_cost'], items['1942']['base_cost'])
        self.assertEqual(armour['helmet/fr06_covered'], armour['helmet/fr06_raised'])
        pieces = [v for k, v in sets[''].items() if k.startswith('fr06/pieces[')]
        self.assertCountEqual(pieces, [items[str(i)]['name'] for i in (1941, 1942, 1944, 1945, 1946, 1947)])
        self.assertCountEqual([v for k, v in sets[''].items() if k.startswith('fr06/bonus[')], ['1394', '1414'])

    def test_each_built_in_bonus_that_rolls_is_one_of_its_kinds_two_strongest(self):
        """docs/notes/built-in-bonuses.md: a built-in bonus of a kind that rolls is that kind's second-
        strongest row or its strongest (the strength: the drop weight, rarer is stronger), or a row
        that does not roll and gives as much or more (two ammo bags, where a roll gives one)."""
        here = Path(ce.__file__).resolve().parent
        _, _, mods = ce.read_stats(str(here / 'modifications.tsv'))
        _, columns, armour = ce.read_stats(str(here / 'armor.tsv'))
        # The owner kept Whisper's gloves at +8%. Only this cell is exempt from the ranking.
        exception = ('gloves/fr06_hands', 'chamber_speed')
        self.assertEqual(armour[exception[0]][exception[1]], '1472')
        self.assertEqual(mods['1472']['kind'], 'parameters/chamber_a_round_modifier')
        self.assertEqual(float(mods['1472']['value']), 0.08)
        ranked = {}
        for mid, row in mods.items():
            if float(row['drop_weight'] or 0) > 0:
                ranked.setdefault(row['kind'], []).append((-float(row['drop_weight']), int(mid)))
        strongest = {kind: [mid for _, mid in sorted(rows)][-2:] for kind, rows in ranked.items()}
        bonuses = [column for column, key in columns.items() if key == 'default_modifications']
        checked = 0
        for piece, cells in armour.items():
            for column in bonuses:
                if (piece, column) == exception:
                    continue
                kind = cells[column] and mods[cells[column]]['kind']
                if kind in strongest:
                    value, least = (float(mods[str(mid)]['value']) for mid in (cells[column], strongest[kind][0]))
                    if float(mods[cells[column]]['drop_weight'] or 0) > 0 or abs(value) < abs(least):
                        self.assertIn(int(cells[column]), strongest[kind], '%s %s' % (piece, column))
                    checked += 1
        self.assertGreater(checked, 50)

    def test_a_medicine_card_uses_course_totals_independent_of_duration(self):
        medkit = config({'data': {'activity_time_sec': 3, 'activation_delay_sec': 2,
                                  'influences': [{'body_part': p, 'amount': a} for p, a in
                                                 (('left_hand', 0.25), ('right_leg', 0.25), ('body', 0.6),
                                                  ('head', 0.24), ('pain', 0.4))]},
                         'parameters': {'weight': 0.15}})
        self.assertEqual([ce.cell_text(medkit, o) for _, o in
                          ce.resolve(medkit, ce.STATS['medicines']['columns']['limbs'])], ['0.25', '0.25'])
        expected = {18: '3.0', 19: '2.0', 15: '0.15', 135: '50', 136: '60', 137: '40'}
        self.assertEqual(ce.medicine_card(medkit), expected)
        ce.set_number(medkit, 'data/activity_time_sec', 3, 6)
        self.assertEqual(ce.medicine_card(medkit), {**expected, 18: '6.0'})

    def test_an_items_row_gives_a_form_its_base_item(self):
        dictionary = config({'items_dict': [{'dict_id': 1, 'name': 'rpd', 'base_cost': 900, 'is_premium': 0},
                                            {'dict_id': 2, 'name': 'rpd_bipod', 'base_cost': 900, 'is_premium': 0}]})
        text = 'items\tname\tbase_cost\tpremium\tform\n1\trpd\t900\t0\t\n2\trpd_bipod\t900\t0\trpd\n'
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'live/gameplay').mkdir(parents=True)
            (root / 'live' / ce.DICTIONARY).write_bytes(bytes(dictionary))
            (root / 'items.tsv').write_text(text)
            result = subprocess.run([sys.executable, str(Path(ce.__file__).resolve()), str(root / 'items.tsv'),
                                     str(root / 'live'), str(root / 'out')], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn('0 unexpected differences', result.stdout)
            out = bytearray((root / 'out' / ce.DICTIONARY).read_bytes())
        self.assertEqual(value(out, 'items_dict[1]/srp_form'), 'rpd')
        self.assertEqual(ce.resolve(out, 'items_dict[0]/srp_form'), [])
        category = ce.STATS['items']
        columns, rows = read_table(category, text)
        files = {ce.DICTIONARY: out}
        self.assertEqual(ce.stats_problems(category, columns, rows, ce.stats_targets(category, files), files, 't'), [])


if __name__ == '__main__':
    unittest.main()
