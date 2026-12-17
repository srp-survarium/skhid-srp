#!/usr/bin/env python3
"""Patches 403 and 404: btTriangleConvexcastCallback::processTriangle
(0xB8670), with its call of btContinuousConvexCollision::calcTimeOfImpact
(0xB9320), in the original exe and in the built one (Unicorn), on the same
inputs: character controller sweeps (the capsule standing and crouched, the
move test's cylinder, a sphere) along and against floors, walls, slopes,
steps, edges, slivers, points and far triangles, starting clear, touching
and inside, zero-length; under a rotated mesh or a rotated cast (the game's
function); corners, margins and radii past the bound (the game's function);
many triangles and objects with the closest hit first, last and between;
random ones; every x87 and MXCSR mode the game or a careless one could run.
Patch 401 (capsule_support_026g.asm) makes a capsule's support in SSE
floats, the x87's bits only at 24-bit precision. That is the precision of
every engine thread (setup_floating_point_control, 0xFE5E0, sets _PC_24 at
each thread's start; collision_world.md section 6). So at 53 or 64 bits
(0x027F, 0x037F) a capsule run is compared with the built exe whose site
calls the game's calcTimeOfImpact (patches 403 and 404 alone), and every
other run with the original; which path ran is checked in every run.
Each sweep's triangles run one after another on the stack the one before
left. For each: every hit reported (the whole convex result, its shape
info, the normal flag), the callee-saved registers, the stack, the x87
stack and control word, the MXCSR's modes, which path ran; the answer and
the cast result and simplex solver bytes where calcTimeOfImpact returns,
the same unless patch 404 answered no hit where the game's answer was not
reported (and then, the solver's leftovers aside, what each later call
wrote). Then the algebra the fast path stands on, on the game's own
functions: integrateTransform leaves the identity's bits for every lambda in
(0, 1] and calculateVelocity gives an angular velocity of +0 on identity
bases; and that a processTriangle call reads no stack byte it did not write
but the solver's used-vertices word (0xB8696)."""
import argparse
import math
import random
import struct
from pathlib import Path

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_HOOK_MEM_READ, UC_HOOK_MEM_WRITE
from unicorn import x86_const as x

import patch_026g as patch

PROCESS_TRIANGLE, SITE, TOI, TOI_RETURN = 0xB8670, 0xB876D, 0xB9320, 0xB8772
CALCULATE_VELOCITY, INTEGRATE, DISC, CLOSEST_POINTS = 0x72EB0, 0x8B2D0, 0x8E570, 0xB8900
CAPSULE, CYLINDER, SPHERE, TRIANGLE = 0xA5E20, 0xA9D40, 0x74210, 0x90330
BRIDGE_VTABLE, CONCAVE_BRIDGE, BASE_CALLBACK, CAST_RESULT = 0x9E4820, 0x9E4830, 0x9E4E70, 0x9E47D8
USED_VERTICES_READ = 0xB8696
STACK, STACK_SIZE = 0x30000000, 0x40000
DATA = 0x40000000
STUBS = 0x50000000
RETURN, ALLOC, FREE, ADD = STUBS + 0xF00, STUBS + 0x100, STUBS + 0x200, STUBS + 0x300
RESULT_VTABLE, DISC_STUB, DISC_OUT, NO_POINTS = STUBS + 0x400, STUBS + 0x500, DATA + 0x90, STUBS + 0x600
SHAPE, RESULT, CALLBACK, CORNERS, TRIANGLE_SHAPE = DATA + 0x100, DATA + 0x300, DATA + 0x400, DATA + 0x600, DATA + 0x700
SAVED = {x.UC_X86_REG_EBX: 0xB0B0B0B0, x.UC_X86_REG_ESI: 0x51515151, x.UC_X86_REG_EDI: 0xD1D1D1D1,
         x.UC_X86_REG_EBP: 0xEBEBEBEB}
SCRATCH = {x.UC_X86_REG_EAX: 0xAAAA0001, x.UC_X86_REG_ECX: 0xCCCC0002, x.UC_X86_REG_EDX: 0xDDDD0003,
           **{getattr(x, f"UC_X86_REG_XMM{r}"): 0x7FC00000_FFC00000_00000000_80000000 + r for r in range(8)}}
GARBAGE = 0x10000
PATTERNS = [random.Random(seed).randbytes(GARBAGE) for seed in range(7)]
IDENTITY = (1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0)
GAME_MODES = (0x007F, 0x9FC0)
# Unicorn flushes the x87 and not SSE under MXCSR's FTZ (a real CPU does the opposite): every mode runs.
MODES = (GAME_MODES, (0x007F, 0x1FC0), (0x007F, 0x1F80), (0x027F, 0x9FC0), (0x037F, 0xDFC0), (0x0C7F, 0xFFC0))


def bits(v):
    return struct.unpack("<I", struct.pack("<f", v))[0]


def single(v):
    return struct.unpack("<f", struct.pack("<f", v))[0]


def transform(basis=IDENTITY, origin=(0.0, 0.0, 0.0), w=0.0):
    return struct.pack("<12f", *basis) + struct.pack("<4f", *origin, w)


def rotation(yaw, pitch=0.0):
    cy, sy, cp, sp = math.cos(yaw), math.sin(yaw), math.cos(pitch), math.sin(pitch)
    return (cy, sy * sp, sy * cp, 0.0, 0.0, cp, -sp, 0.0, -sy, cy * sp, cy * cp, 0.0)


