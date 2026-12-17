#!/usr/bin/env python3
"""Run patch 401 (capsule_support_026g.asm, a code hook at the capsule case of
btConvexShape::localGetSupportVertexWithoutMarginNonVirtual) beside the
original on the same capsules and directions, and require the same bits.

    python check_capsule_support_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are, the
original's and the default build's, and each runs the function whole (0x8D680;
ECX the shape, the result and the direction on the stack, `ret 8`; its switch
takes a capsule, type 10, to 0x8D9BB) to a sentinel return, with the engine
threads' x87 control word 0x007F (24-bit precision, round to nearest), on:

- each up axis, the dimensions, scaling and margin random (a few of them 0,
  -0, denormal, infinite or NaN);
- directions random at sizes 2^-70 to 2^70, some components 0 or -0; around
  a squared length of 0.0001; with denormal components and components around
  2^-60 and 2^-126 beside large ones; of every float kind (infinities, quiet
  and signalling NaNs of several payloads, overflowing ones);

each under MXCSR 0x9FC0 (the engine's: flush to zero, denormals are zero) and
0x1FC0 (denormals are zero alone). Unicorn 2.1.4 (QEMU 5.0) applies MXCSR's
flush to zero to the x87 rather than to the SSE: under 0x9FC0 its x87
flushes and its SSE does not, under 0x1FC0 its x87 runs as the CPU's. The
patch's own path meets no value below 2^-126, so flushing changes none of its
operations; the game's code both exes share runs the same in both, either way.

Compared: the result's 16 bytes, the shape, the direction and the caller's
stack, EAX ECX EDX EBX ESI EDI EBP ESP and the flags, XMM0..7 whole, the x87's
control word, stack top and tags, MXCSR's control bits. Not compared: the
function's own frame (below the caller's ESP once it returned), the sticky
status flags (the original sets the x87's, the patch the SSE's) and what the
original left in the x87's empty registers.

Each case's path is checked as well: the original's (under 0.0001 the
direction (1, 0, 0), else made unit in the x87, its squared length read
there) against the patch's (its own, or the game's branch at 0x8D9C3). The
patch takes the game's branch exactly when the original makes the direction
unit and the squared length is infinite or NaN or a component is neither 0
nor at least 2^-60 in size. Prints the instructions of each.
"""
import os
import random
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI,
                               UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EIP,
                               UC_X86_REG_EFLAGS, UC_X86_REG_XMM0, UC_X86_REG_XMM1, UC_X86_REG_XMM2,
                               UC_X86_REG_XMM3, UC_X86_REG_XMM4, UC_X86_REG_XMM5, UC_X86_REG_XMM6,
                               UC_X86_REG_XMM7, UC_X86_REG_MXCSR, UC_X86_REG_FPCW, UC_X86_REG_FPSW,
                               UC_X86_REG_FPTAG)

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

SUPPORT = 0x8D680                   # btConvexShape::localGetSupportVertexWithoutMarginNonVirtual
UNIT_X, X87 = 0x8DA66, 0x8DA76      # the original's two ways: (1, 0, 0), or made unit in the x87
GAME = 0x8D9C3                      # the branch past the patch's jump: its way to the original's code
CAPSULE = 10
OBJ, STACK, SENTINEL = 0x30000000, 0x31000000, 0x32000000
SHAPE, DIRECTION, RESULT = OBJ, OBJ + 0x100, OBJ + 0x200
TOP = STACK + 0xF0000               # the caller's ESP before it pushes
ABOVE = 0x40                        # the caller's stack compared above its ESP
GPRS = (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI,
        UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EFLAGS)
XMMS = (UC_X86_REG_XMM0, UC_X86_REG_XMM1, UC_X86_REG_XMM2, UC_X86_REG_XMM3, UC_X86_REG_XMM4, UC_X86_REG_XMM5,
        UC_X86_REG_XMM6, UC_X86_REG_XMM7)
CONTROL = 0x007F                    # the engine threads' x87 control word
ENGINE, X87_LIKE = 0x9FC0, 0x1FC0   # MXCSR: FTZ and DAZ; DAZ alone
SMALLEST = 0x21800000               # 2^-60
NANS = (0x7FC00000, 0xFFC00000, 0x7FC12345, 0xFFFFFFFF, 0x7F800001, 0xFF812345, 0x7FBFFFFF)


def as_float(word):
    return struct.unpack("<f", struct.pack("<I", word))[0]


def word(x):
    return struct.unpack("<I", struct.pack("<f", x))[0]


