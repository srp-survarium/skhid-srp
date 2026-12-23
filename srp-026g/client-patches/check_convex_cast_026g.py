#!/usr/bin/env python3
"""Patch 471 (the Rust convex_cast over crates/physics): btContinuousConvexCollision::calcTimeOfImpact 0xB9320 and
btTriangleConvexcastCallback::processTriangle 0xB8670 of the original exe and of the built one on the same inputs, on
this machine's CPU (native_run_026g.py):

    python check_convex_cast_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

The time of impact of a character's capsule or cylinder at a map's triangles, at the maps' coordinates, and of any two
shapes on a way from a point to another, turned the same at both ends, a little otherwise, or by up to half a turn;
starting clear, touching and inside; ways of no length, past the other shape and away from it; a convex hull, which the
game's own function answers; broken numbers. The same sweeps at one triangle of a mesh, for both classes of the game's
callback and one of the check's own: with the fractions a hit must be under at 1, at random, and at the hit's own
fraction, one bit above and one below it.

Compared, bit for bit: the answer, the cast's result (fraction, normal, point), every hit handed on (its object, part,
triangle, normal, point, fraction), the inputs (unchanged), the caller's registers, stack and floating-point modes. Not
compared: the vectors' unused fourth floats; the native simplex solver, which every user resets first; and which
not-a-number an answer to broken numbers is. The built exe given a place one bit off must be told from the original, or
the check checks nothing."""
import argparse
import math
import random
import struct
import sys
from collections import Counter
from pathlib import Path

import check_closest_points_026g as shapes
import native_run_026g as native
import patch_026g as patch

TIME_OF_IMPACT, PROCESS_TRIANGLE, PROLOGUE = 0xB9320, 0xB8670, bytes.fromhex("558bec83e4f0")
#: the C library's start-up (0x432F90) sets it where the CPU has SSE2: its arccosine is the double one then
SSE2_FLAG = 0xA2B40B8
RESULT_CLASS, MESH_BRIDGE, CONCAVE_BRIDGE = 0x9E47D8, 0x9E4820, 0x9E4830
DATA, FRAME, SOLVER = shapes.DATA, shapes.FRAME, shapes.SOLVER
#: the check's own code and classes, in the shared memory
ENTER, ADD_RESULT, RESULT_VTABLE, REPORT_HIT, OWN_VTABLE = (DATA + at for at in (0x300, 0x400, 0x500, 0x540, 0x640))
#: the hulls' points, in the shared memory
HULL_POINTS = DATA + 0x700
HULL = [[1.0, 0.2, 0.1], [-0.9, 0.1, 0.4], [0.2, 1.1, -0.3], [0.1, -0.8, 0.2], [-0.2, 0.3, 1.2], [0.3, -0.1, -0.7]]
# a time of impact's frame: the caster, its result, the three places, the shapes; the simplex solver last
CASTER, RESULT, FROM, TO, AT, SHAPE_A, SHAPE_B, SIMPLEX = 0, 0x20, 0xE0, 0x120, 0x160, 0x1A0, 0x230, 0x2C0
TOI_SIZE = SIMPLEX + 0x190
# a triangle's frame: the hit handed on, the sweep's result callback, the triangle, the callback, the shape
EVENT, CLOSEST, CORNERS, CALLBACK, SHAPE = 0, 0x60, 0x70, 0xA0, 0x190
TRIANGLE_SIZE = 0x220
HIT_FRACTION, CLOSEST_FRACTION = CALLBACK + 0xD0, CLOSEST + 4
OBJECT, PART, INDEX = 0x0B1EC700, 7, 4321


def enter(target):
    """The game's start-up flag, then the function."""
    code = bytes.fromhex("c705") + struct.pack("<II", SSE2_FLAG, 1) + b"\xE9"
    return code + struct.pack("<i", target - (ENTER + len(code) + 4))


