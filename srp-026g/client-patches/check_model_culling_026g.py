#!/usr/bin/env python3
"""Run patch 234 (the Rust patch `model_culling`: render::scene's model tree
held and answered by an index of ours, the game's own tree left without a
node) in the default build and the original exe, on the same made-up scenes,
and require the same results.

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
Also: a tree destroyed and made again at its address; an object whose
vtable is not the render model's (the tree given back to the game's
methods); 5000 models (past the mirror's first room) queried straight
through the tree's +18h with a vector of ours, with the check on
(SKHID_CULLING_CHECK=1) and with a frustum whose far corners are not the
normal's (the game's walk). Not driven: the portal sectors' caller
(0x1C7290), the same +18h with a 2048-entry vector.
Stubbed imports: VirtualAlloc (fresh zeroed room), VirtualFree,
GetCurrentThreadId, CreateFileA (the patches' log: fails),
GetEnvironmentVariableA (unset, or "1" for the check's run). Compared: the models each query found (a
multiset: the mirror's order is its own), each object's box and moved byte
after every step. The instructions both took are printed.

Two differences are the build's own (docs/PLAN-RUST-ENGINE.md, "Differences"),
and are the only ones let through, each counted: an object whose move takes
its box out of the tree's cube is marked moved by the build and left as it was
by the original (0x3A29D); an object the original marks moved because its tree
was built again around it (initialize 0x39509, after a removal left one node
and at most eight objects) is not marked by the build. After such a step the
original's byte is made the build's, so the runs go on from the same state.
With the check on (SKHID_CULLING_CHECK=1) the game's tree is kept beside the
index and nothing differs.
"""
import math
import os
import random
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE, UC_HOOK_MEM_READ, UC_HOOK_MEM_WRITE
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
CHECK_MOVED, MEMBER_MANAGER = 0x150220, 0x9F07C8
UNMOVE, UNMOVED = 0x13DE6B, 0x13DE78
DESTROY, DESTROYED = 0x14FB23, 0x14FB3C
MOVE_LEFT_CUBE = 0x3A29D           # loose_oct_tree::move's erase and insert of a box out of its cube: EDI the object
FIRST_MARKED = 0x39509             # initialize marks a tree's first object moved: ECX the object
TREE_ROOT, TREE_INITIALIZED = 4, 0x30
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


FOREIGN = STUBS + 0xC00            # a copy of the render model object's vtable: not the model's
CUBOID, VECTOR, RESULTS, RESULTS_ROOM = DATA + 0x2000, DATA + 0x3000, DATA + 0x10000, 0x2000
CALLBACK = DATA + 0x4000