class Machine:
    """One exe loaded; runs the function on a case and records the way it took."""

    def __init__(self, data, watch):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at in (OBJ, STACK, SENTINEL):
            emu.mem_map(at, 0x100000, UC_PROT_ALL)
        emu.mem_write(SENTINEL, b"\xf4")
        for at in watch:
            emu.hook_add(UC_HOOK_CODE, self.passed, begin=at, end=at)
        emu.hook_add(UC_HOOK_CODE, self.count)
        self.steps = 0

    def count(self, *_):
        self.steps += 1

    def passed(self, emu, address, _size, _data):
        self.way = address
        if address == X87:
            self.length = struct.unpack("<I", emu.mem_read(emu.reg_read(UC_X86_REG_ESP) + 0x1C, 4))[0]

    def run(self, case, mxcsr):
        emu = self.emu
        emu.mem_write(SHAPE, case.shape)
        emu.mem_write(DIRECTION, case.direction)
        emu.mem_write(RESULT, case.garbage)
        sp = TOP - 12
        emu.mem_write(sp, struct.pack("<3I", SENTINEL, RESULT, DIRECTION) + case.caller)
        for reg, value in zip(GPRS, case.registers):
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ECX, SHAPE)
        emu.reg_write(UC_X86_REG_ESP, sp)
        for reg, value in zip(XMMS, case.xmms):
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_FPCW, CONTROL)
        emu.reg_write(UC_X86_REG_FPSW, 0)
        emu.reg_write(UC_X86_REG_FPTAG, 0xFFFF)
        emu.reg_write(UC_X86_REG_MXCSR, mxcsr)
        self.way, self.length = None, None
        emu.emu_start(SUPPORT, SENTINEL, count=10_000)
        assert emu.reg_read(UC_X86_REG_EIP) == SENTINEL, "did not return"
        memory = tuple(bytes(emu.mem_read(at, size)) for at, size in
                       ((RESULT, 16), (SHAPE, len(case.shape)), (DIRECTION, 16), (TOP, ABOVE)))
        status = emu.reg_read(UC_X86_REG_FPSW)
        state = (tuple(emu.reg_read(r) for r in GPRS), tuple(emu.reg_read(r) for r in XMMS),
                 emu.reg_read(UC_X86_REG_FPCW), status >> 11 & 7, emu.reg_read(UC_X86_REG_FPTAG),
                 emu.reg_read(UC_X86_REG_MXCSR) & ~0x3F)
        return memory + state


class Case:
    """A capsule and a direction (the direction's four words given), with random registers around them."""

    def __init__(self, rng, direction):
        self.components = direction[:3]
        self.direction = struct.pack("<4I", *direction)
        up = rng.randrange(3)
        if rng.random() < 0.9:
            dims = [word(rng.uniform(0.05, 2.0)) for _ in range(3)] + [0]
            scaling = [word(1.0)] * 3 + [0] if rng.random() < 0.7 else [word(rng.uniform(-3, 3))
                                                                         for _ in range(3)] + [0]
            margin = word(rng.choice((0.04, 0.0, rng.uniform(0, 0.5))))
        else:
            dims, scaling = [odd(rng) for _ in range(4)], [odd(rng) for _ in range(4)]
            margin = odd(rng)
        shape = bytearray(0x50)
        struct.pack_into("<II", shape, 0, 0x9E48A4, CAPSULE)    # btCapsuleShape's vtable, its type
        struct.pack_into("<4I", shape, 0x10, *scaling)
        struct.pack_into("<4I", shape, 0x20, *dims)
        struct.pack_into("<I", shape, 0x30, margin)
        struct.pack_into("<I", shape, 0x40, up)
        self.shape = bytes(shape)
        self.garbage = rng.randbytes(16)
        self.caller = rng.randbytes(ABOVE)
        self.registers = [rng.getrandbits(32) for _ in GPRS[:7]]
        self.xmms = [rng.getrandbits(128) for _ in XMMS]

    def game_expected(self, length):
        """The patch leaves a made-unit direction to the game's code: an infinite or NaN squared length, or a
        component neither 0 nor at least 2^-60 in size."""
        return length >= 0x7F800000 or any(0 < c & 0x7FFFFFFF < SMALLEST for c in self.components)


def odd(rng):
    """A float word of any kind."""
    return rng.choice((
        lambda: 0, lambda: 0x80000000, lambda: 0x7F800000, lambda: 0xFF800000, lambda: rng.choice(NANS),
        lambda: rng.getrandbits(23) | rng.getrandbits(1) << 31 or 1,                            # denormal
        lambda: 0x7F7FFFFF | rng.getrandbits(1) << 31,                                          # the largest
        lambda: word(rng.choice((1.8446742e19, 1.8446744e19, 2.6e19, 1e30))) | rng.getrandbits(1) << 31,
        lambda: (rng.randrange(1, 255) << 23 | rng.getrandbits(23)) | rng.getrandbits(1) << 31,  # normal
        lambda: word(rng.uniform(-2, 2)),
    ))()


