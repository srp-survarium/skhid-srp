#!/usr/bin/env python3
"""Patch 472 (the Rust ray_cast over crates/physics): btCollisionWorld::rayTestSingle 0xA02D0 and
btTriangleRaycastCallback::processTriangle 0xB8010 of the original exe and of the built one on the same inputs, on this
machine's CPU (native_run_026g.py):

    python check_ray_cast_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

Rays at a box, a sphere, an upright cylinder and a capsule on each axis, and at a lying cylinder and a convex hull, which
the game's function answers; where the maps are and turned any way: at the shape, past
it, from inside it, along a face, of no length, the ray's own places turned; broken numbers. Rays at a triangle: at it,
at its edges and corners, past it, in its plane, either side, with each of the callback's flags; for both classes of the
game's callback and one of the check's own. The fraction a hit must be under at 1, at random, and at the hit's own
fraction, one bit above and one below it. And rays at a compound of two such shapes, by the game's walk.

Compared, bit for bit: every hit handed on (its object, shape info, normal, fraction, space), the callback's fields after
the call, the inputs (unchanged), the caller's registers, stack and floating-point modes. Not compared: which
not-a-number an answer to broken numbers is. The built exe given a ray one bit off must be told from the original, or
the check checks nothing."""
import argparse
import math
import random
import struct
import sys
from collections import Counter
from pathlib import Path

import check_closest_points_026g as shapes
import check_convex_cast_026g as casts
import native_run_026g as native
import patch_026g as patch

RAY_TEST_SINGLE, RAY_TRIANGLE, PROLOGUE = 0xA02D0, 0xB8010, bytes.fromhex("558bec83e4f0")
MESH_BRIDGE, CONCAVE_BRIDGE = 0x9E47EC, 0x9E47FC
DATA, FRAME, HULL, HULL_POINTS = shapes.DATA, shapes.FRAME, casts.HULL, casts.HULL_POINTS
ENTER, ADD_RESULT, RESULT_VTABLE, REPORT_HIT, OWN_VTABLE = (DATA + at for at in (0x300, 0x400, 0x500, 0x540, 0x640))
# a ray's frame: the hit handed on, the result callback, the three places, the object (its shape at +0CCh), the shape
EVENT, CALLBACK, FROM, TO, PLACE, OBJECT, SHAPE = 0, 0x60, 0x80, 0xC0, 0x100, 0x140, 0x240
# a compound's more: itself, its two children, the second one's shape
COMPOUND, CHILDREN, SECOND = 0x2D0, 0x330, 0x3D0
SINGLE_SIZE = 0x460
#: RayResultCallback's fourth method, which every class of the game shares
SHARED_METHOD = 0x73550
# a triangle's frame: the hit, the result callback, the corners, the triangle callback
CORNERS, TRIANGLES = 0x80, 0xB0
TRIANGLE_SIZE = 0x140
PART, INDEX = 7, 4321


def memory(target, size):
    """The shared memory: the game's function entered with the C library's start-up flag set, and the check's classes."""
    data = bytearray(casts.memory(target, max(size, casts.TOI_SIZE)))
    data[ADD_RESULT - DATA:RESULT_VTABLE - DATA] = bytes(0x100)
    data[REPORT_HIT - DATA:OWN_VTABLE - DATA] = bytes(0x100)
    at = lambda offset: struct.pack("<I", FRAME + EVENT + offset)
    word = lambda source, offset: bytes.fromhex(source) + b"\xA3" + at(offset)
    keep = lambda source, offset: bytes.fromhex(source) + bytes.fromhex("0f1000 0f1105") + at(offset)
    broken = bytes.fromhex("83c9ff 83caff 83c8ff") + b"".join(bytes((0x0F, 0x57, 0xC0 | r * 9)) for r in range(8))
    count = bytes.fromhex("ff05") + at(0)
    # addSingleResult(result, in_world_space): the fields; with a shape info, what it says; the callback's fraction (+4)
    # is the hit's from here on, the answer half of it
    info = word("8b01", 8) + word("8b4104", 12)
    add = (bytes.fromhex("8b542404") + word("8b02", 4) + keep("8d4210", 0x20) + word("8b4220", 0x30) + word("0fb6442408", 0x34)
           + b"\x89\x0D" + at(0x38) + bytes.fromhex("8b4a04 85c9 74") + bytes((len(info),)) + info + count
           + bytes.fromhex("d94220 dc0d") + struct.pack("<I", ADD_RESULT + 0xF0) + broken + bytes.fromhex("c20800"))
    keep_closest = bytes.fromhex("8b4220 894104")                          # mov eax,[edx+20h] / mov [ecx+4],eax
    add = add[:4] + keep_closest + add[4:]
    # reportHit(normal, fraction, part, index) of the check's own class
    report = (keep("8b442404", 0x20) + word("8b442408", 0x30) + word("8b44240c", 8) + word("8b442410", 12)
              + b"\x89\x0D" + at(0x38) + count + bytes.fromhex("d9442408 dc0d") + struct.pack("<I", ADD_RESULT + 0xF0)
              + broken + bytes.fromhex("c21000"))
    for place, made in ((ADD_RESULT, add), (ADD_RESULT + 0xF0, struct.pack("<d", 0.5)), (REPORT_HIT, report),
                        (RESULT_VTABLE + 0xC, struct.pack("<I", SHARED_METHOD))):
        assert not any(data[place - DATA:place - DATA + len(made)]), hex(place)
        data[place - DATA:place - DATA + len(made)] = made
    return bytes(data)


