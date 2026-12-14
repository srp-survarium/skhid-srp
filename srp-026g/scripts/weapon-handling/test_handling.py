"""Contract between the 0.21 movement source, the final edit and the offline viewer."""
import json
import struct
import unittest
from pathlib import Path

import numpy as np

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
        specific = {}
        for path, (folder, groups, slots) in spec.sets.items():
            dest = spec.dest(folder, make_pack.AK + 'stand/1st_view/run/forward')
            self.assertTrue(dest.startswith(check['at'] + folder + '/'))
            keys = {(s.group, s.index) for s in slots}
            self.assertEqual(len(keys), len(slots))
            self.assertEqual(len(keys), 85 if path == make_pack.RIFLES else 64)
            total += len(keys)
            for s in slots:
                group = groups.get(s.group, groups['stand'])
                variants = dict(make_pack.variants(folder, s, group))
                self.assertEqual(variants.pop(folder), group.added)
                if variants:
                    self.assertEqual((path, s.group), (make_pack.RIFLES, 'sprint'))
                    self.assertEqual(variants, {'pkp': preview.GUNS['pkp'][4]})
                    specific[s.index] = variants
                if s.group in ('sprint', 'jump'):
                    self.assertEqual(path, make_pack.RIFLES)
                    self.assertEqual(s.index, s.donor_index)
                else:
                    self.assertIn(s.group, groups)
                    direction, role = divmod(s.index, 6)
                    self.assertIn(direction, range(1, 9))
                    self.assertIn(role, (0, 1))
                    self.assertEqual(s.donor_index, 3 * direction + role)
        self.assertEqual(set(specific), {0, 2, 4})
        self.assertEqual(total + len(specific), check['count'])

    def test_only_the_pkp_sprint_views_change_in_the_copy_of_the_final_set(self):
        edits = Path(__file__).resolve().parent.parent / 'content-edit' / 'weapon-handling-pkp-1.json'
        data = json.loads(edits.read_text())
        copy, = data['copy']
        self.assertEqual(copy['files'], make_pack.RIFLES)
        self.assertEqual(copy['from'], make_pack.RIFLES)
        item, *views = data['set_string']
        self.assertEqual(item, {'file': 'gameplay/items/weapons/wpn_pkp_pecheneg.options',
                                'path': 'user_animations', 'from': make_pack.RIFLES, 'to': copy['to']})
        self.assertEqual(len(views), 3)
        for view, (index, suffix) in zip(views, [(0, ''), (2, '_right'), (4, '_left')]):
            name = make_pack.AK + 'stand/1st_view/sprint/sprint' + suffix
            self.assertEqual(view, {'file': copy['to'], 'path': f'sprint_hud[{index}]',
                                    'from': 'resources/' + make_pack.V021.dest('rifles', name),
                                    'to': 'resources/' + make_pack.V021.dest('pkp', name)})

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

    def test_a_stretched_spine_keeps_its_bones_roll(self):
        # Pack 3 rolled a stretched-out spine by the plane of its bend, which it does not have: Spin
        # came out half a turn about its own length from the body clip's and Chest half a turn back,
        # and every mix with a 0.26g clip (the gun-stock hit from a sprint) twisted the trunk.
        names = ['Hip', 'Spin', 'Spin_1', 'Chest']
        rig = handling.Rig(names, dict(zip(names[1:], names)))
        up = lambda turn=np.eye(3): (turn, np.array([0.0, 0.2, 0.0]))
        local = {'Hip': up(), 'Spin': up(), 'Spin_1': up(), 'Chest': up()}
        lean = handling.clips.rotation([0.3, 0.0, 0.1])
        far = rig.place(local, 'Spin')[3, :3] + np.array([0.0, 1.0, 0.0]) @ lean
        reach = handling.solve_chain(local, rig, handling.SPINE, far, np.eye(3), far + [0.0, 0.0, 1.0], hinged=False)
        self.assertGreater(reach, 1.0)
        spin, chest = rig.place(local, 'Spin'), rig.place(local, 'Chest')
        np.testing.assert_allclose(spin[:3, :3] @ spin[:3, :3].T, np.eye(3), atol=1e-12)
        np.testing.assert_allclose((chest[3, :3] - spin[3, :3]) / 0.4, [0.0, 1.0, 0.0] @ lean, atol=1e-3)
        # the shortest arc from up to the lean (the chain keeps a hair's bend), no half turn
        angle = np.arccos((np.trace(local['Spin'][0]) - 1) / 2)
        self.assertAlmostEqual(angle, np.arccos(([0.0, 1.0, 0.0] @ lean)[1]), delta=0.02)
        np.testing.assert_allclose(local['Spin_1'][0], np.eye(3), atol=0.04)

    def test_the_second_set_pairs_each_slot_with_the_donors_own(self):
        # 0.26g's groups hold six clips a direction (6d + r), 0.21d's three (3d + r): the move and the
        # fire clip of every direction, the idle's among them. 0.26g's sprint jumps are a jump and a
        # landing into a run (36 + 4k, 38 + 4k), 0.21d's a jump, a landing into a stop and one into a
        # run (36 + 6k, 38 + 6k, 40 + 6k). The looks stay 0.26g's.
        spec = make_pack.SET021
        for path, (folder, target, hands, pairs) in spec.sets.items():
            self.assertNotIn(target, (make_pack.RIFLES, make_pack.PISTOLS))
            self.assertEqual(len({(p.group, p.index) for p in pairs}), len(pairs))
            self.assertEqual(len(pairs), 105)
            moving = 'stand' if path == make_pack.RIFLES else 'bare'
            for p in pairs:
                self.assertIn(p.hands, hands)
                if p.group in ('stand', 'aimed_stand', 'crouch', 'aimed_crouch'):
                    direction, role = divmod(p.index, 6)
                    self.assertIn(role, (0, 1))
                    self.assertEqual((p.donor_index, p.hands, p.loop), (3 * direction + role, p.group, True))
                elif p.group == 'sprint':
                    self.assertEqual((p.index, p.hands, p.loop), (p.donor_index, moving, True))
                    self.assertIn(p.index, (0, 2, 4))
                else:
                    self.assertEqual((p.group, p.hands, p.loop), ("jump", moving, False))
                    k, r = divmod(p.index - 36, 4) if p.index >= 36 else (None, p.index % 4)
                    self.assertIn(r, (0, 2))
                    self.assertEqual(p.donor_index, p.index if k is None else 36 + 6 * k + {0: 0, 2: 4}[r])
            for name in ('ak/player/stand/1st_view/run/forward', 'ak/player/stand/3rd_view/run/forward'):
                self.assertTrue(spec.dest(folder, make_pack.CLIPS + name).startswith(make_pack.CLIPS + 'srp_set_021/' + folder + '/'))
        self.assertEqual(spec.variant_sets['pkp'][0], make_pack.RIFLES)

    def test_an_added_clip_is_posed_as_the_engine_adds_one(self):
        # a bone's turn after the still pose's, places added (bone_matrices_computer 0x3B2050)
        turn = handling.clips.rotation([0.3, -0.2, 0.1])
        added = handling.clips.rotation([0.0, 0.4, 0.0])

        class Clip:
            names, length, raw, start, heads, tracks, events, pads = ['Hip'], 30.0, b'', b'', [], [], [], []

            def local(self, t, bones=None):
                return {'Hip': (added, np.array([0.0, 0.1, 0.0]))}

        layered = handling.Layered(Clip(), {'Hip': (turn, np.array([0.0, 0.9, 0.2]))})
        r, p = layered.local(10.0)['Hip']
        np.testing.assert_allclose(r, turn @ added)
        np.testing.assert_allclose(p, [0.0, 1.0, 0.2])
        self.assertEqual(layered.length, 30.0)

    def test_the_preview_ignores_padding_after_the_last_bone_index(self):
        # A vertex with two influences, then two bytes of exporter padding.
        vertex = struct.pack('<3f4Bf20x', 0, 0, 0, 2, 1, 255, 254, 0.75)
        mesh = struct.pack('<III', 3, 4 + len(vertex), 1) + vertex + struct.pack('<III', 4, 4, 0)
        _, indices, weights, _ = preview.battery_rig.mesh_data(mesh)
        self.assertEqual(indices.tolist(), [[2, 1, 0, 0]])
        self.assertEqual(weights.tolist(), [[0.75, 0.25, 0, 0]])


if __name__ == '__main__':
    unittest.main()
