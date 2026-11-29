#!/usr/bin/env python3
"""Run patch 228 (the Rust patch `model_culling`: render::scene's model tree
answered from its mirror) in the default build and the original exe, on the
same made-up scenes, and require the same results.

    python check_model_culling_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are; each
step runs the game's own code that calls the tree:

- the tree made: loose_oct_tree::loose_oct_tree (0x393B0, 400h nodes) and
  the scene constructor's store (0x14F95E, `scene.models_tree_made`);
- render::scene's add (0x14FE76 to 0x14FE99: the model's transform, the
  tree's insert), update (0x14FED0 to 0x14FEFC: its move, which erases and
  inserts again when a box leaves the tree's bounds) and remove (0x150186 to
  0x15019C: its erase);
- select_models (0x150560, whole): the tree's objects query, and its
  moved-only one (a boost::function, 0x150220);
- renderer::render's unmove_all (0x13DE6B to 0x13DE78) and the scene
  destructor's (0x14FB23 to 0x14FB3C).

The models are made up: a vtable whose transform (+4Ch), get_aabb (+54h)
and get_surfaces (+58h, which select_models calls for each model found)
are stubs; their collision objects (model +118h) are render models' (vtable
0x9F0E6C, whose update_aabb 0x1598B0 and aabb::modify are the game's).
Stubbed imports: VirtualAlloc (fresh zeroed room), VirtualFree,
GetCurrentThreadId, CreateFileA (the patches' log: fails),
GetEnvironmentVariableA (unset). Compared: the models each query found (a
multiset: the mirror's order is its own), each object's box and moved byte
after every step. The instructions both took are printed.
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

TREE_CONSTRUCTOR, TREE_MADE, TREE_STORED = 0x393B0, 0x14F95E, 0x14F964
ADD, ADDED = 0x14FE76, 0x14FE99
UPDATE, UPDATED = 0x14FED0, 0x14FEFC
REMOVE, REMOVED = 0x150186, 0x15019C
SELECT_MODELS = 0x150560
UNMOVE, UNMOVED = 0x13DE6B, 0x13DE78
DESTROY, DESTROYED = 0x14FB23, 0x14FB3C
FRUSTUM = 0xEF940
OPTIONS_SLOT, OPTIONS_DRAW_MODELS = 0x2260498, 0x12A
MODELS_TREE, PORTALS, FIXED_LOD = 0x9B7664, 0x9B7694, 0x114
OBJECT, OBJECT_VTABLE = 0x118, 0x9F0E6C
ORIGINAL_METHODS = 0x9DE254

SCENE = 0x30000000                 # 0xA00000 bytes: the fields at +9B7664h and +9B7694h
TREE = 0x31000000
MODELS, MODEL_SIZE = 0x32000000, 0x400
TRANSFORM, BOX = 0x200, 0x280      # a model's transform and its own box, at these offsets
STUBS = 0x3E000000                 # the model's methods, the imports
METHODS = STUBS + 0x800            # the models' vtable
DATA, STACK, SENTINEL = 0x3F000000, 0x3C000000, 0x3D000000
OPTIONS, MATRIX, EYE, SURFACES = DATA, DATA + 0x1000, DATA + 0x1100, DATA + 0x1200
ROOM = 0x40000000
IMPORTS = {0x87015C: "VirtualAlloc", 0x870160: "VirtualFree", 0x870118: "GetCurrentThreadId",
           0x870048: "CreateFileA", 0x8701B4: "GetEnvironmentVariableA"}
POPS = {"VirtualAlloc": 16, "VirtualFree": 12, "GetCurrentThreadId": 0, "CreateFileA": 28,
        "GetEnvironmentVariableA": 12}
LIMIT = 50_000_000


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((SCENE, 0xA00000), (TREE, 0x10000), (MODELS, 0x1000000), (STUBS, 0x1000),
                         (DATA, 0x10000), (STACK - 0x100000, 0x200000), (SENTINEL, 0x1000), (ROOM, 0x8000000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        self.stubs = {}
        for i, (slot, name) in enumerate(IMPORTS.items()):
            self.stub(STUBS + 0x10 * i, name)
            self.word(slot, STUBS + 0x10 * i)
        for slot, name in ((0x4C, "transform"), (0x54, "get_aabb"), (0x58, "get_surfaces")):
            self.stub(STUBS + 0x100 + slot, name)
            self.word(METHODS + slot, STUBS + 0x100 + slot)
        self.word(OPTIONS_SLOT, OPTIONS)
        emu.mem_write(OPTIONS + OPTIONS_DRAW_MODELS, b"\x01")
        self.word(SCENE + FIXED_LOD, 0xFFFFFFFF)
        self.room, self.found, self.steps, self.stop = ROOM, [], 0, None
        emu.hook_add(UC_HOOK_CODE, self.step)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def stub(self, at, name):
        self.emu.mem_write(at, b"\xCC")
        self.stubs[at] = name

    def step(self, emu, address, size, _):
        self.steps += 1
        if address == self.stop:
            emu.emu_stop()
            return
        name = self.stubs.get(address)
        if name is None:
            return
        sp = emu.reg_read(UC_X86_REG_ESP)
        ecx = emu.reg_read(UC_X86_REG_ECX)
        pops, result = POPS.get(name, 0), 0
        if name == "VirtualAlloc":
            size = self.read(sp + 8)
            result, self.room = self.room, self.room + ((size + 0xFFFF) & ~0xFFFF)
        elif name in ("VirtualFree", "GetCurrentThreadId"):
            result = 1
        elif name == "CreateFileA":
            result = 0xFFFFFFFF
        elif name == "transform":                    # thiscall, the model's float4x4
            result = ecx + TRANSFORM
        elif name == "get_aabb":                     # thiscall (its aabb's room): the model's own box
            out = self.read(sp + 4)
            emu.mem_write(out, bytes(emu.mem_read(ecx + BOX, 24)))
            result, pops = out, 4
        elif name == "get_surfaces":                 # thiscall, seven arguments: the model found
            self.found.append(ecx)
            pops = 28
        emu.reg_write(UC_X86_REG_EAX, result)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def run(self, start, stop, regs, args=()):
        """From `start` to `stop` (a sentinel return for a whole function), the stack ours."""
        sp = STACK - 4 * (len(args) + 1)
        self.emu.mem_write(sp, struct.pack(f"<{len(args) + 1}I", SENTINEL, *args))
        for reg in (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, UC_X86_REG_ESI,
                    UC_X86_REG_EDI, UC_X86_REG_EBP):
            self.emu.reg_write(reg, regs.get(reg, 0x0BADF00D))
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.stop = stop
        try:
            self.emu.emu_start(start, SENTINEL, count=LIMIT)
        except UcError as error:
            raise SystemExit(f"{start:#x}: {error} at {self.emu.reg_read(UC_X86_REG_EIP):#x}")
        at = self.emu.reg_read(UC_X86_REG_EIP)
        if at not in (stop, SENTINEL):
            raise SystemExit(f"{start:#x}: stopped at {at:#x}, not {stop:#x}")

    # the scene's calls

    def make_tree(self):
        self.run(TREE_CONSTRUCTOR, SENTINEL, {UC_X86_REG_ECX: TREE + 0x34, UC_X86_REG_EDX: 0x400}, (TREE,))
        self.run(TREE_MADE, TREE_STORED, {UC_X86_REG_EAX: TREE, UC_X86_REG_EBP: SCENE})

    def model(self, index, matrix, box):
        at = MODELS + MODEL_SIZE * index
        if self.read(at) == 0:
            self.word(at, METHODS)
            self.word(at + 0xD0, 1)
            obj = at + OBJECT
            self.emu.mem_write(obj, bytes(0x34))
            self.word(obj, OBJECT_VTABLE)
            self.word(obj + 0x28, 1)                 # render_collision_object's type
            self.emu.mem_write(obj + 0x2C, b"\x01")  # moved, as the object's constructor leaves it
            self.word(obj + 0x30, at)                # its owner
        self.emu.mem_write(at + TRANSFORM, struct.pack("<16f", *matrix))
        self.emu.mem_write(at + BOX, struct.pack("<6f", *box))
        return at

    def add(self, model):
        self.run(ADD, ADDED, {UC_X86_REG_ECX: model, UC_X86_REG_EDI: SCENE})

    def update(self, model):
        self.run(UPDATE, UPDATED, {UC_X86_REG_EDI: SCENE}, (model,))

    def remove(self, model):
        frame = DATA + 0x8000
        self.word(frame + 0xC, model)
        self.run(REMOVE, REMOVED, {UC_X86_REG_EBX: SCENE, UC_X86_REG_EBP: frame})

    def select(self, matrix, moved_only):
        self.emu.mem_write(MATRIX, struct.pack("<16f", *matrix))
        self.emu.mem_write(EYE, bytes(12))
        self.word(SURFACES, SURFACES + 0x10)
        self.word(SURFACES + 4, SURFACES + 0x10)
        self.found = []
        self.run(SELECT_MODELS, SENTINEL, {UC_X86_REG_ECX: MATRIX, UC_X86_REG_EDI: SURFACES},
                 (SCENE, MATRIX, EYE, 1, int(moved_only)))
        return sorted(self.found)

    def unmove(self):
        self.run(UNMOVE, UNMOVED, {UC_X86_REG_ESI: SCENE})

    def destroy(self):
        self.run(DESTROY, DESTROYED, {UC_X86_REG_EBP: SCENE})

    def objects(self, count):
        """Each model's object: its box's and moved byte's bytes."""
        return [bytes(self.emu.mem_read(MODELS + MODEL_SIZE * i + OBJECT + 4, 24))
                + bytes(self.emu.mem_read(MODELS + MODEL_SIZE * i + OBJECT + 0x2C, 1)) for i in range(count)]