class Ray:
    def __init__(self, what, shape, start, end, place):
        self.what, self.shape, self.start, self.end, self.place = what, shape, start, end, place
        #: the callback's +14h: what its fourth method (0x73550) answers for a compound's child; -1 for the child's own index
        self.child = -1

    def frame(self, closest):
        made = (bytes(CALLBACK) + struct.pack("<If", RESULT_VTABLE, closest) + bytes(0xC) + struct.pack("<i", self.child) + bytes(8)
                + casts.transform(self.start)
                + casts.transform(self.end) + casts.transform(self.place) + b"\xAB" * 0xCC
                + struct.pack("<I", FRAME + SHAPE) + b"\xAB" * 0x30 + self.shape.bytes(HULL_POINTS))
        return made + bytes(SINGLE_SIZE - len(made))


def at_shape(rng):
    size = 10 ** rng.uniform(-1, 0.7)
    while True:
        shape = casts.round_only(shapes.any_shape(rng, size))
        if shape.kind != shapes.TRIANGLE:
            break
    if rng.random() < 0.04:
        shape = shapes.Shape(shapes.HULL, margin=0.04, corners=HULL)
    if rng.random() < 0.1:                                                 # off its own scale, as a sphere or a capsule may be
        shape.scaling = [rng.uniform(0.5, 2.0)] * 3
    reach = shape.reach()
    middle = [rng.choice((0.0, rng.uniform(-300, 300))) for _ in range(3)]
    place = (shapes.basis(rng), middle)
    pick = rng.random()
    way, length = shapes.direction(rng), reach * 10 ** rng.uniform(-0.3, 2.0)
    if pick < 0.15:                                                        # from inside its box
        start = [m + reach * rng.uniform(-0.6, 0.6) for m in middle]
        end = [s + w * length for s, w in zip(start, way)]
    elif pick < 0.75:                                                      # at it, or by it
        aim = [m + reach * rng.uniform(-0.9, 0.9) for m in middle]
        back, on = rng.uniform(0.0, 1.0), rng.uniform(0.0, 1.2)
        start = [a - w * length * back for a, w in zip(aim, way)]
        end = [a + w * length * on for a, w in zip(aim, way)]
    elif pick < 0.93:                                                      # along an axis, on its surface or its middle
        axis, off = rng.randrange(3), rng.choice((0.0, 0.0, reach, shape.dims[0] + shape.margin if shape.dims else 0.0))
        start, end = list(middle), list(middle)
        start[axis] -= length
        end[axis] += length
        start[(axis + 1) % 3] += off
        end[(axis + 1) % 3] += off
    else:                                                                  # no length
        start = end = [m + reach * rng.uniform(-1, 1) for m in middle]
    turned = shapes.basis(rng) if rng.random() < 0.2 else shapes.IDENTITY  # its normals are turned by the start's basis
    name = shapes.NAMES[shape.kind] + (" lying" if shape.kind == shapes.CYLINDER and shape.up != 1 else "")
    return Ray(name, shape, (turned, start), (turned, end), place)


class AtTriangle:
    def __init__(self, what, corners, start, end, flags, vtable):
        self.what, self.corners, self.start, self.end, self.flags, self.vtable = what, corners, start, end, flags, vtable

    def frame(self, hit_fraction, closest):
        """The callback: its vtable, the ray, the flags, the bound; the result callback, the object (+40h, +44h) and
        the mesh's place (+50h, a turned one)."""
        turned = ((0.0, 0.0, 1.0), (0.0, 1.0, 0.0), (-1.0, 0.0, 0.0))
        callback = (struct.pack("<4I", self.vtable, 0, 0, 0) + struct.pack("<8f", *self.start, 0.0, *self.end, 0.0)
                    + struct.pack("<If2I", self.flags, hit_fraction, 0, 0)
                    + struct.pack("<4I", FRAME + CALLBACK, 0x0B1EC700, 0, 0) + casts.transform((turned, (1.0, 2.0, 3.0))))
        made = (bytes(CALLBACK) + struct.pack("<If", RESULT_VTABLE, closest) + bytes(0x18)
                + b"".join(struct.pack("<4f", *c, 0.0) for c in self.corners) + callback)
        made += bytes(TRIANGLE_SIZE - len(made))
        assert len(made) == TRIANGLE_SIZE, hex(len(made))
        return made