class Machine:
    def __init__(self, image, patched):
        self.cpu = cpu = Uc(UC_ARCH_X86, UC_MODE_32)
        pe, = struct.unpack_from("<I", image, 60)
        count, = struct.unpack_from("<H", image, pe + 6)
        optional, = struct.unpack_from("<H", image, pe + 20)
        arena = None
        for i in range(count):
            off = pe + 24 + optional + i * 40
            name = image[off:off + 8].rstrip(b"\0")
            size, rva, disk, raw = struct.unpack_from("<IIII", image, off + 8)
            cpu.mem_map(patch.IMAGE_BASE + rva, (max(size, disk) + 4095) & ~4095)
            if disk:
                cpu.mem_write(patch.IMAGE_BASE + rva, image[raw:raw + min(disk, size or disk)])
            if name == b".srpx":
                arena = range(patch.IMAGE_BASE + rva, patch.IMAGE_BASE + rva + size)
        site = bytes(cpu.mem_read(SITE, 5))
        target = SITE + 5 + struct.unpack_from("<i", site, 1)[0]
        assert site[0] == 0xE8 and (target in arena if patched else target == TOI), site.hex()
        for page, size in ((STACK, STACK_SIZE), (DATA, 0x10000), (STUBS, 0x1000)):
            cpu.mem_map(page, size)
        # Bullet's allocator (pointers at 0xA7AAF0): never reached, so a halt
        cpu.mem_write(ALLOC, b"\xf4")
        cpu.mem_write(FREE, b"\xf4")
        cpu.mem_write(0xA7AAF0, struct.pack("<2I", ALLOC, FREE))
        # The result callback's addSingleResult (thiscall, ret 8): the closest fraction is the hit's
        # (ClosestConvexResultCallback's rule), ST0 the fraction
        cpu.mem_write(ADD, bytes.fromhex("8b442404 f30f104030 f30f114104 d94030 c20800"))
        cpu.mem_write(RESULT_VTABLE, struct.pack("<4I", 0, 0, ADD, 0))
        cpu.mem_write(RETURN, b"\xf4")
        cpu.mem_write(NO_POINTS, b"\xc2\x08\x00")    # computeClosestPoints finding nothing: ret 8
        # call getAngularMotionDisc, fstp dword [DISC_OUT], ret: the radius as calcTimeOfImpact stores it (0xB9396)
        cpu.mem_write(DISC_STUB, b"\xe8" + struct.pack("<i", DISC - (DISC_STUB + 5)) + b"\xd9\x1d"
                      + struct.pack("<I", DISC_OUT) + b"\xc3")
        cpu.hook_add(UC_HOOK_CODE, self.added, begin=ADD, end=ADD)
        cpu.hook_add(UC_HOOK_CODE, self.answered, begin=TOI_RETURN, end=TOI_RETURN)
        cpu.hook_add(UC_HOOK_CODE, self.stock, begin=TOI, end=TOI)
        cpu.hook_add(UC_HOOK_CODE, self.closest_points, begin=CLOSEST_POINTS, end=CLOSEST_POINTS)
        self.patched = patched
        self.points, self.nothing_at = 0, None

    def closest_points(self, cpu, _address, _size, _data):
        # the sweep's `nothing_at`-th closest points find nothing, in both exes: a round's failure (reportFailure(-1)),
        # which finite rounds past patch 404's cut do not reach in a made case
        self.points += 1
        if self.points == self.nothing_at:
            cpu.reg_write(x.UC_X86_REG_EIP, NO_POINTS)

    def added(self, cpu, _address, _size, _data):
        sp = cpu.reg_read(x.UC_X86_REG_ESP)
        result, flag = struct.unpack("<II", cpu.mem_read(sp + 4, 8))
        info, = struct.unpack("<I", cpu.mem_read(result + 4, 4))
        # LocalConvexResult: the object, (the info's address, padding), the normal, the point, the fraction;
        # the info: the part, the triangle and the byte reportHit sets
        self.events.append(("hit", bytes(cpu.mem_read(result, 4)) + bytes(cpu.mem_read(result + 0x10, 0x24)), flag,
                            bytes(cpu.mem_read(info, 9)), cpu.reg_read(x.UC_X86_REG_ECX)))

    def answered(self, cpu, _address, _size, _data):
        # processTriangle's frame: the cast result at esp+30h, the simplex solver from esp+170h
        sp = cpu.reg_read(x.UC_X86_REG_ESP)
        self.events.append(("toi", cpu.reg_read(x.UC_X86_REG_EAX) & 0xFF, bytes(cpu.mem_read(sp + 0x30, 0xC0)),
                            bytes(cpu.mem_read(sp + 0x170, 0x180)), cpu.reg_read(x.UC_X86_REG_EDI),
                            cpu.reg_read(x.UC_X86_REG_ESI), sp))

    @staticmethod
    def written(run):
        """What a run wrote whatever the stack held before: the cast result's normal, point and fraction only after
        a hit (the frame's other bytes, the solver's unused ones and a result left as it was are the stack's)."""
        events, *objects = run
        kept = []
        for event in events:
            if event[0] == "toi":
                answer, result = event[1], event[2]
                kept.append(("toi", answer, result[0x90:0xBC] if answer else result[0xB0:0xBC], *event[4:]))
            else:
                kept.append(event)
        return kept, *objects

    def stock(self, cpu, _address, _size, _data):
        self.stock_calls += 1

    def modes(self, cw, mxcsr):
        self.cpu.reg_write(x.UC_X86_REG_FPCW, cw)
        self.cpu.reg_write(x.UC_X86_REG_MXCSR, mxcsr)

    def call(self, va, args=(), regs=None, garbage=0):
        cpu = self.cpu
        sp = STACK + STACK_SIZE - 0x100
        # the stack below holds what earlier code left: the same bytes in both exes, or other ones; or (None)
        # what the call before left
        if garbage is not None:
            cpu.mem_write(sp - GARBAGE, PATTERNS[garbage % len(PATTERNS)])
        cpu.mem_write(sp, struct.pack("<I", RETURN) + b"".join(struct.pack("<I", a) for a in args))
        for reg, value in {**SCRATCH, **SAVED, **(regs or {})}.items():
            cpu.reg_write(reg, value)
        cpu.reg_write(x.UC_X86_REG_ESP, sp)
        cpu.reg_write(x.UC_X86_REG_FPTAG, 0xFFFF)     # an empty x87 stack, as at any call
        cpu.reg_write(x.UC_X86_REG_FPSW, 0)
        cpu.emu_start(va, RETURN, count=20_000_000)
        assert cpu.reg_read(x.UC_X86_REG_EIP) == RETURN, hex(cpu.reg_read(x.UC_X86_REG_EIP))
        return sp

    def shape(self, kind, dims):
        self.cpu.mem_write(SHAPE, bytes(0x60))
        if kind == "capsule":
            self.call(CAPSULE, (bits(dims[0]),), {x.UC_X86_REG_EAX: SHAPE, x.UC_X86_REG_XMM2: bits(dims[1])})
        elif kind == "cylinder":
            self.cpu.mem_write(DATA + 0x80, struct.pack("<4f", *dims, 0.0))
            self.call(CYLINDER, (), {x.UC_X86_REG_EAX: SHAPE, x.UC_X86_REG_EDI: DATA + 0x80})
        else:
            self.call(SPHERE, (bits(dims[0]),), {x.UC_X86_REG_EAX: SHAPE})

    def sweep(self, case, mode, garbage):
        """processTriangle for each triangle of each object of the case, as convexSweepTest does: a bridge
        callback an object, its hitFraction the result callback's closest when the object starts; the
        triangles one after another on what the one before left on the stack. What it did."""
        cpu = self.cpu
        self.modes(*mode)
        self.shape(*case.shape)
        for at, value in case.pokes:
            cpu.mem_write(SHAPE + at, value)
        cpu.mem_write(RESULT, struct.pack("<If", RESULT_VTABLE, case.closest) + bytes(0x18))
        self.events, self.stock_calls, self.points = [], 0, 0
        for number, (mesh, triangles) in enumerate(case.objects):
            closest, = struct.unpack("<f", cpu.mem_read(RESULT + 4, 4))
            callback = bytearray(0xF0)
            struct.pack_into("<II", callback, 0, case.bridge, SHAPE)
            callback[0x10:0xD0] = case.start + case.end + mesh
            struct.pack_into("<3f", callback, 0xD0, case.hit_fraction if number == 0 else closest, case.margin,
                             case.allowed)
            struct.pack_into("<III", callback, 0xE0, RESULT, 0x0BC0BC0B + number, 0x00ABCDEF)
            cpu.mem_write(CALLBACK, bytes(callback))
            for index, corners in enumerate(triangles):
                cpu.mem_write(CORNERS, b"".join(struct.pack("<4I", *c, 0x7FC0DEAD) for c in corners))
                sp = self.call(PROCESS_TRIANGLE, (CORNERS, 3, index), {x.UC_X86_REG_ECX: CALLBACK},
                               garbage if number == index == 0 else None)
                assert cpu.reg_read(x.UC_X86_REG_ESP) == sp + 16
                assert all(cpu.reg_read(reg) == value for reg, value in SAVED.items())
                assert cpu.reg_read(x.UC_X86_REG_FPSW) & 0x3800 == 0 and cpu.reg_read(x.UC_X86_REG_FPTAG) == 0xFFFF
                self.events.append(("after", cpu.reg_read(x.UC_X86_REG_FPCW),
                                    cpu.reg_read(x.UC_X86_REG_MXCSR) & ~0x3F, bytes(cpu.mem_read(CALLBACK, 0xF0))))
        return (self.events, bytes(cpu.mem_read(RESULT, 0x20)), bytes(cpu.mem_read(SHAPE, 0x60)))