def memory(target, size):
    data = bytearray(shapes.memory())
    data += bytes(max(0, 0x1000 + size - len(data)))
    at = lambda offset: struct.pack("<I", FRAME + EVENT + offset)
    keep = lambda source, offset: bytes.fromhex(source) + bytes.fromhex("0f1000 0f1105") + at(offset)
    word = lambda source, offset: bytes.fromhex(source) + b"\xA3" + at(offset)
    broken = bytes.fromhex("83c9ff 83caff 83c8ff") + b"".join(bytes((0x0F, 0x57, 0xC0 | r * 9)) for r in range(8))
    count = bytes.fromhex("ff05") + at(0)
    # addSingleResult(result, in_world_space): mov edx,[esp+4], then each field of the LocalConvexResult; fld1 / ret 8
    add = (bytes.fromhex("8b542404") + word("8b02", 4) + word("8b4204 8b00", 8) + word("8b4204 8b4004", 12)
           + keep("8d4210", 0x20) + keep("8d4220", 0x30) + word("8b4230", 0x40) + word("0fb6442408", 0x44)
           + b"\x89\x0D" + at(0x48) + count + broken + bytes.fromhex("d9e8 c20800"))
    # reportHit(normal, point, fraction, part, index) of the check's own class
    report = (keep("8b442404", 0x20) + keep("8b442408", 0x30) + word("8b44240c", 0x40) + word("8b442410", 8)
              + word("8b442414", 12) + b"\x89\x0D" + at(0x48) + count + broken + bytes.fromhex("d9e8 c21400"))
    vtable = lambda method: struct.pack("<4I", 0, 0, method, 0)
    for place, made in ((ENTER, enter(target)), (ADD_RESULT, add), (RESULT_VTABLE, vtable(ADD_RESULT)),
                        (REPORT_HIT, report), (OWN_VTABLE, vtable(REPORT_HIT)),
                        (HULL_POINTS, b"".join(struct.pack("<4f", *corner, 0.0) for corner in HULL))):
        assert len(made) <= 0x100 and not any(data[place - DATA:place - DATA + len(made)]), hex(place)
        data[place - DATA:place - DATA + len(made)] = made
    return bytes(data)


def transform(place):
    basis, origin = place
    return b"".join(struct.pack("<4f", *row, 0.0) for row in basis) + struct.pack("<4f", *origin, 0.0)


def times(a, b):
    return tuple(tuple(sum(a[r][k] * b[k][c] for k in range(3)) for c in range(3)) for r in range(3))


def turn(rng, angle):
    x, y, z = shapes.direction(rng)
    c, s = math.cos(angle), math.sin(angle)
    d = 1 - c
    return ((c + x * x * d, x * y * d - z * s, x * z * d + y * s), (y * x * d + z * s, c + y * y * d, y * z * d - x * s),
            (z * x * d - y * s, z * y * d + x * s, c + z * z * d))


def round_only(shape):
    """The game's cylinders are round; the port knows no others."""
    if shape.kind == shapes.CYLINDER:
        radius, half = shape.dims[2 if shape.up == 0 else 0], shape.dims[shape.up]
        shape.dims = [radius] * 3
        shape.dims[shape.up] = half
    return shape


