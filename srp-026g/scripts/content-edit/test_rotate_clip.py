"""rotate_clip: a looping clip started later (phase-aligned runs)."""
import math
import struct
import unittest

import content_edit as ce

LENGTH = 24.0


def bezier_track(values):
    """A track through values at frames 0..len-1 (the clips' Bezier form, slopes from neighbours)."""
    n = len(values) - 1
    knots, points = [0.0] * 4, [values[0]]
    for i in range(n):
        s0 = (values[(i + 1) % n] - values[(i - 1) % n]) / 2
        s1 = (values[(i + 2) % n] - values[i % n]) / 2
        points += [values[i] + s0 / 3, values[i + 1] - s1 / 3, values[i + 1]]
        knots += [float(i + 1)] * (3 if i < n - 1 else 1)
    return knots, points + [-1e9]


def constant(v):
    return [0.0, 0.0, 0.0, 0.0, LENGTH], [v] * 4 + [-1e9]


def evaluate(knots, points, t):
    segs = ce._bezier_segments(knots, points) or ce._general_segments(knots, points)
    for seg in segs:
        if seg[0] <= t <= seg[1]:
            a, b, (p0, p1, p2, p3) = seg
            u = (t - a) / (b - a)
            v = 1 - u
            return v ** 3 * p0 + 3 * v * v * u * p1 + 3 * v * u * u * p2 + u ** 3 * p3
    raise ValueError(t)


def clip(sound=(2.0, 14.0)):
    frames = range(25)
    root = [constant(0.0)] * 9
    root[0] = bezier_track([-1.795 * f / 24 for f in frames])  # object_movement x: the travel
    leg = [constant(0.0)] * 9
    leg[3] = bezier_track([0.4 * math.sin(2 * math.pi * f / 24) for f in frames])
    leg[1] = bezier_track([0.1 * math.cos(2 * math.pi * f / 24) ** 2 for f in frames])
    start = ce.CLIP_HEAD.pack(2, 0, 0) + bytes(2 * ce.CLIP_BONE)
    channels = [dict(name='anim_intervals', type=1, knots=[0.0, 12.0], domains=[1, 0]),
                dict(name='player_sound_events', type=2, knots=list(sound), domains=[1, 0])]
    heads = [bytes(8) + struct.pack('<HBB', 2, 2, c['type']) + bytes(4) for c in channels]
    return bytes(ce.clip_bytes(start, heads, ce._spline_bytes(root + leg), channels, []))


NAMES = ['object_movement', 'LeftFoot']


def tracks(b):
    return ce._spline_tracks(ce.clip_parse(b)[2])


class Rotate(unittest.TestCase):
    def test_a_whole_loop_is_the_same_clip(self):
        source = clip()
        for frames in (0, 24, 48):
            self.assertEqual(ce.rotate_clip(source, NAMES, frames), (source, [], 0.0))

    def test_poses_and_travel(self):
        source = clip()
        out, moved, seam = ce.rotate_clip(source, NAMES, 12)
        self.assertEqual(moved, [])  # half a loop: each knot lands on the other's frame
        self.assertLess(seam, 1e-6)
        old, new = tracks(source), tracks(out)
        for t in [x / 4 for x in range(97)]:
            for i in (10, 12):  # the leg's two moving channels
                self.assertAlmostEqual(evaluate(*new[i], t), evaluate(*old[i], (t + 12) % 24), places=5)
        travel = lambda tr: evaluate(*tr[0], 24) - evaluate(*tr[0], 0)
        self.assertAlmostEqual(travel(new), travel(old), places=5)
        self.assertAlmostEqual(evaluate(*new[0], 0), evaluate(*old[0], 0), places=6)
        # the root moves as before: its step over each frame is the old one's 12 frames on
        for t in range(24):
            step = lambda tr, a: evaluate(*tr[0], a + 1) - evaluate(*tr[0], a)
            self.assertAlmostEqual(step(new, t), step(old, (t + 12) % 24), places=5)
        channels = ce.clip_parse(out)[3]
        self.assertEqual(channels[0], ce.clip_parse(source)[3][0])  # the intervals stay
        self.assertEqual((channels[1]['knots'], channels[1]['domains']), ([2.0, 14.0], [0, 1]))  # each on its foot

    def test_there_and_back(self):
        source = clip()
        back = ce.rotate_clip(ce.rotate_clip(source, NAMES, 12)[0], NAMES, 12)[0]
        self.assertEqual(ce.clip_parse(back)[3], ce.clip_parse(source)[3])
        for a, b in zip(tracks(back), tracks(source)):
            for t in [x / 2 for x in range(49)]:
                self.assertAlmostEqual(evaluate(*a, t), evaluate(*b, t), places=5)

    def test_the_knots_keep_their_frames_and_each_its_foot(self):
        out, moved, _ = ce.rotate_clip(clip(), NAMES, 19)  # 2 -> 7 and 14 -> 19: kept at 2 and 14
        self.assertEqual(moved, [('player_sound_events', 7.0, 2.0), ('player_sound_events', 19.0, 14.0)])
        sound = ce.clip_parse(out)[3][1]
        self.assertEqual((sound['knots'], sound['domains']), ([2.0, 14.0], [1, 0]))
        out, moved, _ = ce.rotate_clip(clip(), NAMES, 7)  # 2 -> 19 (the right foot, 1), 14 -> 7 (the left, 0)
        sound = ce.clip_parse(out)[3][1]
        self.assertEqual((sound['knots'], sound['domains']), ([2.0, 14.0], [0, 1]))


if __name__ == '__main__':
    unittest.main()
