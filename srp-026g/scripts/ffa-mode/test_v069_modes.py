"""School (v0.69)'s and Cologne (v0.69)'s list is their Blackout and Free for All: the configs, the copy, the
picks as points, the maps_dict rows, and nothing of Team Deathmatch's or the battery modes' own files."""
import json
import unittest

import make_v069_modes as m

MODES = 'gameplay/game_modes/'


class V069Modes(unittest.TestCase):
    def setUp(self):
        self.recipe = json.loads(m.OUTPUT.read_text())

    def test_the_dictionary_rows_are_new_ids_each_after_the_one_before(self):
        rows = [e for e in self.recipe['add_entry'] if e['list'] == 'maps_dict']
        want = []
        for map_ in m.MAPS:
            want += [(map_.blackout, f'blackout/{map_.level}_day_2.options'),
                     (map_.ffa, f'ffa/{map_.level}_day_8.options')]
        self.assertEqual([(e['values']['id'], e['values']['cfg_mode_name']) for e in rows], want)
        for before, row in zip(rows, rows[1:]):
            self.assertEqual(row['after'], {'id': before['values']['id']})
        self.assertEqual(len({i for i, _ in want}), len(want))
        self.assertNotIn('append_entry', self.recipe)  # no row count to keep in step

    def test_blackout_is_the_battery_config_once_more(self):
        for map_ in m.MAPS:
            with self.subTest(map=map_.name):
                battery, dark = f'{MODES}{map_.level}_day_2.options', f'{MODES}blackout/{map_.level}_day_2.options'
                self.assertIn({'files': battery, 'from': MODES, 'to': MODES + 'blackout/'}, self.recipe['copy'])
                self.assertIn({'files': dark, 'from': 'st_mode_02_name', 'to': 'st_srp_mode_blackout'},
                              self.recipe['replace_string'])
                self.assertIn({'files': [dark], 'table': 'mode', 'key': 'srp_variant', 'value': 'blackout'},
                              self.recipe['add_value'])

    def test_free_for_all_is_its_picks_on_its_own_copy(self):
        for map_ in m.MAPS:
            with self.subTest(map=map_.name):
                level = map_.level
                ffa, copy = f'{MODES}ffa/{level}_day_8.options', f'projects/{level}/day_8/client_project'
                self.assertIn({'files': f'projects/{level}/day_4/client_project', 'from': f'projects/{level}/day_4/',
                               'to': f'projects/{level}/day_8/'}, self.recipe['copy'])
                self.assertIn({'file': ffa, 'path': 'mode/mode', 'from': 4, 'to': 8}, self.recipe['set'])
                self.assertIn({'file': ffa, 'path': 'mode/rules', 'value': 90}, self.recipe['remove_item'])
                self.assertIn({'files': ffa, 'from': f'{level}/day_4', 'to': f'{level}/day_8'},
                              self.recipe['replace_string'])
                points = [e for e in self.recipe['add_entry'] if e['files'] == copy]
                self.assertEqual([(e['values']['point_id'], e['values']['position'], e['values']['rotation'])
                                  for e in points], [(i, p, [0., yaw, 0.]) for i, p, yaw in m.picks(map_)])
                self.assertLessEqual(len(points), 128)  # exe patch 142 chooses among the first 128
                for e in points:
                    self.assertEqual((e['values']['name'], e['values']['team'], e['values']['enemy_check_radius'],
                                      e['values']['invulnerability_time']),
                                     (f'{map_.prefix}{e["values"]["point_id"]}', 2, 20., 0))
                protection = [v for v in self.recipe['add_value'] if v['files'] == [copy]]
                self.assertEqual({(v['key'], v['value']) for v in protection}, {('invulnerability_time_ms', 500)})
                self.assertEqual(len(protection), len(points))

    def test_the_team_modes_own_files_are_only_copied(self):
        own = {f'{MODES}{map_.level}_day_{n}.options' for map_ in m.MAPS for n in (2, 4)}
        own |= {f'projects/{map_.level}/day_{n}/client_project' for map_ in m.MAPS for n in (2, 4)}
        for kind, entries in self.recipe.items():
            if kind in ('_about', 'copy'):
                continue
            for e in entries:
                files = e.get('file') or e.get('files')
                self.assertFalse(set([files] if isinstance(files, str) else files) & own, (kind, e))


if __name__ == '__main__':
    unittest.main()