class Sweep:
    def __init__(self, what, a, b, start, end, at, allowed):
        self.what, self.a, self.b, self.start, self.end, self.at, self.allowed = what, a, b, start, end, at, allowed

    def caster(self):
        caster = struct.pack("<5I", 0, FRAME + SIMPLEX, SOLVER, FRAME + SHAPE_A, FRAME + SHAPE_B) + bytes(12)
        result = struct.pack("<I", RESULT_CLASS) + b"\xCC" * 0xAC + struct.pack("<fIf", 1.0, 0, self.allowed) + bytes(4)
        simplex = shapes.simplex(b"\0")
        made = (caster + result + transform(self.start) + transform(self.end) + transform(self.at) + self.a.bytes(HULL_POINTS)
                + self.b.bytes(0) + simplex + bytes(0x190 - len(simplex)))
        assert len(made) == TOI_SIZE, hex(len(made))
        return made

    def callback(self, vtable, hit_fraction, closest):
        corners = b"".join(struct.pack("<4f", *c, 0.0) for c in self.b.corners)
        callback = (struct.pack("<4I", vtable, FRAME + SHAPE, 0, 0) + transform(self.start) + transform(self.end)
                    + transform(self.at) + struct.pack("<4f", hit_fraction, self.b.margin, self.allowed, 0.0)
                    + struct.pack("<2I", FRAME + CLOSEST, OBJECT))
        made = (bytes(CLOSEST) + struct.pack("<If2I", RESULT_VTABLE, closest, 0, 0) + corners + callback
                + bytes(SHAPE - CALLBACK - len(callback)) + self.a.bytes(0))
        assert len(made) == TRIANGLE_SIZE, hex(len(made))
        return made


def character(rng):
    """A controller's sweep at a triangle: a random way, or one at it."""
    case = shapes.controller(rng)
    way = [rng.gauss(0, 1) * rng.choice((0.0, 0.3, 1.0, 3.0)) for _ in range(3)]
    if rng.random() < 0.6:
        middle = [sum(c[i] for c in case.b.corners) / 3 for i in range(3)]
        way = [(m - o) * rng.uniform(0.5, 2.5) for m, o in zip(middle, case.ta[1])]
    return Sweep("a character", case.a, case.b, case.ta, (case.ta[0], [o + w for o, w in zip(case.ta[1], way)]), case.tb, 0.0)


def between(rng, what, a, b):
    reach, way = a.reach() + b.reach(), shapes.direction(rng)
    place = [rng.choice((0.0, rng.uniform(-200, 200))) for _ in range(3)]
    off, far = reach * rng.uniform(0.3, 2.0), rng.choice((0.0, 1.0, 1.0, 1.0, -1.0)) * rng.uniform(0.5, 2.5)
    aside = [reach * rng.uniform(-0.4, 0.4) if far else 0.0 for _ in range(3)]
    start = [p + w * off for p, w in zip(place, way)]
    end = [s - w * off * far + m for s, w, m in zip(start, way, aside)]
    first, pick = shapes.basis(rng), rng.random()
    if pick < 0.4:
        last = first
    elif pick < 0.55:
        last = times(turn(rng, 10 ** rng.uniform(-7, -2)), first)
    elif pick < 0.95:
        last = times(turn(rng, rng.uniform(0, 3.1)), first)
    else:
        last = times(turn(rng, math.pi), first)
    return Sweep(what, a, b, (first, start), (last, end), (shapes.basis(rng), place), rng.choice((0.0, 0.0, 0.0, 0.02)))


def anything(rng):
    size = 10 ** rng.uniform(-1, 0.7)
    a, b = (round_only(shapes.any_shape(rng, s)) for s in (size, size * rng.uniform(0.3, 3)))
    return between(rng, "any two shapes", a, b)


def triangle(rng):
    while True:
        sweep = anything(rng)
        if sweep.b.kind == shapes.TRIANGLE:
            sweep.what = "any shape"
            return sweep


def broken(rng, make):
    sweep = make(rng)
    odd = lambda v: rng.choice((math.nan, math.inf, -math.inf, 1e19, -1e30, 3e38)) if rng.random() < 0.3 else v
    pick = rng.randrange(3)
    if pick == 0:
        sweep.start = (sweep.start[0], [odd(v) for v in sweep.start[1]])
    elif pick == 1:
        sweep.end = (sweep.end[0], [odd(v) for v in sweep.end[1]])
    else:
        sweep.at = (sweep.at[0], [odd(v) for v in sweep.at[1]])
    sweep.what = "broken numbers"
    return sweep


