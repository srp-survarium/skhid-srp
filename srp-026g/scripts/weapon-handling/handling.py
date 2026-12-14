"""Another build's first-person weapon handling on 0.26g's own movement clips
(docs/notes/weapon-handling-021.md).

A first-person clip of 0.26g is made from two clips of one slot of a
`user_animations` set:

- the body clip 0.26g plays there today (`body`): every byte of it stays but
  the tracks of the handling bones, so its length, its events, its root
  motion, the eye (`Item`), the hips and the legs are 0.26g's;
- the donor build's first-person clip of that slot (`donor`, 0.21d's): where its chest, its gun and its hands are in its view, each
  taken as a move from the donor's own stance and put on 0.26g's stance in
  0.26g's view (`Retarget.sample`).

The donors' first views have a body of their own above the hips: the chest
stands still under the eye while the legs run, and the gun and the arms move
before it. So the made clip turns the spine toward that chest (as far as
0.26g's hips let it, nothing stretched), puts the gun (`Weapon`, a child of
`Root`) in the view as the donor moves it about its grip, bends the arms onto
the hands' places on the gun, and gives the clavicles, the fingers and the
roll bones the donor's own turns.

A donor is read on its own rig (`Rig`: its bones' parents and where its
camera is): 0.21d hangs `Weapon` from the right clavicle and looks from the
`Head` bone, 0.26g hangs it from `Root` and looks from `Item`.

A set whose guns stand on a hands clip of their own (0.26g's pistols: the
rifles' stance with the pistol's hands clip added) is retargeted with one such
clip as its reference (`added`), and the donor with its own (`donor_added`,
0.21d's pistols): the poses are matched with them added, and the made tracks
are those poses less ours.

The second set (`Own`, `Layer`) is the donor's own clips, for a player who
plays the donor's set: each clip as the donor has it on 0.26g's rig, `Weapon`
where the donor holds it, `Item` (the eye) the donor's camera.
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


def item_eye(world):
    """0.26g's first-person camera: the bone `Item` (0.26g's computed_head_transform
    0x2DA4B0)."""
    return world[EYE]


def head_camera(world):
    """0.21d's first-person camera: the bone `Head` turned by create_rotation((0, pi/2, 0)) after
    create_rotation((0, 0, pi/2)) and lifted 10 cm along its own up axis (0.21d's
    base_player::computed_head_transform 0x1D57E4 reads "Head", calculated_head_matrix 0x24CC39 turns
    and lifts it). In 0.21d's first-person stance its axes are the model's, as `Item`'s are in 0.26g's."""
    m = matrix(clips.rotation([0.0, math.pi / 2, 0.0]) @ clips.rotation([0.0, 0.0, math.pi / 2]), [0.0, 0.0, 0.0])
    m = m @ world['Head']
    m[3, :3] += 0.1 * m[1, :3]
    return m


def handling_bones():
    """Every bone a made clip takes from the donor: their turns, and the gun's place too."""
    return [GUN, *SPINE] + [b for side in SIDES for b in (*solved(side), *carried(side))]


def matrix(r, p):
    m = np.eye(4)
    m[:3, :3], m[3, :3] = r, p
    return m


class Motion:
    """A clip read for evaluation: per bone nine channels (translation, XYZ turn, scale), its length in
    frames and its events. `event_header` is the size in bytes."""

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
    """A build's player rig: its bones' parents and its first-person camera (`eye`, a model-space 4x4
    of the bones' model-space 4x4s)."""

    def __init__(self, names, parents, eye=item_eye):
        self.names, self.parents, self.eye = names, parents, eye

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


def in_view(world, bone, eye):
    return world[bone] @ np.linalg.inv(eye)


def bend_in_view(world, chain, eye):
    """A chain's middle joint from its tip, in the eye's axes."""
    return (world[chain[1]][3, :3] - world[chain[2]][3, :3]) @ eye[:3, :3].T


