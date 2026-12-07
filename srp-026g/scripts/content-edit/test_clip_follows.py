"""clip_follows: a made first-person clip is its body clip but for the handling bones
(weapon-handling-069-1.json)."""
import struct
import unittest

import content_edit as ce
from test_rotate_clip import bezier_track, constant

NAMES = ['object_movement', 'Weapon', 'LeftArm']
BONES, PLACED = ['Weapon', 'LeftArm'], 'Weapon'


def clip(gun_x=0.1, gun_turn=0.0, arm_turn=0.3, arm_x=0.2, travel=-1.8, step=2.0, length=24.0):
    at = lambda knots: [k * length / 24.0 for k in knots]
    track = lambda t: (at(t[0]), t[1])
    root = [constant(0.0)] * 9
    root[0] = bezier_track([travel * f / 24 for f in range(25)])
    gun = [constant(0.0)] * 9
    gun[0], gun[3] = constant(gun_x), constant(gun_turn)
    arm = [constant(0.0)] * 9
    arm[0], arm[3] = constant(arm_x), constant(arm_turn)
    channels = [dict(name='anim_intervals', type=1, knots=at([0.0, 12.0]), domains=[1, 0]),
                dict(name='player_sound_events', type=2, knots=at([step, 14.0]), domains=[1, 0])]
    heads = [bytes(8) + struct.pack('<HBB', 2, 2, c['type']) + bytes(4) for c in channels]
    start = ce.CLIP_HEAD.pack(3, 0, 0) + bytes(3 * ce.CLIP_BONE)
    return bytes(ce.clip_bytes(start, heads, ce._spline_bytes([track(t) for t in root + gun + arm]), channels, []))


class Follows(unittest.TestCase):
    def follows(self, made, body=None):
        ce.clip_follows(made, clip() if body is None else body, NAMES, BONES, PLACED)

    def test_the_handling_bones_are_free(self):
        self.follows(clip())
        self.follows(clip(gun_x=0.3, gun_turn=1.0, arm_turn=-0.5))

    def test_a_handling_bone_other_than_the_gun_keeps_its_place(self):
        with self.assertRaisesRegex(ValueError, 'track 0 of LeftArm'):
            self.follows(clip(arm_x=0.25))

    def test_the_root_motion_and_the_events_are_the_body_clips(self):
        with self.assertRaisesRegex(ValueError, 'track 0 of object_movement'):
            self.follows(clip(travel=-1.9))
        with self.assertRaisesRegex(ValueError, 'player_sound_events'):
            self.follows(clip(step=3.0))

    def test_a_made_clip_of_another_length_is_the_body_clip_at_that_length(self):
        self.follows(clip(gun_turn=0.2, length=200.0), clip(length=36.0))
        with self.assertRaisesRegex(ValueError, 'player_sound_events'):
            self.follows(clip(step=3.0, length=200.0), clip(length=36.0))


if __name__ == '__main__':
    unittest.main()
