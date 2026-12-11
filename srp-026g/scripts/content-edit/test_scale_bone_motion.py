"""scale_bone_motion: one bone's motion scaled about the clip's first frame (gun-kick-1.json)."""
import struct
import unittest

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

    def test_refused(self):
        with self.assertRaises(ValueError):
            ce.scale_bone_motion(clip(), ['Root', 'zatvor'], 'offset', 0.7)
        offset = [([0.0, 1.0, 2.0, 3.0, 4.0], [0.0, 0.1, 0.0, 0.0, -1e9])] * 9  # not clamped at its start
        start = ce.CLIP_HEAD.pack(1, 0, 0) + bytes(ce.CLIP_BONE)
        with self.assertRaises(ValueError):
            ce.scale_bone_motion(bytes(ce.clip_bytes(start, [], ce._spline_bytes(offset), [], [])), ['offset'], 'offset', 0.7)


if __name__ == '__main__':
    unittest.main()
