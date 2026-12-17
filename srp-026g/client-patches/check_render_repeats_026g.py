#!/usr/bin/env python3
"""Run patch 399 (render_repeats_026g.asm) in the default build beside the
original exe, on the same made-up memory, and require the same results.

    python check_render_repeats_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are; the
game's own code runs in both, around the patch's.

The previous cascade's cull: prepare_visibile_objects' call of remove_if
(0x1753B6) runs in both over a list of surfaces, with the game's predicate
(0x173FC0), the models' own get_aabb (static, skeleton and user models, their
vtables the exe's), aabb::modify and cuboid::test_inexact (the build's are
patches 235 and 220), and a cuboid the game's frustum constructor (0xEF940)
made from a light's orthographic matrix along the sun, as a cascade's is.
Lists: empty; runs of 1 to 16 surfaces of one model and transform in any
order, a model again after another; a model's run with a second transform; two
models with one transform; all surfaces in, none in; 4096 surfaces. After it,
in the build as in the original: EAX (the new end), the list's every word to
its old end, the statistics' count of the predicate's yes, EBX, ESI, EDI, EBP
and ESP. How often each asked the predicate is printed.

The frame's clear (0x150460) runs whole in both over a made-up scene's list
of static, skeleton and user models, their surfaces' masks and bytes +62h
random, 0 to 255 surfaces, with its statics made at the call (the first) and
already made. After it, in the build as in the original: every byte of the
models and their surfaces, the statics and their guard, EBX, ESI, EDI, EBP
and ESP. The calls of the static get_surfaces (0x16F390) are printed.
"""
import math
import os
import random
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, \
    UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EIP

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

CALL_SITE, AFTER_CALL = 0x1753B6, 0x1753BB      # prepare's `call 0x176280`
PREDICATE, FRUSTUM, CLEAR = 0x173FC0, 0xEF940, 0x150460
STATIC_GET_SURFACES = 0x16F390
STATISTICS, YES = 0x226048C, 0x38E8
STATICS, STATICS_SIZE = 0x2261888, 0x54          # the clear's zero eye, identity and guard (0x22618D8)
STATIC, SKELETON, USER = 0x9F2B24, 0x9F0F24, 0x9ECE6C
SCENE_LIST = 0x9B358C
DATA, DATA_SIZE = 0x30000000, 0x1000000
STACK, SENTINEL, STATS, SCENE = 0x21000000, 0x22000000, 0x23000000, 0x40000000
SP = STACK + 0x1F000
KEPT = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP)
LIMIT = 200_000_000


def f32(x):
    return struct.unpack("<f", struct.pack("<f", x))[0]


