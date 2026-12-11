"""0.69d's first-person weapon handling on 0.26g's own movement clips
(docs/notes/weapon-handling-069.md).

A first-person clip of 0.26g is made from two clips of one slot of a
`user_animations` set:

- the body clip 0.26g plays there today (`body`): every byte of it stays but
  the tracks of the handling bones, so its length, its events, its root
  motion, the eye (`Item`), the hips and the legs are 0.26g's;
- 0.69d's first-person clip of that slot (`donor`): where its chest, its gun
  and its hands are in the view, each taken as a move from 0.69d's own stance
  and put on 0.26g's stance in 0.26g's view (`Retarget.sample`).

0.69d's first view has a body of its own above the hips: the chest stands
still under the eye while the legs run, and the gun and the arms move before
it. So the made clip turns the spine toward that chest (as far as 0.26g's
hips let it, nothing stretched), puts the gun (`Weapon`, a child of `Root`)
in the view as 0.69d moves it about its grip, bends the arms onto the hands'
places on the gun, and gives the clavicles, the fingers and the roll bones
0.69d's own turns.

A set whose guns stand on a hands clip of their own (0.26g's pistols: the
rifles' stance with the pistol's hands clip added) is retargeted with one such
clip as its reference (`added`): the poses are matched with it added, and the
made tracks are those poses less it.
"""
import bisect
import math
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'content-edit'))
sys.path.insert(0, str(HERE.parent / 'battery-hit'))
import content_edit as ce  # noqa: E402
import clips  # noqa: E402

EYE, GUN = 'Item', 'Weapon'
SPINE = ('Spin', 'Spin_1', 'Chest')
SIDES = ('Left', 'Right')
GRIP = 'Right'  # the hand whose hold the gun turns about
FINGERS = ('Thumb', 'Index', 'Middle', 'Ring', 'Pinky')
STEP = 0.5  # frames between two samples of a made track
# A hand the donor takes off the gun (a pistol's left hand in a sprint) is the body's, not the gun's:
# within HELD of its stance hold it is placed on the gun, from FREE on in the view, between them both.
HELD, FREE = 0.04, 0.15  # metres from its stance place on the gun


def solved(side):
    """An arm's chain: the solver turns these."""
    return (side + 'Arm', side + 'ForeArm', side + 'Hand')


def carried(side):
    """The bones that take the donor's own local turns."""
    return ([side + 'Clavicle', side + 'Arm_Roll', side + 'ForeArm_Roll']
            + [side + f + str(i) for f in FINGERS for i in (1, 2, 3)])


def handling_bones():
    """Every bone a made clip takes from the donor: their turns, and the gun's place too."""
    return [GUN, *SPINE] + [b for side in SIDES for b in (*solved(side), *carried(side))]


def matrix(r, p):
    m = np.eye(4)
    m[:3, :3], m[3, :3] = r, p
    return m


class Motion:
    """A clip read for evaluation: per bone nine channels (translation, XYZ turn, scale), its length in
    frames and its events. `event_header` is 12 for a 0.69d clip (0.26g's are 16)."""

    def __init__(self, raw, names, event_header=ce.CLIP_EVENT):
        self.raw = bytes(raw)
        bones = ce.CLIP_HEAD.unpack_from(raw, 0)[0]
        if bones != len(names):
            raise ValueError('a clip of %d bones on a rig of %d' % (bones, len(names)))
        self.names = names
        self.start, self.heads, tracks, self.events, self.pads = ce.clip_parse(raw, event_header=event_header)
        self.tracks = ce._spline_tracks(tracks)
        self.length = ce.clip_end(tracks)
        self.spans = []
        for knots, points in self.tracks:
            spans = clips.Channel(knots, points).spans()
            self.spans.append(([s for s, _ in spans], [c for _, c in spans], points[0], knots[-1]))

    def value(self, track, t):
        starts, coefficients, first, end = self.spans[track]
        if not starts:
            return first
        t = min(max(t, starts[0]), end)
        i = max(bisect.bisect_right(starts, t) - 1, 0)
        u, c = t - starts[i], coefficients[i]
        return u * (u * (u * c[3] + c[2]) + c[1]) + c[0]

    def local(self, t, bones=None):
        """Each bone's local (turn basis, translation) at frame t, row vectors as the engine's."""
        out = {}
        for i, name in enumerate(self.names):
            if bones is not None and name not in bones:
                continue
            v = [self.value(9 * i + c, t) for c in range(6)]
            out[name] = (clips.rotation(v[3:6]), np.array(v[:3]))
        return out

    def euler(self, bone, t):
        i = self.names.index(bone)
        return [self.value(9 * i + c, t) for c in (3, 4, 5)]


