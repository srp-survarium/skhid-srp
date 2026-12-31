#!/usr/bin/env python3
"""Run patch 632 (the Rust patch `particle_cards`) in the default build and the
original exe, on the same emitters, and require the same cards in the same order.

    python check_particle_cards_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are, and the
game's own functions run whole in both, from their entry to a sentinel return,
over made-up emitters with a linked list of live particles:

- render_particle_emitter_instance::render (0x1684C0) with the count of
  cards that are not clear (0x1647E0), so also render_sprites or
  render_subuv_sprites. The D3D11 context is a stub whose Map gives room of
  the check's; res_geometry::apply and backend::render_indexed only have their
  arguments recorded. Every alignment with every locked axis, with and without
  images, cards that are clear, that fade by distance, that did not move, that
  are level with the eye or where it is, more and fewer than a multiple of four;
- sort_particles (0x16A530), both ways round: lists in order, a little out of
  it, in no order, with cards as far as each other, of 0 to 1000 cards.

Compared: the vertices, the indices and the whole of both rooms, what is drawn
and what is counted, the particles and the emitter, ESP and the kept registers.
All to the bit but a vertex's place and its three axes, which are worked out
with fewer steps: the check prints how far they are at most and fails over
LARGEST. The lists' order is the same to the last card.

It then counts the instructions each side runs for a card.
"""
import math
import os
import random
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ESP, UC_X86_REG_EBP, UC_X86_REG_ESI, \
    UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_MXCSR, UC_X86_REG_FPCW

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

RENDER, COUNT, SORT = 0x1684C0, 0x1647E0, 0x16A530
APPLY, DRAW = 0x3D1740, 0x3C92F0        # stdcall, 1 and 3 dwords (backend::render_indexed's count is in EAX)
VTABLE = 0x9F258C                       # render_particle_emitter_instance's
DEVICE, BACKEND, STATISTICS = 0x2260478, 0x2260490, 0x226048C
DATA, STACK, SENTINEL, STUBS = 0x20000000, 0x21000000, 0x22000000, 0x23000000
VERTICES, INDICES, HEAP = 0x24000000, 0x25000000, 0x26000000
EMITTER, LIST, IMAGES, TINT, BUFFERS, CONTEXT, D3D = (DATA + 0x1000 * i for i in range(7))
CAMERA, CARDS = DATA + 0x10000, DATA + 0x20000
CARD = 0x180
IMPORTS = {0x870118: ("GetCurrentThreadId", 0), 0x870114: ("TryEnterCriticalSection", 4),
           0x8700CC: ("LeaveCriticalSection", 4), 0x87004C: ("HeapAlloc", 12), 0x870050: ("GetProcessHeap", 0),
           0x870054: ("HeapFree", 12)}
KEPT = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP)
PLAIN, WITH_IMAGES = 27, 33             # a vertex's floats
#: how far a place may be, in units of the last place of the largest number it is made of, and an axis, absolutely
LARGEST = (4.0, 2e-6)
ALIGNMENTS = ("Square", "Rectangle", "ToPath", "ToAxis", "External")
AXES = ("X", "Y", "Z", "-X", "-Y", "-Z", "RotateX", "RotateY", "RotateZ", "None")


def words(*values):
    return struct.pack(f"<{len(values)}I", *(v & 0xFFFFFFFF for v in values))