def same(one, other, ignored, broken_numbers):
    """Two frames' bytes but the ranges ignored; every not-a-number the same one for broken numbers."""
    def seen(frame):
        frame = bytearray(frame)
        for start, end in ignored:
            frame[start:end] = bytes(end - start)
        return shapes.numbers(bytes(frame)) if broken_numbers else bytes(frame)
    return seen(one) == seen(other)


#: the fourth floats of the cast result's normal and point, then the simplex solver; those of the hit handed on
TOI_IGNORED = ((RESULT + 0x9C, RESULT + 0xA0), (RESULT + 0xAC, RESULT + 0xB0), (SIMPLEX, TOI_SIZE))
TRIANGLE_IGNORED = ((0x2C, 0x30), (0x3C, 0x40))


def compare(name, sweeps, expected, got, ignored, popped, answers):
    failed = []
    for n, (sweep, (a, left_a), (b, left_b)) in enumerate(zip(sweeps, expected, got)):
        what = [] if same(a, b, ignored, sweep.what == "broken numbers") else ["results"]
        if answers and left_a[0] & 0xFF != left_b[0] & 0xFF:
            what.append("the answer")
        what += [f"registers of the {exe}" for exe, left in (("original", left_a), ("built", left_b))
                 if not native.keeps(left, popped)]
        if what:
            failed.append((n, ", ".join(what)))
    for (group, what), count in Counter((sweeps[n].what, what) for n, what in failed).most_common(12):
        print(f"  FAIL {name}: {count} of '{group}' differ in {what}")
    for n, what in failed[:4]:
        s = sweeps[n]
        a, b = expected[n][0], got[n][0]
        words = [(hex(i), struct.unpack_from("<f", a, i)[0], struct.unpack_from("<f", b, i)[0])
                 for i in range(0, len(a) if ignored is TRIANGLE_IGNORED else SIMPLEX, 4) if a[i:i + 4] != b[i:i + 4]]
        print(f"    {n} ({s.what}): {what}; {shapes.NAMES[s.a.kind]} {s.a.dims} {s.a.margin} at "
              f"{shapes.NAMES[s.b.kind]} {s.b.dims} {s.b.margin}; (offset, original, built) {words[:8]}")
    return len(failed)


def one_bit_off(frame, at):
    word, = struct.unpack_from("<I", frame, at)
    return frame[:at] + struct.pack("<I", word + 1) + frame[at + 4:]


