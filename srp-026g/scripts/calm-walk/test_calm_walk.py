"""The calm list changes nothing but itself, and its clips join one another by their steps."""
import json
import unittest

from calm_clips import CLIPS, pace
import make_list as m

RIFLES_ENTRIES = 54  # nine ways (standing and the eight directions), six entries each


class CalmList(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.list = json.loads(m.OUTPUT.read_text(encoding='utf-8'))

    def test_the_rifles_list_is_only_copied_and_nothing_else_is_touched(self):
        self.assertEqual({key for key in self.list if key != '_about'}, {'copy', 'set_string'})
        self.assertEqual([(c['from'], c['to']) for c in self.list['copy']], [(m.RIFLES_LIST, m.CALM_LIST)])
        self.assertEqual({edit['file'] for edit in self.list['set_string']}, {m.CALM_LIST})

    def test_he_is_seen_and_sees_himself_walk_the_same_way(self):
        tables = {table: {e['path'].partition('[')[2]: e['to'] for e in self.list['set_string']
                          if e['path'].startswith(f'{table}[')} for table in ('stand', 'stand_hud')}
        self.assertEqual(tables['stand'], tables['stand_hud'])
        self.assertEqual({path.rpartition('/')[2] for path in tables['stand'].values()}, set(CLIPS))

    def test_every_clip_has_a_way_of_its_own(self):
        ways = [clip.slot // 6 for clip in CLIPS.values()]
        self.assertEqual(len(ways), len(set(ways)))
        for clip in CLIPS.values():
            self.assertEqual(clip.slot % 6, 0)
            self.assertLess(clip.slot, RIFLES_ENTRIES)


class Clips(unittest.TestCase):
    def test_the_start_ends_in_the_walks_second_step(self):
        start, walk = CLIPS['start'], CLIPS['walk']
        self.assertAlmostEqual(start.frames - start.second_piece, walk.frames - walk.second_piece, places=3)

    def test_the_stop_begins_with_the_walks_first_step(self):
        self.assertAlmostEqual(CLIPS['stop'].second_piece, CLIPS['walk'].second_piece, places=3)

    def test_he_walks_at_a_calm_pace(self):
        self.assertAlmostEqual(pace(CLIPS['walk']), 1.55, places=2)

    def test_he_jogs_as_fast_as_a_player_walks(self):
        self.assertAlmostEqual(pace(CLIPS['jog']), 3.71, places=2)


if __name__ == '__main__':
    unittest.main()