def floats(*values):
    return struct.pack(f"<{len(values)}f", *values)


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at in (DATA, STACK, SENTINEL, STUBS, VERTICES, INDICES, HEAP):
            emu.mem_map(at, 0x200000, UC_PROT_ALL)
        self.stubs, self.heap, self.drawn, self.steps = {}, HEAP, [], 0
        for i, (slot, (name, pops)) in enumerate(IMPORTS.items()):
            self.stubs[STUBS + 0x10 * i] = (name, pops)
            emu.mem_write(slot, words(STUBS + 0x10 * i))
        self.stubs |= {STUBS + 0x100: ("Map", 24), STUBS + 0x110: ("Unmap", 12)}
        emu.hook_add(UC_HOOK_CODE, self.stub, begin=STUBS, end=STUBS + 0xFFF)
        for at, (name, pops) in {APPLY: ("apply", 4), DRAW: ("draw", 12)}.items():
            self.stubs[at] = (name, pops)
            emu.hook_add(UC_HOOK_CODE, self.stub, begin=at, end=at)
        # the device's context, the two buffers and the statistics, as the locks and the draw reach them
        emu.mem_write(DEVICE, words(D3D))
        emu.mem_write(D3D + 0x180, words(D3D + 0x200))
        emu.mem_write(D3D + 0x200, words(D3D + 0x300))
        emu.mem_write(D3D + 0x300 + 0x38, words(STUBS + 0x100, STUBS + 0x110))
        emu.mem_map(0x27000000, 0x10000, UC_PROT_ALL)
        emu.mem_write(STATISTICS, words(0x27000000))
        emu.mem_write(BACKEND, words(0x27000000))

    def read(self, at, n):
        return bytes(self.emu.mem_read(at, n))

    def dword(self, at):
        return struct.unpack("<I", self.read(at, 4))[0]

    def stub(self, emu, address, size, _):
        name, pops = self.stubs[address]
        sp = emu.reg_read(UC_X86_REG_ESP)
        given = [self.dword(sp + 4 + 4 * i) for i in range(pops // 4)]
        result = 1
        if name == "Map":                   # (context, resource, 0, type, 0, out): the resource says which room
            emu.mem_write(given[5], words(VERTICES if given[1] == 0xB1 else INDICES, 0, 0))
            self.drawn.append((name, given[1], given[3]))
            result = 0
        elif name == "HeapAlloc":
            result, self.heap = self.heap, self.heap + (given[2] + 15 & ~15)
        elif name in ("Unmap", "apply", "draw"):
            self.drawn.append((name, *given, emu.reg_read(UC_X86_REG_EAX) if name == "draw" else 0))
        emu.reg_write(UC_X86_REG_EAX, result)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.dword(sp))

    def count_steps(self):
        """Before the first run: a block that ran already is not told of a new hook."""
        self.emu.hook_add(UC_HOOK_CODE, self.step)
        return self

    def step(self, *_):
        self.steps += 1

    def call(self, start, regs, *args):
        """`start` with `regs` and `args` on the stack: its result, how far ESP moved, the kept registers."""
        emu = self.emu
        sp = STACK + 0x180000 - 4 * (len(args) + 1)
        emu.mem_write(sp, words(SENTINEL, *args))
        for i, reg in enumerate((UC_X86_REG_EAX, *KEPT)):
            emu.reg_write(reg, regs.get(reg, 0x11111111 * (i + 1)))
        emu.reg_write(UC_X86_REG_ESP, sp)
        emu.reg_write(UC_X86_REG_FPCW, 0x07F)       # the render thread's
        emu.reg_write(UC_X86_REG_MXCSR, 0x9FC0)
        try:
            emu.emu_start(start, SENTINEL)
        except UcError as error:
            sys.exit(f"FAIL: {error} at {emu.reg_read(UC_X86_REG_EIP):#x}")
        return emu.reg_read(UC_X86_REG_EAX), emu.reg_read(UC_X86_REG_ESP) - sp, tuple(emu.reg_read(r) for r in KEPT)


def unit(rng):
    while True:
        v = [rng.uniform(-1, 1) for _ in range(3)]
        n = math.sqrt(sum(x * x for x in v))
        if 0.1 < n <= 1:
            return [x / n for x in v]


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def frame(rng):
    a = unit(rng)
    b = cross(a, unit(rng))
    n = math.sqrt(sum(x * x for x in b))
    b = [x / n for x in b]
    return a, b, cross(a, b)


class Scene:
    """An emitter, its cards and the camera, the same bytes in both machines."""

    def __init__(self, rng, alignment, axis, images, count, like="any"):
        self.images, self.count = images, count
        self.eye = [rng.uniform(-80, 80) for _ in range(3)]
        right, up, forward = frame(rng)
        x, y, z = frame(rng)
        scale = rng.choice((1.0, 1.0, 1.0, 0.5, 2.0))
        place = [e + 12 * f + rng.uniform(-3, 3) for e, f in zip(self.eye, forward)]
        emitter = bytearray(0x190)
        emitter[0:4] = words(VTABLE)
        for i, row in enumerate((x, y, z)):
            emitter[0xB4 + 16 * i:0xC4 + 16 * i] = floats(*(scale * c for c in row), 0.0)
        emitter[0xE4:0xF4] = floats(*place, 1.0)
        emitter[0x134:0x13C] = words(0xA1, 0xA2)                    # the two geometries
        emitter[0x140:0x148] = words(BUFFERS, BUFFERS + 0x20)
        emitter[0x14C:0x150] = words(LIST)
        emitter[0x154:0x158] = words(IMAGES)
        emitter[0x160:0x164] = words(TINT)
        emitter[0x164:0x174] = words(int(images), axis, alignment, rng.choice((0, 0, 1, 3)))
        emitter[0x18C:0x190] = words(-1)
        columns = rng.choice((0, 1, 2, 4, 8)) if images else 0
        rows = rng.choice((1, 2, 4, 8))
        self.pieces = [
            (EMITTER, bytes(emitter)),
            (LIST, words(count, *(0,) * 8, CARDS if count else 0, CARDS + CARD * (count - 1) if count else 0)),
            (IMAGES, words(0, rng.choice((0, 1, 2, 3)), 0, columns, rows, max(columns, 1) * rows)),
            (TINT, floats(*(rng.choice((1.0, rng.uniform(0, 4))) for _ in range(3)), rng.choice((1.0, rng.uniform(0.1, 1))))),
            (BUFFERS, words(BUFFERS + 0x40, 0x90000, rng.choice((0, 108, 132 * 9)), 0, 0, 0)),
            (BUFFERS + 0x20, words(BUFFERS + 0x60, 0x30000, rng.choice((0, 6, 60)), 0, 0, 0)),
            (BUFFERS + 0x50, words(0xB1)), (BUFFERS + 0x70, words(0xB2)),
            (CAMERA + 0x4154, floats(*up)), (CAMERA + 0x4160, floats(*right)),
            (CAMERA + 0x54A4, floats(*self.eye)), (CAMERA + 0x54B4, floats(*forward)),
        ]
        cards = bytearray(CARD * count)
        wild = like == "any"
        for i in range(count):
            card = bytearray(rng.getrandbits(8) & 0x3F for _ in range(CARD))
            alpha = rng.choice((0.0, 0.0005, 0.3, 0.3, 1.0)) if wild else 0.5
            at = [p + rng.uniform(-4, 4) for p in place]
            if wild and rng.random() < 0.1:                         # level with the eye: the camera's right has its say
                ahead, aside = rng.uniform(2, 20), rng.uniform(-9, 9)
                at = [e + ahead * f + aside * r for e, f, r in zip(self.eye, forward, right)]
            if wild and rng.random() < 0.01:
                at = self.eye
            before = at if wild and rng.random() < 0.1 else [a + rng.uniform(-0.2, 0.2) for a in at]
            card[0:0x10] = floats(*(rng.uniform(0, 1) for _ in range(3)), alpha)
            card[0x14:0x2C] = floats(*at, *before)
            card[0x74:0x7C] = floats(rng.uniform(0.01, 5), rng.uniform(0.01, 5))
            card[0xCC:0xD0] = floats(rng.choice((0.0, 2.0)))
            card[0xF4] = rng.getrandbits(1)                         # an external alignment's: by its path from a place
            card[0xF8:0x104] = floats(*(rng.uniform(-1, 1) for _ in range(3)))
            card[0x104:0x107] = bytes(rng.randrange(n) for n in (3, 3, 2))
            near = rng.uniform(1, 10)
            card[0x108:0x118] = floats(near, near + rng.uniform(0.1, 5), near + 6, near + 6 + rng.uniform(0.1, 8)) \
                if wild and rng.random() < 0.3 else floats(0, 0, 0, 0)
            card[0x128:0x12C] = words(CARDS + CARD * (i + 1) if i + 1 < count else 0)
            card[0x12C:0x130] = floats(rng.choice((0.0, rng.uniform(-7, 7), rng.uniform(-400, 400))))
            age = rng.uniform(0, 5)
            card[0x150:0x158] = floats(age, rng.choice((0.0, age + rng.uniform(0.01, 3))))
            card[0x160:0x168] = floats(*(rng.uniform(0, max(columns, 1) * rows - 0.01) for _ in range(2)))
            cards[CARD * i:CARD * (i + 1)] = card
        self.pieces.append((CARDS, bytes(cards)))

    def lay(self, run):
        for at, data in self.pieces:
            run.emu.mem_write(at, data)

    def after(self, run):
        """The emitter, its list and its cards."""
        return run.read(EMITTER, 0x190), run.read(LIST, 0x30), run.read(CARDS, CARD * self.count)

    def drawn(self, run):
        self.lay(run)
        run.drawn = []
        size = 4 * (WITH_IMAGES if self.images else PLAIN)
        room = 4 * self.count * size + 64
        run.emu.mem_write(VERTICES, b"\xEE" * (room + 132 * 9 + 132))
        run.emu.mem_write(INDICES, b"\xEE" * (12 * self.count + 256))
        run.emu.mem_write(0x27000000, bytes(0x9000))
        count = run.call(COUNT, {}, EMITTER, CAMERA + 0x54A4)
        first = None
        if count[0]:
            first = run.call(RENDER, {UC_X86_REG_EAX: EMITTER, UC_X86_REG_EDI: CAMERA}, count[0])[1:]
        start = 0 if not count[0] else run.dword(BUFFERS + 8) - 4 * count[0] * size
        return {"count": count, "render": first, "calls": run.drawn, "statistics": run.read(0x27000000, 0x9000),
                "buffers": run.read(BUFFERS, 0x40), "indices": run.read(INDICES, 12 * self.count + 256),
                "around": (run.read(VERTICES, start), run.read(VERTICES + start + 4 * count[0] * size, 64)),
                "objects": self.after(run)}, run.read(VERTICES + start, 4 * count[0] * size)


def compare(images, a, b, eye, worst):
    """The two sides' vertices: exact but the place and the axes, whose largest differences go to `worst`. What differs else."""
    size = WITH_IMAGES if images else PLAIN
    exact = tuple(range(3, 18)) + tuple(range(27, size))
    for at in range(0, len(a), 4 * size):
        one, other = (struct.unpack_from(f"<{size}f", side, at) for side in (a, b))
        for i in exact:
            if a[at + 4 * i:at + 4 * i + 4] != b[at + 4 * i:at + 4 * i + 4]:
                return f"vertex {at // 4 // size} float {i}: {one[i]} {other[i]}"
        largest = max(map(abs, (*one[:3], *one[9:11], *one[15:18], *eye)))
        last_place = 2.0 ** (math.frexp(largest)[1] - 24)
        worst[0] = max(worst[0], *(abs(x - y) / last_place for x, y in zip(one[:3], other[:3])))
        worst[1] = max(worst[1], *(abs(x - y) for x, y in zip(one[18:27], other[18:27])))
        if any(math.isnan(x) != math.isnan(y) for x, y in zip(one, other)):
            return f"vertex {at // 4 // size}: a NaN"
    return None


def distances(rng, count, like):
    """How far the cards of a list are from the eye, from the first to the last."""
    far = sorted((rng.uniform(1, 40) for _ in range(count)), reverse=True)
    if like == "in order":
        return far
    if like == "a few moved":
        for _ in range(max(1, count // 12)):
            if count > 1:
                i = rng.randrange(count - 1)
                far[i], far[i + 1] = far[i + 1], far[i]
        return far + [rng.uniform(1, 40)] if count else far
    if like == "as far as each other":
        return [rng.choice(far[:max(1, count // 2)]) for _ in far]
    if like == "the other way":
        return far[::-1]
    rng.shuffle(far)
    return far


def order_of(run):
    out, card = [], run.dword(LIST + 0x24)
    while card:
        out.append((card - CARDS) // CARD)
        card = run.dword(card + 0x128)
    return out, (run.dword(LIST), run.dword(LIST + 0x28))


def sorted_by(run, rng_state, far, farthest_first):
    rng = random.Random(rng_state)
    scene = Scene(rng, 0, 9, False, len(far), "plain")
    scene.lay(run)
    for i, distance in enumerate(far):
        run.emu.mem_write(CARDS + CARD * i + 0x14, floats(scene.eye[0] + distance, scene.eye[1], scene.eye[2]))
    run.heap = HEAP
    ends = run.call(SORT, {}, EMITTER, CAMERA + 0x54A4, farthest_first)[1:]
    return ends, order_of(run)


LIKES = ("in order", "a few moved", "as far as each other", "the other way", "none")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, patched = Run(original), Run(bytes(built))
    rng = random.Random(632)
    failed = 0

    for alignment, name in enumerate(ALIGNMENTS):
        worst, bad, drawn = [0.0, 0.0], [], 0
        for axis in range(10):
            for images in (False, True):
                for count in (0, 1, 2, 3, 4, 5, 7, 8, 13, 30, 41):
                    scene = Scene(rng, alignment, axis, images, count)
                    (a, vertices), (b, ours) = scene.drawn(stock), scene.drawn(patched)
                    drawn += a["count"][0]
                    other = [key for key in a if a[key] != b[key]]
                    said = compare(images, vertices, ours, scene.eye, worst) if len(vertices) == len(ours) else "lengths"
                    if other or said:
                        bad.append((AXES[axis], images, count, other, said))
        ok = not bad and worst[0] <= LARGEST[0] and worst[1] <= LARGEST[1]
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {name}: {drawn} cards over every axis; a place is {worst[0]:.2f} last places off at "
              f"most, an axis {worst[1]:.1e}; {len(bad)} emitters differ in anything else")
        for case in bad[:6]:
            print("       ", *case)

    bad, cards = [], 0
    for like in LIKES:
        for count in (0, 1, 2, 3, 5, 16, 17, 40, 100, 100, 100, 400, 1000):
            for farthest_first in (0, 1):
                far, state = distances(rng, count, like), rng.getrandbits(32)
                if farthest_first == 0:
                    far.reverse()
                cards += len(far)
                if sorted_by(stock, state, far, farthest_first) != sorted_by(patched, state, far, farthest_first):
                    bad.append((like, count, farthest_first))
    failed += bool(bad)
    print(f"  {'ok' if not bad else 'FAIL'}  the order of {cards} cards both ways round, lists in every order: {len(bad)} lists differ {bad[:6]}")

    print("  instructions a card, the original's and the build's")
    stock, patched = Run(original).count_steps(), Run(bytes(built)).count_steps()

    def steps(what):
        out = []
        for run in (stock, patched):
            run.steps = 0
            what(run)
            out.append(run.steps)
        return out
    for label, alignment, axis, images in (("Square", 0, 9, False), ("Rectangle, images", 1, 9, True), ("ToPath", 2, 9, False),
                                           ("ToPath, images", 2, 9, True), ("ToAxis Y", 3, 1, False), ("ToAxis RotateY", 3, 7, False)):
        scene = Scene(random.Random(1), alignment, axis, images, 100, "plain")
        a, b = steps(lambda run: scene.drawn(run))
        print(f"    built and counted, {label}: {a / 100:.0f} {b / 100:.0f}")
    for like in LIKES:
        for count in (100, 1000):
            far = distances(random.Random(2), count, like)
            a, b = steps(lambda run: sorted_by(run, 3, far, 1))
            print(f"    sorted, {count} cards, {like}: {a / len(far):.0f} {b / len(far):.0f}")
    if failed:
        sys.exit(1)
    print("all checks passed")


if __name__ == "__main__":
    main()