class Memory:
    """A made-up heap at DATA, the same bytes for both exes."""

    def __init__(self, rng):
        self.rng, self.bytes, self.used = rng, bytearray(), 0

    def room(self, size, fill=None):
        at = DATA + self.used
        self.used += (size + 15) & ~15
        assert self.used <= DATA_SIZE
        self.bytes.extend(b"\0" * (self.used - len(self.bytes)))
        self.put(at, self.rng.randbytes(size) if fill is None else fill * size)
        return at

    def put(self, at, data):
        self.bytes[at - DATA:at - DATA + len(data)] = data

    def word(self, at, value):
        self.put(at, struct.pack("<I", value & 0xFFFFFFFF))


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        emu.mem_map(DATA, DATA_SIZE, UC_PROT_ALL)
        for at in (STACK, SENTINEL, STATS):
            emu.mem_map(at, 0x20000, UC_PROT_ALL)
        emu.mem_map(SCENE + (SCENE_LIST & ~0xFFF), 0x1000, UC_PROT_ALL)
        self.asked = self.listed = 0
        emu.hook_add(UC_HOOK_CODE, self._asked, begin=PREDICATE, end=PREDICATE)
        emu.hook_add(UC_HOOK_CODE, self._listed, begin=STATIC_GET_SURFACES, end=STATIC_GET_SURFACES)

    def _asked(self, *_):
        self.asked += 1

    def _listed(self, *_):
        self.listed += 1

    def dword(self, at):
        return struct.unpack("<I", bytes(self.emu.mem_read(at, 4)))[0]

    def call(self, start, stop, regs, stack=b""):
        emu = self.emu
        emu.mem_write(SP, stack)
        for reg, value in regs.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESP, SP)
        try:
            emu.emu_start(start, stop, count=LIMIT)
        except UcError as error:
            return f"fault at {emu.reg_read(UC_X86_REG_EIP):#x}: {error}"
        if emu.reg_read(UC_X86_REG_EIP) != stop:
            return f"stopped at {emu.reg_read(UC_X86_REG_EIP):#x}"
        return None

    def cull(self, case):
        """frustum::frustum on the light's matrix, then prepare's call of remove_if."""
        emu = self.emu
        emu.mem_write(DATA, bytes(case["memory"]))
        self.word(STATISTICS, STATS)
        self.word(STATS + YES, 7)
        fault = self.call(FRUSTUM, SENTINEL, {UC_X86_REG_EAX: case["light"], UC_X86_REG_ESI: case["cuboid"]},
                          struct.pack("<I", SENTINEL))
        if fault:
            return fault
        first, end = case["list"], case["list"] + 4 * case["count"]
        self.asked = 0
        regs = {UC_X86_REG_EAX: 0x11111111, UC_X86_REG_EBX: 0x22222222, UC_X86_REG_ECX: 0x33333333,
                UC_X86_REG_EDX: 0x44444444, UC_X86_REG_ESI: end, UC_X86_REG_EDI: end, UC_X86_REG_EBP: 0x55555555}
        stack = struct.pack("<I3fI", first, *case["sun"], case["cuboid"])
        fault = self.call(CALL_SITE, AFTER_CALL, regs, stack)
        if fault:
            return fault
        return {"new end": emu.reg_read(UC_X86_REG_EAX) - first,
                "list": bytes(emu.mem_read(first, end - first)),
                "yes count": self.dword(STATS + YES),
                "registers": [emu.reg_read(r) for r in KEPT],
                "cuboid": bytes(emu.mem_read(case["cuboid"], 0x78))}

    def clear(self, case):
        """renderer::render's call of the clear over the case's scene."""
        emu = self.emu
        emu.mem_write(DATA, bytes(case["memory"]))
        emu.mem_write(SCENE + SCENE_LIST, struct.pack("<II", case["models"], case["models"] + 4 * case["count"]))
        if case["first"]:
            emu.mem_write(STATICS, bytes(STATICS_SIZE))
        self.listed = 0
        regs = {UC_X86_REG_EAX: SCENE, UC_X86_REG_EBX: 0x22222222, UC_X86_REG_ECX: 0x33333333,
                UC_X86_REG_EDX: 0x44444444, UC_X86_REG_ESI: 0x66666666, UC_X86_REG_EDI: 0x77777777,
                UC_X86_REG_EBP: 0x55555555}
        fault = self.call(CLEAR, SENTINEL, regs, struct.pack("<I", SENTINEL))
        if fault:
            return fault
        return {"memory": bytes(emu.mem_read(DATA, len(case["memory"]))),
                "statics": bytes(emu.mem_read(STATICS, STATICS_SIZE)),
                "registers": [emu.reg_read(r) for r in KEPT]}

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value))


def rotation(rng, upright=False):
    """Rows i, j, k of a rotation (row vectors)."""
    a, b, c = rng.uniform(-math.pi, math.pi), rng.uniform(-1.2, 1.2), rng.uniform(-math.pi, math.pi)
    if upright:
        b = c = 0.0
    ca, sa, cb, sb, cc, sc = math.cos(a), math.sin(a), math.cos(b), math.sin(b), math.cos(c), math.sin(c)
    return [[ca * cc + sa * sb * sc, cb * sc, -sa * cc + ca * sb * sc],
            [-ca * sc + sa * sb * cc, cb * cc, sa * sc + ca * sb * cc],
            [sa * cb, -sb, ca * cb]]


def matrix(rows, at):
    return struct.pack("<16f", *[f32(x) for r in rows for x in r + [0.0]], *[f32(x) for x in at], 1.0)


def sun_frame(rng):
    """The sun's direction and an orthonormal frame with it as the third axis."""
    az, alt = rng.uniform(0, 2 * math.pi), rng.uniform(0.3, 1.4)
    k = [math.cos(az) * math.cos(alt), -math.sin(alt), math.sin(az) * math.cos(alt)]
    up = [0.0, 1.0, 0.0] if abs(k[1]) < 0.9 else [1.0, 0.0, 0.0]
    i = [up[1] * k[2] - up[2] * k[1], up[2] * k[0] - up[0] * k[2], up[0] * k[1] - up[1] * k[0]]
    n = math.sqrt(sum(x * x for x in i))
    i = [x / n for x in i]
    j = [k[1] * i[2] - k[2] * i[1], k[2] * i[0] - k[0] * i[2], k[0] * i[1] - k[1] * i[0]]
    return i, j, k