def at_triangle(rng):
    centre = [rng.choice((0.0, rng.uniform(-300, 300))) for _ in range(3)]
    size = 10 ** rng.uniform(-1.5, 1.5)
    corners = [[c + size * rng.uniform(-1, 1) for c in centre] for _ in range(3)]
    if rng.random() < 0.4:                                                 # a level floor
        for c in corners:
            c[1] = centre[1]
    pick, u, v = rng.random(), *sorted((rng.random(), rng.random()))
    if pick < 0.15:                                                        # on an edge
        v = u
    elif pick < 0.25:                                                      # at a corner
        u, v = rng.choice(((0.0, 0.0), (0.0, 1.0), (1.0, 1.0)))
    elif pick < 0.4:                                                       # past it
        u, v = rng.uniform(-0.5, 1.5), rng.uniform(-0.5, 1.5)
    aim = [corners[0][i] * u + corners[1][i] * (v - u) + corners[2][i] * (1 - v) for i in range(3)]
    way = shapes.direction(rng)
    if rng.random() < 0.3:                                                 # straight down
        way = [0.0, -1.0, 0.0]
    elif rng.random() < 0.05:                                              # in its plane
        way = [corners[1][i] - corners[0][i] for i in range(3)]
    before, after = 10 ** rng.uniform(-2, 2), rng.choice((0.0, 10 ** rng.uniform(-2, 2), -0.001))
    start, end = ([a + w * k for a, w in zip(aim, way)] for k in (-before, after))
    vtable = rng.choice((MESH_BRIDGE, MESH_BRIDGE, CONCAVE_BRIDGE, OWN_VTABLE))
    return AtTriangle("a triangle", corners, start, end, rng.choice((0, 0, 1, 2, 3, 4)), vtable)


class AtCompound(Ray):
    """The ray at a compound without a tree: its children one after another, each at its place in the compound."""
    def __init__(self, ray, places, second):
        super().__init__("a compound", ray.shape, ray.start, ray.end, ray.place)
        self.places, self.second = places, second

    def frame(self, closest):
        made = super().frame(closest)
        # btCompoundShape: type 31, two children (+10h, +18h), no tree (+40h)
        compound = struct.pack("<8I", 0, 31, 0, 0, 2, 2, FRAME + CHILDREN, 0) + bytes(0x40)
        children = b"".join(casts.transform(place) + struct.pack("<4I", FRAME + shape, kind.kind, 0, 0)
                            for place, shape, kind in zip(self.places, (SHAPE, SECOND), (self.shape, self.second)))
        made = made[:COMPOUND] + compound + children + self.second.bytes(HULL_POINTS)
        assert len(made) == SINGLE_SIZE, hex(len(made))
        return made


def at_compound(rng):
    ray, other = at_shape(rng), at_shape(rng)
    near = lambda: [ray.shape.reach() * rng.uniform(-0.5, 0.5) for _ in range(3)]
    return AtCompound(ray, [(shapes.basis(rng), near()), (shapes.basis(rng), near())], other.shape)


def broken(rng, make):
    ray = make(rng)
    odd = lambda v: rng.choice((math.nan, math.inf, -math.inf, 1e19, -1e30, 3e38)) if rng.random() < 0.3 else v
    which = rng.choice(("start", "end"))
    old = getattr(ray, which)
    setattr(ray, which, (old[0], [odd(v) for v in old[1]]) if isinstance(ray, Ray) else [odd(v) for v in old])
    ray.what = "broken numbers"
    return ray


def bounds(rng, first):
    """A bound for each case: about the fraction of the hit its first run gave, else any."""
    found = []
    for frame, _ in first:
        count, fraction = struct.unpack_from("<I", frame)[0], struct.unpack_from("<f", frame, 0x30)[0]
        if count and fraction > 0 and rng.random() < 0.7:
            found.append(rng.choice((casts.bits(fraction, 0), casts.bits(fraction, 1), casts.bits(fraction, -1))))
        else:
            found.append(rng.choice((1.0, rng.random(), 0.0)))
    return found


