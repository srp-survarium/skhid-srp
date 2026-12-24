"""A row of srp_weapon_views that the game would leave out stops the build (build_content.weapon_view_problems)."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build_content as bc  # noqa: E402

ce = bc.own_content_edit()
GUN = dict(gun=4505, fov=[1.0, 0.5], aim_offset_026g=-0.03, hip_move=[0.005, -0.012, 0.075], hip_turn=[0.0, 0.0, 0.0, 1.0])


def problems(**rows):
    data = bytearray(24)
    data[:24] = ce.value_record(data, ce.append(data, b'\0'), '', ce.as_table({'srp_weapon_views': rows}, vectors=True))
    return bc.weapon_view_problems(data)


def without(*keys):
    return {key: value for key, value in GUN.items() if key not in keys}


class WeaponViews(unittest.TestCase):
    def test_a_row_as_the_game_reads_it(self):
        self.assertEqual(problems(a=GUN, b=dict(gun=1, fov=[1.0, 1.0])), [])
        self.assertEqual(problems(a=dict(GUN, aim_offset_026g=1)), [])

    def test_a_dictionary_without_views(self):
        data = bytearray(24)
        data[:24] = ce.value_record(data, ce.append(data, b'\0'), '', ce.as_table({'items_dict': {}}))
        self.assertEqual(bc.weapon_view_problems(data), [])

    def test_each_row_the_game_leaves_out(self):
        for why, row in {
            'go together': without('hip_turn'),
            'one of them': without('hip_move'),
            'unit turn': dict(GUN, hip_turn=[0.0, 0.0, 0.1, 1.0]),
            'hip_turn': dict(GUN, hip_turn=[0.0, 0.0, 1.0]),
            'hip_move': dict(GUN, hip_move=[0.8, 0.8, 0.0]),
            'two factors': dict(GUN, fov=[1.0, 0.0]),
            'fov None': without('fov'),
            'aim_offset_026g': dict(GUN, aim_offset_026g=-1.5),
            'dict id': dict(GUN, gun=0),
        }.items():
            with self.subTest(why):
                found = problems(a=row)
                self.assertEqual(len(found), 1, found)
                self.assertIn(why, found[0])

    def test_a_gun_with_two_rows(self):
        self.assertRegex(' '.join(problems(a=GUN, b=GUN)), "^[ab]: gun 4505 is [ab]'s already$")


if __name__ == '__main__':
    unittest.main()