class Rig:
    def __init__(self, names, parents):
        self.names, self.parents = names, parents

    def world(self, local):
        """Model-space 4x4 of every bone of `local` (a bone whose parent is not in it stands as a root)."""
        out = {}
        for name in self.names:
            if name not in local:
                continue
            m = matrix(*local[name])
            parent = self.parents.get(name)
            out[name] = m @ out[parent] if parent in out else m
        return out

    def chain(self, *bones):
        """The bones and all their ancestors."""
        out = set()
        for b in bones:
            while b is not None and b not in out:
                out.add(b)
                b = self.parents.get(b)
        return out

    def place(self, local, bone):
        """A bone's 4x4 in model space."""
        return self.world({b: local[b] for b in self.chain(bone)})[bone]


def relative(world, bone, frame):
    return world[bone] @ np.linalg.inv(world[frame])


def bend_in_view(world, chain):
    """A chain's middle joint from its tip, in the eye's axes."""
    return (world[chain[1]][3, :3] - world[chain[2]][3, :3]) @ world[EYE][:3, :3].T


class Stance:
    """A standing pose: the chest and the gun in the view, each hand on the gun, the chains' turns and
    bends in the view, and the carried bones' local turns."""

    def __init__(self, rig, local):
        world = rig.world(local)
        chains = [SPINE] + [solved(s) for s in SIDES]
        self.chest = relative(world, SPINE[2], EYE)
        self.gun = relative(world, GUN, EYE)
        self.hand = {s: relative(world, s + 'Hand', GUN) for s in SIDES}
        self.seen = {s: relative(world, s + 'Hand', EYE) for s in SIDES}
        self.turn = {b: relative(world, b, EYE)[:3, :3] for chain in chains for b in chain[:2]}
        self.bend = {chain: bend_in_view(world, chain) for chain in chains}
        self.local = {b: local[b][0] for s in SIDES for b in carried(s)}


def set_world_turn(local, rig, bone, r):
    parent = rig.place(local, rig.parents[bone])
    local[bone] = (r @ parent[:3, :3].T, local[bone][1])


def aim(local, rig, bone, old_tip, new_tip, old_hint, new_hint):
    """Turn `bone` about its own origin so that it points at `new_tip` instead of `old_tip`, its roll
    kept by the plane of the hint (battery-hit/swing.py solve_arm's)."""
    world = rig.place(local, bone)
    origin, r = world[3, :3], world[:3, :3]
    unit = lambda v: v / max(np.linalg.norm(v), 1e-12)
    a0, a1 = unit(old_tip - origin), unit(new_tip - origin)
    n0, n1 = unit(np.cross(a0, old_hint - origin)), unit(np.cross(a1, new_hint - origin))
    f0, f1 = np.array([a0, n0, np.cross(a0, n0)]), np.array([a1, n1, np.cross(a1, n1)])
    set_world_turn(local, rig, bone, r @ (f0.T @ f1))


def mixed(a, b, share):
    """A place and turn `share` of the way from `a` to `b` (4x4s), eased in and out."""
    w = share * share * (3.0 - 2.0 * share)
    out = np.eye(4)
    u, _, vt = np.linalg.svd((1.0 - w) * a[:3, :3] + w * b[:3, :3])
    out[:3, :3] = u @ vt
    out[3, :3] = (1.0 - w) * a[3, :3] + w * b[3, :3]
    return out


