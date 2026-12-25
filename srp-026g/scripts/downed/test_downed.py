"""A fallen player's list has the clips of clips.tsv, and the pack refuses a clip that is not as its row says."""
import json
import unittest
from unittest import mock

import downed_list as d
import downed_pack as pack


class Downed(unittest.TestCase):
    def test_the_list_has_the_clips_in_the_first_standing_places_of_both_views(self):
        edits = json.loads(d.OUTPUT.read_text(encoding='utf-8'))
        have = {edit['path']: edit['to'].rpartition('/')[2] for edit in edits['set_string']}
        names = ['srp_down_fall', 'srp_down_lie', 'srp_down_pulled', 'srp_down_alone', 'srp_down_helped', 'srp_help_kneel',
                 'srp_help_pull']
        self.assertEqual(have, {f'stand{view}[{at}]': name for view in ('', '_hud') for at, name in enumerate(names)})
        self.assertEqual({edit['file'] for edit in edits['set_string']}, {d.DOWNED_LIST})

    def test_a_clip_that_leaves_the_body_elsewhere_than_its_row_says_is_refused(self):
        moves = [[0.0] * 6, [0.5, 0.0, 1.4, 0.0, 0.0, 0.0]]
        row = d.Clip('stand', 'srp_down_fall', 1000, right=0.5, ahead=1.5, turn=0)
        with mock.patch.object(pack.motions, 'way', return_value=(30, moves)), \
                mock.patch.object(pack.motions, 'shape_faults', return_value=[]):
            self.assertEqual(len(list(pack.faults(row, b'', b''))), 1)
            self.assertEqual(list(pack.faults(row._replace(ahead=1.4), b'', b'')), [])


if __name__ == '__main__':
    unittest.main()
