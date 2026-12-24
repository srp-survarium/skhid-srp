"""The calm rifle changes nothing but itself, and its clips fill the entries a calm man's ways ask for."""
import json
import unittest

import make_rifle as m
import rifle

RIFLES_ENTRIES = 54  # nine ways (standing and the eight directions), six entries each


class CalmRifle(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.list = json.loads(m.OUTPUT.read_text(encoding='utf-8'))

    def test_the_ak_74m_and_the_shared_list_are_only_copied(self):
        self.assertEqual({(c['from'], c['to']) for c in self.list['copy']},
                         {(m.RIFLE, m.CALM_RIFLE), (m.CLIP_LIST, m.CALM_CLIP_LIST)})
        for edit in self.list['set'] + self.list['set_string']:
            self.assertIn(edit['file'], (m.CALM_RIFLE, m.CALM_CLIP_LIST))

    def test_no_shop_sells_it_and_no_match_gives_it(self):
        [item] = self.list['add_entry']
        self.assertEqual((item['values']['dict_id'], item['values']['base_cost']), (m.DICT_ID, 0))
        self.assertIn(('parameters/drop_weight', 0), [(e['path'], e['to']) for e in self.list['set']])

    def test_it_takes_rounds(self):
        pairs = [e['value'] for e in self.list['add_value']]
        self.assertTrue(pairs)
        self.assertEqual({pair['first_item'] for pair in pairs}, {m.DICT_ID})

    def test_he_is_seen_and_sees_himself_walk_the_same_way(self):
        tables = {table: {e['path'].partition('[')[2]: e['to'] for e in self.list['set_string']
                          if e['path'].startswith(f'{table}[')} for table in ('stand', 'stand_hud')}
        self.assertEqual(tables['stand'], tables['stand_hud'])
        self.assertEqual({path.rpartition('/')[2] for path in tables['stand'].values()}, set(rifle.CLIPS))

    def test_every_clip_has_a_way_of_its_own(self):
        ways = [clip.slot // 6 for clip in rifle.CLIPS.values()]
        self.assertEqual(len(ways), len(set(ways)))
        for clip in rifle.CLIPS.values():
            self.assertEqual(clip.slot % 6, 0)
            self.assertLess(clip.slot, RIFLES_ENTRIES)

    def test_the_body_walks_at_the_pace_of_the_clip(self):
        walk = rifle.CLIPS['walk']
        self.assertAlmostEqual(walk.metres / walk.seconds, 1.5, places=2)
        [slowed] = [e['to'] for e in self.list['set'] if e['path'].endswith('movement_speed_modifier')]
        # The body's top speed must not hold the clip back.
        self.assertGreaterEqual(3.71 * (1 + slowed), walk.metres / walk.seconds)


if __name__ == '__main__':
    unittest.main()
