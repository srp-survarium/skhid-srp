"""The motions' list has the clips of clips.tsv, each in the place that the match server reckons for it."""
import json
import unittest

import make_list as m


class MotionsList(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.list = json.loads(m.OUTPUT.read_text(encoding='utf-8'))

    def test_the_rifles_list_is_only_copied_and_nothing_else_is_touched(self):
        self.assertEqual({key for key in self.list if key != '_about'}, {'copy', 'set_string'})
        self.assertEqual([(c['from'], c['to']) for c in self.list['copy']], [(m.RIFLES_LIST, m.MOTIONS_LIST)])
        self.assertEqual({edit['file'] for edit in self.list['set_string']}, {m.MOTIONS_LIST})

    def test_every_clip_of_the_file_has_its_place_for_both_views(self):
        have = {edit['path']: edit['to'].removeprefix(f'resources/{m.CLIP_FOLDER}') for edit in self.list['set_string']}
        want = {f'{table}{view}[{at}]': clip.name for clip, table, at in m.places(m.clips()) for view in ('', '_hud')}
        self.assertEqual(have, want)

    def test_the_second_table_of_a_stance_begins_where_the_first_is_full(self):
        standing = [m.Clip('stand', f'clip_{at}', 100) for at in range(108)]
        crouched = m.Clip('crouch', 'clip', 100)
        placed = [(table, at) for _, table, at in m.places([*standing, crouched])]
        self.assertEqual((placed[53], placed[54], placed[107], placed[108]),
                         (('stand', 53), ('aimed_stand', 0), ('aimed_stand', 53), ('crouch', 0)))
        with self.assertRaises(ValueError):
            list(m.places([*standing, m.Clip('stand', 'one_more', 100)]))


if __name__ == '__main__':
    unittest.main()