def solve_chain(local, rig, chain, place, turn, hint):
    """Two-bone IK from where the chain is: its first two bones reach `place` with their own lengths,
    the middle joint on the side of `hint`, then its tip takes `turn` (all model space). A place out
    of reach is neared as far as the chain goes. Returns the reach as a share of the chain's length
    (past 1 the tip cannot be there)."""
    upper, fore, tip = chain
    origin = lambda bone: rig.place(local, bone)[3, :3]
    s, e0, h0 = origin(upper), origin(fore), origin(tip)
    l1, l2 = np.linalg.norm(e0 - s), np.linalg.norm(h0 - e0)
    d = place - s
    reach = float(np.linalg.norm(d)) / (l1 + l2)
    dist = float(np.clip(np.linalg.norm(d), abs(l1 - l2) + 1e-4, (l1 + l2) * 0.9999))
    dn = d / np.linalg.norm(d)
    along = (l1 * l1 - l2 * l2 + dist * dist) / (2 * dist)
    height = math.sqrt(max(l1 * l1 - along * along, 0.0))
    pole = hint - s
    pole = pole - dn * np.dot(pole, dn)
    pole /= max(np.linalg.norm(pole), 1e-9)
    middle, end = s + dn * along + pole * height, s + dn * dist
    aim(local, rig, upper, e0, middle, h0, end)
    aim(local, rig, fore, origin(tip), end, s, s)
    set_world_turn(local, rig, tip, turn)
    return reach


def feet(rig, motion, samples):
    """Both feet's places from the hips over a loop, `samples` rows of six."""
    legs = rig.chain('LeftFoot', 'RightFoot')
    rows = []
    for i in range(samples):
        world = rig.world(motion.local(motion.length * i / samples, legs))
        hip = world['Hip'][3, :3]
        rows.append(np.r_[world['LeftFoot'][3, :3] - hip, world['RightFoot'][3, :3] - hip])
    return np.array(rows)


def phase_shift(rig, body, donor, samples=96):
    """Where in the donor's loop (a share of it) the body clip's frame 0 is: the turn of the donor's loop
    under which its feet go most like the body's. A loop's foot cycle is both feet's places from the
    hips, each component about its mean and by its spread (one that moves under a centimetre in
    either clip is left out). Returns (shift, the likeness there, the likeness without a shift), a
    likeness being the mean product of the two cycles (1: the same)."""
    a, b = feet(rig, body, samples), feet(rig, donor, samples)
    keep = (a.std(axis=0) > 0.01) & (b.std(axis=0) > 0.01)
    a, b = ((x[:, keep] - x[:, keep].mean(axis=0)) / x[:, keep].std(axis=0) for x in (a, b))
    score = lambda k: float((a * np.roll(b, -k, axis=0)).mean())
    best = max(range(samples), key=score)
    return best / samples, score(best), score(0)


def nearest_euler(r, like):
    """The XYZ turn of basis `r` nearest to `like`: of the two triples that make a basis, each angle on
    the turn (2 pi) nearest to `like`'s."""
    x, y, z = clips.euler(r)
    best = None
    for triple in ((x, y, z), (x + math.pi, math.pi - y, z + math.pi)):
        fitted = [a + 2 * math.pi * round((b - a) / (2 * math.pi)) for a, b in zip(triple, like)]
        distance = sum((a - b) ** 2 for a, b in zip(fitted, like))
        if best is None or distance < best[0]:
            best = (distance, fitted)
    return best[1]


