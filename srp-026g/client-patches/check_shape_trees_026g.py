#!/usr/bin/env python3
"""Patch 473 (the Rust shape_trees over crates/physics): the walks through a mesh's tree 0xC2FF0 and a compound's
(0xA54A0 for a ray, 0xA58F0 for a sweep) of the original exe and of the built one on the same inputs, on this machine's
CPU (native_run_026g.py):

    python check_shape_trees_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

Trees of one leaf to a thousand, balanced, random and as deep as they have leaves, to either side (the original's stack
of waiting nodes then grows past its first size). Rays and swept boxes: at a leaf, past the tree, from inside a box, on
the very plane of a box's side, along an axis, of no length; broken numbers.

Compared: every leaf offered, in its order, and to whom; the inputs (unchanged); the caller's registers, stack and
floating-point modes. Then the check is checked: each comparison of the original's own code is turned from "past" into
"past or at" in turn (and the steps a mesh's query is rounded to moved), and that exe must be told from the
original."""
import argparse
import math
import random
import struct
import subprocess
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from dataclasses import replace
from pathlib import Path

import native_run_026g as native
import patch_026g as patch

WALK_MESH, WALK_RAY, WALK_SWEEP = 0xC2FF0, 0xA54A0, 0xA58F0
VISIT_RAY, VISIT_SWEEP = 0xA10B0, 0xA2C30
PROLOGUE = bytes.fromhex("558bec83e4f0")
DATA, FRAME, TREES, DATA_SIZE = 0x50000000, 0x50020000, 0x50030000, 0x400000
#: a case's frame: what was offered (a count, a hash of all, the first ones), then the inputs
LISTED = 24
FROM, TO, SWEPT_MIN, SWEPT_MAX, TREE, COUNT, VISITOR, FRAME_SIZE = 0xD0, 0xE0, 0xF0, 0x100, 0x110, 0x114, 0x120, 0x130
NODE_SIZE, MESH_TREE_SIZE = 0x30, 0xA0

CODE = f"""
bits 32
org {DATA}
frame equ {FRAME}
%macro entry 1
    times (%1 * 64) - ($ - $$) db 0xCC
    mov dword [0xA7AAF0], take
    mov dword [0xA7AAF4], give
    mov dword [heap], {DATA + 0x1000}
%endmacro
entry 0                                 ; a mesh
    jmp mesh
entry 1                                 ; a compound, a ray
    mov eax, frame + {TO}
    push frame + {VISITOR}
    push frame + {FROM}
    push dword [frame + {TREE}]
    call {WALK_RAY}
    add esp, 12
    ret
entry 2                                 ; a compound, a box
    mov eax, frame + {SWEPT_MIN}
    push frame + {VISITOR}
    push dword [frame + {TREE}]
    call {WALK_SWEEP}
    ret
times 256 - ($ - $$) db 0xCC
visit:                                  ; a compound's child: ESI who is asked, EDX the child
    mov eax, esi
    call offered
    ret
times 320 - ($ - $$) db 0xCC
vtable: dd 0, visit_mesh, 0, 0
visit_mesh:                             ; a mesh's triangle: ECX who is asked, its part and number
    mov eax, [esp + 4]
    mov edx, [esp + 8]
    imul eax, eax, 0x01000193
    xor eax, ecx
    call offered
    ret 8
mesh:
    push edi
    mov edi, [frame + {TREE}]
    push dword [frame + {COUNT}]
    push frame + {SWEPT_MAX}
    push frame + {SWEPT_MIN}
    push frame + {TO}
    push frame + {FROM}
    push frame + {VISITOR}
    call {WALK_MESH}
    pop edi
    ret
offered:
    mov ecx, [frame]
    cmp ecx, {LISTED}
    jae .hash
    mov [frame + 8 + ecx * 8], eax
    mov [frame + 12 + ecx * 8], edx
.hash:
    inc dword [frame]
    mov ecx, [frame + 4]
    imul ecx, ecx, 0x01000193
    xor ecx, eax
    imul ecx, ecx, 0x01000193
    xor ecx, edx
    mov [frame + 4], ecx
    or eax, -1                          ; a call may leave anything in these
    or ecx, eax
    or edx, eax
    xorps xmm0, xmm0
    movaps xmm1, xmm0
    movaps xmm2, xmm0
    movaps xmm3, xmm0
    movaps xmm4, xmm0
    movaps xmm5, xmm0
    movaps xmm6, xmm0
    movaps xmm7, xmm0
    ret
take:                                   ; Bullet's allocator: (bytes, alignment)
    mov eax, [heap]
    mov ecx, [esp + 4]
    add ecx, 15
    and ecx, -16
    add [heap], ecx
    ret
give:
    ret
heap: dd 0
"""
ENTRIES = {WALK_MESH: DATA, WALK_RAY: DATA + 64, WALK_SWEEP: DATA + 128}
VISIT, VTABLE = DATA + 256, DATA + 320

