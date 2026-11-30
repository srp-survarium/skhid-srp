import struct
import unittest

import make_pack as pack


class CharacterAnimationTests(unittest.TestCase):
    def test_clip_calibration_only_edits_native_authored_speeds(self):
        rows = []
        for gait in pack.GAITS:
            for i, speed in enumerate([3, 3, 3, 2, 0, 2, 1, 1, 1]):
                for field, value in [('default', speed), ('desired', 10), ('minimal', 1)]:
                    rows.append(f'player.movement_speed.{field}.{gait}[{i}]\tf32:{value}')
        values = pack.authored_speeds('\n'.join(rows))
        groups = {'walk', 'walk_aim', 'crouch', 'crouch_aim'}
        expected = {f'player.movement_speed.default.{g}_{d}': {'float': v}
                    for g in groups for d, v in [('fwd', 3), ('side', 2), ('back', 1)]}
        expected['player.movement_speed.default.sprint_fwd'] = {'float': 3}
        self.assertEqual(values, expected)
        rows.append('player.movement_speed.default.sprint[2]\tf32:4')
        with self.assertRaisesRegex(ValueError, 'sprint fwd'):
            pack.authored_speeds('\n'.join(rows))

    def test_view_pairs_keep_each_direction_and_role(self):
        for suffix in ('', '_hud'):
            native = range(54)
            donor = range(81)
            for posture in pack.MOVEMENT:
                clips = pack.adapted(posture + suffix, donor, native)
                for direction in range(9):
                    start = direction * 6
                    self.assertEqual(clips[start:start + 6],
                                     list(range(direction * 9, direction * 9 + 6)))

    def test_only_locomotion_roles_are_replaced(self):
        self.assertEqual([i for i in range(12) if pack.movement_slot("stand_hud", i)],
                         [0, 2, 3, 6, 7, 8, 9])

    def test_sprint_direction_order_and_two_foot_takeoffs(self):
        donor = list(range(78))
        for start, extra in ((36, 60), (44, 72), (52, 66)):
            donor[start + 6] = donor[start + 2]
            for index in [*range(start + 1, start + 8, 2), *range(extra + 1, extra + 6, 2)]:
                donor[index] = f'look-{start}'
        for view in ('jump', 'jump_hud'):
            mapped = pack.adapted(view, donor, range(60))
            self.assertEqual(mapped[:36], list(range(36)))
            for start, extra in ((36, 60), (44, 72), (52, 66)):
                self.assertEqual(mapped[start:start + 8],
                                 [start, f'look-{start}', extra, start + 2,
                                  start + 4, f'look-{start}', extra + 2, extra + 4])

    def test_widen_two_event_headers_keeps_every_payload(self):
        # One bone, nine tracks, two different event channels. Relative offsets
        # are measured from each pointer word to that track or channel's knots.
        header = struct.pack('<HBB', 1, 2, 0)
        track = struct.pack('<Iff', 1, 11.0, 0.5)
        tracks = track * 9
        data = len(header) + 9 * 8
        track_start = data + 2 * 12
        bone = b''.join(struct.pack('<Q', track_start + len(track)*i - (4 + 8*i))
                        for i in range(9))
        first = struct.pack('<ff', 0., 11.) + b'\x01jump\x00\x00\x00'
        last = struct.pack('<f', 0.) + b'anim_intervals\x00\x00'
        start = track_start + len(tracks)
        events = (struct.pack('<QHBB', start - data, 2, 1, 0)
                  + struct.pack('<QHBB', start + len(first) - data - 12, 1, 0, 0))
        result, length = pack.widen_clip(header + bone + events + tracks + first + last, 1)
        self.assertEqual(length, 11.)
        self.assertEqual(result[data + 32:], tracks + first + last)
        for i in range(9):
            at = 4 + 8*i
            self.assertEqual(at + struct.unpack_from('<Q', result, at)[0],
                             track_start + 8 + len(track)*i)
        for i, offset in enumerate((0, len(first))):
            at = data + 16*i
            self.assertEqual(at + struct.unpack_from('<Q', result, at)[0], start + 8 + offset)
        channels = pack.ce.clip_parse(result)[3]
        self.assertEqual([c['name'] for c in channels], ['jump', 'anim_intervals'])
        self.assertEqual(channels[0]['domains'], [1])


if __name__ == '__main__':
    unittest.main()
