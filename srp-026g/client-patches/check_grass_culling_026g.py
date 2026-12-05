#!/usr/bin/env python3
"""Run patch 307 (the Rust patch `grass_culling`: grass_world's patches tree
walked only as far as its caller keeps patches) against the game's own walk,
on the same made-up grass worlds, and require what the callers keep to be
the same, in the same order.

    python check_grass_culling_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are; each
step runs the game's own code:

- the tree made: loose_oct_tree::loose_oct_tree (0x393B0) and
  grass_world::grass_world's store of it (0x15F95F to 0x15F965,
  `grass_world.tree_made`, where the patch puts its methods on the tree);
- every patch's collision object inserted through the tree's vtable (+0),
  its box from its own update_aabb (+20h): its origin +- its half size, the
  origin the box center moved by -0.25..-0.15 m on each axis as
  grass_patch::init_collision makes it;
- grass_world::process_culling (0x160470, whole): the camera's frustum
  query, the 100 m (or the detail setting's) filter, the LODs, the sort;
- grass_world::render (0x1606F0, whole) with its shadow flag: the
  cascade's frustum query, the camera frustum's filter, the sort; its
  grass_patch::render (0x1CC980) is a stub that records each call and
  whether the real one would draw (the box center within the draw
  distance, (dz^2 + dy^2) + dx^2 in single precision as 0x1CCBB1..0x1CCC2C).

Compared, the build with the tree's methods ours against the same build
with the game's methods left on the tree (the same detail patch, the same
sort), for each detail setting, and the original exe at Normal:
process_culling's visible patches and each patch's LOD after it, byte for
byte; the shadow pass's grass_patch::render calls that draw (the patch and
every argument), in order, and every call of ours being one of the game's,
in its order. Also two patches of the same shadow key within the draw
distance (the walk gives the query back to the game: every call the
same), and the check (SKHID_GRASS_CHECK=1) on.
Stubbed: the delay-loaded D3DPERF_BeginEvent / EndEvent (0xAF0038,
0xAF0040), CreateFileA (the patches' log: fails), GetEnvironmentVariableA
(unset, or "1" for the check's run), grass_patch::render, the collision
objects' cuboid_test (+10h: 1, as a grass box instance's 0x301CA0) and
update_aabb (+20h). The instructions each took are printed.
"""
import math
import os
import random
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, \
    UC_X86_REG_ESP, UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EIP

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

TREE_CONSTRUCTOR, TREE_MADE, TREE_STORED = 0x393B0, 0x15F95F, 0x15F965
PROCESS_CULLING, RENDER, PATCH_RENDER = 0x160470, 0x1606F0, 0x1CC980
ORIGINAL_METHODS = 0x9DE254
STATS_SLOT, OPTIONS_SLOT = 0x226048C, 0x2260498
DELAYED = {0xAF0038: ("D3DPERF_BeginEvent", 8), 0xAF0040: ("D3DPERF_EndEvent", 0)}
IMPORTS = {0x870048: ("CreateFileA", 28), 0x8701B4: ("GetEnvironmentVariableA", 12),
           0x870118: ("GetCurrentThreadId", 0)}
PATCH_SIZE, OBJECT_SIZE = 0x40BC, 0x60
CELL = 16.0

WORLD, PATCHES, OBJECTS, TREE = 0x30000000, 0x31000000, 0x33000000, 0x34000000
CTX, STATS, OPTIONS, VISIBLE = 0x35000000, 0x35100000, 0x35110000, 0x35120000
STUBS, DATA, STACK, SENTINEL = 0x3E000000, 0x3F000000, 0x3C000000, 0x3D000000
OBJECT_METHODS = STUBS + 0x800
CAMERA, VIEWER = DATA + 0x100, DATA + 0x200
NODES, LIMIT = 0x2000, 80_000_000
TREE_ROOM = 0x34 + 0x28 * NODES + 0x1000


def f32(x):
    return struct.unpack("<f", struct.pack("<f", x))[0]


