"""Each family of pistols has a list wherever a long gun has one, with the same clips in the same places."""
import json
import unittest

import pistol_list as m

families = m.families
LONG_GUNS = {'calm_walk': 'calm-walk-1.json', 'motions': 'motions-1.json', 'downed': 'downed-1.json'}


def places(edits, file):
    """{place in the list: clip name} of what the edits set in that list."""
    return {e['path']: e['to'].rpartition('/')[2] for e in edits['set_string'] if e['file'] == file}


class PistolLists(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.lists = json.loads(m.OUTPUT.read_text(encoding='utf-8'))

    def test_every_family_has_the_long_guns_clips_in_the_long_guns_places(self):
        for kind, name in LONG_GUNS.items():
            long_gun = json.loads((families.SCRIPTS / 'content-edit' / name).read_text(encoding='utf-8'))
            want = places(long_gun, long_gun['set_string'][0]['file'])
            for family in families.FAMILIES:
                with self.subTest(kind=kind, family=family):
                    self.assertEqual(places(self.lists, families.list_path(family, kind)), want)

    def test_no_pistol_list_plays_a_long_guns_clip_where_it_has_one_of_its_own(self):
        for edit in self.lists['set_string']:
            family = edit['file'].split('/')[3]
            self.assertTrue(edit['to'].startswith(f'resources/{families.clip_folder(family)}'), edit)

    def test_the_rifles_list_is_only_copied_and_nothing_else_is_touched(self):
        self.assertEqual({key for key in self.lists if key != '_about'}, {'copy', 'set_string'})
        made = {families.list_path(family, kind) for family in families.FAMILIES for kind in families.LISTS}
        self.assertEqual({c['to'] for c in self.lists['copy']}, made)
        self.assertEqual({c['from'] for c in self.lists['copy']}, {m.motions.RIFLES_LIST})
        self.assertEqual({edit['file'] for edit in self.lists['set_string']}, made)


if __name__ == '__main__':
    unittest.main()
