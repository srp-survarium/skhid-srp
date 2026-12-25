#!/usr/bin/env python3
"""The colours of make_pack.py. usage: python3 -I test_make_pack.py"""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import make_pack as pack  # noqa: E402
from make_pack import T_NAMED, T_STR  # noqa: E402


class Colours(unittest.TestCase):
    def test_a_colour_keeps_its_brightness_and_alpha_and_takes_the_yellow(self):
        self.assertEqual(pack.in_yellow([0.0, 0.5, 0.4, 0.25]), [0.5, 0.5 * 0.82, 0.5 * 0.35, 0.25])
        self.assertEqual(pack.in_yellow([0.0, 0.0, 0.0, 1.0]), [0.0, 0.0, 0.0, 1.0])

    def test_every_colour_and_the_core_material_of_a_particle_change_and_nothing_else(self):
        core = 'fx/artifacts/shain_light_core'
        tree = (T_NAMED, [('LightColor', (pack.T_COLOUR, [0.0, 1.0, 0.8, 1.0])),
                          ('Direction', (pack.T_COLOUR, [0.0, 1.0, 0.0, 0.0])),
                          ('Material', (T_STR, core))])
        yellow = dict(pack.yellowed(tree)[1])
        self.assertEqual(yellow['LightColor'][1], [1.0, 0.82, 0.35, 1.0])
        self.assertEqual(yellow['Direction'], dict(tree[1])['Direction'])
        self.assertEqual(yellow['Material'], (T_STR, pack.CORE))


if __name__ == '__main__':
    unittest.main()