def bits(value, by):
    return struct.unpack("<f", struct.pack("<I", struct.unpack("<I", struct.pack("<f", value))[0] + by))[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    parser.add_argument("--cases", type=int, default=60_000)
    parser.add_argument("--seed", type=int, default=471)
    args = parser.parse_args()
    original = args.original.read_bytes()
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section, late_join = (Path(p).read_bytes() for p in (patch.default_bin("section"), patch.late_join_bin()))
        built = bytes(patch.build(original, "section", section, None, late_join)[0])
    for va in (TIME_OF_IMPACT, PROCESS_TRIANGLE):
        at = patch.file_offset(va)
        assert original[at:at + 6] == PROLOGUE and built[at] == 0xE9, (hex(va), built[at:at + 6].hex())
    rng, runner, failed, told = random.Random(args.seed), native.Runner(), 0, []

    # --- the time of impact
    sweeps = [make(rng) for make, share in ((character, 0.35), (anything, 0.6)) for _ in range(int(args.cases * share))]
    sweeps += [broken(rng, anything) for _ in range(args.cases // 50)]
    for _ in range(args.cases // 50):
        sweep = anything(rng)
        sweep.a = shapes.Shape(shapes.HULL, margin=0.04, corners=HULL)
        sweep.what = "a hull (the game's function)"
        sweeps.append(sweep)
    job = native.Job(ENTER, tuple(FRAME + at for at in (FROM, TO, AT, AT, RESULT)), DATA, memory(TIME_OF_IMPACT, TOI_SIZE),
                     FRAME, [sweep.caster() for sweep in sweeps], ecx=FRAME + CASTER)
    expected, got = runner.run(original, job), runner.run(built, job)
    hits = Counter((sweep.what, "hit" if left[0] & 0xFF else "none") for sweep, (_, left) in zip(sweeps, expected))
    turning = sum(sweep.start[0] != sweep.end[0] for sweep in sweeps)
    print(f"{len(sweeps)} times of impact, {turning} of turning shapes: {dict(sorted(hits.items()))}")
    failed += compare("time of impact", sweeps, expected, got, TOI_IGNORED, 0x14, True)
    some = [n for n in range(0, int(args.cases * 0.9), 20) if expected[n][1][0] & 0xFF]
    blind = runner.run(built, native.Job(job.entry, job.args, job.data, job.memory, job.frame,
                                         [one_bit_off(job.frames[n], FROM + 0x34) for n in some], ecx=job.ecx))
    told.append((sum(expected[n][0][RESULT:FROM] != b[0][RESULT:FROM] for n, b in zip(some, blind)), len(some)))

    # --- a mesh's triangle: first with every hit taken, then with the bounds around the hit's own fraction
    sweeps = [make(rng) for make, share in ((character, 0.6), (triangle, 0.4)) for _ in range(int(args.cases * share / 2))]
    sweeps += [broken(rng, character) for _ in range(args.cases // 100)]
    vtables = [rng.choice((MESH_BRIDGE, MESH_BRIDGE, CONCAVE_BRIDGE, OWN_VTABLE)) for _ in sweeps]
    triangle_job = lambda frames: native.Job(ENTER, (FRAME + CORNERS, PART, INDEX), DATA,
                                             memory(PROCESS_TRIANGLE, TRIANGLE_SIZE), FRAME, frames, ecx=FRAME + CALLBACK)
    free = triangle_job([sweep.callback(vtable, 1.0, 1.0) for sweep, vtable in zip(sweeps, vtables)])
    taken = runner.run(original, free)
    bounds = []
    for frame, _ in taken:
        count, fraction = struct.unpack_from("<I", frame)[0], struct.unpack_from("<f", frame, 0x40)[0]
        near = lambda: rng.choice((1.0, bits(fraction, 0), bits(fraction, 1), bits(fraction, -1) if fraction > 0 else 0.0))
        bounds.append((near(), near()) if count and rng.random() < 0.7 else (rng.random(), rng.choice((1.0, rng.random(), 0.0))))
    bound = triangle_job([sweep.callback(vtable, *b) for sweep, vtable, b in zip(sweeps, vtables, bounds)])
    for name, job in (("every hit taken", free), ("bounds near the hit", bound)):
        expected, got = runner.run(original, job), runner.run(built, job)
        hits = Counter((sweep.what, "hit" if frame[0] else "none") for sweep, (frame, _) in zip(sweeps, expected))
        print(f"{len(sweeps)} sweeps at a triangle, {name}: {dict(sorted(hits.items()))}")
        failed += compare(f"a triangle, {name}", sweeps, expected, got, TRIANGLE_IGNORED, 0xC, False)
    some = [n for n in range(0, len(sweeps) - args.cases // 100, 10) if taken[n][0][0]]
    blind = runner.run(built, triangle_job([one_bit_off(free.frames[n], CALLBACK + 0x44) for n in some]))
    told.append((sum(taken[n][0][:CLOSEST] != b[0][:CLOSEST] for n, b in zip(some, blind)), len(some)))

    for name, (seen, of) in zip(("time of impact", "triangle"), told):
        print(f"  a start one bit higher is told from the original in {seen} of {of} hits ({name})")
    if failed or any(seen < of // 2 or not of for seen, of in told):
        sys.exit(1)
    print("ok: the built exe's convex casts are the original's, bit for bit")


if __name__ == "__main__":
    main()
