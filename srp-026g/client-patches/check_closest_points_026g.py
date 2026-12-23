#!/usr/bin/env python3
"""Patch 470 (the Rust closest_points over crates/physics): btGjkPairDetector::getClosestPointsNonVirtual 0xD6CD0 of
the original exe and of the built one on the same inputs, on this machine's CPU (native_run_026g.py):

    python check_closest_points_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

Pairs of every shape the port knows (triangle, box, sphere, cylinder and capsule on each axis) and of a convex hull,
which the game's own function answers: a character's capsule and cylinder at a map's triangles, at the maps'
coordinates; any two shapes turned any way, apart, touching and inside each other; shapes and places that meet
exactly; flat, thin, tiny and huge ones; margins ignored; no penetration solver; a small largest distance.

Compared, bit for bit: every contact reported (normal, point, distance, which result), the detector's fields after
the call, the input and the shapes (unchanged), the caller's registers, stack and floating-point modes. Not compared:
the native simplex solver, which every user resets first and none reads after the call; the port keeps its own; and
which not-a-number an answer to broken numbers is. The original runs a second time with other bytes in that solver:
the answers that change are made of what the call before left there, those that end before the first point, and the
port's is the one a new solver gives (docs/PLAN-RUST-ENGINE.md, Differences). The built exe
given a place one bit off must be told from the original, or the check checks nothing.
Then the cycles of a call: the original, the built exe, and the built exe with the game's function back in place
(what players have without the patch)."""
import argparse
import math
import random
import struct
import sys
from collections import Counter
from pathlib import Path

import native_run_026g as native
import patch_026g as patch

CLOSEST_POINTS, PROLOGUE = 0xD6CD0, bytes.fromhex("558bec83e4f0")
DETECTOR_VTABLE, EPA_VTABLE = 0x9E4EAC, 0x9E47CC
BOX, TRIANGLE, HULL, SPHERE, CAPSULE, CYLINDER = 0, 1, 4, 8, 10, 13
VTABLES = {BOX: 0x9E4AFC, TRIANGLE: 0x9E4254, HULL: 0x9E50B4, SPHERE: 0x9E2FCC, CAPSULE: 0x9E48A4, CYLINDER: 0x9E4B9C}
NAMES = {BOX: "box", TRIANGLE: "triangle", HULL: "hull", SPHERE: "sphere", CAPSULE: "capsule", CYLINDER: "cylinder"}

DATA = 0x50000000
ADD, RESULT_VTABLE, RESULT, SOLVER, FRAME = (DATA + at for at in (0, 0x100, 0x200, 0x240, 0x1000))
# a case's frame: the contact reported, the detector, the input, the shapes, a hull's points; the simplex solver last
EVENT, DETECTOR, INPUT, SHAPE_A, SHAPE_B, POINTS_A, POINTS_B = 0, 0x40, 0xA0, 0x130, 0x1C0, 0x250, 0x2D0
SIMPLEX, FRAME_SIZE = 0x350, 0x4E0
#: m_equalVertexThreshold (+140h) at its default, 1e-4: nothing in the game sets another
THRESHOLD = 0x140
IDENTITY = ((1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0))


