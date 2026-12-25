"""The missions' Rudnya is Batteries' with what a mission needs, and no other map is touched."""
import json
import math
import unittest

import depot
import make_rudnya as m

ROOM = 0.6  # free ground between a crate and a place where bodies appear, m
CRATE_HALF = (0.85, 0.6)  # a crate's foot, half its length and half its depth, m
LANGUAGES = sorted((m.HERE.parents[1] / 'client-patches/localization').glob('*.tsv'))


class Rudnya(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.list = json.loads(m.OUTPUT.read_text(encoding='utf-8'))

    def edits(self, action, section):
        return [e for e in self.list[action] if e['list'] == section]

    def added(self):
        return {e['list']: e['values'] for e in self.list['append_entry']}

    def test_only_the_missions_own_files_and_the_dictionary_change(self):
        self.assertEqual({(c['from'], c['to']) for c in self.list['copy']},
                         {(m.BATTERIES, m.PROJECT), (m.CONFIG_FROM, m.CONFIG)})
        changed = set()
        for action, edits in self.list.items():
            if action in ('_about', 'copy'):
                continue
            for edit in edits:
                files = edit['files'] if 'files' in edit else edit['file']
                changed.update([files] if isinstance(files, str) else files)
        self.assertEqual(changed, {m.PROJECT, m.CONFIG, m.DICTIONARY})
        self.assertEqual([e['values']['id'] for e in self.edits('add_entry', 'maps_dict')], [m.MAP_ID])

    def test_the_config_is_a_missions_with_the_carried_things_rule_for_the_tickets_one(self):
        self.assertEqual({e['path']: e['to'] for e in self.list['set']},
                         {'mode/mode': m.MISSION_MODE, 'mode/parameters/match_time': m.MATCH_TIME,
                          'mode/parameters/wait_player_percent': 0.0, 'mode/rules[2]': m.THING_RULE})
        self.assertEqual([e for e in self.list['add_value'] if e['files'] == [m.CONFIG]],
                         [{'files': [m.CONFIG], 'table': 'mode/parameters', 'key': 'victory_items_count', 'value': 1}])

    def test_its_name_and_description_are_the_missions_in_every_language(self):
        named = {e['from']: e['to'] for e in self.list['replace_string']}
        keys = {named['st_mode_04_name'], named['st_mode_04_description']}
        self.assertEqual(keys, {f'st_mode_{m.MISSION_MODE}_name', f'st_mode_{m.MISSION_MODE}_description'})
        self.assertEqual(len(LANGUAGES), 12)
        for table in LANGUAGES:
            texts = dict(line.split('\t') for line in table.read_text(encoding='utf-8').splitlines())
            for key in keys:
                self.assertTrue(texts.get(key), f'{table.name}: {key}')

    def test_both_stairs_have_three_boxes_that_stop_bodies_and_bullets(self):
        boxes = {section: [e['where'] for e in self.edits('copy_entries', section)]
                 for section in ('render_visuals', 'collision_objects')}
        self.assertEqual(len(boxes['render_visuals']), 6)
        solid = {(c['lib_name'], tuple(c['position'])) for c in boxes['collision_objects']}
        for box in boxes['render_visuals']:
            for kind in ('collision', 'walker_collision'):
                self.assertIn((m.model_files(box['lib_name']) + kind, tuple(box['position'])), solid)

    def test_team_0_has_the_start_alone(self):
        points = self.edits('set_entry', 'server_objects/respawn_points')
        self.assertEqual([tuple(p['to']['position']) for p in points], m.STARTS)
        kept = {p['where']['point_id'] for p in points}
        gone = {p['where']['point_id'] for p in self.edits('remove_entry', 'server_objects/respawn_points')}
        self.assertFalse(kept & gone)
        # The ids stay without a gap.
        self.assertEqual(max(kept) + 1, min(gone))

    def test_no_base_and_no_battery_search_is_left(self):
        self.assertEqual(self.list['remove_key'], [{'files': m.PROJECT, 'keys': [
            'server_objects/victory_items_containers', 'server_objects/victory_item_spawners']}])
        gone = {e['where']['full_name'].rpartition('/')[2] for e in self.edits('remove_entry', 'client_objects')}
        self.assertEqual(gone, {'effect_zone', 'inv_collision_geometry', 'container_collision'})

    def test_each_crate_serves_both_teams_and_moved_whole(self):
        for folder, (place, _) in m.CRATES.items():
            with self.subTest(crate=folder):
                pieces = [e['to'] for e in self.edits('set_entry', 'client_objects')
                          if e['where']['full_name'].startswith(folder)]
                self.assertEqual(len(pieces), 3)
                self.assertEqual([p['team'] for p in pieces if 'team' in p], [m.BOTH_TEAMS])
                for piece in pieces:
                    self.assertLess(math.dist(piece['position'], place), 1.2)
        for section in ('render_visuals', 'collision_objects'):
            self.assertEqual([[round(x, 3) for x in e['to']['position']] for e in self.edits('set_entry', section)],
                             [list(place) for place, _ in m.CRATES.values()])

    def test_no_body_appears_in_a_crate(self):
        for place, turn in m.CRATES.values():
            for x, y, z in m.STARTS + self.depot_points():
                if abs(y - place[1]) > 2:
                    continue
                c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
                along, across = (x - place[0]) * c + (z - place[2]) * s, (z - place[2]) * c - (x - place[0]) * s
                self.assertGreater(max(abs(along) - CRATE_HALF[0], abs(across) - CRATE_HALF[1]), ROOM)

    @staticmethod
    def depot_points():
        """Team 1's respawn points in the back room with the crate, as Batteries has them."""
        return [(-44.2, 22.36, -100.8), (-45.78, 22.33, -103.62), (-42.98, 22.36, -102.43), (-46.67, 22.46, -101.11)]

    def test_the_fire_burns_where_it_is_seen(self):
        added = {section: [e for e in entries if math.dist(e['position'], m.FIRE) < 0.8]
                 for section, entries in self.added().items()}
        fire = {o['game_object_type']: o for o in added['client_objects']}
        self.assertEqual(set(fire), {'particle', 'object_sound', 'light', 'collision_geometry', 'damage_zone'})
        self.assertEqual([v['lib_name'] for v in added['render_visuals']], [m.BONFIRE])
        self.assertEqual(len(added['collision_objects']), 2)
        self.assertEqual(fire['damage_zone']['collision_geometries'],
                         [{'name': fire['collision_geometry']['full_name']}])
        self.assertEqual(len(fire['collision_geometry']['meshes']), 1)

    def test_every_piece_of_the_depot_stops_bodies_and_bullets(self):
        solid = [(c['lib_name'].split('.model/'), c['position'], c['scale']) for c in self.added()['collision_objects']]
        for piece in depot.wall() + depot.seats():
            seen = piece.seen()
            scaled = '' if piece.scale == (1.0, 1.0, 1.0) else '#' + ''.join(f'[{s:.2f}]' for s in piece.scale)
            for part in ('collision', 'walker_collision'):
                name = [f"resources/models/{seen['lib_name']}", part + scaled]
                self.assertIn((name, seen['position'], seen['scale']), solid)
            # The name of a scaled shape has two digits, so the scale may have no more.
            self.assertEqual(seen['scale'], [round(s, 2) for s in seen['scale']])

    def test_the_wall_leaves_the_doorway_alone_open(self):
        frame, leaf, *sheets = depot.wall()
        shut = sorted(self.span(sheet) for sheet in sheets) + [self.span(frame, 1.34)]
        shut.sort()
        # From the outer wall to the pillar, and from the pillar to the other wall: no gap for a look.
        for before, after in zip(shut, shut[1:]):
            pillar = before[1] < depot.SOUTH_STRIP[1] + 0.1 < after[0] + 0.45
            self.assertLess(after[0] - before[1], 0.45 if pillar else 0.01, (before, after))
        self.assertGreater(math.dist(leaf.position, frame.position), 0.6)

    @staticmethod
    def span(piece, width=None):
        """From where to where a piece reaches across the depot."""
        x, _, z = (p - o for p, o in zip(piece.position, depot.ORIGIN))
        middle = x * math.cos(depot.ASKEW) + z * math.sin(depot.ASKEW)
        if width:
            edges = -width / 2, width / 2
        else:
            edges = {depot.SHEET: depot.SHEET_EDGES, depot.STRIP: (-0.14, 0.14)}[piece.model]
            if abs(piece.turn - depot.ASKEW) > 1:  # turned round
                edges = -edges[1], -edges[0]
        return tuple(middle + edge * piece.scale[0] for edge in edges)

    def test_no_broken_corner_of_a_sheet_is_open_to_look_through(self):
        frame, _, *pieces = depot.wall()
        sheets = [piece for piece in pieces if piece.model == depot.SHEET]
        whole, corners = [self.span(frame, 1.34)], []
        for sheet in sheets:
            left, right = self.span(sheet)
            wide = depot.SHEET_CORNER * sheet.scale[0]
            turned = abs(sheet.turn - depot.ASKEW) > 1
            corners.append((right - wide, right) if turned else (left, left + wide))
            whole.append((left, right - wide) if turned else (left + wide, right))
        for start, end in corners:
            in_the_outer_wall = end <= depot.SOUTH_STRIP[0]
            self.assertTrue(in_the_outer_wall or any(a <= start and end <= b for a, b in whole), (start, end))

    def test_a_bullet_that_breaks_a_lantern_puts_out_its_own_glass_and_flame(self):
        seen = next(e for e in self.list['append_entry'] if e['list'] == 'render_visuals')
        flames = {o['full_name']: o for o in self.added()['client_objects'] if o['lib_name'] == 'fx/lights/oil_lamp'}
        rows = {e['key']: e['value'] for e in self.list['add_value'] if e['table'] == 'srp_lamps/lamps'}
        self.assertEqual(set(rows), set(depot.LANTERNS))
        for name, row in rows.items():
            glass = seen['values'][row['visuals']['intact0']['index'] - seen['expected_count']]
            self.assertEqual(glass['lib_name'], f'{depot.LANTERN}_glass_emit')
            flame = row['particles']['particle0']
            self.assertEqual(flames[flame['name']]['position'], [flame[axis] for axis in 'xyz'])
            for place in (glass['position'], [flame[axis] for axis in 'xyz']):
                for at, axis in zip(place, 'xyz'):
                    self.assertTrue(row[f'min_{axis}'] - 0.001 <= at <= row[f'max_{axis}'], (name, axis))

    def test_who_sits_by_the_fire_is_near_it_and_does_not_burn(self):
        for seat in depot.seats():
            self.assertTrue(1.5 < math.dist(seat.position, m.FIRE) < 3, seat)


if __name__ == '__main__':
    unittest.main()