class Stance:
    """A standing pose: the chest and the gun in the view, each hand on the gun, the chains' turns and
    bends in the view, and the carried bones' local turns."""

    def __init__(self, rig, local):
        world = rig.world(local)
        eye = rig.eye(world)
        chains = [SPINE] + [solved(s) for s in SIDES]
        self.chest = in_view(world, SPINE[2], eye)
        self.gun = in_view(world, GUN, eye)
        self.hand = {s: relative(world, s + 'Hand', GUN) for s in SIDES}
        self.seen = {s: in_view(world, s + 'Hand', eye) for s in SIDES}
        self.turn = {b: in_view(world, b, eye)[:3, :3] for chain in chains for b in chain[:2]}
        self.bend = {chain: bend_in_view(world, chain, eye) for chain in chains}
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


def swing(local, rig, bone, old_tip, new_tip):
    """Turn `bone` about its own origin by the shortest arc that points it at `new_tip` instead of
    `old_tip`: its roll about its own length stays (no turn at all when it points there already)."""
    world = rig.place(local, bone)
    origin, r = world[3, :3], world[:3, :3]
    unit = lambda v: v / np.linalg.norm(v)
    a0, a1 = unit(old_tip - origin), unit(new_tip - origin)
    x, y, z = np.cross(a0, a1)
    k = np.array([[0.0, -z, y], [z, 0.0, -x], [-y, x, 0.0]])
    turn = np.eye(3) + k + k @ k / (1.0 + float(np.dot(a0, a1)))
    set_world_turn(local, rig, bone, r @ turn.T)


def mixed(a, b, share):
    """A place and turn `share` of the way from `a` to `b` (4x4s), eased in and out."""
    w = share * share * (3.0 - 2.0 * share)
    out = np.eye(4)
    u, _, vt = np.linalg.svd((1.0 - w) * a[:3, :3] + w * b[:3, :3])
    out[:3, :3] = u @ vt
    out[3, :3] = (1.0 - w) * a[3, :3] + w * b[3, :3]
    return out


def solve_chain(local, rig, chain, place, turn, hint, hinged=True):
    """Two-bone IK from where the chain is: its first two bones reach `place` with their own lengths,
    the middle joint on the side of `hint`, then its tip takes `turn` (all model space). A place out
    of reach is neared as far as the chain goes. A hinged chain (an arm: its middle joint is a hinge)
    rolls its bones with the plane it bends in; the spine is not one: it is nearly straight, so that
    plane turns freely about it (stretched out, it is no plane at all), and its bones keep the roll
    they start with. Returns the reach as a share of the chain's length (past 1 the tip cannot be
    there)."""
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
    if hinged:
        aim(local, rig, upper, e0, middle, h0, end)
        aim(local, rig, fore, origin(tip), end, s, s)
    else:
        swing(local, rig, upper, e0, middle)
        swing(local, rig, fore, origin(tip), end)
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


def boots_down(rig, motion, grid=10):
    """Where each foot comes down in a loop: per side ('Left', 'Right') the moments (frames, on a
    `grid`th of a frame) at which its ankle (`Foot`) and toe both come within 1 cm of their lowest
    heights in the loop (room-acoustics.md, "Where the boots come down"; heights along the model's
    up axis, y)."""
    legs = rig.chain('LeftToe', 'RightToe')
    count = int(round(motion.length * grid))
    worlds = [rig.world(motion.local(i / grid, legs)) for i in range(count)]
    out = {}
    for side in SIDES:
        down = np.ones(count, dtype=bool)
        for bone in (side + 'Foot', side + 'Toe'):
            heights = np.array([world[bone][3, 1] for world in worlds])
            down &= heights - heights.min() < 0.01
        out[side] = [i / grid for i in range(count) if down[i] and not down[i - 1]]
    return out


