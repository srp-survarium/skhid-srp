"""Regression for a retimed footstep also moving the body's water splash."""
import unittest

import content_edit as editor
from test_reload_commit import clip


class MovementAudio(unittest.TestCase):
    def test_a_split_keeps_native_contacts_and_unrelated_channels(self):
        source = bytearray(clip(18, [4]))  # An unrelated native sound channel.
        original = dict(name='player_sound_events', type=2, knots=[3, 12], domains=[1, 0])
        editor.add_event_channel(source, editor.clip_parse(source)[3], original)
        target = dict(frames=18, channel='srp_movement_audio', knots=[2, 8, 14], domains=[5, 6, 5])
        result = editor.movement_sound_track(source, dict(frames=18, knots=[3, 12], domains=[1, 0]), target)
        before, after = editor.clip_parse(source), editor.clip_parse(result)
        self.assertEqual(before[2], after[2])
        self.assertEqual(before[3][0], after[3][0])
        body, audio = after[3][1:]
        self.assertEqual(body, dict(original, name='srp_body_contacts', domains=[8, 7]))
        self.assertEqual(audio, dict(name='srp_movement_audio', type=2, knots=[2, 8, 14], domains=[5, 6, 5]))
        # The domains the game plays nothing for (revision 79's sprint markers) are refused.
        with self.assertRaises(ValueError):
            editor.movement_sound_track(source, dict(frames=18, knots=[3, 12], domains=[1, 0]),
                                        dict(target, domains=[0, 1, 2]))

    def test_native_track_stays_as_the_base_has_it(self):
        source = bytearray(clip(18, [4]))
        editor.add_event_channel(source, editor.clip_parse(source)[3],
                                 dict(name='player_sound_events', type=2, knots=[1, 10], domains=[1, 0]))
        old = dict(frames=18, knots=[1, 10], domains=[1, 0])
        self.assertEqual(editor.movement_sound_track(source, old, dict(old, channel='player_sound_events')), bytes(source))
        with self.assertRaises(ValueError):
            editor.movement_sound_track(source, old, dict(old, channel='player_sound_events', knots=[1, 9]))