def compare(expected, got):
    """The original's run against the built one's: the same hits, registers, objects and, call by call, the same
    answer, cast result and solver where calcTimeOfImpact returns, unless the built one answered no hit where the
    original's answer was not reported (patch 404's cut). After a cut the solver and the frame hold other leftovers:
    then what each call wrote. The number of cuts."""
    (expected_events, *expected_objects), (got_events, *got_objects) = expected, got
    assert expected_objects == got_objects

    def calls(events):
        out, call = [], []
        for event in events:
            call.append(event)
            if event[0] == "after":
                out.append(call)
                call = []
        return out

    cuts, parted = 0, False
    for before, after in zip(calls(expected_events), calls(got_events), strict=True):
        assert [e for e in before if e[0] != "toi"] == [e for e in after if e[0] != "toi"]
        (_, *toi_before), = [e for e in before if e[0] == "toi"]
        (_, *toi_after), = [e for e in after if e[0] == "toi"]
        if toi_before == toi_after:
            continue
        reported = any(e[0] == "hit" for e in before)
        if toi_after[0] == 0 and not reported:
            cuts += 1
            parted = True
            continue
        assert parted and Machine.written(([("toi", *toi_before)],))[0] == Machine.written(([("toi", *toi_after)],))[0]
    return cuts