def phase_shift(rig, body, donor, samples=96, donor_rig=None):
    """Where in the donor's loop (a share of it) the body clip's frame 0 is: the turn of the donor's loop
    under which its feet go most like the body's. A loop's foot cycle is both feet's places from the
    hips, each component about its mean and by its spread (one that moves under a centimetre in
    either clip is left out). Returns (shift, the likeness there, the likeness without a shift), a
    likeness being the mean product of the two cycles (1: the same)."""
    a, b = feet(rig, body, samples), feet(donor_rig or rig, donor, samples)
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


def donor_frame(t, length, donor_length, shift):
    """Align a loop to the foot cycle. A one-shot (shift=None) includes its final pose."""
    phase = t / length
    if shift is not None:
        phase = (phase + shift) % 1.0
    return phase * donor_length


class Made:
    """A made clip: `body` (the clip whose bytes it keeps), `sample(t)` (its local pose at frame t),
    `loops`; it makes the tracks of `bones` (their turns, and the places of `placed` too), sampled
    every `step` frames."""

    bones = tuple(handling_bones())
    placed = (GUN,)
    step = STEP

    def tracks(self):
        """The made tracks, {track index: (knots, points)}: sampled every `step` frames, each a curve
        through its samples with the samples' own slopes (clips.Channel.bezier). A loop's last sample
        is its first pose again, its angles on the turn the loop came round on (an arm near the XYZ
        turn's pole can come round a whole turn later: the same pose)."""
        loop = self.loops
        length = self.body.length
        count = int(round(length / self.step))
        times = [length * i / count for i in range(count + 1)]
        bones = self.bones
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
            if b in self.placed:
                series = [[row[b][1][c] for row in rows] for c in range(3)] + series
            first = 9 * index[b] + (0 if b in self.placed else 3)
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


class Retarget(Made):
    """One made clip: `body` (0.26g's clip of the slot) with the handling bones as `donor` (the donor
    build's first-person clip of the slot, on `donor_rig`, by default `rig`) moves them from
    `donor_stance` (the donor's stance clip, frame 0), on `stance` (0.26g's). `added`, `donor_added`:
    the set's reference hands clips (their frame 0) in 0.26g and in the donor, or None. `shift`: the
    donor's loop at the body's frame 0, a share of the loop (phase_shift). None for a one-shot."""

    def __init__(self, rig, body, donor, stance, donor_stance, added=None, shift=0.0, donor_rig=None,
                 donor_added=None):
        self.rig, self.body, self.donor, self.shift = rig, body, donor, shift
        self.donor_rig = donor_rig or rig
        self.added = added.local(0.0) if added is not None else {}
        self.donor_added = donor_added.local(0.0) if donor_added is not None else {}
        self.stance = Stance(rig, self.final(stance.local(0.0)))
        self.donor_stance = Stance(self.donor_rig, self.final(donor_stance.local(0.0), self.donor_added))
        self.reach = 0.0   # the longest reach of an arm over the samples, a share of its length
        self.short = 0.0   # the farthest the chest stays from 0.21d's place (0.26g's hips too far), m
        self.error = 0.0   # the made tracks' largest turn from the motion between two samples, radians
        self.away = 0.0    # the farthest the donor takes the other hand from its stance hold on the gun, m
        self.moved = 0.0   # the farthest the donor moves its gun's origin in its view from its stance, m
        self.turned = 0.0  # and turns it, radians

    def final(self, local, added=None):
        """A pose with the reference hands clip added (ours unless `added`): a bone's turn after the
        base's, places added (the engine's additive clip, docs/notes/weapon-hands.md)."""
        out = dict(local)
        for bone, (r, p) in (self.added if added is None else added).items():
            out[bone] = (local[bone][0] @ r, local[bone][1] + p)
        return out

    def less_added(self, final, bone):
        if bone not in self.added:
            return final[bone]
        r, p = self.added[bone]
        return final[bone][0] @ r.T, final[bone][1] - p

    def sample(self, t):
        """The body clip's local pose at frame t with the handling bones retargeted."""
        rig, s0, s1 = self.rig, self.stance, self.donor_stance
        base = self.body.local(t)
        local = self.final(base)
        d_local = self.final(self.donor.local(donor_frame(t, self.body.length, self.donor.length, self.shift)), self.donor_added)
        ours, theirs = rig.world(local), self.donor_rig.world(d_local)
        eye, view = rig.eye(ours), self.donor_rig.eye(theirs)
        turn = eye[:3, :3]
        inv = np.linalg.inv

        def start(chain):
            # a chain starts as the donor holds it in the view, from its stance, on ours ...
            for bone in chain[:2]:
                set_world_turn(local, rig, bone, in_view(theirs, bone, view)[:3, :3] @ s1.turn[bone].T
                               @ s0.turn[bone] @ turn)

        def bend(chain, tip):
            # ... and bends where the donor's does, from its stance's bend, on ours
            return tip + (s0.bend[chain] + bend_in_view(theirs, chain, view) - s1.bend[chain]) @ turn

        # the chest: the donor's move from its stance, in the chest's own stance frame, on our stance
        chest = in_view(theirs, SPINE[2], view) @ inv(s1.chest) @ s0.chest @ eye
        start(SPINE)
        solve_chain(local, rig, SPINE, chest[3, :3], chest[:3, :3], bend(SPINE, chest[3, :3]), hinged=False)
        self.short = max(self.short, float(np.linalg.norm(rig.place(local, SPINE[2])[3, :3] - chest[3, :3])))
        # the gun: the donor's move from its stance about its grip (the grip hand's stance place on
        # the gun, the same point of a gun in both builds wherever each hangs it from `Weapon`)
        grip0, grip1 = s0.hand[GRIP], s1.hand[GRIP]
        held = in_view(theirs, GUN, view)
        self.moved = max(self.moved, float(np.linalg.norm(held[3, :3] - s1.gun[3, :3])))
        cosine = (np.trace(held[:3, :3] @ s1.gun[:3, :3].T) - 1) / 2
        self.turned = max(self.turned, math.acos(min(max(cosine, -1.0), 1.0)))
        gun = (inv(grip0) @ grip1 @ held @ inv(grip1 @ s1.gun) @ grip0 @ s0.gun) @ eye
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
                seen = in_view(theirs, chain[2], view)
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

    @property
    def loops(self):
        return self.shift is not None


