"""Scale gun kick and keep the Kedr's offset at its grip throughout a switch."""
import json
import struct
import unittest
from pathlib import Path

import content_edit as ce
from test_rotate_clip import bezier_track, constant, evaluate

NAMES = ['offset', 'zatvor']


def clip(offset_z=(0.0, 0.03, 0.01, 0.0, 0.0, 0.0)):
    offset = [constant(0.25)] * 9
    offset[2] = bezier_track([0.1 + v for v in offset_z])
    offset[3] = bezier_track([0.02, 0.01, -0.005, 0.0, 0.02, 0.02])
    bolt = [constant(0.0)] * 9
    bolt[2] = bezier_track([0.0, 0.1, 0.05, 0.0, 0.0, 0.0])
    channels = [dict(name='shoot', type=2, knots=[0.0], domains=[0])]
    heads = [bytes(8) + struct.pack('<HBB', 1, 1, 2) + bytes(4)]
    start = ce.CLIP_HEAD.pack(2, 1, 0) + bytes(2 * ce.CLIP_BONE)
    return bytes(ce.clip_bytes(start, heads, ce._spline_bytes(offset + bolt), channels, []))


class Scale(unittest.TestCase):
    def test_only_the_bone_moves_less(self):
        source = clip()
        out = ce.scale_bone_motion(source, NAMES, 'offset', 0.7)
        old, new = ce.clip_parse(source), ce.clip_parse(out)
        self.assertEqual((old[0], old[1], old[3]), (new[0], new[1], new[3]))  # header, events
        a, b = ce._spline_tracks(old[2]), ce._spline_tracks(new[2])
        self.assertEqual(a[6:], b[6:])  # scales and the other bone
        for (k, p), (k2, p2) in zip(a[:6], b[:6]):
            self.assertEqual((k, p[0], p[-1]), (k2, p2[0], p2[-1]))
            for t in (0.0, 0.5, 1.0, 2.5, 4.9):
                self.assertAlmostEqual(evaluate(k2, p2, t) - p[0], 0.7 * (evaluate(k, p, t) - p[0]), places=6)
            self.assertEqual(evaluate(k2, p2, 0.0), evaluate(k, p, 0.0))

    def test_draw_ends_in_the_grip_and_holster_starts_there(self):
        source = clip(offset_z=(0.45, 0.3, 0.21, 0.11, 0.05, 0.0))
        orig = ce.clip_parse(source)
        tracks = ce._spline_tracks(orig[2])
        plan = Path(__file__).with_name('kedr-switch-1.json')
        edits = json.loads(plan.read_text())['scale_bone_motion']
        endpoints = {'states/show/animations': -2, 'states/hide/animations': 0}
        self.assertCountEqual([e['clips'] for e in edits], endpoints)
        for edit in edits:
            self.assertEqual(edit['files'], 'gameplay/items/weapons/wpn_kedr.options')
            end = endpoints[edit['clips']]
            out = ce.clip_parse(ce.scale_bone_motion(source, NAMES, edit['bone'], edit['by'], edit['anchor']))
            self.assertEqual(orig[:2] + orig[3:], out[:2] + out[3:])
            scaled = ce._spline_tracks(out[2])
            self.assertEqual(scaled[6:], tracks[6:])
            for (knots, points), (k, p) in zip(tracks[:6], scaled[:6]):
                self.assertEqual(k, knots)
                self.assertEqual(p, [points[end]] * (len(points) - 1) + points[-1:])
                self.assertAlmostEqual(evaluate(k, p, 2.5), points[end])

    def test_refused(self):
        with self.assertRaises(ValueError):
            ce.scale_bone_motion(clip(), NAMES, 'offset', 0, 'later')
        with self.assertRaises(ValueError):
            ce.scale_bone_motion(clip(), ['Root', 'zatvor'], 'offset', 0.7)
        offset = [([0.0, 1.0, 2.0, 3.0, 4.0], [0.0, 0.1, 0.0, 0.0, -1e9])] * 9  # not clamped at its start
        start = ce.CLIP_HEAD.pack(1, 0, 0) + bytes(ce.CLIP_BONE)
        with self.assertRaises(ValueError):
            ce.scale_bone_motion(bytes(ce.clip_bytes(start, [], ce._spline_bytes(offset), [], [])), ['offset'], 'offset', 0.7)
        offset = [([0., 0., 0., 0., 1., 1.], [0., 0., 0., 0., 1., -1e9])] * 9
        with self.assertRaisesRegex(ValueError, 'final span'):
            ce.scale_bone_motion(bytes(ce.clip_bytes(start, [], ce._spline_bytes(offset), [], [])),
                                 ['offset'], 'offset', 0, 'last')


if __name__ == '__main__':
    unittest.main()
