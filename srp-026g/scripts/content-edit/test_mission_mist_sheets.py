#!/usr/bin/env python3
"""The marks of mission-mist-sheets-1: what lights itself in a mission is marked, and exe patch 641 has a place for
every colour marked."""
import json
from pathlib import Path
import re
import unittest

HERE = Path(__file__).resolve().parent
PATCH = HERE.parent.parent / 'client-patches/rust/patches/src/mist_sheets.rs'
# The stock game's constant_emissive (first channel) and multiplier of every material that may be marked.
OWN = {
    'fx/level_1_anomaly/cloud_mesh': (1.0, 1.0),
    'fx/level_1_anomaly/cloud_mesh_rein': (1.0, 0.2),
    'fx/level_1_anomaly/column_mash': (0.52, 1.0),
    'fx/level_1_anomaly/column_mash_rein': (0.52, 0.4),
    'fx/explosions/smoke_grenade_no_light': (0.48, 1.0),
    'fx/explosions/smoke_spone_no_light': (0.497, 1.0),
}


def marked():
    edits = json.loads((HERE / 'mission-mist-sheets-1.json').read_text(encoding='utf-8'))['add_value']
    return {name.removeprefix('material_instances/').removesuffix('.material'): edit['key']
            for edit in edits for name in edit['files']}


class MissionMistSheets(unittest.TestCase):
    def test_the_smoke_grenades_cloud_takes_the_hours_light(self):
        for material in ('fx/explosions/smoke_grenade_no_light', 'fx/explosions/smoke_spone_no_light'):
            self.assertEqual(marked().get(material), 'srp_hour_lit', material)

    def test_every_marked_colour_has_a_place(self):
        places = int(re.search(r'const COLOURS: usize = (\d+);', PATCH.read_text(encoding='utf-8'))[1])
        self.assertLessEqual(len({(OWN[material], key) for material, key in marked().items()}), places)


if __name__ == '__main__':
    unittest.main()
