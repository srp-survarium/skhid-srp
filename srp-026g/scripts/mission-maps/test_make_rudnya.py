"""The missions' Rudnya is Batteries' with what a mission needs, and no other map is touched."""
import json
import math
import sys
import unittest

import make_rudnya as m

sys.path.insert(0, str(m.HERE.parents[2] / 'release'))
import build_content  # noqa: E402

ROOM = 0.6  # free ground between a crate and a place where bodies appear, m
CRATE_HALF = (0.85, 0.6)  # a crate's foot, half its length and half its depth, m
LANGUAGES = sorted((m.HERE.parents[1] / 'client-patches/localization').glob('*.tsv'))


class Rudnya(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.list = json.loads(m.OUTPUT.read_text(encoding='utf-8'))

    def edits(self, action, section):
        return [e for e in self.list[action] if e['list'] == section]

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

    def test_the_release_reads_the_project_that_the_stairs_come_from(self):
        sources = {e['source'] for e in self.list['copy_entries']}
        self.assertTrue(sources)
        self.assertLessEqual(sources, set(build_content.edit_paths(self.list, [m.BATTERIES, m.CONFIG_FROM, *sources])))

    def test_the_config_is_a_missions_without_the_tickets_rule(self):
        self.assertEqual({e['path']: e['to'] for e in self.list['set']},
                         {'mode/mode': m.MISSION_MODE, 'mode/parameters/match_time': m.MATCH_TIME,
                          'mode/parameters/wait_player_percent': 0.0})
        self.assertEqual(self.list['remove_item'], [{'file': m.CONFIG, 'path': 'mode/rules', 'value': 90}])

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
        added = {e['list']: e['values'] for e in self.list['append_entry']}
        fire = {o['game_object_type']: o for o in added['client_objects']}
        self.assertEqual(set(fire), {'particle', 'object_sound', 'light', 'collision_geometry', 'damage_zone'})
        self.assertEqual([v['lib_name'] for v in added['render_visuals']], [m.BONFIRE])
        self.assertEqual(len(added['collision_objects']), 2)
        for entry in [e for entries in added.values() for e in entries]:
            self.assertLess(math.dist(entry['position'], m.FIRE), 0.8)
        self.assertEqual(fire['damage_zone']['collision_geometries'],
                         [{'name': fire['collision_geometry']['full_name']}])
        self.assertEqual(len(fire['collision_geometry']['meshes']), 1)


if __name__ == '__main__':
    unittest.main()
