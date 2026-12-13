#!/usr/bin/env python3
"""Run patch 225 (the Rust patch `dbvt_ray`, dbvt_ray_026g.asm) beside the
original on made-up broadphase trees and rays.

    python check_dbvt_ray_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are, the
original's and the default build's, and each runs the game's own
btDbvtBroadphase::rayTest (0xB4FE0, ECX the broadphase, `ret 14h`: rayFrom,
rayTo, the btBroadphaseRayCallback, aabbMin, aabbMax), which walks its two
trees with btDbvt::rayTestInternal (0xB5CA0, the patch's):

- 3000 seeded cases: trees of 1 to 300 leaves (boxes that hold their
  children, as btDbvt keeps them, and random ones that need not), coordinates
  with zeros, equal faces, infinities and NaNs among them; rays of every
  direction with an axis of 0 (BT_LARGE_FLOAT's inverse), infinite and NaN
  inverses, lambda_max in and out of [0, 1], 0 and NaN; cast boxes of 0
  (a ray test), of a sphere's and inverted ones;
- deep trees, where the original grows its stack on the heap and the patch
  walks a subtree in a call of its own: 40 chains of 200 to 1200 internal
  nodes whose boxes are the whole space, and 300 chains of 260 to 1500 whose
  boxes are their children's union (as btDbvt keeps them) over small leaf
  boxes, so the ray leaves the chain at some depth; the patch must have
  recursed in both sets;
- the callback's process (vtable +4, thiscall, `ret 4`) a stub that records
  its ECX and proxy and leaves random EAX, ECX, EDX and XMM0..7;
- all eight sign masks, nonfinite slabs on every axis and signalling NaNs
  in the two padding words. Compare the SSE status as well as the leaves.

Both must give the callback the same proxies in the same order and return
with the same EBX, ESI, EDI, EBP and ESP; the original's allocations are
freed, the patch makes none. Prints the instructions of each.
"""
import itertools
import os
import random
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI,
                               UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EIP, UC_X86_REG_XMM0,
                               UC_X86_REG_XMM1, UC_X86_REG_XMM2, UC_X86_REG_XMM3, UC_X86_REG_XMM4,
                               UC_X86_REG_XMM5, UC_X86_REG_XMM6, UC_X86_REG_XMM7, UC_X86_REG_MXCSR)

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

RAY_TEST = 0xB4FE0                  # btDbvtBroadphase::rayTest
INTERNAL = 0xB5CA0                  # btDbvt::rayTestInternal
ALLOC, FREE = 0xA7AAF0, 0xA7AAF4    # btAlignedAlloc's and btAlignedFree's function pointers
NODE = 0x30                         # btDbvtNode: mi, mx (16 each), parent, childs[2] / data
STUBS, OBJ, NODES, HEAP, STACK = 0x30000000, 0x30100000, 0x31000000, 0x34000000, 0x37000000
RETURN, PROCESS, MALLOC, MFREE = STUBS, STUBS + 0x10, STUBS + 0x20, STUBS + 0x30
BROADPHASE, CALLBACK, VTABLE, FROM, TO, AABB_MIN, AABB_MAX = (OBJ, OBJ + 0x100, OBJ + 0x200, OBJ + 0x300,
                                                              OBJ + 0x310, OBJ + 0x320, OBJ + 0x330)
PROXY = 0x50000000                  # a leaf's data: PROXY + its index
GAME = {UC_X86_REG_EBX: 0x11111111, UC_X86_REG_EBP: 0x22222222, UC_X86_REG_ESI: 0x33333333,
        UC_X86_REG_EDI: 0x44444444}
KEPT = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP)
XMMS = (UC_X86_REG_XMM0, UC_X86_REG_XMM1, UC_X86_REG_XMM2, UC_X86_REG_XMM3, UC_X86_REG_XMM4, UC_X86_REG_XMM5,
        UC_X86_REG_XMM6, UC_X86_REG_XMM7)
F = struct.Struct("<f")
LARGE = 1e18                        # BT_LARGE_FLOAT


def f32(x):
    return F.unpack(F.pack(x))[0]