def tiny(rng):
    """A float word near the patch's limit 2^-60 or the normal floats' 2^-126, or a denormal."""
    sign = rng.getrandbits(1) << 31
    return sign | rng.choice((
        SMALLEST - 1, SMALLEST, SMALLEST + 1, SMALLEST - rng.randrange(1, 1 << 23), SMALLEST + rng.randrange(1 << 23),
        0x00800000, 0x00800001, 0x007FFFFF, 0x00800000 + rng.randrange(1 << 25),               # around 2^-126
        rng.randrange(1, 0x00800000),                                                           # denormal
        rng.randrange(0x00800000, SMALLEST),                                                    # 2^-126 to 2^-60
        word(rng.choice((1e-38, 1.2e-38, 5e-30, 1e-20, 8.6e-19, 8.7e-19)))))


def random_direction(rng):
    scale = 2.0 ** rng.uniform(-70, 70)
    v = [word(rng.gauss(0, 1) * scale) for _ in range(3)]
    for i in range(3):
        if rng.random() < 0.15:
            v[i] = rng.choice((0, 0x80000000))
    return v + [rng.getrandbits(32) if rng.random() < 0.3 else 0]


def near_limit_direction(rng):
    """A squared length at 0.0001 or a few ulps from it."""
    u = [rng.gauss(0, 1) for _ in range(3)]
    n = sum(x * x for x in u) ** 0.5
    v = [word(0.01 * x / n) for x in u]
    v = [w + rng.randrange(-8, 9) if w & 0x7FFFFFFF > 8 else w for w in v]
    return v + [0]


def tiny_direction(rng):
    """One or two components tiny or denormal, beside a large one."""
    v = [word(rng.choice((rng.uniform(-1, 1), rng.uniform(-1e10, 1e10), 2.0 ** rng.randrange(-20, 60))))
         for _ in range(3)]
    for i in rng.sample(range(3), rng.choice((1, 2))):
        v[i] = tiny(rng)
    return v + [0]


def odd_direction(rng):
    return [odd(rng) if rng.random() < 0.6 else word(rng.uniform(-5, 5)) for _ in range(3)] + [odd(rng)]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, patched = Machine(original, (UNIT_X, X87)), Machine(bytes(built), (GAME,))
    rng = random.Random(401)
    failed = 0
    for what, count, make in (("random directions at 2^-70..2^70", 30000, random_direction),
                              ("squared lengths at 0.0001", 6000, near_limit_direction),
                              ("tiny and denormal components beside large ones", 20000, tiny_direction),
                              ("directions of every float kind", 20000, odd_direction)):
        bad, ways, steps, differ, astray = [], {}, [0, 0], 0, 0
        for n in range(count):
            case = Case(rng, make(rng))
            for mxcsr in (ENGINE, X87_LIKE):
                stock.steps = patched.steps = 0
                a, b = stock.run(case, mxcsr), patched.run(case, mxcsr)
                steps[0] += stock.steps
                steps[1] += patched.steps
                way = ("(1, 0, 0)" if stock.way == UNIT_X else "made unit",
                       "the game's" if patched.way == GAME else "its own")
                ways[way] = ways.get(way, 0) + 1
                expected = stock.way == X87 and case.game_expected(stock.length)
                differ += a != b
                astray += (patched.way == GAME) != expected
                if a != b or (patched.way == GAME) != expected:
                    bad.append((n, mxcsr, case.direction.hex(), case.shape[0x10:0x44].hex(), way, a, b))
        failed += bool(bad)
        print(f"  {'ok' if not bad else 'FAIL'}  {what}: {count} cases twice, {differ} differ, {astray} took the "
              f"wrong way; ways (original, patch) {dict(sorted(ways.items()))}; instructions {steps[0]} original, "
              f"{steps[1]} patched")
        bad.sort(key=lambda case: case[5] == case[6])        # differing bits first
        for n, mxcsr, direction, shape, way, a, b in bad[:5]:
            print(f"        case {n} MXCSR {mxcsr:#x}: direction {direction} shape {shape} {way}")
            for x, y, name in zip(a, b, ("result", "shape", "direction", "caller", "registers", "xmm", "x87 cw",
                                         "x87 top", "x87 tags", "mxcsr")):
                if x != y:
                    print(f"          {name}: original {x}, patched {y}")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
