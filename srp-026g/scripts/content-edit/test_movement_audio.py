"""Regression for a retimed footstep also moving the body's water splash."""
import unittest

import content_edit as editor
from test_reload_commit import clip


class MovementAudio(unittest.TestCase):
    def native(self, knots):
        source = bytearray(clip(24, [4]))  # An unrelated native sound channel.
        original = dict(name='player_sound_events', type=2, knots=knots, domains=[1, 0])
        editor.add_event_channel(source, editor.clip_parse(source)[3], original)
        return source, original

    def test_split_keeps_native_contacts_and_unrelated_channels(self):
        source, original = self.native([3, 12])
        target = dict(frames=24, channel='srp_movement_audio', knots=[2, 13], domains=[6, 5])
        result = editor.movement_sound_track(source, dict(frames=24, knots=[3, 12], domains=[1, 0]), target)
        before, after = editor.clip_parse(source), editor.clip_parse(result)
        self.assertEqual(before[2], after[2])
        self.assertEqual(before[3][0], after[3][0])
        body, audio = after[3][1:]
        self.assertEqual(body, dict(original, name='srp_body_contacts', domains=[8, 7]))
        self.assertEqual(audio, dict(name='srp_movement_audio', type=2, knots=[2, 13], domains=[6, 5]))

    def test_native_contacts_move_in_place(self):
        source, original = self.native([1, 10])
        old = dict(frames=24, knots=[1, 10], domains=[1, 0])
        target = dict(frames=24, channel='player_sound_events', knots=[8.5, 17.9], domains=[0, 1])
        result = editor.movement_sound_track(source, old, target)
        before, after = editor.clip_parse(source), editor.clip_parse(result)
        self.assertEqual(len(result), len(source))
        self.assertEqual((before[0], before[1], before[2], before[3][0]), (after[0], after[1], after[2], after[3][0]))
        self.assertEqual(after[3][1], dict(original, knots=editor.f32([8.5, 17.9]), domains=[0, 1]))
        for wrong in (dict(target, knots=[2, 8.5, 17.9], domains=[1, 0, 1]), dict(target, domains=[0, 5])):
            with self.assertRaises(ValueError):
                editor.movement_sound_track(source, old, wrong)