def compare(name, rays, expected, got, popped):
    failed = []
    for n, (ray, (a, left_a), (b, left_b)) in enumerate(zip(rays, expected, got)):
        what = [] if casts.same(a, b, (), ray.what == "broken numbers") else ["results"]
        what += [f"registers of the {exe}" for exe, left in (("original", left_a), ("built", left_b))
                 if not native.keeps(left, popped)]
        if what:
            failed.append((n, ", ".join(what)))
    for (group, what), count in Counter((rays[n].what, what) for n, what in failed).most_common(12):
        print(f"  FAIL {name}: {count} of '{group}' differ in {what}")
    for n, what in failed[:4]:
        a, b = expected[n][0], got[n][0]
        words = [(hex(i), struct.unpack_from("<f", a, i)[0], struct.unpack_from("<f", b, i)[0])
                 for i in range(0, len(a), 4) if a[i:i + 4] != b[i:i + 4]]
        print(f"    {n} ({rays[n].what}): {what}; {vars(rays[n])}; (offset, original, built) {words[:8]}; "
              f"registers {[hex(v) for v in got[n][1]]}")
    return len(failed)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    parser.add_argument("--cases", type=int, default=60_000)
    parser.add_argument("--seed", type=int, default=472)
    args = parser.parse_args()
    original = args.original.read_bytes()
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section, late_join = (Path(p).read_bytes() for p in (patch.default_bin("section"), patch.late_join_bin()))
        built = bytes(patch.build(original, "section", section, None, late_join)[0])
    for va in (RAY_TEST_SINGLE, RAY_TRIANGLE):
        at = patch.file_offset(va)
        assert original[at:at + 6] == PROLOGUE and built[at] == 0xE9, (hex(va), built[at:at + 6].hex())
    rng, runner, failed, told = random.Random(args.seed), native.Runner(), 0, []

    def both(name, rays, job, popped, start):
        """The free run, then one with the bounds at the hits; then the ray one bit off."""
        nonlocal failed
        free = job([ray.frame(*bound) for ray, bound in zip(rays, [(1.0,) if popped == 0 else (1.0, 1.0)] * len(rays))])
        first = runner.run(original, free)
        near = bounds(rng, first)
        bound = job([ray.frame(b) if popped == 0 else ray.frame(b, rng.choice((b, 1.0))) for ray, b in zip(rays, near)])
        for kind, one, expected in (("any hit", free, first), ("bounds at the hit", bound, runner.run(original, bound))):
            hits = Counter((ray.what, "hit" if frame[0] else "none") for ray, (frame, _) in zip(rays, expected))
            print(f"{len(rays)} rays at {name}, {kind}: {dict(sorted(hits.items()))}")
            failed += compare(f"{name}, {kind}", rays, expected, runner.run(built, one), popped)
        some = [n for n in range(0, len(rays), 10) if first[n][0][0] and rays[n].what != "broken numbers"]
        blind = runner.run(built, job([casts.one_bit_off(casts.one_bit_off(free.frames[n], start), start + 4) for n in some]))
        told.append((name, sum(first[n][0][:CALLBACK] != b[0][:CALLBACK] for n, b in zip(some, blind)), len(some)))

    rays = [at_shape(rng) for _ in range(args.cases // 2)] + [broken(rng, at_shape) for _ in range(args.cases // 100)]
    both("one object", rays, lambda frames: native.Job(
        ENTER, (FRAME + FROM, FRAME + TO, FRAME + OBJECT, FRAME + SHAPE, FRAME + PLACE, FRAME + CALLBACK), DATA,
        memory(RAY_TEST_SINGLE, SINGLE_SIZE), FRAME, frames), 0, FROM + 0x30)
    rays = [at_compound(rng) for _ in range(args.cases // 5)]
    both("a compound", rays, lambda frames: native.Job(
        ENTER, (FRAME + FROM, FRAME + TO, FRAME + OBJECT, FRAME + COMPOUND, FRAME + PLACE, FRAME + CALLBACK), DATA,
        memory(RAY_TEST_SINGLE, SINGLE_SIZE), FRAME, frames), 0, FROM + 0x30)
    rays = [at_triangle(rng) for _ in range(args.cases // 2)] + [broken(rng, at_triangle) for _ in range(args.cases // 100)]
    both("a triangle", rays, lambda frames: native.Job(
        ENTER, (FRAME + CORNERS, PART, INDEX), DATA, memory(RAY_TRIANGLE, TRIANGLE_SIZE), FRAME, frames,
        ecx=FRAME + TRIANGLES), 0xC, TRIANGLES + 0x10)

    for name, seen, of in told:
        print(f"  a start one bit off is told from the original in {seen} of {of} hits ({name})")
    if failed or any(seen < of // 4 or not of for _, seen, of in told):
        sys.exit(1)
    print("ok: the built exe's rays are the original's, bit for bit")


if __name__ == "__main__":
    main()