def simplex(left):
    """A simplex solver, its bytes from calls before `left`'s, over and over."""
    made = (left * (SIMPLEX // len(left) + 1))[:FRAME_SIZE - SIMPLEX]
    return made[:THRESHOLD] + struct.pack("<f", 0.0001) + made[THRESHOLD + 4:]


def memory():
    """What every case shares: the result's class, whose addContactPoint keeps what it is given, the penetration
    solver."""
    data = bytearray(0x1000 + FRAME_SIZE)
    # mov eax,[esp+4] / movups xmm0,[eax] / movups [normal],xmm0 / mov eax,[esp+8] / movups xmm0,[eax] /
    # movups [point],xmm0 / mov eax,[esp+0Ch] / mov [distance],eax / inc dword [count] / mov [this],ecx /
    # or ecx,-1 / or edx,-1 / or eax,-1 / xorps xmm0..7 / ret 0Ch
    at = lambda offset: struct.pack("<I", FRAME + EVENT + offset)
    add = (bytes.fromhex("8b442404 0f1000 0f1105") + at(0x10) + bytes.fromhex("8b442408 0f1000 0f1105") + at(0x20)
           + bytes.fromhex("8b44240c a3") + at(0x30) + bytes.fromhex("ff05") + at(0) + bytes.fromhex("890d") + at(4)
           + bytes.fromhex("83c9ff 83caff 83c8ff") + b"".join(bytes((0x0F, 0x57, 0xC0 | r * 9)) for r in range(8))
           + bytes.fromhex("c20c00"))
    data[:len(add)] = add
    data[0x100:0x110] = struct.pack("<4I", 0, 0, 0, ADD)
    data[0x200:0x204] = struct.pack("<I", RESULT_VTABLE)
    data[0x240:0x244] = struct.pack("<I", EPA_VTABLE)
    return bytes(data)


class Shape:
    def __init__(self, kind, dims=(0.0, 0.0, 0.0), margin=0.04, up=1, scaling=(1.0, 1.0, 1.0), corners=()):
        self.kind, self.dims, self.margin, self.up, self.scaling, self.corners = kind, dims, margin, up, scaling, corners

    def own_margin(self):
        if self.kind != SPHERE:
            return self.margin
        single = lambda v: struct.unpack("<f", struct.pack("<f", v))[0]
        return single(single(self.dims[0]) * single(self.scaling[0]))

    def reach(self):
        if self.kind in (TRIANGLE, HULL):
            return max(math.hypot(*c) for c in self.corners) + self.margin
        return math.hypot(*self.dims) + self.margin

    def bytes(self, points):
        head = struct.pack("<IiII4f4ff12xI12x", VTABLES[self.kind], self.kind, 0, 0, *self.scaling, 0.0, *self.dims, 0.0,
                           self.margin, self.up)
        if self.kind == TRIANGLE:
            head += b"".join(struct.pack("<4f", *c, 0.0) for c in self.corners)
        elif self.kind == HULL:
            head += bytes(0x84 - len(head)) + struct.pack("<iII", len(self.corners), 0, points)
        return head + bytes(0x90 - len(head))

    def points(self):
        made = b"".join(struct.pack("<4f", *c, 0.0) for c in self.corners) if self.kind == HULL else b""
        return made + bytes(0x80 - len(made))


class Case:
    def __init__(self, what, a, b, ta, tb, limit=1e36, ignore=False, solver=True, catch=True):
        self.what, self.a, self.b, self.ta, self.tb = what, a, b, ta, tb
        self.limit, self.ignore, self.solver, self.catch = limit, ignore, solver, catch

    def frame(self):
        event = b"\0" * 8 + b"\xCC" * 0x38
        # the fields a call writes hold other bytes before it, so one left as it was shows
        detector = struct.pack("<4I4f6I2fB3xfi3I", DETECTOR_VTABLE, 0, 0, 0, 9.0, 8.0, 7.0, 6.0,
                               SOLVER if self.solver else 0, FRAME + SIMPLEX, FRAME + SHAPE_A, FRAME + SHAPE_B, self.a.kind,
                               self.b.kind, self.a.own_margin(), self.b.own_margin(), self.ignore, 5.0, 77, 88, 99,
                               self.catch)
        transforms = b"".join(b"".join(struct.pack("<4f", *row, 0.0) for row in basis) + struct.pack("<4f", *origin, 0.0)
                              for basis, origin in (self.ta, self.tb))
        made = (event + detector + bytes(0x60 - len(detector)) + transforms + struct.pack("<f3I", self.limit, 0, 0, 0)
                + self.a.bytes(FRAME + POINTS_A) + self.b.bytes(FRAME + POINTS_B) + self.a.points() + self.b.points()
                + simplex(b"\0"))
        assert len(made) == FRAME_SIZE, hex(len(made))
        return made


def direction(rng):
    while True:
        v = [rng.gauss(0, 1) for _ in range(3)]
        size = math.hypot(*v)
        if size > 1e-3:
            return [c / size for c in v]


def turned(rng):
    """A rotation as the game has them: a unit quaternion's matrix, in floats."""
    q = [rng.gauss(0, 1) for _ in range(4)]
    size = math.sqrt(sum(c * c for c in q)) or 1.0
    a, b, c, w = (v / size for v in q)
    return ((1 - 2 * (b * b + c * c), 2 * (a * b - c * w), 2 * (a * c + b * w)),
            (2 * (a * b + c * w), 1 - 2 * (a * a + c * c), 2 * (b * c - a * w)),
            (2 * (a * c - b * w), 2 * (b * c + a * w), 1 - 2 * (a * a + b * b)))


def basis(rng):
    pick = rng.random()
    if pick < 0.35:
        return IDENTITY
    if pick < 0.55:                                            # a turn about the upright axis
        t = rng.uniform(-math.pi, math.pi)
        return ((math.cos(t), 0.0, math.sin(t)), (0.0, 1.0, 0.0), (-math.sin(t), 0.0, math.cos(t)))
    if pick < 0.6:                                             # a quarter turn
        return ((0.0, 0.0, 1.0), (0.0, 1.0, 0.0), (-1.0, 0.0, 0.0))
    return turned(rng)


def any_shape(rng, size=None):
    size = size or 10 ** rng.uniform(-1.5, 1.0)
    margin = rng.choice((0.04, 0.0, 0.01, size * rng.uniform(0, 0.3)))
    kind = rng.choice((TRIANGLE, BOX, SPHERE, CYLINDER, CAPSULE))
    if kind == TRIANGLE:
        corners = [[size * rng.uniform(-1, 1) for _ in range(3)] for _ in range(3)]
        return Shape(kind, margin=margin, corners=corners)
    if kind == SPHERE:
        return Shape(kind, (size * rng.uniform(0.05, 1), 0.0, 0.0), 0.0)
    dims, up = [size * rng.uniform(0.05, 1) for _ in range(3)], rng.randrange(3)
    if kind == CAPSULE:                                        # the radius on both other axes, and its margin
        radius = size * rng.uniform(0.05, 0.8)
        dims[(up + 1) % 3] = dims[(up + 2) % 3] = radius
        margin = rng.choice((radius, radius, margin))
    return Shape(kind, dims, margin, up)


def controller(rng):
    """The move test's capsule or cylinder at a triangle of a map, where the maps are, from inside to 1 m off."""
    centre = [rng.uniform(-300, 300), rng.uniform(-20, 40), rng.uniform(-300, 300)]
    size = 10 ** rng.uniform(-1.2, 1.5)
    corners = [[c + size * rng.uniform(-1, 1) for c in centre] for _ in range(3)]
    if rng.random() < 0.4:                                     # a level floor
        for c in corners:
            c[1] = centre[1]
    u, v = sorted((rng.random(), rng.random()))
    at = [corners[0][i] * u + corners[1][i] * (v - u) + corners[2][i] * (1 - v) for i in range(3)]
    radius, half = rng.choice(((0.35, 0.55), (0.35, 0.2), (0.3, 0.6), (rng.uniform(0.1, 0.6), rng.uniform(0.05, 1))))
    if rng.random() < 0.6:
        cast = Shape(CAPSULE, (radius, half, radius), radius)
    else:
        cast = Shape(CYLINDER, (radius - 0.04, half, radius - 0.04), 0.04)
    way = direction(rng)
    off = (abs(way[1]) * half + radius) * rng.choice((1.0, rng.uniform(0.0, 1.0), 1.0 + 0.1 * rng.random())) \
        + rng.choice((0.0, rng.uniform(0, 1)))
    origin = [a + w * off for a, w in zip(at, way)]
    triangle = Shape(TRIANGLE, margin=rng.choice((0.0, 0.04)), corners=corners)
    return Case("a character at a triangle", cast, triangle, (IDENTITY, origin), (IDENTITY, (0.0, 0.0, 0.0)),
                limit=rng.choice((1e36, 1e36, 4.0)))


def anywhere(rng):
    a, b = any_shape(rng), any_shape(rng)
    reach = a.reach() + b.reach()
    place = [rng.choice((0.0, rng.uniform(-200, 200))) for _ in range(3)]
    way, off = direction(rng), reach * rng.choice((rng.uniform(0, 0.4), rng.uniform(0.2, 0.8), rng.uniform(0.6, 1.5)))
    return Case("two shapes anywhere", a, b, (basis(rng), place), (basis(rng), [p + w * off for p, w in zip(place, way)]),
                limit=rng.choice((1e36, 1e36, (reach * rng.uniform(0, 1.2)) ** 2)), ignore=rng.random() < 0.15,
                solver=rng.random() > 0.08, catch=rng.random() > 0.2)


def exact(rng):
    """Shapes on a grid of halves: faces, edges and corners that meet exactly, the same shape twice at one place."""
    half = lambda low, high: rng.randrange(low, high) / 2
    def shape():
        kind = rng.choice((TRIANGLE, BOX, SPHERE, CYLINDER, CAPSULE))
        margin = rng.choice((0.0, 0.0, 0.5))
        if kind == TRIANGLE:
            return Shape(kind, margin=margin, corners=[[half(-3, 4) for _ in range(3)] for _ in range(3)])
        if kind == SPHERE:
            return Shape(kind, (half(0, 4), 0.0, 0.0), 0.0)
        dims, up = [half(0, 4) for _ in range(3)], rng.randrange(3)
        if kind == CAPSULE:
            dims[(up + 1) % 3] = dims[(up + 2) % 3] = margin = half(0, 3)
        return Shape(kind, dims, margin, up)
    a = shape()
    b = a if rng.random() < 0.15 else shape()
    turn = lambda: rng.choice((IDENTITY, IDENTITY, ((0.0, 0.0, 1.0), (0.0, 1.0, 0.0), (-1.0, 0.0, 0.0))))
    return Case("on a grid", a, b, (turn(), [half(-3, 4) for _ in range(3)]), (turn(), [half(-3, 4) for _ in range(3)]),
                ignore=rng.random() < 0.2, solver=rng.random() > 0.1, catch=rng.random() > 0.2)


def degenerate(rng):
    """Flat triangles, sizes near nothing, distances whose squares are under the smallest float."""
    tiny = lambda: rng.choice((0.0, 10 ** rng.uniform(-38, -3) * rng.choice((-1, 1))))
    a, b = any_shape(rng), any_shape(rng)
    pick = rng.randrange(4)
    if pick == 0:
        start, way = [rng.uniform(-2, 2) for _ in range(3)], direction(rng)
        b = Shape(TRIANGLE, margin=0.0, corners=[[s + w * t for s, w in zip(start, way)]
                                               for t in (0.0, rng.choice((0.0, 1.0)), rng.choice((0.0, 1.0, 2.0)))])
    elif pick == 1:
        scale = 10 ** rng.uniform(-20, -2)
        b = Shape(TRIANGLE, margin=0.0, corners=[[scale * rng.uniform(-1, 1) for _ in range(3)] for _ in range(3)])
        a = Shape(BOX, [abs(tiny()) for _ in range(3)], 0.0)
    elif pick == 2:
        a = Shape(SPHERE, (abs(tiny()), 0.0, 0.0), 0.0)
    return Case("degenerate", a, b, (basis(rng), [tiny() for _ in range(3)]), (basis(rng), [tiny() for _ in range(3)]),
                limit=rng.choice((1e36, 1.0, 1e-20)), ignore=rng.random() < 0.3, solver=rng.random() > 0.2,
                catch=rng.random() > 0.3)


def huge(rng):
    """Shapes from 10 m to 10 billion, deep in each other: a round one takes the penetration solver to its last
    vertex, and past 6.5e8 m its answer is refused (method 9)."""
    size = 10 ** rng.choice((rng.uniform(1, 4), rng.uniform(1, 10)))
    a, b = any_shape(rng, size), any_shape(rng, size * rng.uniform(0.2, 1))
    way, off = direction(rng), size * rng.choice((rng.uniform(0, 0.5), rng.uniform(0, 1.5)))
    return Case("huge", a, b, (basis(rng), (0.0, 0.0, 0.0)), (basis(rng), [w * off for w in way]),
                ignore=rng.random() < 0.1)


def broken(rng):
    """Infinite, huge and not-a-number places and sizes: the call must end, as the original's does."""
    case = anywhere(rng)
    odd = lambda: rng.choice((math.nan, math.inf, -math.inf, 1e19, -1e30, 3e38))
    for _ in range(rng.choice((1, 1, 2))):
        pick = rng.randrange(3)
        if pick == 0:
            case.ta = (case.ta[0], [odd() if rng.random() < 0.5 else v for v in case.ta[1]])
        elif pick == 1:
            case.b.dims = [odd() if rng.random() < 0.5 else v for v in case.b.dims]
            case.b.corners = [[odd() if rng.random() < 0.3 else v for v in c] for c in case.b.corners]
        else:
            case.tb = (tuple(tuple(odd() if rng.random() < 0.2 else v for v in r) for r in case.tb[0]), case.tb[1])
    case.what = "broken numbers"
    return case


def hull(rng):
    case = anywhere(rng)
    corners = [[rng.uniform(-1, 1) for _ in range(3)] for _ in range(rng.randrange(4, 9))]
    made = Shape(HULL, margin=0.04, corners=corners)
    if rng.random() < 0.5:
        case.a = made
    else:
        case.b = made
    case.what = "a hull (the game's function)"
    return case


def numbers(frame):
    """The frame with every not-a-number the same one: which of them an operation makes hangs on the order of its
    operands in the machine code, and nothing tells them apart."""
    return b"".join(b"\0\0\xC0\x7F" if word & 0x7FFFFFFF > 0x7F800000 else struct.pack("<I", word)
                    for word, in struct.iter_unpack("<I", frame))


def differences(cases, expected, got):
    """The cases whose runs differ, with what does."""
    found = []
    for number, (case, one, other) in enumerate(zip(cases, expected, got)):
        if case.what == "broken numbers":
            one, other = ((numbers(frame), left) for frame, left in (one, other))
        if one[0][:SIMPLEX] == other[0][:SIMPLEX] and native.keeps(one[1], 16) and native.keeps(other[1], 16):
            continue
        (a, left_a), (b, left_b) = one, other
        what = [name for name, start, end in (("contact", 0, DETECTOR), ("separating axis", 0x50, 0x60),
                                              ("separating distance", 0x84, 0x88), ("method", 0x88, 0x8C),
                                              ("iterations", 0x8C, 0x90), ("degenerate", 0x90, 0x94),
                                              ("the detector's other fields", 0x40, 0x50),
                                              ("the detector's other fields", 0x60, 0x84),
                                              ("the detector's other fields", 0x94, INPUT),
                                              ("input or shapes", INPUT, SIMPLEX)) if a[start:end] != b[start:end]]
        what += [f"registers of the {name}" for name, left in (("original", left_a), ("built", left_b))
                 if not native.keeps(left, 16)]
        found.append((number, what))
    return found


def show(case, one, other):
    floats = lambda frame, at, n: struct.unpack_from(f"<{n}f", frame, at)
    for name, (frame, left) in (("original", one), ("built", other)):
        count, _, normal, point, distance = struct.unpack_from("<I", frame)[0], 0, *(floats(frame, at, 4) for at in (0x10, 0x20)), floats(frame, 0x30, 1)[0]
        print(f"      {name}: contacts {count} normal {normal} point {point} distance {distance!r} axis "
              f"{floats(frame, 0x50, 4)} cached {floats(frame, 0x84, 1)[0]!r} method, iterations, degenerate "
              f"{struct.unpack_from('<iII', frame, 0x88)} registers {[hex(v) for v in left]}")
    print(f"      {NAMES[case.a.kind]} {case.a.dims} {case.a.margin} {case.a.corners} at {case.ta}, "
          f"{NAMES[case.b.kind]} {case.b.dims} {case.b.margin} {case.b.corners} at {case.tb}, limit {case.limit}, "
          f"ignore {case.ignore}, solver {case.solver}, catch {case.catch}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    parser.add_argument("--cases", type=int, default=120_000)
    parser.add_argument("--seed", type=int, default=470)
    args = parser.parse_args()
    original = args.original.read_bytes()
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section, late_join = (Path(p).read_bytes() for p in (patch.default_bin("section"), patch.late_join_bin()))
        built = bytes(patch.build(original, "section", section, None, late_join)[0])
    at = patch.file_offset(CLOSEST_POINTS)
    assert original[at:at + 6] == PROLOGUE and built[at] == 0xE9, built[at:at + 6].hex()
    without = built[:at] + PROLOGUE + built[at + 6:]

    rng = random.Random(args.seed)
    kinds = ((controller, 0.35), (anywhere, 0.32), (exact, 0.14), (degenerate, 0.12), (huge, 0.04), (hull, 0.02), (broken, 0.01))
    cases = [make(rng) for make, share in kinds for _ in range(int(args.cases * share))]
    runner = native.Runner()
    job = native.Job(CLOSEST_POINTS, (FRAME + DETECTOR, FRAME + INPUT, RESULT, 0), DATA, memory(), FRAME,
                     [case.frame() for case in cases])
    expected, got = runner.run(original, job), runner.run(built, job)
    # the original with what other calls left in its simplex solver
    left = random.Random(args.seed).randbytes(0x40).replace(b"\x7f", b"\x3f").replace(b"\xff", b"\xbf")
    other = runner.run(original, native.Job(job.entry, job.args, job.data, job.memory, job.frame,
                                            [f[:SIMPLEX] + simplex(left) for f in job.frames]))
    stale = Counter((case.what, *struct.unpack_from("<iII", a[0], 0x88)) for case, a, b in zip(cases, expected, other)
                    if a[0][:SIMPLEX] != b[0][:SIMPLEX])
    ways = Counter()
    for case, (frame, _) in zip(cases, expected):
        method, = struct.unpack_from("<i", frame, 0x88)
        ways[method, "contact" if frame[0] else "none"] += 1
    failed = differences(cases, expected, got)
    by = Counter((cases[n].what, ", ".join(sorted(set(what)))) for n, what in failed)
    print(f"{len(cases)} calls ({', '.join(f'{n} {w}' for w, n in Counter(c.what for c in cases).items())}); answers by "
          f"the method that gave them: {dict(sorted(ways.items()))}")
    for (group, what), count in by.most_common(20):
        print(f"  FAIL {count} of '{group}' differ in {what}")
    for n, what in failed[:6]:
        print(f"    case {n} ({cases[n].what}): {', '.join(what)}")
        show(cases[n], expected[n], got[n])

    print(f"  made of what the call before left in the original's solver: {sum(stale.values())} answers, by (what, "
          f"method, iterations, degenerate) {dict(stale)}")

    # shape A's place one bit off in the built exe's input: told apart, or the comparison is blind
    off, field = [], INPUT + 0x34
    some = range(0, int(args.cases * 0.67), 20)
    for n in some:
        frame = job.frames[n]
        word, = struct.unpack_from("<I", frame, field)
        off.append(frame[:field] + struct.pack("<I", word + 1) + frame[field + 4:])
    blind = runner.run(built, native.Job(job.entry, job.args, job.data, job.memory, job.frame, off))
    told = sum(expected[n][0][:INPUT] != b[0][:INPUT] for n, b in zip(some, blind))
    print(f"  a cast shape one bit higher is told from the original in {told} of {len(off)} calls")

    for what, chosen in (("a character at a triangle", None), ("two shapes anywhere", None)):
        frames = [f for f, c in zip(job.frames, cases) if c.what == what][:4000]
        timed = native.Job(job.entry, job.args, job.data, job.memory, job.frame, frames)
        cost = {name: runner.cycles(exe, timed) for name, exe in (("original", original), ("without the patch", without),
                                                                 ("built", built))}
        print(f"  cycles a call, {what}: " + ", ".join(f"{name} {value:.0f}" for name, value in cost.items()))
    if failed or told < len(off) // 2 or any(key[2] != 0 for key in stale):
        sys.exit(1)
    print(f"ok: the built exe's closest points are the original's, bit for bit, in all {len(cases)} calls")


if __name__ == "__main__":
    main()