class Case:
    def __init__(self, shape, start, end, triangles, mesh=None, hit_fraction=1.0, closest=1.0, margin=0.0,
                 allowed=0.0, pokes=(), fast=True, more=(), bridge=BRIDGE_VTABLE):
        self.shape, self.pokes, self.fast, self.bridge = shape, pokes, fast, bridge
        self.start = start if isinstance(start, bytes) else transform(origin=start)
        self.end = end if isinstance(end, bytes) else transform(origin=end)
        self.objects = [(mesh or transform(), triangles), *more]
        self.triangles = [t for _, ts in self.objects for t in ts]
        self.hit_fraction, self.closest, self.margin, self.allowed = hit_fraction, closest, margin, allowed


def tri(*corners):
    return [tuple(bits(c) for c in corner) for corner in corners]


STANDING = ("capsule", (0.38, 1.04))
CROUCHED = ("capsule", (0.38, 0.34))
MOVE_TEST = ("cylinder", (0.38, 0.9, 0.38))
HEAD = ("sphere", (0.38,))
SHAPES = (STANDING, CROUCHED, MOVE_TEST, HEAD)


def floor(y=0.0, size=4.0, at=(0.0, 0.0)):
    x0, z0 = at
    return [tri((x0 - size, y, z0 - size), (x0 + size, y, z0 - size), (x0 - size, y, z0 + size)),
            tri((x0 + size, y, z0 - size), (x0 + size, y, z0 + size), (x0 - size, y, z0 + size))]