def placement(rng, spread):
    """A model's transform (row vectors: a rotation about y, a scale, a
    translation) and its own box around its origin."""
    yaw, scale = rng.uniform(0, 2 * math.pi), rng.choice([1.0, 1.0, rng.uniform(0.5, 2.0)])
    c, s = math.cos(yaw) * scale, math.sin(yaw) * scale
    at = [rng.uniform(-spread, spread), rng.uniform(-5, 40), rng.uniform(-spread, spread)]
    matrix = [c, 0, -s, 0, 0, scale, 0, 0, s, 0, c, 0, at[0], at[1], at[2], 1]
    half = [rng.uniform(0.05, 1) * (rng.uniform(10, 60) if rng.random() < 0.1 else rng.uniform(0.2, 6))
            for _ in range(3)]
    return matrix, [-h for h in half] + half


def view_projection(rng, spread):
    """frustum::frustum's input: a camera's view times projection (row vectors), now and then transposed."""
    eye = [rng.uniform(-spread, spread), rng.uniform(-5, 40), rng.uniform(-spread, spread)]
    yaw, pitch = rng.uniform(0, 2 * math.pi), rng.uniform(-1.2, 1.2)
    f = [math.sin(yaw) * math.cos(pitch), math.sin(pitch), math.cos(yaw) * math.cos(pitch)]
    r = [math.cos(yaw), 0.0, -math.sin(yaw)]
    u = [f[1] * r[2] - f[2] * r[1], f[2] * r[0] - f[0] * r[2], f[0] * r[1] - f[1] * r[0]]
    dot = lambda a, b: sum(x * y for x, y in zip(a, b))
    view = [r[0], u[0], f[0], 0, r[1], u[1], f[1], 0, r[2], u[2], f[2], 0, -dot(r, eye), -dot(u, eye), -dot(f, eye), 1]
    ys = 1 / math.tan(rng.uniform(0.6, 1.5) / 2)
    xs, near, far = ys / rng.uniform(1.25, 2.4), rng.choice([0.05, 0.1, 0.5]), rng.uniform(30, 2000)
    if rng.random() < 0.3:                           # a shadow cascade's: orthographic
        w = rng.uniform(20, 400)
        proj = [2 / w, 0, 0, 0, 0, 2 / w, 0, 0, 0, 0, 1 / (far - near), 0, 0, 0, -near / (far - near), 1]
    else:
        proj = [xs, 0, 0, 0, 0, ys, 0, 0, 0, 0, far / (far - near), 1, 0, 0, -near * far / (far - near), 0]
    return [sum(view[i * 4 + k] * proj[k * 4 + j] for k in range(4)) for i in range(4) for j in range(4)]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    failed = 0

    def check(ok, text):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {text}")

    def scene(seed, count, spread, operations, frusta):
        """Both exes through the same scene: `count` models added, then
        `operations` steps of moves (some out of the tree's bounds), removals
        and adds again, each followed by a query and a moved-only query of
        made-up frusta, and the frame's unmove_all."""
        rng = random.Random(seed)
        runs = [Run(original), Run(bytes(built))]
        for run in runs:
            run.make_tree()
        tree_methods = [run.read(TREE) for run in runs]
        plan, live = [], set()
        for i in range(count):
            plan.append(("add", i, *placement(rng, spread)))
            live.add(i)
        for _ in range(operations):
            pick = rng.random()
            if pick < 0.6 and live:
                i = rng.choice(sorted(live))
                plan.append(("update", i, *placement(rng, spread * (2 if rng.random() < 0.05 else 1))))
            elif pick < 0.8 and live:
                i = rng.choice(sorted(live))
                plan.append(("remove", i, None, None))
                live.discard(i)
            else:
                i = rng.choice([j for j in range(count) if j not in live] or [count + len(plan)])
                plan.append(("add", i, *placement(rng, spread)))
                live.add(i)
            if rng.random() < frusta:
                plan.append(("select", None, view_projection(rng, spread), False))
                plan.append(("select", None, plan[-1][2], True))
                plan.append(("unmove", None, None, None))
        highest = max(step[1] for step in plan if step[1] is not None) + 1
        answers, same_objects, queries, found = [[], []], True, 0, 0
        steps, query_steps = [0, 0], [0, 0]
        for what, i, a, b in plan:
            results = []
            for k, run in enumerate(runs):
                run.steps = 0
                if what in ("add", "update"):
                    model = run.model(i, a, b)
                    run.add(model) if what == "add" else run.update(model)
                elif what == "remove":
                    run.remove(MODELS + MODEL_SIZE * i)
                elif what == "select":
                    answers[k].append(run.select(a, b))
                else:
                    run.unmove()
                steps[k] += run.steps
                if what == "select":
                    query_steps[k] += run.steps
                results.append(run.objects(highest))
            same_objects &= results[0] == results[1]
            if what == "select":
                queries += 1
                found += len(answers[0][-1])
        for run in runs:
            run.destroy()
        differ = sum(a != b for a, b in zip(*answers))
        return dict(tree_methods=tree_methods, differ=differ, queries=queries, found=found,
                    same_objects=same_objects, steps=steps, query_steps=query_steps, after=[run.read(TREE) for run in runs])

    for seed, count, spread, operations, frusta in ((228, 40, 60, 300, 0.4), (229, 300, 400, 600, 0.15),
                                                     (230, 800, 250, 300, 0.1)):
        r = scene(seed, count, spread, operations, frusta)
        print(f"a scene of {count} models within {spread} m, {operations} steps:")
        check(r["tree_methods"][0] == ORIGINAL_METHODS and r["tree_methods"][1] != ORIGINAL_METHODS,
              "the tree made through the scene constructor's store: the game's methods in the original, "
              "the patch's copy in the build")
        check(r["differ"] == 0 and r["queries"] > 0,
              f"objects query through select_models, moved-only query through select_models: {r['queries']} "
              f"queries ({r['found']} models found), {r['differ']} differ")
        check(r["same_objects"], "insert through render::scene's add, move through render::scene's update, "
              "erase through render::scene's remove, unmove_all through loose_oct_tree::unmove_all's callers: "
              "every object's box and moved byte the same after each step")
        check(r["after"] == [ORIGINAL_METHODS, ORIGINAL_METHODS],
              "destroy through render::scene's destructor: loose_oct_tree's methods back on the tree")
        print(f"        instructions {r['steps'][0]} original, {r['steps'][1]} patched; of the queries "
              f"{r['query_steps'][0]} original, {r['query_steps'][1]} patched")

    if failed:
        sys.exit(f"{failed} check(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