def drawn(viewer, box, draw_distance):
    """grass_patch::render's distance test (0x1CCBB1..0x1CCC2C), single precision."""
    d = [f32(viewer[k] - f32(f32(box[k + 3] + box[k]) * 0.5)) for k in range(3)]
    squared = f32(f32(f32(d[2] * d[2]) + f32(d[1] * d[1])) + f32(d[0] * d[0]))
    return not squared > f32(f32(draw_distance) * f32(draw_distance))


class Run:
    def __init__(self, data, adopt, check=False, detail=0):
        self.adopt, self.check = adopt, check
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((WORLD, 0x1000), (PATCHES, 0x2000000), (OBJECTS, 0x100000), (TREE, TREE_ROOM),
                         (CTX, 0x10000), (STATS, 0x10000), (OPTIONS, 0x1000), (VISIBLE, 0x10000),
                         (STUBS, 0x1000), (DATA, 0x10000), (STACK - 0x100000, 0x200000), (SENTINEL, 0x1000)):
            emu.mem_map(at, (size + 0xFFF) & ~0xFFF, UC_PROT_ALL)
        self.stubs = {}
        for i, (slot, (name, pops)) in enumerate({**IMPORTS, **DELAYED}.items()):
            self.stub(STUBS + 0x10 * i, name, pops)
            self.word(slot, STUBS + 0x10 * i)
        self.stub(STUBS + 0x200, "cuboid_test", 4)
        self.word(OBJECT_METHODS + 0x10, STUBS + 0x200)
        self.stub(STUBS + 0x210, "update_aabb", 8)
        self.word(OBJECT_METHODS + 0x20, STUBS + 0x210)
        self.stubs[PATCH_RENDER] = ("patch_render", 0x20)
        self.word(STATS_SLOT, STATS)
        self.word(OPTIONS_SLOT, OPTIONS)
        emu.mem_write(OPTIONS + 0x50, struct.pack("<2f", 60.0, 30.0))   # grass LOD 1 and 2 distances
        if detail:
            self.word(base.BUILT_ARENA[0].symbols["detail_state"], detail)
        self.calls, self.steps, self.stop = [], 0, None
        emu.hook_add(UC_HOOK_CODE, self.step)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def floats(self, at, n):
        return struct.unpack(f"<{n}f", self.emu.mem_read(at, 4 * n))

    def stub(self, at, name, pops):
        self.emu.mem_write(at, b"\xCC")
        self.stubs[at] = (name, pops)

    def step(self, emu, address, size, _):
        self.steps += 1
        if address == self.stop:
            emu.emu_stop()
            return
        stub = self.stubs.get(address)
        if stub is None:
            return
        name, pops = stub
        sp, ecx, result = emu.reg_read(UC_X86_REG_ESP), emu.reg_read(UC_X86_REG_ECX), 0
        if name == "CreateFileA":
            result = 0xFFFFFFFF
        elif name == "GetCurrentThreadId":
            result = 1
        elif name == "GetEnvironmentVariableA" and self.check:      # SKHID_GRASS_CHECK=1
            emu.mem_write(self.read(sp + 8), b"1\0")
            result = 1
        elif name == "cuboid_test":
            result = 1
        elif name == "update_aabb":                                  # thiscall (out, transform): its box
            out = self.read(sp + 4)
            emu.mem_write(out, bytes(emu.mem_read(ecx + 0x34, 24)))
            result = out
        elif name == "patch_render":                                 # stdcall, EDI the patch
            args = struct.unpack("<8I", emu.mem_read(sp + 4, 32))
            patch, viewer = emu.reg_read(UC_X86_REG_EDI), self.floats(args[3], 3)
            box = self.floats(patch + 0x60, 6)
            self.calls.append((patch, args[0], args[1], viewer, args[4], args[5], args[6], args[7],
                               drawn(viewer, box, struct.unpack("<f", struct.pack("<I", args[6]))[0])))
        emu.reg_write(UC_X86_REG_EAX, result)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def run(self, start, stop, regs, args=()):
        sp = STACK - 4 * (len(args) + 1)
        self.emu.mem_write(sp, struct.pack(f"<{len(args) + 1}I", SENTINEL, *args))
        for reg in (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, UC_X86_REG_ESI,
                    UC_X86_REG_EDI, UC_X86_REG_EBP):
            self.emu.reg_write(reg, regs.get(reg, 0x0BADF00D))
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.stop, self.steps = stop, 0
        try:
            self.emu.emu_start(start, SENTINEL, count=LIMIT)
        except UcError as error:
            raise SystemExit(f"{start:#x}: {error} at {self.emu.reg_read(UC_X86_REG_EIP):#x}")
        at = self.emu.reg_read(UC_X86_REG_EIP)
        if at not in (stop, SENTINEL):
            raise SystemExit(f"{start:#x}: stopped at {at:#x}, not {stop:#x}")
        return self.steps

    def world(self, patches):
        """The tree made and stored as grass_world::grass_world does, then every patch:
        its box and origin, its object inserted through the tree's methods."""
        self.emu.mem_write(TREE, bytes(TREE_ROOM))
        self.run(TREE_CONSTRUCTOR, SENTINEL, {UC_X86_REG_ECX: TREE + 0x34, UC_X86_REG_EDX: NODES}, (TREE,))
        if self.adopt:
            self.run(TREE_MADE, TREE_STORED, {UC_X86_REG_ECX: TREE, UC_X86_REG_EBX: WORLD})
        else:
            self.word(WORLD + 0x1C0, TREE)
        self.methods = self.read(TREE)
        self.word(WORLD + 0x148, PATCHES)
        self.word(WORLD + 0x14C, PATCHES + PATCH_SIZE * len(patches))
        for i, (box, origin) in enumerate(patches):
            patch, obj = PATCHES + PATCH_SIZE * i, OBJECTS + OBJECT_SIZE * i
            self.emu.mem_write(patch + 0x60, struct.pack("<6f", *box))
            self.emu.mem_write(patch + 0x4084, struct.pack("<3f", *origin))
            self.word(patch + 0x409C, 3)                                 # its LODs
            half = [f32((box[k + 3] - box[k]) * 0.5) for k in range(3)]
            self.emu.mem_write(obj, bytes(OBJECT_SIZE))
            self.word(obj, OBJECT_METHODS)
            self.word(obj + 0x24, patch)
            self.word(obj + 0x28, 1)
            self.emu.mem_write(obj + 0x34, struct.pack("<6f", *[f32(origin[k] - half[k]) for k in range(3)],
                                                       *[f32(origin[k] + half[k]) for k in range(3)]))
            self.run(self.read(self.methods), SENTINEL, {UC_X86_REG_ECX: TREE}, (obj, CAMERA))

    def culling(self, view_projection, eye):
        self.emu.mem_write(CTX + 0x5098, struct.pack("<16f", *view_projection))
        self.emu.mem_write(CTX + 0x54A4, struct.pack("<3f", *eye))
        for at in (0x154, 0x158):
            self.word(WORLD + at, VISIBLE)
        self.word(WORLD + 0x15C, VISIBLE + 0x10000)
        steps = self.run(PROCESS_CULLING, SENTINEL, {UC_X86_REG_EDI: WORLD}, (CTX,))
        end = self.read(WORLD + 0x158)
        visible = struct.unpack(f"<{(end - VISIBLE) // 4}I", self.emu.mem_read(VISIBLE, end - VISIBLE))
        return [(p, self.read(p + 0x4098)) for p in visible], steps

    def shadow(self, cascade, camera, viewer, draw_distance):
        self.emu.mem_write(CTX + 0x5098, struct.pack("<16f", *cascade))
        self.emu.mem_write(CAMERA, struct.pack("<16f", *camera))
        self.emu.mem_write(VIEWER, struct.pack("<3f", *viewer))
        self.calls = []
        steps = self.run(RENDER, SENTINEL, {}, (WORLD, CTX, CAMERA, VIEWER, 0x1A, 0,
                                                struct.unpack("<I", struct.pack("<f", draw_distance))[0], 0, 1))
        return self.calls, steps


