#!/usr/bin/env python3
"""The material of make_pack.py. usage: python3 -I test_make_pack.py"""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import make_pack as pack  # noqa: E402

CONFIG = pack.config


def settings(material):
    surface = (CONFIG.T_NAMED, [('material_name', (CONFIG.T_STR, material))])
    return CONFIG.serialize((CONFIG.T_NAMED, [('collision_enabled', (CONFIG.T_BOOL, 1)),
                                              ('surfaces', (CONFIG.T_NAMED, [('glass', surface)]))]))


class Unlit(unittest.TestCase):
    def test_the_glass_takes_the_material_without_the_glow_and_no_collision(self):
        tree = CONFIG.parse(pack.unlit_settings(settings(pack.GLOWING)))
        self.assertEqual(CONFIG.get(tree, 'surfaces/glass/material_name'), (CONFIG.T_STR, pack.PLAIN))
        self.assertFalse(CONFIG.get(tree, 'collision_enabled')[1])
        self.assertFalse(CONFIG.get(tree, 'walker_collision_enabled')[1])

    def test_a_model_without_the_glow_is_not_taken_for_the_lit_glass(self):
        with self.assertRaises(ValueError):
            pack.unlit_settings(settings(pack.PLAIN))


if __name__ == '__main__':
    unittest.main()
