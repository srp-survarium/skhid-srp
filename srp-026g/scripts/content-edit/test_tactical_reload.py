"""Deriving a tactical animation from a single reload, with the original empty clip kept."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import content_edit as ce
from test_content_edit import config, value
from test_rotate_clip import bezier_track, constant, evaluate


def clip(event, times, domains):
    motion = bezier_track([float(i % 6) for i in range(25)])
    tracks = ce._spline_bytes([motion] + [constant(0)] * 8)
    buf = bytearray(ce.CLIP_HEAD.pack(1, 0, 0) + bytes(ce.CLIP_BONE) + tracks)
    ce.add_event_channel(buf, [], dict(name=event, type=2, knots=times, domains=domains))
    return buf


class TacticalReload(unittest.TestCase):
    def test_motion_outside_the_cut_and_velocity_on_both_sides_of_each_join(self):
        source = clip('left_hand_ik', [1, 22], [2, 4])
        derived = ce.tactical_clip(source, 24, [9.5, 18.5], 4)
        old, new = (ce._spline_tracks(ce.clip_parse(b)[2])[0] for b in (source, derived))
        for i in range(77):
            t = i / 4
            if t <= 9.5 or t >= 13.5:
                self.assertAlmostEqual(evaluate(*new, t), evaluate(*old, t if t <= 9.5 else t + 5), places=5)
        for t in (9.5, 13.5):
            h = 0.0001
            left = (evaluate(*new, t) - evaluate(*new, t - h)) / h
            right = (evaluate(*new, t + h) - evaluate(*new, t)) / h
            self.assertAlmostEqual(left, right, places=3)
        self.assertEqual(ce.clip_parse(derived)[3][0]['knots'], [1, 17])

    def test_refuse_lost_hand_events_or_a_gap_in_the_sound_sequence(self):
        for channel in ('right_hand_corrector', 'sound_events'):
            with self.subTest(channel=channel), self.assertRaisesRegex(ValueError, 'cut'):
                ce.tactical_clip(clip(channel, [1, 12, 22], [0, 1, 2]), 24, [9, 18], 4)

    def test_conversion_through_the_editor_and_commit_event(self):
        # An IK event exactly at the end of the cut must survive on the return to idle.
        hands = clip('right_hand_ik', [1, 18], [2, 4])
        item = clip('sound_events', [1, 8, 12, 15], [0, 1, 2, 3])
        path = 'gameplay/items/weapons/wpn_test.options'
        cfg = config({
            'parameters': {'reload_time': 3., 'reload_empty_time': 4.},
            'states': {'reload': {
                'state_type': 303, 'user_animations': ['resources/animations/reload_hands'] * 4,
                'animations': ['resources/animations/reload_item'],
                'sounds': {'first_view': [[256, s] for s in ('cloth', 'mag_set', 'last1', 'last2')]}}},
            'ui_desc': {'props_list': [{'prop_id': p, 'prop_value': v}
                                      for p, v in [(15, '7'), (138, '3'), (105, '-5')]]}})
        files = {path: cfg, 'animations/reload_hands.b-spline': hands, 'animations/reload_item.b-spline': item,
                 'animations/reload_hands.bones_names': b'hands', 'animations/reload_item.bones_names': b'item'}
        spec = dict(file=path, frames=24, cut=[9, 18], blend=3, hands_sha256=hashlib.sha256(hands).hexdigest(),
                    item_sha256=hashlib.sha256(item).hexdigest())
        edits = dict(derive_tactical_reload=[spec], retime_reload=[dict(files=path)], reload_commit=[dict(files=path)])
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name, data in files.items():
                f = root / 'live' / name
                f.parent.mkdir(parents=True, exist_ok=True)
                f.write_bytes(data)
            (root / 'edit.json').write_text(json.dumps(edits))
            result = subprocess.run([sys.executable, ce.__file__, 'edit.json', 'live', 'out'],
                                    cwd=root, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            files.update({p.relative_to(root / 'out').as_posix(): p.read_bytes()
                          for p in (root / 'out').rglob('*') if p.is_file()})
        b = files[path]
        self.assertEqual(value(b, 'states/reload/state_type'), 314)
        self.assertEqual(ce.items_of(b, 'states/reload/user_animations'),
                         ['resources/animations/reload_hands_tactic', 'resources/animations/reload_hands'] * 4)
        self.assertAlmostEqual(ce.reload_clip_ratio(b, files.__getitem__), 4 / 3)
        self.assertAlmostEqual(float(ce.prop_text(b, 162)), 4 / 3)
        self.assertEqual(ce.prop_text(b, 105), '-5')
        self.assertEqual(files['animations/reload_hands_tactic.bones_names'], b'hands')
        self.assertEqual(files['animations/reload_item_tactic.bones_names'], b'item')
        self.assertEqual(files['animations/reload_hands.b-spline'], hands)
        hands_events = ce.clip_parse(files['animations/reload_hands_tactic.b-spline'])[3]
        self.assertEqual(hands_events[0]['knots'], [1, 12])
        clips = ce.items_of(b, 'states/reload/animations')
        self.assertEqual(clips, ['resources/animations/reload_item_tactic', 'resources/animations/reload_item'])
        for name, frames, sounds in zip(clips, (18, 24), ([1, 8], [1, 8, 12, 15])):
            _, _, tracks, events, _ = ce.clip_parse(files[name.removeprefix('resources/') + '.b-spline'])
            self.assertEqual(ce.clip_end(tracks), frames)
            self.assertEqual(events[0]['knots'], sounds)
            self.assertEqual(events[1], dict(name='reload_commit', type=2, knots=[8], domains=[1]))
