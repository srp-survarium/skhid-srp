"""movement_sound_track: a loop's native step contacts moved in place, nothing else of the clip."""
import unittest

import content_edit as editor
from test_reload_commit import clip


class MovementAudio(unittest.TestCase):
    def test_native_contacts_move_in_place(self):
        source = bytearray(clip(24, [4]))  # An unrelated native sound channel.
        original = dict(name='player_sound_events', type=2, knots=[1, 10], domains=[1, 0])
        editor.add_event_channel(source, editor.clip_parse(source)[3], original)
        old = dict(frames=24, knots=[1, 10], domains=[1, 0])
        target = dict(frames=24, channel='player_sound_events', knots=[8.5, 17.9], domains=[0, 1])
        result = editor.movement_sound_track(source, old, target)
        before, after = editor.clip_parse(source), editor.clip_parse(result)
        self.assertEqual(len(result), len(source))
        self.assertEqual((before[0], before[1], before[2], before[3][0]), (after[0], after[1], after[2], after[3][0]))
        self.assertEqual(after[3][1], dict(original, knots=editor.f32([8.5, 17.9]), domains=[0, 1]))
        for wrong in (dict(target, knots=[2, 8.5, 17.9], domains=[1, 0, 1]), dict(target, domains=[0, 5]),
                      dict(target, channel='srp_movement_audio'), dict(target, knots=[8.5, 24]),
                      dict(target, frames=18)):
            with self.assertRaises(ValueError):
                editor.movement_sound_track(source, old, wrong)
        with self.assertRaises(ValueError):
            editor.movement_sound_track(source, dict(old, knots=[2, 10]), target)