def light_matrix(frame, centre, half, depth):
    """World to the light's clip space, row vectors: x and y within +-half of the centre across
    the sun, z within +-depth along it, mapped to -1..1, -1..1, 0..1 (a cascade's projection)."""
    i, j, k = frame
    cols = [[x / half for x in i], [x / half for x in j], [x / (2 * depth) for x in k]]
    offset = [-sum(c * v for c, v in zip(col, centre)) for col in cols]
    offset[2] += 0.5
    rows = [[cols[0][r], cols[1][r], cols[2][r], 0.0] for r in range(3)]
    return struct.pack("<16f", *[f32(x) for r in rows for x in r], *[f32(x) for x in offset], 1.0)


def model(memory, kind, box):
    """A model of the kind (its vtable the exe's) whose get_aabb gives `box` (min xyz, max xyz)."""
    packed = struct.pack("<6f", *[f32(x) for x in box])
    if kind == SKELETON:
        at = memory.room(0x62E0)
        memory.put(at + 0x62B8, packed)
    else:
        at, resource = memory.room(0x2A0), memory.room(0x130)
        memory.word(at + 0x290, resource)
        memory.put(resource + (0x108 if kind == STATIC else 0x20), packed)
    memory.word(at, kind)
    return at


def local_box(rng):
    h = [rng.uniform(0.2, 12) for _ in range(3)]
    c = [rng.uniform(-2, 2) for _ in range(3)]
    if rng.random() < 0.1:
        h[rng.randrange(3)] = 0.0
    return [c[n] - h[n] for n in range(3)] + [c[n] + h[n] for n in range(3)]