def made_cases():
    cases = []
    stairs = [t for k in range(6) for t in floor(0.17 * k, 0.15, (0.0, 0.3 * k - 0.6))]
    wall = [tri((0.5, -1.0, -2.0), (0.5, 3.0, -2.0), (0.5, -1.0, 2.0)), tri((0.5, 3.0, -2.0), (0.5, 3.0, 2.0),
                                                                           (0.5, -1.0, 2.0))]
    slope = [tri((-3.0, -1.0, -3.0), (3.0, 1.2, -3.0), (-3.0, -1.0, 3.0)), tri((3.0, 1.2, -3.0), (3.0, 1.2, 3.0),
                                                                               (-3.0, -1.0, 3.0))]
    edge = [tri((0.1, 0.0, -3.0), (0.1, 0.0, 3.0), (-3.0, 0.0, 0.0)), tri((0.1, 0.0, -3.0), (0.1, -2.0, 3.0),
                                                                          (0.1, 0.0, 3.0))]
    slivers = [tri((0.0, 0.0, 0.0), (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)),            # a point
               tri((-1.0, 0.0, 0.0), (0.0, 0.0, 0.0), (1.0, 0.0, 0.0)),           # a segment
               tri((-1.0, 0.0, 0.0), (1.0, 0.0, 1e-7), (1.0, 0.0, -1e-7)),        # a needle
               tri((0.0, 0.0, 0.0), (1e-30, 0.0, 0.0), (0.0, 0.0, 1e-30)),        # smaller than a float's step
               tri((-1e4, 0.0, -1e4), (1e4, 0.0, -1e4), (0.0, 0.0, 1e4))]         # far corners
    for shape in SHAPES:
        lift = 1.0 if shape[0] != "sphere" else 0.5
        for fy, ty in ((lift + 0.4, lift - 0.4), (lift + 0.001, lift - 0.3), (lift, lift - 0.3), (lift - 0.2, lift - 0.5),
                       (lift + 0.3, lift + 0.3), (lift, lift), (lift + 2.0, lift + 1.0), (lift + 0.5, lift + 0.5000001)):
            for tris in (floor(), stairs, slope, edge, slivers):
                cases.append(Case(shape, (0.0, fy, 0.0), (0.0, ty, 0.0), tris))
        for sx, ex in ((-0.5, 0.4), (-0.2, 0.3), (0.12, 0.2), (0.3, -0.5), (-1.0, 1.0)):
            for tris in (wall, edge, stairs):
                cases.append(Case(shape, (sx, lift + 0.05, 0.0), (ex, lift + 0.05, 0.1), tris))
        # grazing: along a face at the margin
        cases.append(Case(shape, (-0.6, lift + 1e-4, 0.0), (0.6, lift + 1e-4, 0.0), floor()))
        cases.append(Case(shape, (0.12 - 1e-4, lift, -0.5), (0.12 - 1e-4, lift, 0.5), wall))
        # a mesh under a translation only (the identity's basis): still the fast path
        cases.append(Case(shape, (0.0, lift + 0.4, 0.0), (0.0, lift - 0.4, 0.0), floor(),
                          mesh=transform(origin=(0.3, -0.1, 7.0))))
        # the basis' w lanes are not read
        cases.append(Case(shape, transform(origin=(0.0, lift + 0.4, 0.0), w=float("nan")),
                          transform(origin=(0.0, lift - 0.4, 0.0), w=-3.0), floor(),
                          mesh=struct.pack("<16I", 0x3F800000, 0, 0, 0xFFFFFFFF, 0, 0x3F800000, 0, 0x7F800000,
                                           0, 0, 0x3F800000, 1, 0, 0, 0, 0)))
        # the game's function: a rotated mesh, a rotated cast, a basis one bit off the identity's, -0
        for basis in (rotation(0.7), rotation(math.pi / 2), rotation(1e-7), rotation(0.3, 0.2)):
            cases.append(Case(shape, (0.0, lift + 0.4, 0.0), (0.0, lift - 0.4, 0.0), floor(),
                              mesh=transform(basis, (0.1, 0.0, 0.0)), fast=False))
            cases.append(Case(shape, transform(basis, (0.0, lift + 0.4, 0.0)), transform(basis, (0.0, lift - 0.4, 0.0)),
                              floor(), fast=False))
        for at in range(12):
            if at % 4 == 3:
                continue
            for word in ((0x3F800001,) if at in (0, 5, 10) else (0x80000000, 0x00000001)):
                raw = bytearray(transform(origin=(0.0, lift + 0.4, 0.0)))
                struct.pack_into("<I", raw, 4 * at, word)
                cases.append(Case(shape, (0.0, lift + 0.4, 0.0), (0.0, lift - 0.4, 0.0), floor(),
                                  mesh=bytes(raw), fast=False))
                cases.append(Case(shape, bytes(raw), (0.0, lift - 0.4, 0.0), floor(), fast=False))
        # the bound: corners and margins at 2^58 take the fast path, past it the game's function
        big = 2.0 ** 58
        cases.append(Case(shape, (0.0, lift + 0.4, 0.0), (0.0, lift - 0.4, 0.0),
                          [tri((-big, 0.0, -big), (big, 0.0, -big), (0.0, 0.0, big))]))
        cases.append(Case(shape, (0.0, lift + 0.4, 0.0), (0.0, lift - 0.4, 0.0), floor(), margin=big))
        for corner in (2.0 ** 59, 1e30, float("inf"), float("nan")):
            cases.append(Case(shape, (0.0, lift + 0.4, 0.0), (0.0, lift - 0.4, 0.0),
                              [tri((-1.0, 0.0, -1.0), (1.0, 0.0, -1.0), (0.0, corner, 1.0))], fast=False))
        cases.append(Case(shape, (0.0, lift + 0.4, 0.0), (0.0, lift - 0.4, 0.0), floor(), margin=2.0 ** 59,
                          fast=False))
        cases.append(Case(shape, (0.0, lift + 0.4, 0.0), (0.0, lift - 0.4, 0.0), floor(), margin=float("nan"),
                          fast=False))
        # margins of the mesh, allowed penetrations and fractions the callback holds
        for margin, allowed in ((0.04, 0.0), (0.0, 0.01), (0.0, -0.01), (1e-30, 0.0), (0.0, float("nan"))):
            cases.append(Case(shape, (0.0, lift + 0.4, 0.0), (0.0, lift - 0.4, 0.0), floor(), margin=margin,
                              allowed=allowed))
        # an allowed penetration that keeps the distance over the band: 64 rounds, then reportFailure(-2)
        cases.append(Case(shape, (0.0, 1.0, 0.0), (0.3, 1.0 - 1e11, 0.0), floor(), allowed=1e9))
        # a way mostly across the floor's normal: the first round lands 1e11 m off, past the collector's 1e9 m,
        # no closest points: reportFailure(-1)
        cases.append(Case(shape, (0.0, lift + 0.1, 0.0), (1e12, lift - 0.9, 0.0), floor()))
        for fraction in (0.0, 0.3, float("nan")):
            cases.append(Case(shape, (0.0, lift + 0.4, 0.0), (0.0, lift - 0.4, 0.0), stairs, hit_fraction=fraction,
                              closest=fraction))
        # a NaN or infinite way: NaN lambdas through the game's integrateTransform
        for way in (float("nan"), float("inf"), 1e30, 1e-30, 1e-40):
            cases.append(Case(shape, (0.0, lift + 0.4, 0.0), (0.0, lift + 0.4 - way, 0.0), floor()))
            cases.append(Case(shape, (0.0, lift + 0.4, 0.0), (way, lift - 0.4, 0.0), floor()))
    # shape A's radius overflows in the game's modes (rounding towards zero it is the largest float): the game's
    # function, its angular term NaN; a NaN margin is NaN in every mode
    for dims in ((1e30, 1e30), (3e38, 1.0)):
        cases.append(Case(("capsule", dims), (0.0, 1.0, 0.0), (0.0, 0.5, 0.0), floor(), fast=not_in_game_modes))
    cases.append(Case(STANDING, (0.0, 1.0, 0.0), (0.0, 0.5, 0.0), floor(), pokes=((0x30, struct.pack("<f", 3e38)),),
                      fast=not_in_game_modes))
    cases.append(Case(STANDING, (0.0, 1.0, 0.0), (0.0, 0.5, 0.0), floor(),
                      pokes=((0x30, struct.pack("<I", 0x7FC00001)),), fast=False))
    return cases


def not_in_game_modes(mode):
    """The game's function in the game's modes; another mode's rounding decides."""
    return False if mode == GAME_MODES else None


def random_cases(rng, count):
    def value():
        r = rng.random()
        if r < 0.05:
            return rng.choice((0.0, -0.0, 1e-30, -1e-38, 2.0 ** -126, 1e20, 3e38))
        return rng.uniform(-3.0, 3.0)

    cases = []
    for _ in range(count):
        shape = rng.choice(SHAPES)
        start = tuple(rng.uniform(-1.5, 1.5) for _ in range(3))
        way = [rng.uniform(-1.0, 1.0) * rng.choice((1.0, 0.1, 0.01, 0.0)) for _ in range(3)]
        end = tuple(s + w for s, w in zip(start, way))
        triangles = [tri(*[tuple(value() for _ in range(3)) for _ in range(3)]) for _ in range(rng.randint(1, 4))]
        rotated = rng.random() < 0.15
        mesh = transform(rotation(rng.uniform(0, 6.3)) if rotated else IDENTITY,
                         tuple(rng.uniform(-0.5, 0.5) for _ in range(3)))
        cases.append(Case(shape, start, end, triangles, mesh=mesh, hit_fraction=rng.choice((1.0, 1.0, 0.5)),
                          margin=rng.choice((0.0, 0.0, 0.0, 0.04)), fast=None if not rotated else False))
    return cases


