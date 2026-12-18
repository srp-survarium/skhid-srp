"""Targeted weapon hold-pose, lobby index, and bind_pose alignment tests."""
import json
import math
import struct
import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import content_edit as ce


EXPECTED_SPAS_MODELS = {
    f'models/weapons/remodel_069/{name}/{name}{suffix}.skinned_model/render/export_properties'
    for name in ('spas_12', 'spas_12_hw2016', 'spas_12_premium')
    for suffix in ('', '_bare')
}

EXPECTED_FORT_PREVIEW = [
    'resources/animations/single/weapons/ak/player/stand/3rd_view/on_site/idle_wpn_lobby_5',
    'resources/animations/single/weapons/ak/player/stand/3rd_view/on_site/idle_wpn_loby',
    'resources/animations/single/weapons/ak/player/stand/3rd_view/on_site/idle_wpn_loby_1',
    'resources/animations/single/weapons/ak/player/stand/3rd_view/on_site/idle_wpn_loby_2',
    'resources/animations/single/weapons/ak/player/stand/3rd_view/on_site/idle_wpn_loby_3',
    'resources/animations/single/weapons/ak/player/stand/3rd_view/on_site/idle_wpn_loby_5',
    'resources/animations/single/weapons/ak/player/stand/3rd_view/on_site/idle_wpn_loby_6',
    'resources/animations/single/weapons/ak/player/stand/3rd_view/on_site/idle_wpn_loby_7',
    'resources/animations/single/weapons/ak/player/stand/3rd_view/on_site/idle_wpn_loby_8',
]

SPAS_DELTA = (1.1347510709086225e-05, -3.755681798936483e-05, -6.740544736156245e-02)
FINGERS = ('Thumb', 'Index', 'Middle', 'Ring', 'Pinky')
HAND_PARTS = ('Hand',) + tuple(f'{f}{j}' for f in FINGERS for j in (1, 2, 3))
INDEX_LEN1 = 0.0395365
INDEX_LEN2 = 0.0296522

METRO_FOLDERS = ('sammy', 'stallion', 'shambler', 'valve', 'bastard', 'revolver', 'bulldog', 'ashot')
METRO_MODELS = {
    f'models/weapons/metro/{f}/metro_{f}{s}.skinned_model/render/export_properties'
    for f in METRO_FOLDERS
    for s in (('',) if f == 'stallion' else ('', '_bare'))
}

PISTOL_DELTAS = {
    'models/weapons/remodel_069/cz_75/cz_75.skinned_model/render/export_properties': (0.0062, 0.0, 0.0),
    'models/weapons/remodel_069/cz_75/cz_75_bare.skinned_model/render/export_properties': (0.0062, 0.0, 0.0),
    'models/weapons/remodel_069/pm/pm.skinned_model/render/export_properties': (0.0078, 0.0, 0.0),
    'models/weapons/remodel_069/pm/pm_bare.skinned_model/render/export_properties': (0.0078, 0.0, 0.0),
}

MP153_BIND_Z = {
    'zatvor': 0.44266,
    'nab': 0.04806,
    'safety_cap': 0.11896,
}


def dist(a, b):
    return math.sqrt(sum((x - y) ** 2 for x, y in zip(a, b)))


def make_bind_pose(bones):
    out = bytearray(struct.pack('<H', len(bones)))
    for name, pos, rot, scale in bones:
        out += name.encode() + b'\x00' + struct.pack('<9f', *pos, *rot, *scale)
    return bytes(out)


class SetBindPoseOp(unittest.TestCase):
    def test_updates_position_in_place_and_preserves_other_bytes(self):
        raw = make_bind_pose([
            ('offset', (0.0, 0.0, 0.0), (0.0, 0.0, 0.0), (1.0, 1.0, 1.0)),
            ('zatvor', (0.0, 0.0251, 0.31683), (-3.14159, 0.0, -3.14159), (1.0, 1.0, 1.0)),
        ])
        out = ce.set_bind_pose(raw, {
            'zatvor': {'from': [0.0, 0.0251, 0.31683], 'to': [0.0, 0.0251, 0.44266]},
        })
        self.assertEqual(len(out), len(raw))
        expected = make_bind_pose([
            ('offset', (0.0, 0.0, 0.0), (0.0, 0.0, 0.0), (1.0, 1.0, 1.0)),
            ('zatvor', (0.0, 0.0251, 0.44266), (-3.14159, 0.0, -3.14159), (1.0, 1.0, 1.0)),
        ])
        self.assertEqual(out, expected)

    def test_refuses_stale_from_missing_bone_and_trailing_bytes(self):
        raw = make_bind_pose([
            ('zatvor', (0.0, 0.0251, 0.31683), (0.0, 0.0, 0.0), (1.0, 1.0, 1.0)),
        ])
        with self.assertRaises(ValueError):
            ce.set_bind_pose(raw, {'zatvor': {'from': [0.0, 0.0251, 0.99], 'to': [0.0, 0.0251, 0.44]}})
        with self.assertRaises(ValueError):
            ce.set_bind_pose(raw, {'missing': {'from': [0.0, 0.0, 0.0], 'to': [0.0, 0.0, 1.0]}})
        with self.assertRaises(ValueError):
            ce.set_bind_pose(raw + b'\x00', {'zatvor': {'from': [0.0, 0.0251, 0.31683], 'to': [0.0, 0.0251, 0.44]}})