def cull_case(rng, what, runs, spread=90.0, flat=False, kinds=(STATIC, STATIC, STATIC, USER, SKELETON)):
    """`runs` runs of surfaces; each run one model and transform, 1 to 16 long; models drawn from a
    pool, so a model comes again after others; some runs with another transform of their model,
    some models with another's transform."""
    memory = Memory(rng)
    frame = sun_frame(rng)
    centre = [rng.uniform(-200, 200), rng.uniform(-20, 20), rng.uniform(-200, 200)]
    light, cuboid = memory.room(64), memory.room(0x78)
    memory.put(light, light_matrix(frame, centre, 60.0, 400.0))

    def place():
        i, j, k = frame
        u, v, w = rng.uniform(-spread, spread), rng.uniform(-spread, spread), rng.uniform(-150, 150)
        return [centre[n] + u * i[n] + v * j[n] + w * k[n] for n in range(3)]

    def transform():
        at = memory.room(64)
        memory.put(at, matrix(rotation(rng, upright=flat), place()))
        return at

    pool = []
    for _ in range(max(1, runs // 3)):
        kind = rng.choice(kinds)
        pool.append((model(memory, kind, local_box(rng)), transform()))
    surfaces = []
    for _ in range(runs):
        owner, own = rng.choice(pool)
        shape = rng.random()
        if shape < 0.12:
            own = transform()                                    # the model with a second transform
        elif shape < 0.2:
            own = rng.choice(pool)[1]                            # another model's transform
        for _ in range(rng.choice((1, 1, 2, 3, 4, 6, 8, 16))):
            surface = memory.room(0x64)
            memory.word(surface + 0x3C, owner)
            memory.word(surface + 0x50, own)
            surfaces.append(surface)
    at = memory.room(4 * len(surfaces) + 16)
    memory.put(at, struct.pack(f"<{len(surfaces)}I", *surfaces))
    sun = [f32(x) for x in frame[2]]
    return {"what": what, "memory": memory.bytes, "light": light, "cuboid": cuboid, "sun": sun,
            "list": at, "count": len(surfaces)}


def surfaces_of(memory, rng, count, masks):
    at = memory.room(0x64 * max(count, 1))
    for n in range(count):
        surface = at + 0x64 * n
        memory.word(surface + 0x44, masks(rng))
        memory.put(surface + 0x62, bytes([rng.choice((0, 1, 1, 0xFF, rng.randrange(256)))]))
    return at


def clear_case(rng, what, models, first, counts=None, masks=None):
    memory = Memory(rng)
    counts = counts or (lambda r: r.choice((0, 1, 2, 5, 12, 30, r.randrange(256))))
    masks = masks or (lambda r: r.choice((1, 3, 2, 0, 5, r.getrandbits(32))))
    made = []
    for _ in range(models):
        kind = rng.choice((STATIC, STATIC, STATIC, STATIC, SKELETON, USER))
        if kind == STATIC:
            at = memory.room(0x2A0)
            count = counts(rng)
            memory.put(at + 0x294, bytes([count]))
            memory.word(at + 0x298, surfaces_of(memory, rng, count, masks))
        elif kind == SKELETON:
            at = memory.room(0x62E0)
            count = rng.choice((0, 1, 7, 40))
            memory.put(at + 0x62D0, bytes([count]))
            memory.word(at + 0x62D4, surfaces_of(memory, rng, count, masks))
        else:
            at = memory.room(0x300)
            memory.word(at + 0x294 + 0x44, masks(rng))
        memory.word(at, kind)
        made.append(at)
    at = memory.room(4 * len(made) + 16)
    memory.put(at, struct.pack(f"<{len(made)}I", *made))
    return {"what": what, "memory": memory.bytes, "models": at, "count": len(made), "first": first}


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, patched = Run(original), Run(bytes(built))
    failed = 0

    def check(what, ok, detail=""):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f"\n      {detail}" if not ok and detail else ""))

    for site, opcode in ((CALL_SITE, 0xE8), (0x1504FC, 0xE9)):
        at = site - base.IMAGE_BASE - 0x1000 + 0x400                 # .text: RVA 1000h at file 400h
        check(f"the site {site:#x} is hooked in the build",
              built[at] == opcode and bytes(built[at:at + 5]) != original[at:at + 5])

    rng = random.Random(399)
    cull = [cull_case(rng, "an empty list", 0)]
    cull += [cull_case(rng, f"runs of one model and transform, seed {n}", rng.randrange(5, 120)) for n in range(40)]
    cull += [cull_case(rng, f"close together: most surfaces inside, seed {n}", 60, spread=25.0) for n in range(10)]
    cull += [cull_case(rng, f"spread out: most surfaces across or outside, seed {n}", 60, spread=200.0)
             for n in range(10)]
    cull += [cull_case(rng, "one skeleton model's runs", 30, kinds=(SKELETON,)),
             cull_case(rng, "user models' runs", 30, kinds=(USER,)),
             cull_case(rng, "upright transforms", 80, flat=True)]
    big = cull_case(rng, "4096 surfaces, a full list", 1000, spread=60.0)
    assert big["count"] >= 4096
    big["count"] = 4096
    cull.append(big)
    asked = [0, 0]
    yes = 0
    for case in cull:
        a, b = stock.cull(case), patched.cull(case)
        asked[0] += stock.asked
        asked[1] += patched.asked
        if isinstance(a, dict):
            yes += case["count"] - a["new end"] // 4
        check(f"cull: {case['what']} ({case['count']} surfaces)", a == b and isinstance(a, dict),
              f"original {a if isinstance(a, str) else ''} build {b if isinstance(b, str) else ''}"
              + "".join(f" {k} differ" for k in (a if isinstance(a, dict) and isinstance(b, dict) else {})
                        if a[k] != b[k]))
    print(f"  the predicate asked {asked[0]} times by the original, {asked[1]} by the build; "
          f"{yes} surfaces left out")
    check("the cases have surfaces left out and kept", 0 < yes < sum(c["count"] for c in cull))

    clear = [clear_case(rng, "an empty scene, the statics made at the call", 0, True),
             clear_case(rng, "a scene, the statics made at the call", 40, True),
             clear_case(rng, "a scene, the statics already made", 60, False),
             clear_case(rng, "static models of 255 surfaces", 6, False, counts=lambda r: 255),
             clear_case(rng, "every mask with bit 1", 50, False, masks=lambda r: r.getrandbits(32) | 1),
             clear_case(rng, "no mask with bit 1", 50, False, masks=lambda r: r.getrandbits(32) & ~1)]
    clear += [clear_case(rng, f"a scene, seed {n}", rng.randrange(1, 200), False) for n in range(20)]
    listed = [0, 0]
    for case in clear:
        a, b = stock.clear(case), patched.clear(case)
        listed[0] += stock.listed
        listed[1] += patched.listed
        check(f"clear: {case['what']} ({case['count']} models)", a == b and isinstance(a, dict),
              f"original {a if isinstance(a, str) else ''} build {b if isinstance(b, str) else ''}"
              + "".join(f" {k} differ" for k in (a if isinstance(a, dict) and isinstance(b, dict) else {})
                        if a[k] != b[k]))
    print(f"  the static get_surfaces called {listed[0]} times by the original, {listed[1]} by the build")
    check("the build lists no static model", listed[0] > 0 and listed[1] == 0)

    if failed:
        sys.exit(f"{failed} check(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