def many_cases():
    """Many triangles and objects, the closest hit first, last and between: under one bridge, each object under its
    own (its hitFraction the closest when it starts), some rotated; starting on the top floor (every later object
    refused); the concave shapes' bridge too."""
    cases = []
    floors = [floor(-0.05 * k, 2.0) for k in range(5)]
    walls = [[tri((0.3 + 0.1 * k, -1.0, -2.0), (0.3 + 0.1 * k, 3.0, -2.0), (0.3 + 0.1 * k, -1.0, 2.0))]
             for k in range(5)]
    for shape in SHAPES:
        lift = 1.0 if shape[0] != "sphere" else 0.5
        rest = {STANDING: 0.9, CROUCHED: 0.55, MOVE_TEST: 0.9, HEAD: 0.38}[shape] + 0.0004   # on the top floor
        for order in ((0, 1, 2, 3, 4), (4, 3, 2, 1, 0), (2, 4, 0, 3, 1), (3, 0, 4, 1, 2)):
            for bridge in (BRIDGE_VTABLE, CONCAVE_BRIDGE):
                down = [t for k in order for t in floors[k]]
                cases.append(Case(shape, (0.0, lift + 0.3, 0.0), (0.0, lift - 0.4, 0.0), down, bridge=bridge))
                cases.append(Case(shape, (0.0, rest, 0.0), (0.0, rest - 0.4, 0.0), down, bridge=bridge))
                cases.append(Case(shape, (-0.3, lift, 0.0), (0.6, lift, 0.0), [t for k in order for t in walls[k]],
                                  bridge=bridge))
                objects = [(transform(rotation(0.6) if k == 3 else IDENTITY, (0.0, -0.05 * k, 0.0)), floor(0.0, 2.0))
                           for k in order]
                for start in (lift + 0.3, rest):
                    cases.append(Case(shape, (0.0, start, 0.0), (0.0, start - 0.7, 0.0), objects[0][1],
                                      mesh=objects[0][0], more=objects[1:], bridge=bridge, fast=None))
    return cases


def check_algebra(cpu):
    """integrateTransform with a +0 angular velocity and calculateVelocity on identity bases, as the game runs them."""
    lambdas = [2.0 ** -e for e in range(0, 150)] + [single(1.0 - 2.0 ** -24), single(0.5 + 2.0 ** -24)]
    rng = random.Random(403)
    lambdas += [single(rng.random()) for _ in range(2000)] + [single(rng.random() * 1e-6) for _ in range(200)]
    rows = struct.pack("<12f", *IDENTITY)
    cur, lin, ang, out = DATA + 0x1000, DATA + 0x1080, DATA + 0x1090, DATA + 0x1100
    checked = bounded = 0
    for mode in MODES:
        cpu.modes(*mode)
        for t in lambdas:
            if t == 0.0:
                continue
            origin = tuple(single(rng.uniform(-1e3, 1e3)) for _ in range(3))
            velocity = tuple(single(rng.uniform(-3.0, 3.0)) for _ in range(3))
            cpu.cpu.mem_write(cur, transform(origin=origin, w=float("nan")))
            cpu.cpu.mem_write(lin, struct.pack("<4f", *velocity, 0.0))
            cpu.cpu.mem_write(ang, bytes(16))
            cpu.call(INTEGRATE, (bits(t), out), {x.UC_X86_REG_ECX: cur, x.UC_X86_REG_EAX: lin, x.UC_X86_REG_EDI: ang})
            got = bytes(cpu.cpu.mem_read(out, 64))
            assert got[:48] == rows and got[60:] == bytes(4), (mode, t, got.hex())
            checked += 1
        # a NaN lambda does not leave the identity's basis: the patch hands it to the game's function
        cpu.call(INTEGRATE, (0x7FC00000, out), {x.UC_X86_REG_ECX: cur, x.UC_X86_REG_EAX: lin, x.UC_X86_REG_EDI: ang})
        assert bytes(cpu.cpu.mem_read(out, 48)) != rows
        for _ in range(50):
            a, b = (transform(origin=tuple(single(rng.uniform(-1e4, 1e4)) for _ in range(3))) for _ in range(2))
            cpu.cpu.mem_write(cur, a)
            cpu.cpu.mem_write(cur + 0x40, b)
            cpu.call(CALCULATE_VELOCITY, (cur, bits(1.0)),
                     {x.UC_X86_REG_EAX: cur + 0x40, x.UC_X86_REG_EDX: lin, x.UC_X86_REG_ESI: out})
            assert bytes(cpu.cpu.mem_read(out, 16)) == bytes(16)
        # the triangle's radius is finite with every corner coordinate and the margin within 2^58, at the bound
        # with every sign (its box is widest there); rounding to nearest, 2^64 overflows it
        for signs in range(1 << 10):
            values = [(-1.0 if signs >> i & 1 else 1.0) * 2.0 ** 58 for i in range(10)]
            assert math.isfinite(triangle_disc(cpu, values[:9], values[9]))
            bounded += 1
        if mode[0] & 0xC00 == 0 and mode[1] & 0x6000 == 0:
            assert not math.isfinite(triangle_disc(cpu, [2.0 ** 64, 0, 0, -2.0 ** 64, 0, 0, 0, 2.0 ** 64, 0], 0.0))
    return checked, bounded