def grass(rng, side, ties=()):
    """A field of patches on the game's 16 m grid, some cells empty: each box
    a cell with its grass's height, its origin the box center moved by
    -0.25..-0.15 m on each axis (init_collision's jitter); `ties` origins as given."""
    out = []
    for i in range(side):
        for j in range(side):
            if rng.random() < 0.15:
                continue
            x0, z0, y0 = (i - side / 2) * CELL, (j - side / 2) * CELL, rng.uniform(-3, 8)
            box = [f32(x0), f32(y0 - 0.2), f32(z0), f32(x0 + CELL), f32(y0 + rng.uniform(0.3, 1.5) + 3), f32(z0 + CELL)]
            origin = [f32((box[k] + box[k + 3]) * 0.5 + rng.uniform(-0.25, -0.15)) for k in range(3)]
            out.append((box, origin))
    for origin in ties:
        box = [f32(origin[0] - 8), f32(origin[1] - 1), f32(origin[2] - 8), f32(origin[0] + 8), f32(origin[1] + 2),
               f32(origin[2] + 8)]
        out.append((box, [f32(k) for k in origin]))
    return out


def camera(rng, eye, far):
    yaw, pitch = rng.uniform(0, 2 * math.pi), rng.uniform(-0.6, 0.4)
    return look(eye, yaw, pitch, perspective(rng.uniform(0.9, 1.4), rng.uniform(1.3, 2.0), 0.1, far))