f32 = lambda v: struct.unpack("<f", struct.pack("<f", max(-3.4e38, min(3.4e38, v)) if math.isfinite(v) else v))[0]


def assembled():
    with tempfile.TemporaryDirectory(prefix="shape-trees-") as folder:
        source, out = Path(folder, "code.asm"), Path(folder, "code.bin")
        source.write_text(CODE)
        subprocess.run(["nasm", "-w-all", "-f", "bin", "-o", out, source], check=True)
        return out.read_bytes()


class Shared:
    """The memory every case reads: the check's code and the trees."""
    def __init__(self):
        self.data = bytearray(DATA_SIZE)
        code = assembled()
        assert len(code) < 0x1000
        self.data[:len(code)] = code
        self.end = TREES

    def room(self, size):
        at, self.end = self.end, (self.end + size + 15) & ~15
        assert self.end <= DATA + DATA_SIZE, "more trees than memory"
        return at

    def put(self, at, made):
        self.data[at - DATA:at - DATA + len(made)] = made


def shaped(rng, count, how):
    """A tree of `count` leaves: a leaf's number, or its two subtrees."""
    def build(lo, hi):
        if hi - lo == 1:
            return lo
        middle = {"balanced": (lo + hi) // 2, "first deep": hi - 1, "second deep": lo + 1}.get(how) or rng.randrange(lo + 1, hi)
        return build(lo, middle), build(middle, hi)
    return build(0, count)


def boxes(rng, count, size, thin):
    """The leaves' boxes, near ones next to each other."""
    middles = [[size * rng.uniform(-1, 1) for _ in range(3)] for _ in range(count)]
    axis = rng.randrange(3)
    middles.sort(key=lambda m: (m[axis], m))
    out = []
    for m in middles:
        half = [size * 10 ** rng.uniform(-2.5, -0.3) for _ in range(3)]
        if rng.random() < thin:
            half[rng.randrange(3)] = 0.0
        # on round numbers now and then: planes that two boxes share
        place = (lambda v: float(round(v))) if rng.random() < 0.4 else f32
        out.append(([place(a - h) for a, h in zip(m, half)], [place(a + h) for a, h in zip(m, half)]))
    return out


def merged(a, b, low=min, high=max):
    return [low(x, y) for x, y in zip(a[0], b[0])], [high(x, y) for x, y in zip(a[1], b[1])]


class MeshTree:
    """A btQuantizedBvh with its nodes in the walk's order."""
    kind = WALK_MESH

    def __init__(self, shared, rng, count, how):
        size = 10 ** rng.uniform(0, 2.5)
        given = boxes(rng, count, size, 0.3)
        low = [f32(min(b[0][k] for b in given) - 1.0) for k in range(3)]
        high = [f32(max(b[1][k] for b in given) + 1.0) for k in range(3)]
        scale = [f32(65533.0 / f32(h - l)) for l, h in zip(low, high)]
        step = lambda v, k: int(f32(f32(f32(v) - low[k]) * scale[k]))
        quantized = [([step(b[0][k], k) & 0xFFFE for k in range(3)], [step(b[1][k], k) + 1 & 0xFFFF | 1 for k in range(3)])
                     for b in given]
        nodes = []

        def lay(tree):
            at = len(nodes)
            nodes.append(None)
            if isinstance(tree, int):
                box, number = quantized[tree], rng.randrange(4) << 21 | tree
            else:
                box = merged(lay(tree[0]), lay(tree[1]))
                number = at - len(nodes)
            nodes[at] = struct.pack("<6Hi", *box[0], *box[1], number)
            return box
        lay(shaped(rng, count, how))
        self.count = len(nodes)
        first = shared.room(16 * self.count)
        shared.put(first, b"".join(nodes))
        self.at = shared.room(MESH_TREE_SIZE)
        tree = bytearray(b"\xAB" * MESH_TREE_SIZE)
        for offset, vector in ((0x10, low), (0x20, high), (0x30, scale)):
            struct.pack_into("<4f", tree, offset, *vector, 0.0)
        struct.pack_into("<I", tree, 0x94, first)
        shared.put(self.at, tree)
        # where the walk puts the boxes' sides
        side = lambda q, k: f32(low[k] + f32(q * f32(1.0 / scale[k])))
        self.boxes = [([side(b[0][k], k) for k in range(3)], [side(b[1][k], k) for k in range(3)]) for b in quantized]
        self.size, self.step = size, [1.0 / s for s in scale]


class ChildTree:
    """A compound's btDbvt: linked nodes."""
    def __init__(self, shared, rng, count, how, kind):
        self.kind, self.count, self.size = kind, 0, 10 ** rng.uniform(-1, 1.5)
        self.boxes, self.step = boxes(rng, count, self.size, 0.1), [self.size * 1e-6] * 3

        def link(tree, parent):
            at = shared.room(NODE_SIZE)
            if isinstance(tree, int):
                box, two = self.boxes[tree], (tree, 0)
            else:
                (first, one), (second, other) = link(tree[0], at), link(tree[1], at)
                box, two = merged(one, other), (first, second)
            shared.put(at, struct.pack("<8f3I", *box[0], 0.0, *box[1], 0.0, parent, *two))
            return at, box
        self.at = link(shaped(rng, count, how), 0)[0]


def over_an_edge(rng, low, high):
    """A ray that meets a box in one point of an edge: as steep along two axes, so that it reaches the one's near side
    at the very number at which it leaves the other's far side. None where the numbers do not allow it."""
    a, b, c = rng.sample(range(3), 3)
    for _ in range(20):
        back, on = (float(2 ** rng.randint(-3, 5)) for _ in range(2))
        start = [f32(rng.uniform(l, h)) for l, h in zip(low, high)]
        end = list(start)
        for k, side in ((a, low[a]), (b, high[b])):
            start[k], end[k] = f32(side - back), f32(side + on)
        ways = [f32(e - s) for s, e in zip(start, end)]
        if ways[a] == ways[b] and f32(low[a] - start[a]) == f32(high[b] - start[b]):
            return start, end
    return None


def query(rng, tree, broken):
    """(what it is, from, to, the box's corners)."""
    low, high = rng.choice(tree.boxes)
    aim = [rng.uniform(a, b) for a, b in zip(low, high)]
    way = [rng.gauss(0, 1) for _ in range(3)]
    length = tree.size * 10 ** rng.uniform(-2, 1)
    pick = rng.random()
    if pick < 0.2 and (edge := over_an_edge(rng, low, high)):
        what, (start, end) = "over an edge", edge
    elif pick < 0.35:
        what, start, end = "at a leaf", [a - w * length for a, w in zip(aim, way)], [a + w * length for a, w in zip(aim, way)]
    elif pick < 0.75:                                                      # along an axis, on the planes of boxes' sides
        what, axis, planes = "on a box's side", rng.randrange(3), rng.choice((low, high))
        start = [rng.choice((p, p, a)) for p, a in zip(planes, aim)]
        end = list(start)
        far = rng.choice(rng.choice(tree.boxes))                           # it ends on a side too
        start[axis], end[axis] = rng.choice(((planes[axis], far[axis]), (far[axis], planes[axis]),
                                             (aim[axis] - length, planes[axis]), (planes[axis], aim[axis] + length)))
        if rng.random() < 0.4:                                             # a few of a mesh's steps beside them
            what, beside = "beside a box's side", [s * rng.uniform(-4, 4) for s in tree.step]
            start, end = ([v + b for v, b in zip(point, beside)] for point in (start, end))
    elif pick < 0.85:
        what, start, end = "of no length", aim, list(aim)
    elif pick < 0.93:
        what, start, end = "ends in a leaf", [a - w * length for a, w in zip(aim, way)], aim
    else:
        what, start = "past the tree", [tree.size * rng.choice((-3, 3)) for _ in range(3)]
        end = [s + tree.size * rng.uniform(-1, 1) for s in start]
    half = [0.0] * 3 if what == "over an edge" or rng.random() < 0.5 else [tree.size * 10 ** rng.uniform(-3, -0.5) for _ in range(3)]
    if what != "over an edge" and rng.random() < 0.3:
        half = [float(rng.randrange(3))] * 3
    if tree.kind == WALK_SWEEP:                                            # the box of the whole sweep, touching now and then
        swept = [min(a, b) - h for a, b, h in zip(start, end, half)], [max(a, b) + h for a, b, h in zip(start, end, half)]
    else:
        swept = [-h for h in half], half
    if broken:
        what = "broken numbers"
        for vector in (start, end, *swept):
            for k in range(3):
                if rng.random() < 0.12:
                    vector[k] = rng.choice((math.nan, math.inf, -math.inf, 1e30, -3e38, 1e-40, -0.0))
    return what, start, end, swept


def frame(tree, start, end, swept):
    made = bytes(FROM) + b"".join(struct.pack("<4f", *map(f32, v), 0.0) for v in (start, end, *swept))
    made += struct.pack("<4I", tree.at, tree.count, 0, 0) + struct.pack("<4I", VTABLE, 0, 0, 0)
    assert len(made) == FRAME_SIZE
    return made


def recording(exe):
    """The exe with the check's own code where a compound's child is tried."""
    exe = bytearray(exe)
    for va in (VISIT_RAY, VISIT_SWEEP):
        at = patch.file_offset(va)
        exe[at:at + 5] = b"\xE9" + struct.pack("<i", VISIT - va - 5)
    return bytes(exe)


#: the original's comparisons, each turned from "past" into "past or at", and its steps moved: where, its bytes,
#: the bytes then
TURNED = {
    WALK_MESH: (
        ("enters past the y slab's end", 0xC36CE, "77", "73"), ("the y slab past the end", 0xC36D3, "77", "73"),
        ("enters past the z slab's end", 0xC371D, "77", "73"), ("the z slab past the end", 0xC3722, "77", "73"),
        ("enters before the ray's end", 0xC373D, "76", "72"), ("leaves after its start", 0xC3742, "76", "72"),
        ("the query's lowest step, two more", 0xC336F, "6623c1", "83c002"),
        ("the query's highest step, one less", 0xC344C, "f30f58cf", "90909090")),
    WALK_RAY: (
        ("enters past the y slab's end", 0xA5735, "0f87", "0f83"), ("the y slab past the end", 0xA573E, "0f87", "0f83"),
        ("enters past the z slab's end", 0xA578C, "0f87", "0f83"), ("the z slab past the end", 0xA5795, "0f87", "0f83"),
        ("enters before the ray's end", 0xA57B4, "0f86", "0f82"), ("leaves after its start", 0xA57C1, "0f86", "0f82")),
    WALK_SWEEP: (
        ("the node ends before the box", 0xA596A, "0fc2c101", "0fc2c102"),
        ("the node starts after the box", 0xA5973, "0fc2ca01", "0fc2ca02")),
}


def turned(exe, va, was, now):
    exe, at = bytearray(exe), patch.file_offset(va)
    was, now = bytes.fromhex(was), bytes.fromhex(now)
    assert exe[at:at + len(was)] == was, (hex(va), exe[at:at + len(was)].hex())
    exe[at:at + len(was)] = now
    return bytes(exe)


def check(name, kind, seed, cases, original, built):
    """One walk: its lines, and whether all is well."""
    rng, runner, shared, lines, fine = random.Random(f"{seed} {name}"), native.Runner(), Shared(), [], True
    trees = []
    for n in range(48):
        count = (1, 2, 3)[n] if n < 3 else int(10 ** rng.uniform(0.6, 3 if n < 12 else 2))
        how = rng.choice(("balanced", "random"))
        if n in (12, 13, 14, 15):
            count, how = 300, ("first deep", "second deep")[n % 2]
        trees.append(MeshTree(shared, rng, count, how) if kind == WALK_MESH else ChildTree(shared, rng, count, how, kind))
    if kind == WALK_RAY:                                                   # none: a compound whose tree is empty
        trees.append(ChildTree(shared, rng, 1, "balanced", kind))
        trees[-1].at = 0
    asked = [(tree, *query(rng, tree, n % 25 == 0)) for n in range(cases) for tree in (rng.choice(trees),)]
    job = native.Job(ENTRIES[kind], (), DATA, bytes(shared.data), FRAME, [frame(t, a, b, s) for t, _, a, b, s in asked])
    expected, got = runner.run(original, job), runner.run(built, job)
    offered = Counter()
    for (_, what, *_), (a, _) in zip(asked, expected):
        offered[what, "some" if a[0:4] != bytes(4) else "none"] += 1
    most = max(struct.unpack_from("<I", a)[0] for a, _ in expected)
    lines.append(f"{cases} times {name}, leaves offered: {dict(sorted(offered.items()))}, at most {most}")
    failed = [n for n, ((a, left_a), (b, left_b)) in enumerate(zip(expected, got))
              if a != b or not native.keeps(left_a, 0) or not native.keeps(left_b, 0)]
    for what, count in Counter(asked[n][1] for n in failed).most_common(8):
        lines.append(f"  FAIL {name}: {count} of '{what}' differ")
    for n in failed[:3]:
        lines.append(f"    {n} {asked[n][1:]}: offered {struct.unpack_from('<2I', expected[n][0])}, built "
                     f"{struct.unpack_from('<2I', got[n][0])}, registers {[hex(v) for v in got[n][1]]}")
    fine &= not failed
    some = replace(job, frames=job.frames[:cases // 4])
    for what, va, was, now in TURNED[kind]:
        other = runner.run(turned(original, va, was, now), some)
        told = sum(a[0] != b[0] for a, b in zip(expected, other))
        lines.append(f"  {'told' if told else 'FAIL: NOT told'} from the original in {told} cases: {what}, turned (0x{va:X})")
        fine &= told > 0
    return lines, fine


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    parser.add_argument("--cases", type=int, default=40_000)
    parser.add_argument("--seed", type=int, default=473)
    args = parser.parse_args()
    original = args.original.read_bytes()
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section, late_join = (Path(p).read_bytes() for p in (patch.default_bin("section"), patch.late_join_bin()))
        built = bytes(patch.build(original, "section", section, None, late_join)[0])
    for va in (WALK_MESH, WALK_RAY, WALK_SWEEP):
        at = patch.file_offset(va)
        assert original[at:at + 6] == PROLOGUE and built[at] == 0xE9, (hex(va), built[at:at + 6].hex())
    original, built = recording(original), recording(built)
    walks = (("a mesh's triangles", WALK_MESH), ("a compound's children for a ray", WALK_RAY),
             ("a compound's children for a sweep", WALK_SWEEP))
    sys.setrecursionlimit(5000)
    with ThreadPoolExecutor(3) as pool:
        done = list(pool.map(lambda w: check(*w, args.seed, args.cases, original, built), walks))
    for lines, _ in done:
        print("\n".join(lines))
    if not all(fine for _, fine in done):
        sys.exit(1)
    print("ok: the built exe offers the original's leaves in the original's order")


if __name__ == "__main__":
    main()