def triangle_disc(cpu, corners, margin):
    """getAngularMotionDisc of a btTriangleShape made by the game's constructor (0x90330), stored as a float."""
    cpu.cpu.mem_write(CORNERS, b"".join(struct.pack("<4f", *corners[3 * i:3 * i + 3], 0.0) for i in range(3)))
    cpu.call(TRIANGLE, (TRIANGLE_SHAPE,), {x.UC_X86_REG_ESI: CORNERS, x.UC_X86_REG_EDX: CORNERS + 16,
                                           x.UC_X86_REG_ECX: CORNERS + 32})
    cpu.cpu.mem_write(TRIANGLE_SHAPE + 0x30, struct.pack("<f", margin))
    cpu.call(DISC_STUB, (), {x.UC_X86_REG_ECX: TRIANGLE_SHAPE})
    return struct.unpack("<f", cpu.cpu.mem_read(DISC_OUT, 4))[0]


def check_entry(linked):
    """The patch's function called as processTriangle calls calcTimeOfImpact (EDI its callback): with a debug drawer
    in the cast result (processTriangle's is 0), a cast result or a callback of another class, or a rotated cast it
    reaches the game's function with the caller's ECX and stack; with a hitFraction not over +0 or a closest under
    +0 (NaN too) it answers no hit at once, for any basis, without the game's function."""
    cpu = linked.cpu
    site = bytes(cpu.mem_read(SITE, 5))
    entry = SITE + 5 + struct.unpack_from("<i", site, 1)[0]
    caster, result, transforms, bridge, results = DATA + 0x2000, DATA + 0x2100, DATA + 0x2200, DATA + 0x2400, DATA + 0x2600
    linked.shape(*STANDING)
    linked.cpu.mem_write(CORNERS, b"".join(struct.pack("<4f", *c, 0.0) for c in ((0, 0, 0), (1, 0, 0), (0, 0, 1))))
    linked.call(TRIANGLE, (TRIANGLE_SHAPE,), {x.UC_X86_REG_ESI: CORNERS, x.UC_X86_REG_EDX: CORNERS + 16,
                                               x.UC_X86_REG_ECX: CORNERS + 32})
    cpu.mem_write(caster, struct.pack("<6I", 0x9E4E80, DATA + 0x2800, DATA + 0x2900, SHAPE, TRIANGLE_SHAPE, 0))
    nan = float("nan")
    for drawer, kind, callback, basis, hit, closest, stops in (
            (DATA + 0x2A00, CAST_RESULT, BRIDGE_VTABLE, IDENTITY, 1.0, 1.0, TOI),
            (0, 0x9E47CC, BRIDGE_VTABLE, IDENTITY, 1.0, 1.0, TOI),
            (0, CAST_RESULT, BASE_CALLBACK, IDENTITY, 1.0, 1.0, TOI),
            (0, CAST_RESULT, BRIDGE_VTABLE, rotation(0.5), 1.0, 1.0, TOI),
            (0, CAST_RESULT, CONCAVE_BRIDGE, rotation(0.5), 1.0, 1.0, TOI),
            *((0, CAST_RESULT, bridge_class, basis, hit, closest, TOI_RETURN)
              for bridge_class in (BRIDGE_VTABLE, CONCAVE_BRIDGE) for basis in (IDENTITY, rotation(0.5))
              for hit, closest in ((0.0, 1.0), (-0.0, 1.0), (-1.0, 1.0), (nan, 1.0), (1.0, -1e-30), (1.0, nan)))):
        cpu.mem_write(result, struct.pack("<I", kind) + bytes(0xAC) + struct.pack("<fIf", 1.0, drawer, 0.0))
        cpu.mem_write(transforms, transform(basis, (0.0, 1.0, 0.0)) + transform(basis, (0.0, 0.5, 0.0))
                      + transform() + transform())
        cpu.mem_write(results, struct.pack("<If", RESULT_VTABLE, closest))
        cpu.mem_write(bridge, struct.pack("<I", callback) + bytes(0xCC) + struct.pack("<fffIII", hit, 0.0, 0.0, 0,
                                                                                         results, 0))
        sp = STACK + STACK_SIZE - 0x100
        frame = struct.pack("<6I", TOI_RETURN, transforms, transforms + 0x40, transforms + 0x80, transforms + 0xC0,
                            result)
        cpu.mem_write(sp, frame)
        linked.points = 0
        regs = {**SCRATCH, **SAVED, x.UC_X86_REG_ECX: caster, x.UC_X86_REG_EDI: bridge, x.UC_X86_REG_ESP: sp}
        for reg, value in regs.items():
            cpu.reg_write(reg, value)
        cpu.emu_start(entry, stops, count=10_000)
        assert cpu.reg_read(x.UC_X86_REG_EIP) == stops and linked.points == 0
        saved = {**SAVED, x.UC_X86_REG_EDI: bridge}
        assert all(cpu.reg_read(reg) == value for reg, value in saved.items())
        if stops == TOI:
            assert cpu.reg_read(x.UC_X86_REG_ESP) == sp and cpu.reg_read(x.UC_X86_REG_ECX) == caster
            assert bytes(cpu.mem_read(sp, len(frame))) == frame
        else:
            assert cpu.reg_read(x.UC_X86_REG_ESP) == sp + 0x18 and cpu.reg_read(x.UC_X86_REG_EAX) & 0xFF == 0


