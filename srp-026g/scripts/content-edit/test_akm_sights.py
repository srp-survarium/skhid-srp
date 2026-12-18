"""AKM iron-sight alignment on the plain gun, its paints and their attachment bodies."""
import json
import math
from pathlib import Path
import unittest


class AkmSights(unittest.TestCase):
    def test_notch_and_post_share_the_aim_line(self):
        plan = Path(__file__).with_name('sight-alignment-1.json')
        edits = [e for e in json.loads(plan.read_text())['set_entry'] if '/akmn' in e['file']]
        expected = {
            f'models/weapons/remodel_069/{name}/{name}{suffix}.skinned_model/render/export_properties'
            for name in ('akmn', 'akmn_premium', 'akmn_premium_2', 'akmn_victoryday2019')
            for suffix in ('', '_bare', '_bare_parts')
        }
        self.assertCountEqual([e['file'] for e in edits], expected)

        # Centres of the notch rim and post tip in the aim bone's frame, metres
        # (akmn_s in weapon-modules@82, posed by the AK idle clip).
        rim = (-0.000330736, 0.096076538, -0.195887805)
        tip = (-0.000330679, 0.091680297, -0.575295546)
        for edit in edits:
            with self.subTest(model=edit['file']):
                self.assertEqual(edit['list'], 'locators')
                self.assertEqual(edit['where'], {'name': 'aim'})
                x, y, z = edit['to']['position']
                pitch, yaw, roll = edit['to']['rotation']
                self.assertEqual((yaw, roll), (0, 0))
                self.assertEqual(z, edit['from']['position'][2])
                # The engine moves the eye along this line for every sight
                # distance. Both points must stay centred along the whole line.
                for px, py, pz in (rim, tip):
                    self.assertAlmostEqual(x, px, delta=1e-6)
                    self.assertAlmostEqual(y + (pz - z) * math.tan(pitch), py, delta=1e-6)