class Run:
    def __init__(self, data, check=False):
        self.check = check
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((SCENE, 0xA00000), (TREE, 0x10000), (MODELS, 0x1000000), (STUBS, 0x1000),
                         (DATA, 0x20000), (STACK - 0x100000, 0x200000), (SENTINEL, 0x1000), (ROOM, 0x8000000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        self.stubs = {}
        for i, (slot, name) in enumerate(IMPORTS.items()):
            self.stub(STUBS + 0x10 * i, name)
            self.word(slot, STUBS + 0x10 * i)
        for slot, name in ((0x4C, "transform"), (0x54, "get_aabb"), (0x58, "get_surfaces")):
            self.stub(STUBS + 0x100 + slot, name)
            self.word(METHODS + slot, STUBS + 0x100 + slot)
        self.stub(STUBS + 0x200, "accept_all")
        self.moved_calls = 0
        emu.mem_write(FOREIGN, bytes(emu.mem_read(OBJECT_VTABLE, 0x40)))
        self.word(OPTIONS_SLOT, OPTIONS)
        emu.mem_write(OPTIONS + OPTIONS_DRAW_MODELS, b"\x01")
        self.word(SCENE + FIXED_LOD, 0xFFFFFFFF)
        self.room, self.found, self.steps, self.stop = ROOM, [], 0, None
        self.left_cube, self.first_marked = set(), set()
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
        if address == CHECK_MOVED:
            self.moved_calls += 1
        elif address == MOVE_LEFT_CUBE:
            self.left_cube.add(emu.reg_read(UC_X86_REG_EDI))
        elif address == FIRST_MARKED:
            self.first_marked.add(emu.reg_read(UC_X86_REG_ECX))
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
        elif name == "GetEnvironmentVariableA" and self.check:     # SKHID_CULLING_CHECK=1
            emu.mem_write(self.read(sp + 8), b"1\0")
            result = 1
        elif name == "transform":                    # thiscall, the model's float4x4
            result = ecx + TRANSFORM
        elif name == "get_aabb":                     # thiscall (its aabb's room): the model's own box
            out = self.read(sp + 4)
            emu.mem_write(out, bytes(emu.mem_read(ecx + BOX, 24)))
            result, pops = out, 4
        elif name == "get_surfaces":                 # thiscall, seven arguments: the model found
            self.found.append(ecx)
            pops = 28
        elif name == "accept_all":                   # same member binding, different predicate
            self.found.append(self.read(sp + 4) - OBJECT)
            pops = 4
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

    def model(self, index, matrix, box, vtable=OBJECT_VTABLE):
        at = MODELS + MODEL_SIZE * index
        if self.read(at) == 0:
            self.word(at, METHODS)
            self.word(at + 0xD0, 1)
            obj = at + OBJECT
            self.emu.mem_write(obj, bytes(0x34))
            self.word(obj, vtable)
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
        self.moved_calls = 0
        self.emu.mem_write(MATRIX, struct.pack("<16f", *matrix))
        self.emu.mem_write(EYE, bytes(12))
        self.word(SURFACES, SURFACES + 0x10)
        self.word(SURFACES + 4, SURFACES + 0x10)
        self.found = []
        self.run(SELECT_MODELS, SENTINEL, {UC_X86_REG_ECX: MATRIX, UC_X86_REG_EDI: SURFACES},
                 (SCENE, MATRIX, EYE, 1, int(moved_only)))
        return sorted(self.found)

    def all_by_callback(self, matrix):
        """A generic callback must still receive every visible object in mirror order."""
        self.frustum(matrix)
        self.emu.mem_write(CALLBACK, struct.pack("<4I", MEMBER_MANAGER | 1, 0, STUBS + 0x200, VECTOR))
        self.found = []
        self.run(self.read(self.read(TREE) + 0x14), SENTINEL, {UC_X86_REG_ECX: TREE}, (0xFFFFFFFF, CUBOID, CALLBACK))
        return self.found

    def unmove_accesses(self):
        """Which objects' fields did the renderer actually touch at frame end?"""
        touched = []

        def record(emu, access, address, size, value, _):
            touched.append((address - OBJECT - 0x2C, size))

        hook = self.emu.hook_add(UC_HOOK_MEM_READ | UC_HOOK_MEM_WRITE, record,
                                 begin=MODELS, end=MODELS + 0xFFFFFF)
        self.unmove()
        self.emu.hook_del(hook)
        return sorted(touched)

    def frustum(self, matrix):
        """frustum::frustum's cuboid of a view-projection (EAX the matrix, ESI the cuboid)."""
        self.emu.mem_write(MATRIX, struct.pack("<16f", *matrix))
        self.run(FRUSTUM, SENTINEL, {UC_X86_REG_EAX: MATRIX, UC_X86_REG_ESI: CUBOID})
        return bytes(self.emu.mem_read(CUBOID, 0x78))

    def query(self, cuboid, mask=0xFFFFFFFF):
        """The tree's objects query (its vtable's +18h, whichever methods it has) on `cuboid`,
        into a vector of ours: the objects of the selected types, sorted, and AL."""
        self.emu.mem_write(CUBOID, cuboid)
        for i, value in enumerate((RESULTS, RESULTS, RESULTS + 4 * RESULTS_ROOM)):
            self.word(VECTOR + 4 * i, value)
        self.run(self.read(self.read(TREE) + 0x18), SENTINEL, {UC_X86_REG_ECX: TREE}, (mask, CUBOID, VECTOR))
        end = self.read(VECTOR + 4)
        return sorted(struct.unpack(f"<{(end - RESULTS) // 4}I", self.emu.mem_read(RESULTS, end - RESULTS))), \
            self.emu.reg_read(UC_X86_REG_EAX) & 0xFF

    def unmove(self):
        self.run(UNMOVE, UNMOVED, {UC_X86_REG_ESI: SCENE})

    def destroy(self):
        self.run(DESTROY, DESTROYED, {UC_X86_REG_EBP: SCENE})

    def native_nodes(self):
        """Whether the game's own tree holds anything: its root, or its initialized byte."""
        return self.read(TREE + TREE_ROOT) != 0 or self.emu.mem_read(TREE + TREE_INITIALIZED, 1) != b"\0"

    def objects(self, count):
        """Each model's object: its box's and moved byte's bytes."""
        return [bytes(self.emu.mem_read(MODELS + MODEL_SIZE * i + OBJECT + 4, 24))
                + bytes(self.emu.mem_read(MODELS + MODEL_SIZE * i + OBJECT + 0x2C, 1)) for i in range(count)]


def placement(rng, spread, big=False):
    """A model's transform (row vectors: a rotation about y, a scale, a
    translation) and its own box around its origin."""
    yaw, scale = rng.uniform(0, 2 * math.pi), rng.choice([1.0, 1.0, rng.uniform(0.5, 2.0)])
    c, s = math.cos(yaw) * scale, math.sin(yaw) * scale
    at = [rng.uniform(-spread, spread), rng.uniform(-5, 40), rng.uniform(-spread, spread)]
    matrix = [c, 0, -s, 0, 0, scale, 0, 0, s, 0, c, 0, at[0], at[1], at[2], 1]
    half = [rng.uniform(0.05, 1) * (rng.uniform(10, 60) if rng.random() < 0.1 else rng.uniform(0.2, 6))
            for _ in range(3)] if not big else [rng.uniform(20, 60) for _ in range(3)]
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

    def scene(seed, count, spread, operations, frusta, runs=None, big=False, foreign=(), select=True):
        """Both exes through the same scene: `count` models added (those in `foreign` with a
        vtable not the render model's), then `operations` steps of moves (some out of the tree's
        bounds), removals and adds again, each now and then followed by a query and a moved-only
        query of made-up frusta (select_models; without `select` the tree's objects query
        straight, also with a frustum whose far corners are not the normal's), and the frame's
        unmove_all; the tree destroyed at the end."""
        rng = random.Random(seed)
        runs = runs or [Run(original), Run(bytes(built))]
        for run in runs:
            run.emu.mem_write(MODELS, bytes(0x1000000))      # new models (a run again: the last scene's gone)
            run.make_tree()
        tree_methods = [run.read(TREE) for run in runs]
        plan, live = [], set()
        for i in range(count):
            if big and i == 4094:
                # Grow with both clean and pending lanes in the old room.
                plan.append(("unmove", None, None, None))
            plan.append(("add", i, *placement(rng, spread, big)))
            live.add(i)
        if big:
            plan.append(("select", None, view_projection(random.Random(seed), spread), True))
        for _ in range(operations):
            pick = rng.random()
            if pick < 0.6 and live:
                i = rng.choice(sorted(live))
                plan.append(("update", i, *placement(rng, spread * (2 if rng.random() < 0.05 else 1), big)))
            elif pick < 0.8 and live:
                i = rng.choice(sorted(live))
                plan.append(("remove", i, None, None))
                live.discard(i)
            else:
                i = rng.choice([j for j in range(count) if j not in live] or [count + len(plan)])
                plan.append(("add", i, *placement(rng, spread, big)))
                live.add(i)
            if rng.random() < frusta:
                view = view_projection(rng, spread)
                if select:
                    plan.append(("select", None, view, False))
                    plan.append(("select", None, view, True))
                else:
                    plan.append(("query", None, view, False))
                    plan.append(("query", None, view, True))
                plan.append(("unmove", None, None, None))
        highest = max(step[1] for step in plan if step[1] is not None) + 1
        answers, same_objects, queries, found = [[], []], True, 0, 0
        steps, query_steps = [0, 0], [0, 0]
        ours = {"left the cube": 0, "tree built again": 0}   # the build's own differences, counted
        for what, i, a, b in plan:
            results = []
            for k, run in enumerate(runs):
                run.steps = 0
                run.left_cube, run.first_marked = set(), set()
                if what in ("add", "update"):
                    model = run.model(i, a, b, FOREIGN if i in foreign else OBJECT_VTABLE)
                    run.add(model) if what == "add" else run.update(model)
                elif what == "remove":
                    run.remove(MODELS + MODEL_SIZE * i)
                elif what == "select":
                    answers[k].append(run.select(a, b))
                elif what == "query":
                    cuboid = bytearray(run.frustum(a))
                    if b:                                  # plane 0's far corner the other one
                        cuboid[0x10] ^= 7
                    answers[k].append(run.query(bytes(cuboid)))
                else:
                    run.unmove()
                steps[k] += run.steps
                if what in ("select", "query"):
                    query_steps[k] += run.steps
                if big and what != "unmove":
                    continue
                results.append(run.objects(highest))
            if results and results[0] != results[1]:
                for index, (theirs, mine) in enumerate(zip(*results)):
                    if theirs == mine:
                        continue
                    obj = MODELS + MODEL_SIZE * index + OBJECT
                    moved = (theirs[24], mine[24])
                    # only the moved byte, only in a build that has the tree alone, only the two cases
                    if theirs[:24] != mine[:24] or runs[1].check or runs[1].native_nodes():
                        same_objects = False
                    elif obj in runs[0].left_cube and moved[1] == 1:
                        ours["left the cube"] += 1
                    elif obj in runs[0].first_marked and moved == (1, 0):
                        ours["tree built again"] += 1
                    else:
                        same_objects = False
                    runs[0].emu.mem_write(obj + 0x2C, bytes([moved[1]]))
            if what in ("select", "query"):
                queries += 1
                found += len(answers[0][-1]) if what == "select" else len(answers[0][-1][0])
        mirrored = runs[1].read(TREE) != ORIGINAL_METHODS
        native_nodes = runs[1].native_nodes()
        for run in runs:
            run.destroy()
        differ = sum(a != b for a, b in zip(*answers))
        return dict(tree_methods=tree_methods, differ=differ, queries=queries, found=found, mirrored=mirrored,
                    most=max((len(a[0]) if isinstance(a, tuple) else len(a)) for a in answers[0]) if answers[0] else 0,
                    same_objects=same_objects, steps=steps, query_steps=query_steps, after=[run.read(TREE) for run in runs],
                    runs=runs, ours=ours, native_nodes=native_nodes)

    # the last two are small on purpose: a tree of a few objects is the one the game builds again
    met = {"left the cube": 0, "tree built again": 0}
    for seed, count, spread, operations, frusta in ((228, 40, 60, 300, 0.4), (229, 300, 400, 600, 0.15),
                                                     (230, 800, 250, 300, 0.1), (302, 9, 30, 400, 0.5),
                                                     (304, 4, 100, 300, 0.5)):
        r = scene(seed, count, spread, operations, frusta)
        for what in met:
            met[what] += r["ours"][what]
        print(f"a scene of {count} models within {spread} m, {operations} steps:")
        check(r["tree_methods"][0] == ORIGINAL_METHODS and r["tree_methods"][1] != ORIGINAL_METHODS,
              "the tree made through the scene constructor's store: the game's methods in the original, "
              "the patch's copy in the build")
        check(r["differ"] == 0 and r["queries"] > 0,
              f"objects query through select_models, moved-only query through select_models: {r['queries']} "
              f"queries ({r['found']} models found), {r['differ']} differ")
        check(r["same_objects"], "insert through render::scene's add, move through render::scene's update, "
              "erase through render::scene's remove, unmove_all through loose_oct_tree::unmove_all's callers: "
              "every object's box and moved byte the same after each step, but for the build's own two differences "
              f"({r['ours']['left the cube']} moves out of the tree's cube marked, {r['ours']['tree built again']} "
              "marks of a tree built again not made)")
        check(not r["native_nodes"], "the game's own tree never got a node: no root, not initialized")
        check(r["after"] == [ORIGINAL_METHODS, ORIGINAL_METHODS],
              "destroy through render::scene's destructor: loose_oct_tree's methods back on the tree")
        print(f"        instructions {r['steps'][0]} original, {r['steps'][1]} patched; of the queries "
              f"{r['query_steps'][0]} original, {r['query_steps'][1]} patched")

    check(all(met.values()), f"both of the build's own differences were met in those scenes: {met['left the cube']} "
          f"moves out of the tree's cube, {met['tree built again']} marks of a tree built again")
    print("the tree destroyed and made again at its address, a scene again:")
    r = scene(231, 200, 150, 300, 0.2, runs=r["runs"])
    check(r["tree_methods"][1] != ORIGINAL_METHODS and r["differ"] == 0 and r["same_objects"] and not r["native_nodes"]
          and r["after"] == [ORIGINAL_METHODS, ORIGINAL_METHODS],
          f"the new tree mirrored anew: {r['queries']} queries, {r['differ']} differ, the objects the same")
    # More than two callback batches, with a partial final block. Only the models
    # in the unit frustum are expected. Every added model initially counts as moved.
    identity = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]
    # A fully covered group and a partial last block. Move one box
    # from inside to just touching, one float beyond, then back inside.
    def edge_queries(exe):
        run = Run(bytes(exe))
        run.make_tree()
        view = run.frustum(identity)
        transform = identity.copy()
        transform[14] = 0.5
        box = [-0.125] * 3 + [0.125] * 3
        for i in range(35):
            run.add(run.model(i, transform, box))
        answers = [run.query(view), run.query(view, 2)]
        for x in (1.125, 1.125 + 2 ** -23, 0.0):
            transform[12] = x
            run.update(run.model(31, transform, box))
            answers.append(run.query(view))
        run.destroy()
        return answers

    reference = edge_queries(original)
    check([len(found) for found, _ in reference] == [35, 0, 35, 34, 35] and edge_queries(built) == reference,
          "inside and crossing groups retain the type filter and the exact plane boundary after moves")
    visible = [MODELS + i * MODEL_SIZE for i in range(603) if i % 13]
    for exe in (original, built):
        run = Run(bytes(exe))
        run.make_tree()
        for i in range(603):
            transform = identity.copy()
            transform[12:15] = [4 if i % 13 == 0 else (i % 7) / 10, 0, 0.5]
            run.add(run.model(i, transform, [-0.01] * 3 + [0.01] * 3))
        check(run.select(identity, True) == visible, "moved-only query returns every visible model across three batches")
    # Continue with the built mirror. Mix clean and dirty lanes during a
    # second spatial sort, include hidden objects, then swap-delete one.
    run.unmove()
    check(run.select(identity, True) == [] and run.moved_calls == 0 and not run.unmove_accesses(),
          "stationary frame: no moved callback or native object access at frame end")
    for i in range(603, 862):
        run.add(run.model(i, identity, [-0.01] * 3 + [0.01] * 3))
    for i in (0, 1, 31, 32, 63, 64, 31, 602):
        run.update(MODELS + i * MODEL_SIZE)
    run.remove(MODELS + MODEL_SIZE)
    all_visible = run.all_by_callback(identity)
    check(sorted(all_visible) == visible[1:] + [MODELS + i * MODEL_SIZE for i in range(603, 862)],
          "ordinary member callback still includes stationary models after erase and sort")
    moved = [MODELS + i * MODEL_SIZE for i in (0, 31, 32, 63, 64, 602, *range(603, 862))]
    expected = [model for model in all_visible if model in moved]
    for _ in range(2):
        run.select(identity, True)
        check(run.found == expected and run.moved_calls == len(expected),
              f"only the {len(expected)} moved visible objects reach check_object, in order across batches")
    check(run.unmove_accesses() == [(model, 1) for model in moved] and not run.unmove_accesses(),
          "one native clear per moved object including off-screen, none after erase or a second clear")
    check(run.select(identity, True) == [] and run.select(identity, False) == sorted(all_visible),
          "ordinary query after clearing still sees all visible models")
    # select_models gives the query a fixed buffer. Start partway into
    # one, with room for exactly this answer. A generic callback gives
    # us the mirror's expected order, including the last partial block.
    run.frustum(identity)
    query = run.read(run.read(TREE) + 0x18)
    native = run.read(ORIGINAL_METHODS + 0x18)
    prefix = [model + OBJECT for model in all_visible[:3]]
    expected = [model + OBJECT for model in all_visible]
    start = RESULTS + 4 * len(prefix)
    limit = start + 4 * len(expected)
    run.emu.mem_write(RESULTS, struct.pack("<3I", *prefix))
    run.emu.mem_write(VECTOR, struct.pack("<3I", RESULTS, start, limit))
    run.word(limit, 0xDEADF00D)
    ends = []
    hook = run.emu.hook_add(UC_HOOK_MEM_WRITE, lambda uc, access, addr, size, value, data: ends.append(value),
                            begin=VECTOR + 4, end=VECTOR + 7)
    run.run(query, SENTINEL, {UC_X86_REG_ECX: TREE}, (1, CUBOID, VECTOR))
    run.emu.hook_del(hook)
    check(ends == [limit] and run.read(VECTOR + 4) == limit and run.read(limit) == 0xDEADF00D
          and [run.read(at) for at in range(RESULTS, limit, 4)] == prefix + expected
          and run.emu.reg_read(UC_X86_REG_EAX) & 0xFF == 1,
          "an exact fit preserves existing entries, appends in mirror order and publishes the end once")
    run.run(query, native, {UC_X86_REG_ECX: TREE}, (2, CUBOID, VECTOR))
    check(run.emu.reg_read(UC_X86_REG_EIP) == SENTINEL and run.emu.reg_read(UC_X86_REG_EAX) & 0xFF == 0
          and run.read(VECTOR + 4) == limit and run.read(limit) == 0xDEADF00D,
          "a full vector can still receive an empty answer")
    # One slot short: the game's push_back would assert and write past the end. The build fills the
    # vector, leaves the last object out and never reaches the game's query (its tree is empty).
    run.word(VECTOR + 4, start)
    run.word(VECTOR + 8, limit - 4)
    run.word(limit - 4, 0xBAADF00D)
    run.run(query, native, {UC_X86_REG_ECX: TREE}, (1, CUBOID, VECTOR))
    check(run.emu.reg_read(UC_X86_REG_EIP) == SENTINEL and run.read(VECTOR + 4) == limit - 4
          and [run.read(at) for at in range(RESULTS, limit - 4, 4)] == prefix + expected[:-1]
          and run.read(limit - 4) == 0xBAADF00D and run.read(limit) == 0xDEADF00D
          and run.emu.reg_read(UC_X86_REG_EAX) & 0xFF == 1,
          "one slot short fills the vector and leaves the last object out, nothing written past its end")
    run.destroy()
    # These addresses hash to bucket 8188 of 8192. Remove from both
    # sides of the wrap, move the two objects swapped into the holes
    # and reuse one of the removed addresses.
    run = Run(bytes(built))
    run.make_tree()
    transform = identity.copy()
    transform[14] = 0.5
    collision = [run.model(i, transform, [-0.1] * 3 + [0.1] * 3) for i in range(495, 12 * 1024, 1024)]
    for model in collision:
        run.add(model)
    run.unmove()
    run.remove(collision[1])
    run.remove(collision[8])
    run.update(collision[-1])
    run.update(collision[-2])
    check(run.select(identity, True) == collision[-2:] and run.moved_calls == 2,
          "both moved slots still resolve after deleting across the end of the index")
    run.unmove()
    run.add(collision[1])
    run.update(collision[1])
    check(run.select(identity, True) == [collision[1]] and run.moved_calls == 1
          and run.select(identity, False) == collision[:8] + collision[9:],
          "reusing an address after collision repair yields just one live slot and movement bit")
    run.destroy()
    print("an object that is not a render model's among them:")
    r = scene(232, 120, 100, 200, 0.2, foreign={40})
    check(r["tree_methods"][1] != ORIGINAL_METHODS and not r["mirrored"] and r["differ"] == 0 and r["same_objects"]
          and r["native_nodes"],
          f"the tree given back to the game's methods at its insert, the game's own tree built from the index's "
          f"objects: {r['queries']} queries the game's, {r['differ']} differ")
    print("past the mirror's first room (4096 objects), the tree's objects query straight, the check on:")
    r = scene(233, 5000, 40, 300, 0.1, runs=[Run(original), Run(bytes(built), check=True)], big=True, select=False)
    check(r["same_objects"] and r["native_nodes"] and not any(r["ours"].values()),
          "the game's tree kept beside the index: clean and moved lanes survive growth and unmove_all clears the "
          "same objects, no difference of the build's own")
    check(r["mirrored"] and r["differ"] == 0 and r["queries"] > 0 and r["most"] > RESULTS_ROOM // 2,
          f"objects query, also of a frustum whose far corners are not the normal's, with the check's compare: "
          f"{r['queries']} queries, up to {r['most']} objects found, {r['differ']} differ")
    print(f"        instructions {r['steps'][0]} original, {r['steps'][1]} patched; of the queries "
          f"{r['query_steps'][0]} original, {r['query_steps'][1]} patched")

    if failed:
        sys.exit(f"{failed} check(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