class Retarget:
    """One made clip: `body` (0.26g's clip of the slot) with the handling bones as `donor` (0.69d's
    first-person clip of the slot) moves them from `donor_stance` (0.69d's stance clip, frame 0), on
    `stance` (0.26g's). `added`: the set's reference hands clip (its frame 0), or None. `shift`: the
    donor's loop at the body's frame 0, a share of the loop (phase_shift)."""

    def __init__(self, rig, body, donor, stance, donor_stance, added=None, shift=0.0):
        self.rig, self.body, self.donor, self.shift = rig, body, donor, shift
        self.added = added.local(0.0) if added is not None else {}
        self.stance = Stance(rig, self.final(stance.local(0.0)))
        self.donor_stance = Stance(rig, donor_stance.local(0.0))
        self.reach = 0.0   # the longest reach of an arm over the samples, a share of its length
        self.short = 0.0   # the farthest the chest stays from 0.69d's place (0.26g's hips too far), m
        self.error = 0.0   # the made tracks' largest turn from the motion between two samples, radians
        self.away = 0.0    # the farthest the donor takes the other hand from its stance hold on the gun, m

    def final(self, local):
        """A pose with the reference hands clip added: a bone's turn after the base's, places added
        (the engine's additive clip, docs/notes/weapon-hands.md)."""
        out = dict(local)
        for bone, (r, p) in self.added.items():
            out[bone] = (local[bone][0] @ r, local[bone][1] + p)
        return out

    def less_added(self, final, bone):
        if bone not in self.added:
            return final[bone]
        r, p = self.added[bone]
        return final[bone][0] @ r.T, final[bone][1] - p

    def donor_frame(self, t):
        return ((t / self.body.length + self.shift) % 1.0) * self.donor.length

    def sample(self, t):
        """The body clip's local pose at frame t with the handling bones retargeted."""
        rig, s0, s1 = self.rig, self.stance, self.donor_stance
        base = self.body.local(t)
        local = self.final(base)
        d_local = self.donor.local(self.donor_frame(t))
        ours, theirs = rig.world(local), rig.world(d_local)
        eye, turn = ours[EYE], ours[EYE][:3, :3]
        inv = np.linalg.inv

        def start(chain):
            # a chain starts as the donor holds it in the view, from its stance, on ours ...
            for bone in chain[:2]:
                set_world_turn(local, rig, bone, relative(theirs, bone, EYE)[:3, :3] @ s1.turn[bone].T
                               @ s0.turn[bone] @ turn)

        def bend(chain, tip):
            # ... and bends where the donor's does, from its stance's bend, on ours
            return tip + (s0.bend[chain] + bend_in_view(theirs, chain) - s1.bend[chain]) @ turn

        # the chest: the donor's move from its stance, in the chest's own stance frame, on our stance
        chest = relative(theirs, SPINE[2], EYE) @ inv(s1.chest) @ s0.chest @ eye
        start(SPINE)
        solve_chain(local, rig, SPINE, chest[3, :3], chest[:3, :3], bend(SPINE, chest[3, :3]))
        self.short = max(self.short, float(np.linalg.norm(rig.place(local, SPINE[2])[3, :3] - chest[3, :3])))
        # the gun: the donor's move from its stance about its grip (the grip hand's stance place on
        # the gun, the same point of a gun in both builds wherever each hangs it from `Weapon`)
        grip0, grip1 = s0.hand[GRIP], s1.hand[GRIP]
        gun = (inv(grip0) @ grip1 @ relative(theirs, GUN, EYE) @ inv(grip1 @ s1.gun) @ grip0 @ s0.gun) @ eye
        gun_local = gun @ inv(ours[rig.parents[GUN]])
        local[GUN] = (gun_local[:3, :3], gun_local[3, :3])
        for side in SIDES:
            for bone in carried(side):
                local[bone] = (d_local[bone][0] @ s1.local[bone].T @ s0.local[bone], local[bone][1])
            chain = solved(side)
            # the hand's place on the gun: the donor's move from its stance's, on ours
            on_gun = relative(theirs, chain[2], GUN)
            hand = s0.hand[side] @ inv(s1.hand[side]) @ on_gun @ gun
            away = float(np.linalg.norm(on_gun[3, :3] - s1.hand[side][3, :3]))
            if side != GRIP and away > HELD:
                # off the gun: where the donor has it in the view, from its stance's place there, on ours
                seen = relative(theirs, chain[2], EYE)
                free = np.eye(4)
                free[:3, :3] = seen[:3, :3] @ s1.seen[side][:3, :3].T @ s0.seen[side][:3, :3] @ turn
                free[3, :3] = (seen[3, :3] - s1.seen[side][3, :3] + s0.seen[side][3, :3]) @ turn + eye[3, :3]
                hand = mixed(hand, free, min((away - HELD) / (FREE - HELD), 1.0))
            self.away = max(self.away, away if side != GRIP else 0.0)
            start(chain)
            self.reach = max(self.reach, solve_chain(local, rig, chain, hand[3, :3], hand[:3, :3],
                                                     bend(chain, hand[3, :3])))
        for bone in handling_bones():
            base[bone] = self.less_added(local, bone)
        return base

    def tracks(self, loop=True):
        """The handling bones' made tracks, {track index: (knots, points)}: sampled every STEP frames,
        each a curve through its samples with the samples' own slopes (clips.Channel.bezier). A loop's
        last sample is its first pose again, its angles on the turn the loop came round on (an arm
        near the XYZ turn's pole can come round a whole turn later: the same pose)."""
        length = self.body.length
        count = int(round(length / STEP))
        times = [length * i / count for i in range(count + 1)]
        bones = handling_bones()
        index = {b: self.body.names.index(b) for b in bones}
        like = {b: self.body.euler(b, 0.0) for b in bones}
        rows = []
        for i, t in enumerate(times):
            local = self.sample(t if i < count or not loop else 0.0)
            row = {}
            for b in bones:
                like[b] = nearest_euler(local[b][0], like[b])
                row[b] = (list(like[b]), list(local[b][1]))
            rows.append(row)
        out = {}
        for b in bones:
            series = [[row[b][0][c] for row in rows] for c in range(3)]
            if b == GUN:
                series = [[row[b][1][c] for row in rows] for c in range(3)] + series
            first = 9 * index[b] + (0 if b == GUN else 3)
            for c, values in enumerate(series):
                slopes = []
                for i in range(count + 1):
                    lo, hi = i - 1, i + 1
                    if loop:
                        # the loop's own slope at its ends: a sample's neighbours round the loop
                        turned = values[count] - values[0]
                        before = values[lo] if lo >= 0 else values[count - 1] - turned
                        after = values[hi] if hi <= count else values[1] + turned
                        slopes.append((after - before) / (2 * length / count))
                    else:
                        lo, hi = max(lo, 0), min(hi, count)
                        slopes.append((values[hi] - values[lo]) / (times[hi] - times[lo]))
                channel = clips.Channel.bezier(times, values, slopes)
                out[first + c] = (ce.f32(channel.knots), ce.f32(channel.points))
        # between two samples the tracks must be the motion too
        curves = {i: clips.Channel(*track) for i, track in out.items()}
        for i in range(count):
            t = (times[i] + times[i + 1]) / 2
            local = self.sample(t)
            for b in bones:
                made = clips.rotation([curves[9 * index[b] + c].evaluate(t) for c in (3, 4, 5)])
                cosine = (np.trace(made @ local[b][0].T) - 1) / 2
                self.error = max(self.error, math.acos(min(max(cosine, -1.0), 1.0)))
        return out