def with_hands(local, hands):
    """A pose with a hands clip (its frame 0, local) added as the engine adds one: a bone's turn after
    the pose's, places added."""
    out = dict(local)
    for bone, (r, p) in hands.items():
        out[bone] = (local[bone][0] @ r, local[bone][1] + p)
    return out


def under(world, rig, bone, local):
    """A bone's local transform on `rig` (its parent from `local`) that puts it where `world` (4x4) is."""
    m = world @ np.linalg.inv(rig.place(local, rig.parents[bone]))
    return m[:3, :3], m[3, :3]


class Own(Made):
    """A clip of the second set: `clip`, the donor's own clip of a slot, as it is (its timing, events,
    root motion and every bone), on 0.26g's rig (`rig`; the donor's, `donor_rig`, hangs `Weapon` from
    the right clavicle, 0.26g's from `Root`): `Item` (the eye 0.26g looks and shoots from) the donor's
    camera, and `Weapon` where `grip` (0.26g's stance's hold of the grip hand on `Weapon`, a 4x4) puts
    it in the donor's grip hand, so that 0.26g's gun is in the hand where 0.26g holds it (the rifles
    are held alike in both builds; 0.21d's TT-33 hangs 20 cm further along `Weapon`, and its
    first-person pistol sprints and jumps leave `Weapon` 11 to 13 cm from the hand). `added`,
    `donor_added`: the hands clips 0.26g and the donor add over the slot (frame 0, or None); every bone
    either turns or moves is the donor's with its own added, less ours, so that 0.26g adding its own
    draws what the donor drew. `loop`: whether the clip loops. Sampled four times a frame: 0.21d's
    jumps swing the arms faster than a run."""

    placed = (GUN, EYE)
    step = 0.25

    def __init__(self, rig, clip, donor_rig, grip, added=None, donor_added=None, loop=True):
        self.rig, self.body, self.donor_rig, self.grip, self.loops = rig, clip, donor_rig, grip, loop
        self.added = added.local(0.0) if added is not None else {}
        self.donor_added = donor_added.local(0.0) if donor_added is not None else {}
        still = lambda r, p: np.allclose(r, np.eye(3), atol=1e-6) and np.allclose(p, 0.0, atol=1e-6)
        self.hands = tuple(b for b in clip.names if b not in self.placed
                           and not all(still(*hands[b]) for hands in (self.added, self.donor_added) if b in hands))
        self.bones = (*self.placed, *self.hands)
        self.error = 0.0

    def sample(self, t):
        local = self.body.local(t)
        drawn = with_hands(local, self.donor_added)
        world = self.donor_rig.world(drawn)
        out = dict(local)
        gun = np.linalg.inv(self.grip) @ world[GRIP + 'Hand']
        for bone, place in ((GUN, gun), (EYE, self.donor_rig.eye(world))):
            out[bone] = under(place, self.rig, bone, drawn)
        for bone in self.hands:
            out[bone] = drawn[bone]
        for bone in self.bones:
            if bone in self.added:
                r, p = self.added[bone]
                out[bone] = (out[bone][0] @ r.T, out[bone][1] - p)
        return out