def check_unwritten_reads(machine, cases):
    """Each processTriangle call of the built exe on these sweeps reads no stack byte it has not written itself,
    but the simplex solver's used-vertices word (0xB8696, of which the game reads its four used bits only): what a
    call cut short leaves there is never read. The triangles run."""
    sp = STACK + STACK_SIZE - 0x100
    written, unwritten, state = bytearray(GARBAGE), set(), {"on": False}

    def wrote(_cpu, _access, address, size, _value, _data):
        if state["on"]:
            written[address - (sp - GARBAGE):address - (sp - GARBAGE) + size] = b"\x01" * size

    def read(cpu, _access, address, size, _value, _data):
        if state["on"] and not all(written[address - (sp - GARBAGE):address - (sp - GARBAGE) + size]):
            unwritten.add(cpu.reg_read(x.UC_X86_REG_EIP))

    def started(_cpu, _address, _size, _data):
        written[:] = bytes(GARBAGE)
        state["on"] = True

    hooks = [machine.cpu.hook_add(UC_HOOK_MEM_WRITE, wrote, begin=sp - GARBAGE, end=sp - 1),
             machine.cpu.hook_add(UC_HOOK_MEM_READ, read, begin=sp - GARBAGE, end=sp - 1),
             machine.cpu.hook_add(UC_HOOK_CODE, started, begin=PROCESS_TRIANGLE, end=PROCESS_TRIANGLE)]
    triangles = 0
    for number, case in enumerate(cases):
        machine.sweep(case, GAME_MODES, number)
        state["on"] = False
        triangles += len(case.triangles)
    for hook in hooks:
        machine.cpu.hook_del(hook)
    assert unwritten <= {USED_VERTICES_READ}, sorted(hex(e) for e in unwritten)
    return triangles


def support_exact(case, mode):
    """Whether the built exe's support of shape A is the original's bits in this mode. Patch 401
    (capsule_support_026g.asm) makes a capsule's unit direction in SSE floats, the x87's only at its 24-bit
    precision (precision control 00), the engine threads' 0x007F (collision_world.md section 6): at 53 or 64 bits
    the original's x87 keeps more bits before it stores a float."""
    return case.shape[0] != "capsule" or mode[0] & 0x300 == 0


def check(original, built):
    stock, linked = Machine(original, False), Machine(built, True)
    # the built exe with the game's call of calcTimeOfImpact at the site: what patches 403 and 404 replace, on the
    # built exe's other functions (patch 401's capsule support among them)
    at = patch.file_offset(SITE)
    called = Machine(built[:at] + original[at:at + 5] + built[at + 5:], False)
    check_entry(linked)
    algebra = check_algebra(stock)
    rng = random.Random(4031)
    cases = made_cases() + many_cases() + random_cases(rng, 400)
    counts = {"fast": 0, "stock": 0, "hits": 0, "triangles": 0, "runs": 0, "cuts": 0, "points": [0, 0], "own": 0}
    for number, case in enumerate(cases):
        for mode in (MODES if number % 3 == 0 or case.fast is False else (GAME_MODES, MODES[number % len(MODES)])):
            # the original wherever the built exe's other patches give its bits, else the built exe's own call
            reference = stock if support_exact(case, mode) else called
            counts["own"] += reference is called
            expected = reference.sweep(case, mode, number)
            counts["points"][0] += reference.points
            got = linked.sweep(case, mode, number)
            counts["points"][1] += linked.points
            counts["cuts"] += compare(expected, got)
            fast = linked.stock_calls == 0
            # the stack below holds other bytes in the built exe's run: what it writes is the same again
            again = linked.sweep(case, mode, number + 1)
            assert Machine.written(again) == Machine.written(got), (number, "stack")
            expect = case.fast(mode) if callable(case.fast) else case.fast
            assert expect in (None, fast), (number, fast)
            counts["fast" if fast else "stock"] += 1
            counts["hits"] += sum(1 for e in expected[0] if e[0] == "hit")
            counts["triangles"] += len(case.triangles)
            counts["runs"] += 1
    # a round's closest points finding nothing (reportFailure(-1)), the same stand-in in both exes
    for number, case in enumerate(made_cases()[:40]):
        stock.nothing_at = linked.nothing_at = 2
        counts["cuts"] += compare(stock.sweep(case, GAME_MODES, number), linked.sweep(case, GAME_MODES, number))
    stock.nothing_at = linked.nothing_at = None
    reads = check_unwritten_reads(linked, many_cases() + made_cases()[::3])
    return algebra, len(cases), counts, reads


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    args = parser.parse_args()
    original = args.original.read_bytes()
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section = Path(patch.default_bin("section")).read_bytes()
        late_join = Path(patch.late_join_bin()).read_bytes()
        built, _ = patch.build(original, "section", section, None, late_join)
    (checked, bounded), cases, c, reads = check(original, bytes(built))
    print(f"integrateTransform keeps the identity's basis on {checked} lambdas, the triangle's radius is finite on "
          f"{bounded} bounded triangles; {cases} sweeps, {c['runs']} runs ({c['fast']} on the fast path, {c['stock']} "
          f"on the game's function), {c['triangles']} triangles, {c['hits']} hits: the original's and the built "
          f"processTriangle agree ({c['own']} capsule runs at 53 or 64-bit x87 precision against the built exe's "
          f"own call of calcTimeOfImpact); {c['cuts']} answers cut short, closest points made {c['points'][0]} -> "
          f"{c['points'][1]} times; {reads} triangles read no stack byte they did not write but the solver's "
          f"used-vertices word")


if __name__ == "__main__":
    main()