class Machine:
    """One exe loaded, with the callback's and the allocator's stubs."""

    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((STUBS, 0x1000), (OBJ, 0x10000), (NODES, 0x1000000), (HEAP, 0x1000000),
                         (STACK, 0x100000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        emu.mem_write(RETURN, b"\xf4")
        emu.mem_write(PROCESS, b"\xc2\x04\x00")     # process(proxy): ret 4
        emu.mem_write(MALLOC, b"\xc3")              # btAlignedAlloc(size, alignment): cdecl
        emu.mem_write(MFREE, b"\xc3")               # btAlignedFree(memory)
        self.word(ALLOC, MALLOC)
        self.word(FREE, MFREE)
        self.word(CALLBACK, VTABLE)
        self.word(VTABLE + 4, PROCESS)
        self.rng = random.Random(0)
        self.entries = 0
        jump = bytes(emu.mem_read(INTERNAL, 5))
        if jump[0] == 0xE9:                         # the build's: count the patch's own calls (its recursion)
            target = (INTERNAL + 5 + struct.unpack("<i", jump[1:])[0]) & 0xFFFFFFFF
            emu.hook_add(UC_HOOK_CODE, self.entered, begin=target, end=target)
        emu.hook_add(UC_HOOK_CODE, self.model, begin=PROCESS, end=MFREE)
        emu.hook_add(UC_HOOK_CODE, self.count)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def entered(self, _emu, _address, _size, _data):
        self.entries += 1

    def count(self, _emu, _address, _size, _data):
        self.steps += 1

    def model(self, emu, address, _size, _data):
        sp = emu.reg_read(UC_X86_REG_ESP)
        if address == PROCESS:
            self.leaves.append((emu.reg_read(UC_X86_REG_ECX), self.read(sp + 4)))
            for reg in (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX):
                emu.reg_write(reg, self.rng.getrandbits(32))
            for reg in XMMS:
                emu.reg_write(reg, self.rng.getrandbits(128))
        elif address == MALLOC:
            size = self.read(sp + 4)
            block, self.heap = self.heap, self.heap + ((size + 0x1F) & ~0xF)
            self.live.add(block)
            self.allocations += 1
            emu.reg_write(UC_X86_REG_EAX, block)
        elif address == MFREE:
            block = self.read(sp + 4)
            assert block in self.live, f"btAlignedFree of {block:#x}, not allocated"
            self.live.remove(block)

    def run(self, case):
        """btDbvtBroadphase::rayTest on `case`: the proxies given to process, the kept registers, the
        allocations made."""
        emu = self.emu
        emu.mem_write(NODES, bytes(case.nodes))
        self.word(BROADPHASE + 4, case.roots[0])
        self.word(BROADPHASE + 0x2C, case.roots[1])
        emu.mem_write(CALLBACK + 0x10, struct.pack("<4f", *case.inverse, 0.0))
        emu.mem_write(CALLBACK + 0x20, struct.pack("<3I", *case.signs))
        emu.mem_write(CALLBACK + 0x2C, F.pack(case.lambda_max))
        for at, v in ((FROM, case.origin), (TO, case.target), (AABB_MIN, case.box[0]), (AABB_MAX, case.box[1])):
            emu.mem_write(at, struct.pack("<4f", *v, 0.0))
        sp = STACK + 0xF0000 - 24
        emu.mem_write(sp, struct.pack("<6I", RETURN, FROM, TO, CALLBACK, AABB_MIN, AABB_MAX))
        for reg, value in GAME.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ECX, BROADPHASE)
        emu.reg_write(UC_X86_REG_ESP, sp)
        self.leaves, self.steps, self.heap, self.live, self.allocations = [], 0, HEAP, set(), 0
        self.entries = 0
        emu.emu_start(RAY_TEST, RETURN, count=50_000_000)
        assert emu.reg_read(UC_X86_REG_EIP) == RETURN, "did not return"
        assert not self.live, f"{len(self.live)} blocks not freed"
        recursed = max(0, self.entries - sum(1 for root in case.roots if root))
        return self.leaves, tuple(emu.reg_read(r) for r in KEPT), self.allocations, recursed


SPECIAL = (0.0, -0.0, float("inf"), float("-inf"), float("nan"), 1e-40, -1e-40, 1e30, -1e30)


class Case:
    def __init__(self, rng, kind):
        self.rng = rng
        self.nodes = bytearray()
        self.leaf = 0
        if kind == "chain":
            self.roots = (self.chain(rng.randrange(200, 1200)), 0)
        elif kind == "union chain":
            self.roots = (self.union_chain(rng.randrange(260, 1500)), 0)
        else:
            self.roots = (self.tree(rng.randrange(1, 300)), self.tree(rng.randrange(1, 40)) if rng.random() < .7 else 0)
        self.ray()
        if kind == "union chain" and rng.random() < .8:
            self.lambda_max = 1.0

    def coordinate(self):
        rng = self.rng
        if rng.random() < .02:
            return rng.choice(SPECIAL)
        return f32(rng.choice((rng.uniform(-50, 50), round(rng.uniform(-50, 50)), rng.uniform(-2, 2))))

    def box(self):
        a, b = [self.coordinate() for _ in range(3)], [self.coordinate() for _ in range(3)]
        lo = [min(x, y) if self.rng.random() < .97 else x for x, y in zip(a, b)]
        hi = [max(x, y) if self.rng.random() < .97 else y for x, y in zip(a, b)]
        return lo, hi

    def node(self, lo, hi, childs=None):
        at = NODES + len(self.nodes)
        if childs is None:
            links = (0, PROXY + self.leaf, 0)
            self.leaf += 1
        else:
            links = (0, *childs)
        self.nodes += struct.pack("<4f4f3I4x", *lo, self.coordinate(), *hi, self.coordinate(), *links)
        return at

    def tree(self, leaves):
        """A tree over `leaves` leaves: its root and its box."""
        return self._tree(leaves)[0]

    def _tree(self, leaves):
        if leaves == 1:
            lo, hi = self.box()
            return self.node(lo, hi), lo, hi
        left = self.rng.randrange(1, leaves)
        a, alo, ahi = self._tree(left)
        b, blo, bhi = self._tree(leaves - left)
        if self.rng.random() < .85:         # btDbvt's own: the children's union
            lo = [f32(min(x, y)) for x, y in zip(alo, blo)]
            hi = [f32(max(x, y)) for x, y in zip(ahi, bhi)]
        else:
            lo, hi = self.box()
        return self.node(lo, hi, (a, b)), lo, hi

    def chain(self, depth):
        """Internal nodes each over a leaf and the next: every box the whole space."""
        lo, hi = [-1e6] * 3, [1e6] * 3
        node = self.node(lo, hi)
        for _ in range(depth):
            leaf = self.node(lo, hi)
            node = self.node(lo, hi, (leaf, node) if self.rng.random() < .5 else (node, leaf))
        return node

    def union_chain(self, depth):
        """Internal nodes each over a small leaf and the next, mostly the next as childs[1] (popped first, so
        the stack grows a level each): each box its children's union, as btDbvt keeps them."""
        lo, hi = self.small_box()
        node = self.node(lo, hi)
        for _ in range(depth):
            llo, lhi = self.small_box()
            leaf = self.node(llo, lhi)
            lo = [f32(min(a, b)) for a, b in zip(lo, llo)]
            hi = [f32(max(a, b)) for a, b in zip(hi, lhi)]
            node = self.node(lo, hi, (leaf, node) if self.rng.random() < .9 else (node, leaf))
        return node

    def small_box(self):
        rng = self.rng
        centre = [rng.uniform(-20, 20) for _ in range(3)]
        extent = [abs(rng.gauss(0, 4)) for _ in range(3)]
        return [f32(c - e) for c, e in zip(centre, extent)], [f32(c + e) for c, e in zip(centre, extent)]

    def ray(self):
        rng = self.rng
        self.origin = [self.coordinate() for _ in range(3)]
        self.target = [self.coordinate() for _ in range(3)]
        direction = [f32(t - o) for o, t in zip(self.origin, self.target)]
        if rng.random() < .2:
            direction[rng.randrange(3)] = 0.0
        inverse = []
        for d in direction:
            if rng.random() < .01:
                inverse.append(rng.choice(SPECIAL))
            elif d == 0 or d != d:
                inverse.append(f32(LARGE))
            else:
                inverse.append(f32(1 / d) if abs(d) > 1e-30 else f32(LARGE))
        self.inverse = inverse
        self.signs = [int(i < 0) for i in inverse]
        self.lambda_max = rng.choice((1.0, f32(rng.uniform(0, 1)), f32(rng.uniform(-1, 3)), 0.0,
                                      float("nan"), 1e30))
        r = rng.choice((0.0, 0.0, f32(rng.uniform(0, 1)), f32(rng.uniform(0, 5))))
        if rng.random() < .05:
            self.box = ([f32(r)] * 3, [f32(-r)] * 3)
        else:
            self.box = ([-r] * 3, [r] * 3)


class Slabs:
    """Two identical leaves. Visiting the second also tests the masks after process."""
    origin = target = (0., 0., 0.)
    box = ((0., 0., 0.), (0., 0., 0.))
    lambda_max = 2.
    roots = (NODES, 0)

    def __init__(self, signs, axis, low, high, inverse):
        self.signs = signs
        self.inverse = [(-1 if sign else 1) * (inverse if i == axis else 1.)
                        for i, sign in enumerate(signs)]
        lo, hi = [-1.] * 3, [1.] * 3
        lo[axis], hi[axis] = low, high
        # Preserve the signalling bit. Packing Python floats can quiet NaNs.
        bounds = struct.pack("<3fI3fI", *lo, 0x7f800001, *hi, 0xff800002)
        self.nodes = b"".join(bounds + struct.pack("<3I4x", 0, left, right)
                              for left, right in ((NODES + NODE, NODES + 2 * NODE),
                                                  (PROXY, 0), (PROXY + 1, 0)))


def check_slabs(stock, patched):
    inf, nan = float("inf"), float("nan")
    bounds = ((-1., 1., 1.), (nan, 1., 1.), (-1., nan, 1.), (-inf, inf, 1.),
              (0., 1., inf), (-1., -0., inf), (-1., 1., nan), (1., 1., 1.))
    checked = 0
    axes = list(itertools.product(range(3), bounds))
    for signs, (axis, values) in itertools.product(itertools.product((0, 1), repeat=3), axes):
        case = Slabs(signs, axis, *values)
        results = []
        for machine in (stock, patched):
            machine.emu.reg_write(UC_X86_REG_MXCSR, 0x1f80)
            leaves, kept, _, _ = machine.run(case)
            results.append((leaves, kept, machine.emu.reg_read(UC_X86_REG_MXCSR)))
        assert results[0] == results[1], (signs, axis, values, results)
        if values == bounds[0]:
            assert results[0][0] == [(CALLBACK, PROXY + 1), (CALLBACK, PROXY)]
            assert not results[0][2] & 1, "padding raised invalid"
        checked += 1
    # An X/Y miss must suppress 0 * infinity on Z, even with packed math.
    for signs in itertools.product((0, 1), repeat=3):
        case = Slabs(signs, 2, 0., 1., inf)
        case.origin = (10., 0., 0.)
        for machine in (stock, patched):
            machine.emu.reg_write(UC_X86_REG_MXCSR, 0x1f80)
            assert not machine.run(case)[0]
            assert not machine.emu.reg_read(UC_X86_REG_MXCSR) & 1, "evaluated Z after an XY miss"
        checked += 1
    print(f"  ok  {checked} slab cases with signalling padding, all sign masks and SSE status")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, patched = Machine(original), Machine(bytes(built))
    check_slabs(stock, patched)
    rng = random.Random(225)
    failed = 0
    for what, count, kind in (("trees", 3000, "tree"), ("deep chains", 40, "chain"),
                              ("deep union chains", 300, "union chain")):
        bad, steps, leaves, allocations, recursed = [], [0, 0], 0, [0, 0], 0
        for n in range(count):
            case = Case(rng, kind)
            a, b = stock.run(case), patched.run(case)
            steps[0] += stock.steps
            steps[1] += patched.steps
            leaves += len(a[0])
            allocations[0] += a[2]
            allocations[1] += b[2]
            recursed += b[3]
            if a[:2] != b[:2] or b[2]:
                bad.append((n, a, b))
        unrecursed = kind != "tree" and not recursed     # the deep sets are there to run the patch's own call
        failed += bool(bad) or unrecursed
        print(f"  {'ok' if not bad and not unrecursed else 'FAIL'}  {what}: {count} cases, {leaves} leaves given, "
              f"{len(bad)} differ; allocations {allocations[0]} original, {allocations[1]} patched; the patch's "
              f"own calls {recursed}; instructions {steps[0]} original, {steps[1]} patched")
        for n, a, b in bad[:5]:
            print(f"        case {n}: original {a[0][:8]} {a[1]}, patched {b[0][:8]} {b[1]}")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