class Layered:
    """An added clip (a state's, played over the movement) posed over a still pose: its own bytes,
    timing and events, and per bone the pose's turn then the clip's, places added."""

    def __init__(self, clip, pose):
        self.clip, self.pose = clip, pose
        self.raw, self.start, self.heads, self.tracks = clip.raw, clip.start, clip.heads, clip.tracks
        self.events, self.pads, self.names, self.length = clip.events, clip.pads, clip.names, clip.length

    def local(self, t, bones=None):
        return {b: (self.pose[b][0] @ r, self.pose[b][1] + p) for b, (r, p) in self.clip.local(t, bones).items()}

    def euler(self, bone, t):
        return self.clip.euler(bone, t)


class Layer(Made):
    """An added clip of the second set: `clip`, the donor's own (0.23h's punch, played over the
    movement), over `stance` (the donor's still clip it is made over, frame 0), on 0.26g's rig: every
    track the donor's own but `Weapon`'s and `Item`'s, which are the donor's gun and camera over the
    stance, less the stance's, each under its 0.26g parent. Over `Own`'s still clip (the stance
    itself) it draws what the donor drew. Its fist crosses the view in two frames: sampled four times
    a frame."""

    placed = (GUN, EYE)
    bones = placed
    step = 0.25
    loops = False

    def __init__(self, rig, clip, stance, donor_rig):
        self.rig, self.body, self.donor_rig, self.error = rig, clip, donor_rig, 0.0
        self.stance = stance.local(0.0)
        self.rest = self.places(self.stance)

    def places(self, local):
        world = self.donor_rig.world(local)
        return {bone: under(place, self.rig, bone, local) for bone, place in ((GUN, world[GUN]), (EYE, self.donor_rig.eye(world)))}

    def sample(self, t):
        out = self.body.local(t)
        posed = self.places(Layered(self.body, self.stance).local(t))
        for bone, (r, p) in posed.items():
            r0, p0 = self.rest[bone]
            out[bone] = (r0.T @ r, p - p0)
        return out


def made_clip(made):
    """The body clip's bytes with the made tracks (`made`, a `Made`) in place of its own."""
    body = made.body
    tracks = list(body.tracks)
    for i, track in made.tracks().items():
        tracks[i] = track
    out = bytes(ce.clip_bytes(body.start, body.heads, ce._spline_bytes(tracks), body.events, body.pads))
    ce.clip_follows(out, body.raw, body.names, made.bones, made.placed)
    return out