def stretched(body, length, intervals):
    """A still body clip made `length` frames long: every track must be one span that stays in place
    (its last knot goes to `length`), its time-sync intervals go to `intervals`, every other byte
    stays."""
    tracks = []
    for knots, points in body.tracks:
        if len(knots) != 5 or knots[:4] != [knots[0]] * 4 or max(points[:4]) - min(points[:4]) > 1e-5:
            raise ValueError('the stance clip moves: it cannot be stretched')
        tracks.append((knots[:4] + [float(length)], points))
    events = []
    for c in body.events:
        if c['name'] != ce.CLIP_INTERVALS or len(c['knots']) != len(intervals):
            raise ValueError('the stance clip has the event channel %s' % c['name'])
        events.append(dict(c, knots=[float(k) for k in intervals]))
    return bytes(ce.clip_bytes(body.start, body.heads, ce._spline_bytes(tracks), events, body.pads))


def made_clip(body, made):
    """`body`'s bytes with the tracks of `made` ({track index: (knots, points)}) in place of its own."""
    tracks = list(body.tracks)
    for i, track in made.items():
        tracks[i] = track
    out = bytes(ce.clip_bytes(body.start, body.heads, ce._spline_bytes(tracks), body.events, body.pads))
    ce.clip_follows(out, body.raw, body.names, handling_bones(), GUN)
    return out
