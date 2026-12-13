"""Contract between the 0.21 movement source, the final edit and the offline viewer."""
import json
import struct
import unittest
from pathlib import Path

import handling
import make_pack
import preview


class Handling(unittest.TestCase):
    def test_only_movement_is_replaced(self):
        spec = make_pack.V021
        edit = Path(__file__).resolve().parent.parent / 'content-edit' / 'weapon-handling-1.json'
        check, = json.loads(edit.read_text())['clips_follow']
        self.assertEqual(check['bones'], handling.handling_bones())
        self.assertEqual(check['placed'], handling.GUN)
        self.assertNotIn(handling.EYE, check['bones'])
        total = 0
        for path, (folder, groups, slots) in spec.sets.items():
            dest = spec.dest(folder, make_pack.AK + 'stand/1st_view/run/forward')
            self.assertTrue(dest.startswith(check['at'] + folder + '/'))
            keys = {(s.group, s.index) for s in slots}
            self.assertEqual(len(keys), len(slots))
            self.assertEqual(len(keys), 85 if path == make_pack.RIFLES else 64)
            total += len(keys)
            for s in slots:
                if s.group in ('sprint', 'jump'):
                    self.assertEqual(path, make_pack.RIFLES)
                    self.assertEqual(s.index, s.donor_index)
                else:
                    self.assertIn(s.group, groups)
                    direction, role = divmod(s.index, 6)
                    self.assertIn(direction, range(1, 9))
                    self.assertIn(role, (0, 1))
                    self.assertEqual(s.donor_index, 3 * direction + role)
        self.assertEqual(total, check['count'])

    def test_jump_and_landing_end_on_the_donor_final_pose(self):
        for slot in make_pack.V021.sets[make_pack.RIFLES][2]:
            if slot.group != 'jump':
                continue
            self.assertFalse(slot.loop)
            length = 12 if slot.index % 4 else 24
            for frame in (0, length - 0.25, length):
                self.assertAlmostEqual(handling.donor_frame(frame, length, length, None), frame)

    def test_sprint_resamples_and_wraps_even_without_a_phase_offset(self):
        self.assertEqual(handling.donor_frame(9, 18, 22, 0.0), 11)
        self.assertEqual(handling.donor_frame(18, 18, 22, 0.0), 0)
        self.assertEqual(handling.donor_frame(9, 18, 22, 0.75), 5.5)

    def test_the_preview_ignores_padding_after_the_last_bone_index(self):
        # A vertex with two influences, then two bytes of exporter padding.
        vertex = struct.pack('<3f4Bf20x', 0, 0, 0, 2, 1, 255, 254, 0.75)
        mesh = struct.pack('<III', 3, 4 + len(vertex), 1) + vertex + struct.pack('<III', 4, 4, 0)
        _, indices, weights, _ = preview.battery_rig.mesh_data(mesh)
        self.assertEqual(indices.tolist(), [[2, 1, 0, 0]])
        self.assertEqual(weights.tolist(), [[0.75, 0.25, 0, 0]])


if __name__ == '__main__':
    unittest.main()