class WeaponHoldPose(unittest.TestCase):
    def setUp(self):
        self.root = Path(__file__).resolve().parents[3]
        self.plan = json.loads(Path(__file__).with_name('weapon-hold-pose-1.json').read_text(encoding='utf-8'))

    def test_manifest_lists_edit_in_edit_section(self):
        lines = (self.root / 'release/content.tsv').read_text(encoding='utf-8').splitlines()
        rows = [l.split('\t') for l in lines if l and not l.startswith('#')]
        kinds = [r[0] for r in rows]
        idx = next(i for i, r in enumerate(rows) if r[0] == 'edit' and r[1] == 'weapon-hold-pose-1.json')
        self.assertNotIn('drop', kinds[:idx])

    def test_fort_401_uses_rifle_lobby_previews(self):
        sets = self.plan['set_value']
        self.assertEqual(len(sets), 1)
        edit = sets[0]
        self.assertEqual(edit['files'], ['gameplay/items/weapons/wpn_fort_401.options'])
        self.assertEqual(edit['path'], 'user_animations_in_place/preview')
        self.assertEqual(edit['value'], EXPECTED_FORT_PREVIEW)

    def test_set_bind_pose_covers_benelli_shambler_and_spas(self):
        ops = self.plan['set_bind_pose']
        self.assertEqual(len(ops), 14)
        files = {e['file'] for e in ops}
        benelli = [f for f in files if '/benelli_m4' in f]
        shambler = [f for f in files if '/metro/shambler/' in f]
        spas = [f for f in files if '/spas_12' in f]
        self.assertEqual(len(benelli), 6)
        self.assertEqual(len(shambler), 2)
        self.assertEqual(len(spas), 6)
        for e in ops:
            for bname, spec in e['bones'].items():
                self.assertIn(bname, MP153_BIND_Z)
                self.assertAlmostEqual(spec['to'][2], MP153_BIND_Z[bname], delta=1e-4)

    def test_spas_12_all_six_bodies_shift_hands_rigidly_and_keep_index_lengths(self):
        by_file = {}
        for edit in self.plan['set_entry']:
            self.assertEqual(edit['list'], 'locators')
            if edit['file'] in EXPECTED_SPAS_MODELS:
                by_file.setdefault(edit['file'], {})[edit['where']['name']] = edit

        self.assertEqual(set(by_file), EXPECTED_SPAS_MODELS)
        expected_hand_locators = {
            f'{side}{part}{suffix}'
            for side in ('Right', 'Left')
            for suffix in ('_idle', '_lobby')
            for part in HAND_PARTS
        }
        expected_all = expected_hand_locators | {'barrel_point'}

        for model, edits in by_file.items():
            with self.subTest(model=model):
                self.assertEqual(set(edits), expected_all)
                for name in expected_hand_locators - {'RightIndex1_lobby', 'RightIndex2_lobby', 'RightIndex3_lobby'}:
                    edit = edits[name]
                    self.assertEqual(set(edit['to']), {'position'})
                    for a, b, d in zip(edit['from']['position'], edit['to']['position'], SPAS_DELTA):
                        self.assertAlmostEqual(b - a, d, delta=1e-7)
                idx1 = edits['RightIndex1_lobby']['to']['position']
                idx2 = edits['RightIndex2_lobby']['to']['position']
                idx3 = edits['RightIndex3_lobby']['to']['position']
                for a, b, d in zip(edits['RightIndex1_idle']['from']['position'], idx1, SPAS_DELTA):
                    self.assertAlmostEqual(b - a, d, delta=1e-7)
                self.assertAlmostEqual(dist(idx1, idx2), INDEX_LEN1, delta=1e-5)
                self.assertAlmostEqual(dist(idx2, idx3), INDEX_LEN2, delta=1e-5)
                self.assertAlmostEqual(edits['barrel_point']['to']['position'][2], -0.65052, delta=1e-4)

    def test_ak74_tactical_all_32_bodies_refit_lobby_index(self):
        by_file = {}
        for edit in self.plan['set_entry']:
            if '/ak74_tactical' in edit['file']:
                by_file.setdefault(edit['file'], {})[edit['where']['name']] = edit
        self.assertEqual(len(by_file), 32)
        for model, edits in by_file.items():
            with self.subTest(model=model):
                self.assertEqual(set(edits), {'RightIndex1_lobby', 'RightIndex2_lobby', 'RightIndex3_lobby'})
                p1 = edits['RightIndex1_lobby']['to']['position']
                p2 = edits['RightIndex2_lobby']['to']['position']
                p3 = edits['RightIndex3_lobby']['to']['position']
                self.assertAlmostEqual(dist(p1, p2), INDEX_LEN1, delta=1e-5)
                self.assertAlmostEqual(dist(p2, p3), INDEX_LEN2, delta=1e-5)

    def test_metro_eight_weapons_add_complete_right_lobby_and_rigid_shifts(self):
        added = {}
        for edit in self.plan['add_entry']:
            added.setdefault(edit['files'], {})[edit['values']['name']] = edit['values']
        self.assertEqual(set(added), METRO_MODELS)
        expected_right_lobby = {f'Right{part}_lobby' for part in HAND_PARTS}
        for model, entries in added.items():
            with self.subTest(model=model):
                self.assertEqual(set(entries), expected_right_lobby)
                p1 = entries['RightIndex1_lobby']['position']
                p2 = entries['RightIndex2_lobby']['position']
                p3 = entries['RightIndex3_lobby']['position']
                self.assertAlmostEqual(dist(p1, p2), INDEX_LEN1, delta=1e-5)
                self.assertAlmostEqual(dist(p2, p3), INDEX_LEN2, delta=1e-5)

        # Every set_entry shift on Metro models shifts all 16 parts of a hand rigidly by the same delta.
        metro_sets = {}
        for edit in self.plan['set_entry']:
            if edit['file'] in METRO_MODELS:
                metro_sets.setdefault(edit['file'], {})[edit['where']['name']] = edit
        for model, edits in metro_sets.items():
            for side in ('Right', 'Left'):
                for suf in ('_idle', '_lobby'):
                    group = [f'{side}{part}{suf}' for part in HAND_PARTS if f'{side}{part}{suf}' in edits]
                    if not group:
                        continue
                    self.assertEqual(len(group), 16, (model, side, suf))
                    ref = [b - a for a, b in zip(edits[group[0]]['from']['position'], edits[group[0]]['to']['position'])]
                    for name in group[1:]:
                        cur = [b - a for a, b in zip(edits[name]['from']['position'], edits[name]['to']['position'])]
                        for x, y in zip(ref, cur):
                            self.assertAlmostEqual(x, y, delta=1e-6)

    def test_cz_75_and_pm_shift_hands_in_x_and_preserve_index_lengths(self):
        by_file = {}
        for edit in self.plan['set_entry']:
            if edit['file'] in PISTOL_DELTAS:
                by_file.setdefault(edit['file'], {})[edit['where']['name']] = edit
        self.assertEqual(set(by_file), set(PISTOL_DELTAS))
        for model, delta in PISTOL_DELTAS.items():
            edits = by_file[model]
            with self.subTest(model=model):
                for name, edit in edits.items():
                    if name in ('RightIndex1_lobby', 'RightIndex2_lobby', 'RightIndex3_lobby'):
                        continue
                    for a, b, d in zip(edit['from']['position'], edit['to']['position'], delta):
                        self.assertAlmostEqual(b - a, d, delta=1e-6)
                p1 = edits['RightIndex1_lobby']['to']['position']
                p2 = edits['RightIndex2_lobby']['to']['position']
                p3 = edits['RightIndex3_lobby']['to']['position']
                self.assertAlmostEqual(dist(p1, p2), INDEX_LEN1, delta=1e-5)
                self.assertAlmostEqual(dist(p2, p3), INDEX_LEN2, delta=1e-5)


if __name__ == '__main__':
    unittest.main()
