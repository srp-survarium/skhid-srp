"""trim_clip_start: a played-once clip without its first frames (jump-takeoff-1.json)."""
import struct
import unittest

import content_edit as ce
from test_rotate_clip import NAMES, bezier_track, constant, evaluate, tracks


def clip(event=6.0):
    frames = range(25)
    root = [constant(0.0)] * 9
    root[1] = bezier_track([max(0.0, f - 6) * 0.1 for f in frames])  # the rise, from frame 6
    root[2] = bezier_track([0.11 * f for f in frames])  # the travel
    leg = [constant(0.0)] * 9
    leg[3] = bezier_track([0.02 * f * f for f in frames])
    start = ce.CLIP_HEAD.pack(2, 0, 0) + bytes(2 * ce.CLIP_BONE)
    channels = [dict(name='jump', type=2, knots=[event], domains=[4])]
    heads = [bytes(8) + struct.pack('<HBB', 1, 1, 2) + bytes(4)]
    return bytes(ce.clip_bytes(start, heads, ce._spline_bytes(root + leg), channels, []))


class Trim(unittest.TestCase):
    def test_the_rest_is_the_same_curves_sooner(self):
        source = clip()
        out, length, moved = ce.trim_clip_start(source, NAMES, 1.5)
        self.assertEqual((length, moved), (24.0, [('jump', 6.0, 4.5)]))
        self.assertEqual(ce.clip_end(ce.clip_parse(out)[2]), 22.5)
        old, new = tracks(source), tracks(out)
        for t in [x / 4 for x in range(91)]:
            self.assertAlmostEqual(evaluate(*new[1], t), evaluate(*old[1], t + 1.5), places=5)
            self.assertAlmostEqual(evaluate(*new[12], t), evaluate(*old[12], t + 1.5), places=5)
            # the root's travel re-based to its start: each step the same as before
            self.assertAlmostEqual(evaluate(*new[2], t) - evaluate(*new[2], 0),
                                   evaluate(*old[2], t + 1.5) - evaluate(*old[2], 1.5), places=5)
        self.assertAlmostEqual(evaluate(*new[2], 0), evaluate(*old[2], 0), places=6)

    def test_an_event_before_the_cut_is_refused(self):
        with self.assertRaises(ValueError):
            ce.trim_clip_start(clip(event=1.0), NAMES, 1.5)


if __name__ == '__main__':
    unittest.main()
