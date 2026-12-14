"""Contract between the 0.21 movement source, its packs and the offline viewer."""
import struct
import unittest

import numpy as np

import handling
import make_pack
import preview
import steps_021


class Handling(unittest.TestCase):
    def test_only_movement_is_replaced(self):
        spec = make_pack.V021
        self.assertNotIn(handling.EYE, handling.handling_bones())
        total = 0
        specific = {}
        for path, (folder, groups, slots) in spec.sets.items():
            dest = spec.dest(folder, make_pack.AK + 'stand/1st_view/run/forward')
            self.assertTrue(dest.startswith('animations/single/weapons/srp_handling_021/' + folder + '/'))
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
        self.assertEqual(total + len(specific), 152)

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

    def test_a_rustle_knot_steps_on_the_foot_that_comes_down_nearest(self):
        # 0.21d's crouched walks (30 frames, knots 1 and 16): forward, left (a foot down twice), backward
        self.assertEqual(steps_021.step_feet([1.0, 16.0], {'Left': [2.4], 'Right': [17.8]}, 30), [0, 1])
        self.assertEqual(steps_021.step_feet([1.0, 16.0], {'Left': [4.8, 20.9], 'Right': [29.7]}, 30), [1, 0])
        self.assertEqual(steps_021.step_feet([1.0, 16.0], {'Left': [18.8], 'Right': [3.6]}, 30), [1, 0])
        # refused: a knot as near to both feet, a foot that never comes down, both knots on one foot
        for down in ({'Left': [2.0], 'Right': [0.0]}, {'Left': [2.4, 17.8], 'Right': []},
                     {'Left': [2.4, 16.5], 'Right': [9.0]}):
            with self.assertRaises(ValueError):
                steps_021.step_feet([1.0, 16.0], down, 30)

    def test_the_fire_clip_steps_as_its_move_clip_and_no_knot_moves(self):
        intervals = dict(name='anim_intervals', type=1, knots=[0.0, 15.0], domains=[1, 0])
        rustle = dict(name='player_sound_events', type=2, knots=[1.0, 16.0], domains=[2, 2])
        move = dict(path='m.b-spline', length=30.0, channels=[intervals, rustle])
        fire = dict(path='f.b-spline', length=30.0, channels=[intervals])
        steps, edits = steps_021.plan(move, fire, lambda path, knots: [0, 1])
        self.assertEqual(steps, dict(rustle, domains=[0, 1]))
        self.assertEqual(edits, [
            ('event_domains', {'file': 'm.b-spline', 'channel': 'player_sound_events', 'knots': [1.0, 16.0],
                               'from': [2, 2], 'to': [0, 1]}),
            ('add_event_channel', {'file': 'f.b-spline', 'from': [intervals], 'add': dict(rustle, domains=[0, 1])})])
        # a run's own feet stay as 0.21d names them; the aimed groups' one clip for both is one edit less
        run = dict(rustle, knots=[2.0, 14.0], domains=[1, 0])
        steps, edits = steps_021.plan(dict(move, channels=[intervals, run]), dict(move, channels=[intervals, run]), None)
        self.assertEqual((steps, edits), (run, []))
        for bad_fire in (dict(fire, length=24.0), dict(fire, channels=[dict(intervals, knots=[0.0, 12.0])]),
                         dict(fire, channels=[intervals, run])):
            with self.assertRaises(ValueError):
                steps_021.plan(dict(move, channels=[intervals, run]), bad_fire, None)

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