def cascade(rng, eye, width):
    yaw, pitch = rng.uniform(0, 2 * math.pi), -rng.uniform(0.4, 1.3)
    back = [math.sin(yaw) * math.cos(pitch), math.sin(pitch), math.cos(yaw) * math.cos(pitch)]
    at = [eye[k] - back[k] * 300 + rng.uniform(-width / 4, width / 4) for k in range(3)]
    return look(at, yaw, pitch, orthographic(width, 1.0, 600.0))


def perspective(fov, aspect, near, far):
    ys = 1 / math.tan(fov / 2)
    return [ys / aspect, 0, 0, 0, 0, ys, 0, 0, 0, 0, far / (far - near), 1, 0, 0, -near * far / (far - near), 0]


def orthographic(width, near, far):
    return [2 / width, 0, 0, 0, 0, 2 / width, 0, 0, 0, 0, 1 / (far - near), 0, 0, 0, -near / (far - near), 1]


def look(eye, yaw, pitch, projection):
    """A view (row vectors) from `eye` along yaw/pitch, times `projection`."""
    f = [math.sin(yaw) * math.cos(pitch), math.sin(pitch), math.cos(yaw) * math.cos(pitch)]
    r = [math.cos(yaw), 0.0, -math.sin(yaw)]
    u = [f[1] * r[2] - f[2] * r[1], f[2] * r[0] - f[0] * r[2], f[0] * r[1] - f[1] * r[0]]
    dot = lambda a, b: sum(x * y for x, y in zip(a, b))
    view = [r[0], u[0], f[0], 0, r[1], u[1], f[1], 0, r[2], u[2], f[2], 0, -dot(r, eye), -dot(u, eye), -dot(f, eye), 1]
    return [sum(view[i * 4 + k] * projection[k * 4 + j] for k in range(4)) for i in range(4) for j in range(4)]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    built = bytes(built)
    failed = 0

    def check(ok, text):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {text}")

    def field(seed, side, frames, game, ours, ties=(), draw_distance=25.0):
        """The same field and frames through both: each frame process_culling on a camera
        and the shadow pass on two cascades around its eye."""
        rng = random.Random(seed)
        patches = grass(rng, side, ties)
        for run in (game, ours):
            run.world(patches)
        out = dict(culling=0, culling_differ=0, visible=0, shadow=0, shadow_differ=0, extra=0, drawn=0, calls=[0, 0],
                   steps=[[0, 0], [0, 0]], methods=(game.methods, ours.methods), same_calls=0)
        spread = side * CELL / 2
        for _ in range(frames):
            eye = [rng.uniform(-spread, spread), rng.uniform(0, 12), rng.uniform(-spread, spread)]
            if ties:
                eye = [0.0, 0.0, 0.0]
            view = camera(rng, eye, rng.choice([300.0, 1000.0]))
            (a, sa), (b, sb) = game.culling(view, eye), ours.culling(view, eye)
            out["culling"] += 1
            out["visible"] += len(a)
            out["culling_differ"] += a != b
            out["steps"][0][0] += sa
            out["steps"][0][1] += sb
            for width in (60.0, 180.0):
                shadow_view = cascade(rng, eye, width)
                (a, sa), (b, sb) = game.shadow(shadow_view, view, eye, draw_distance), \
                    ours.shadow(shadow_view, view, eye, draw_distance)
                out["shadow"] += 1
                out["calls"][0] += len(a)
                out["calls"][1] += len(b)
                kept_a, kept_b = [c for c in a if c[-1]], [c for c in b if c[-1]]
                out["drawn"] += len(kept_a)
                out["shadow_differ"] += kept_a != kept_b
                out["same_calls"] += a == b
                it = iter(a)
                out["extra"] += not all(any(c == d for d in it) for c in b)     # ours a subsequence of the game's
                out["steps"][1][0] += sa
                out["steps"][1][1] += sb
        return out

    def report(r, label):
        print(f"{label}:")
        check(r["methods"][0] == ORIGINAL_METHODS and r["methods"][1] != ORIGINAL_METHODS,
              "the tree made through grass_world::grass_world's store: the patch's methods on it "
              "(the game's on the other)")
        check(r["culling_differ"] == 0 and r["visible"] > 0,
              f"objects query through process_culling: {r['culling']} frames, {r['visible']} visible patches, "
              f"the list and its LODs differ in {r['culling_differ']}")
        check(r["shadow_differ"] == 0 and r["extra"] == 0 and r["drawn"] > 0,
              f"objects query through the shadow pass: {r['shadow']} cascades, grass_patch::render called "
              f"{r['calls'][0]} times by the game's walk, {r['calls'][1]} by ours, {r['drawn']} drawing; those "
              f"differ in {r['shadow_differ']}, ours not the game's in {r['extra']}")
        print(f"        instructions: process_culling {r['steps'][0][0]} game, {r['steps'][0][1]} ours; "
              f"the shadow pass {r['steps'][1][0]} game, {r['steps'][1][1]} ours")

    for seed, side, frames, detail in ((297, 24, 30, 0), (298, 40, 20, 0), (299, 24, 20, 1), (300, 24, 12, 2)):
        r = field(seed, side, frames, Run(built, adopt=False, detail=detail), Run(built, adopt=True, detail=detail))
        report(r, f"a field of {side}x{side} cells, {frames} frames, detail {('Normal', 'High', 'Maximum')[detail]}")
    # Maximum's shadow distance (detail_grass_shadow_distance's 10^6 m): a reach past the whole tree
    # is the game's own walk, once (not ours, then the game's again when its patches are too many to key)
    r = field(304, 24, 8, Run(built, adopt=False, detail=2), Run(built, adopt=True, detail=2), draw_distance=1.0e6)
    report(r, "a field of 24x24 cells, 8 frames, detail Maximum, the shadow pass's distance 10^6 m")
    check(r["same_calls"] == r["shadow"] and r["steps"][1][1] <= r["steps"][1][0] * 1.01,
          f"the shadow pass's every call the game's ({r['same_calls']} of {r['shadow']} cascades), its walk once: "
          f"{r['steps'][1][1]} instructions against the game's {r['steps'][1][0]}")
    r = field(301, 24, 20, Run(original, adopt=False), Run(built, adopt=True))
    report(r, "the original exe's walk against the build's, Normal")
    r = field(302, 24, 10, Run(built, adopt=False), Run(built, adopt=True, check=True))
    report(r, "the check on (SKHID_GRASS_CHECK=1)")
    r = field(303, 8, 6, Run(built, adopt=False), Run(built, adopt=True), ties=([5.0, 0.0, 3.0], [-5.0, 0.0, 3.0]))
    report(r, "two patches of the same shadow key within the draw distance")
    check(r["same_calls"] == r["shadow"], f"the shadow pass's every call the game's: {r['same_calls']} of "
          f"{r['shadow']} cascades")

    if failed:
        sys.exit(f"{failed} check(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
