#!/usr/bin/env python3
"""Patches 471 and 472 (the Rust convex_cast and ray_cast over crates/physics): a sweep and a ray through the world,
btCollisionWorld::convexSweepTest 0xA36E0 and rayTest 0xA33A0, and a ray at one object, rayTestSingle 0xA02D0, whole, of
the original exe and of the built one on the same inputs, on this machine's CPU (native_run_026g.py):

    python check_object_queries_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

The objects are every kind the game makes. One primitive: a box, a sphere, an upright cylinder (now and then scaled
unevenly), a capsule on each axis. A mesh of one triangle, with a character's capsule or cylinder at it where the maps
are. Meshes and compounds of up to 300 triangles or children, their trees balanced, random and as deep as they have
leaves to either side, some triangles there twice. A compound's children are primitives and meshes (a model's mesh is
its last child), and compounds, which the game does not make but the original can. Worlds of up to 250 such objects,
in the two trees the game's world keeps them in, some of them of a group the callback does not ask for. Rays and sweeps at them, past them, from inside, of no length, through the very edge of a leaf's
box and along its sides; shapes that turn on the way by up to half a turn; broken numbers. Each query twice: with every
hit taken, then with the callback's bound at the first hit's fraction, one bit over or one under it, and a callback that
takes the closest hit, as the game's do, or answers another bound than it holds.

Compared, bit for bit: every object the callback is asked about, in order; every hit handed on, in order (the object, the
shape it had then, part and number, normal, point, fraction, space), the callback, the object and the inputs after the call, the caller's registers, stack and
floating-point modes. Not compared: the vectors' unused fourth floats, and which not-a-number an answer to broken
numbers is. The built exe is compared with the original made to clear its simplex solver before each closest-point call:
for a sweep that starts or ends 10^19 m away or more, the original reports a point the call before left in there
(docs/PLAN-RUST-ENGINE.md, Differences). No other query may change by that.

Then the check is checked. A query one bit off must be told from the original's. And each place listed in GROUPS is
turned in the original's own code (mostly a comparison, "past" into "past or at"), and that exe must be told from the
original."""
import argparse
import math
import random
import struct
import subprocess
import sys
import tempfile
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from dataclasses import dataclass, replace
from pathlib import Path

import check_closest_points_026g as shapes
import laid_world_026g as laid
import native_run_026g as native
import patch_026g as patch

SWEEP, RAY, RAY_AT_ONE, PROLOGUE = 0xA36E0, 0xA33A0, 0xA02D0, bytes.fromhex("558bec83e4f0")
#: a world's way to its trees, and the callbacks' own questions about an object
AXES_RAY_TEST, TREES_RAY_TEST, RAY_WANTS, SWEEP_WANTS = 0x94C70, 0xB4FE0, 0x73520, 0x73D70
#: the C library's start-up (0x432F90) sets it where the CPU has SSE2: its arccosine is the double one then
SSE2_FLAG = 0xA2B40B8
#: RayResultCallback's fourth method, which every class of the game shares
SHARED_METHOD = 0x73550
TRIANGLE_SOURCE_VTABLE = 0x9E3248
MESH, COMPOUND = 21, 31
DATA, HEAP, FRAME, OBJECTS, DATA_SIZE = 0x50000000, 0x50001000, 0x50020000, 0x50030000, 0x3000000

#: a case's frame: the hits (how many, a hash of all, the first ones), what the callback does with one, the callback,
#: the places, the object with its shape at +0CCh, the shape that moves, the shape asked, the world asked, the objects
#: the callback was asked about (how many, a hash of all), and a world of the one object: its proxy, the leaf that holds
#: it, the world, its axes, their trees
LISTED, HIT_SIZE = 6, 0x40
HITS, MODE, HIT, CALLBACK, FROM, TO, PLACE, OBJECT, MOVING, ASKED, WORLD, OFFERED, PROXY, LEAF, OWN_WORLD = (
    0, 8, 0x10, 0x190, 0x1C0, 0x200, 0x240, 0x280, 0x380, 0x410, 0x414, 0x418, 0x420, 0x430, 0x460)
AXES, TREES, WORLD_SIZE = 0x50, 0xD0, 0x130
OWN_LIST = OWN_WORLD + WORLD_SIZE
FRAME_SIZE = OWN_LIST + 0x10
#: what the built exe allocates comes from here
ROOM, ROOM_SIZE = OBJECTS, 0x200000
TAKE_ANY, TAKE_CLOSEST, ANSWER_HALF = 0, 1, 2

CLEAN_SOLVER, RAY_CLASS, SWEEP_CLASS, AXES_CLASS, TREES_CLASS = 384, 512, 528, 544, 576

CODE = f"""
bits 32
org {DATA}
frame equ {FRAME}
%macro entry 1
    times (%1 * 128) - ($ - $$) db 0xCC
    mov dword [{SSE2_FLAG}], 1
    mov dword [0xA7AAF0], take
    mov dword [0xA7AAF4], give
    mov dword [heap], {HEAP}
%endmacro
entry 0
    push frame + {CALLBACK}
    push frame + {PLACE}
    push dword [frame + {ASKED}]
    push frame + {OBJECT}
    push frame + {TO}
    push frame + {FROM}
    call {RAY_AT_ONE}
    add esp, 24
    ret
entry 1
    push frame + {CALLBACK}
    push frame + {TO}
    push frame + {FROM}
    push frame + {MOVING}
    push dword [frame + {WORLD}]
    call world_asked
    push eax
    call {SWEEP}
    jmp own_world_done
entry 2
    push dword [frame + {WORLD}]
    call world_asked
    mov ecx, eax
    push frame + {CALLBACK}
    push frame + {TO} + 0x30
    push frame + {FROM} + 0x30
    call {RAY}
    ret
own_world_done:
    cmp dword [frame + {WORLD}], frame + {OWN_WORLD}
    jne .shared
    push frame + {OWN_WORLD}
    call world_done
    mov dword [frame + {OWN_WORLD + laid.OWN}], 0
    mov dword [frame + {OBJECT + 0xC8}], frame + {PROXY}
.shared:
    ret
times {CLEAN_SOLVER} - ($ - $$) db 0xCC
clean_solver:                           ; in front of the original's closest points: a simplex solver without a past
    push eax
    push ecx
    push edi
    mov edi, [esp + 16]                 ; the detector
    mov edi, [edi + 0x24]
    xor eax, eax
    mov ecx, {shapes.THRESHOLD} / 4
    rep stosd
    pop edi
    pop ecx
    pop eax
    db {", ".join(hex(b) for b in shapes.PROLOGUE)}
    jmp {shapes.CLOSEST_POINTS + len(shapes.PROLOGUE)}
times {RAY_CLASS} - ($ - $$) db 0xCC
ray_class: dd 0, wants_ray, add_ray, {SHARED_METHOD}
sweep_class: dd 0, wants_sweep, add_sweep, 0
axes_class: dd 0, 0, 0, 0, 0, {AXES_RAY_TEST}, 0, 0
trees_class: dd 0, 0, 0, 0, 0, {TREES_RAY_TEST}, 0, 0
%macro asked_about 1                    ; needsCollision(proxy): its object counted, then as the game's own class answers
    mov eax, [esp + 4]
    mov eax, [eax]
    imul edx, [frame + {OFFERED} + 4], 0x01000193
    xor edx, eax
    mov [frame + {OFFERED} + 4], edx
    inc dword [frame + {OFFERED}]
    jmp %1
%endmacro
wants_ray: asked_about {RAY_WANTS}
wants_sweep: asked_about {SWEEP_WANTS}
%macro hands_on 2                       ; addSingleResult(result, in_world_space): where its point and fraction are
    push esi
    push edi
    push ecx
    mov esi, [esp + 16]
    mov edi, hit
    mov eax, [esi]
    mov [edi], eax
    mov eax, [eax + 0xCC]
    mov [edi + 4], eax
    mov [edi + 8], ecx
    movzx eax, byte [esp + 20]
    mov [edi + 12], eax
    or dword [edi + 16], -1
    or dword [edi + 20], -1
    or dword [edi + 24], -1
    mov edx, [esi + 4]
    test edx, edx
    jz %%no_info
    mov eax, [edx]
    mov [edi + 16], eax
    mov eax, [edx + 4]
    mov [edi + 20], eax
    movzx eax, byte [edx + 8]
    mov [edi + 24], eax
%%no_info:
%assign lane 0
%rep 3
    mov eax, [esi + 0x10 + lane]
    mov [edi + 28 + lane], eax
%if %1
    mov eax, [esi + %1 + lane]
    mov [edi + 40 + lane], eax
%endif
%assign lane lane + 4
%endrep
    mov eax, [esi + %2]
    mov [edi + 52], eax
    jmp keep
%endmacro
add_ray: hands_on 0, 0x20
add_sweep: hands_on 0x20, 0x30
keep:
    mov ecx, {HIT_SIZE // 4}
    mov edx, [frame + {HITS} + 4]
.hash:
    imul edx, edx, 0x01000193
    xor edx, [edi + ecx * 4 - 4]
    dec ecx
    jnz .hash
    mov [frame + {HITS} + 4], edx
    mov ecx, [frame + {HITS}]
    inc dword [frame + {HITS}]
    cmp ecx, {LISTED}
    jae .listed
    imul ecx, ecx, {HIT_SIZE}
    lea edx, [frame + {HIT} + ecx]
    mov ecx, {HIT_SIZE // 4}
.copy:
    mov eax, [edi + ecx * 4 - 4]
    mov [edx + ecx * 4 - 4], eax
    dec ecx
    jnz .copy
.listed:
    pop ecx
    mov eax, [edi + 52]
    fld1
    cmp dword [frame + {MODE}], {TAKE_ANY}
    je .done
    mov [ecx + 4], eax                  ; the closest hit so far
    fstp st0
    fld dword [edi + 52]
    cmp dword [frame + {MODE}], {TAKE_CLOSEST}
    je .done
    fmul dword [half]
.done:
    pop edi
    pop esi
    or eax, -1                          ; a call may leave anything in these
    or ecx, eax
    or edx, eax
    xorps xmm0, xmm0
%assign n 1
%rep 7
    movaps xmm %+ n, xmm0
%assign n n + 1
%endrep
    ret 8
half: dd 0.5
hit: times {HIT_SIZE // 4} dd 0
take:                                   ; Bullet's allocator: (bytes, alignment)
    mov eax, [heap]
    mov ecx, [esp + 4]
    add ecx, 15
    and ecx, -16
    add [heap], ecx
give:
    ret
heap: dd 0
{laid.code(ROOM, ROOM_SIZE)}"""


def f32(v):
    return struct.unpack("<f", struct.pack("<f", max(-3.4e38, min(3.4e38, v)) if math.isfinite(v) else v))[0]


def bits(value, by):
    """The float `by` steps from it."""
    return struct.unpack("<f", struct.pack("<I", struct.unpack("<I", struct.pack("<f", value))[0] + by))[0]


def floats4(*vectors):
    return b"".join(struct.pack("<4f", *v, 0.0) for v in vectors)


def transform(place):
    return floats4(*place[0], place[1])


HERE = (shapes.IDENTITY, (0.0, 0.0, 0.0))


def placed(place, v):
    basis, origin = place
    return [sum(row[k] * v[k] for k in range(3)) + o for row, o in zip(basis, origin)]


def times(a, b):
    return tuple(tuple(sum(a[r][k] * b[k][c] for k in range(3)) for c in range(3)) for r in range(3))


def turn(rng, angle):
    x, y, z = shapes.direction(rng)
    c, s = math.cos(angle), math.sin(angle)
    d = 1 - c
    return ((c + x * x * d, x * y * d - z * s, x * z * d + y * s), (y * x * d + z * s, c + y * y * d, y * z * d - x * s),
            (z * x * d - y * s, z * y * d + x * s, c + z * z * d))


def primitive(rng, size):
    """One of the four the game makes; its cylinders are upright."""
    while (shape := shapes.any_shape(rng, size)).kind == shapes.TRIANGLE:
        pass
    if shape.kind == shapes.CYLINDER:
        shape.up, shape.dims = 1, [shape.dims[0], shape.dims[1], shape.dims[0 if rng.random() < 0.8 else 2]]
    if shape.kind != shapes.CYLINDER and rng.random() < 0.1:               # off its own scale, as an object may be
        shape.scaling = [rng.uniform(0.5, 2.0)] * 3
    return shape


# --- the objects, laid into the memory every case reads

class Memory:
    def __init__(self, code=CODE, room=HEAP - DATA):
        with tempfile.TemporaryDirectory(prefix="object-queries-") as folder:
            source, out = Path(folder, "code.asm"), Path(folder, "code.bin")
            source.write_text(code)
            subprocess.run(["nasm", "-w-all", "-f", "bin", "-o", out, source], check=True)
            made = out.read_bytes()
        assert len(made) < room
        self.data, self.end = bytearray(DATA_SIZE), OBJECTS
        self.data[:len(made)] = made

    def put(self, made, size=0):
        at, self.end = self.end, (self.end + max(len(made), size) + 15) & ~15
        assert self.end <= DATA + DATA_SIZE, "more objects than memory"
        self.data[at - DATA:at - DATA + len(made)] = made
        return at

    def bytes(self):
        return bytes(self.data[:self.end - DATA])


@dataclass
class Object:
    """An object's shape in the memory; its leaves' boxes, its size, and the steps its boxes are rounded to."""
    at: int
    boxes: list
    size: float
    step: list


def shaped(rng, count, how):
    """A tree of `count` leaves: a leaf's number, or its two subtrees."""
    def build(lo, hi):
        if hi - lo == 1:
            return lo
        middle = {"balanced": (lo + hi) // 2, "first deep": hi - 1, "second deep": lo + 1}.get(how) or rng.randrange(lo + 1, hi)
        return build(lo, middle), build(middle, hi)
    return build(0, count)


def leaf_boxes(rng, count, size, thin):
    """Boxes, near ones next to each other."""
    middles = sorted([size * rng.uniform(-1, 1) for _ in range(3)] for _ in range(count))
    out = []
    for m in middles:
        half = [size * 10 ** rng.uniform(-2.5, -0.3) for _ in range(3)]
        if rng.random() < thin:
            half[rng.randrange(3)] = 0.0
        place = (lambda v: float(round(v))) if rng.random() < 0.4 else f32  # planes that two boxes share
        out.append(([place(a - h) for a, h in zip(m, half)], [place(a + h) for a, h in zip(m, half)]))
    return out


def box_of(points):
    return [f32(min(p[k] for p in points)) for k in range(3)], [f32(max(p[k] for p in points)) for k in range(3)]


def merged(a, b):
    return [min(x, y) for x, y in zip(a[0], b[0])], [max(x, y) for x, y in zip(a[1], b[1])]


def mesh(rng, memory, triangles, given, size, how, margin, scaling=(1.0, 1.0, 1.0)):
    """A btBvhTriangleMeshShape: its triangles, one part of them (create_btBvhTriangleMeshShape 0x7A6E0), and a tree with
    the boxes `given`, rounded outwards to its steps as btQuantizedBvh does."""
    corners = [c for triangle in triangles for c in triangle]
    vertices = memory.put(b"".join(struct.pack("<3f", *(v / s for v, s in zip(c, scaling))) for c in corners))
    indices = memory.put(struct.pack(f"<{len(corners)}I", *range(len(corners))))
    part = memory.put(struct.pack("<8I", len(triangles), indices, 12, len(corners), vertices, 12, 2, 0))
    source = memory.put(struct.pack("<4I", TRIANGLE_SOURCE_VTABLE, 0, 0, 0) + floats4(scaling)
                        + struct.pack("<5I", 0, 1, 1, part, 1), 0x40)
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
            box, number = quantized[tree], tree
        else:
            box = merged(lay(tree[0]), lay(tree[1]))
            number = at - len(nodes)
        nodes[at] = struct.pack("<6Hi", *box[0], *box[1], number)
        return box
    lay(shaped(rng, len(given), how))
    tree = bytearray(b"\xAB" * 0xA0)
    tree[0x10:0x40] = floats4(low, high, scale)
    struct.pack_into("<II", tree, 0x44, len(nodes), 1)
    struct.pack_into("<I", tree, 0x94, memory.put(b"".join(nodes)))
    shape = bytearray(0x60)
    struct.pack_into("<IIIf", shape, 0, 0x9E4A84, MESH, 0, margin)
    struct.pack_into("<I", shape, 0x30, source)
    struct.pack_into("<I", shape, 0x40, memory.put(bytes(tree)))
    side = lambda q, k: f32(low[k] + f32(q * f32(1.0 / scale[k])))         # where the walk puts the boxes' sides
    boxes = [([side(b[0][k], k) for k in range(3)], [side(b[1][k], k) for k in range(3)]) for b in quantized]
    return Object(memory.put(bytes(shape)), boxes, size, [1.0 / s for s in scale])


def big_mesh(rng, memory, count, how, size=None):
    """Triangles far larger than their leaves' boxes, so that one offered is one hit, or as large as those."""
    size = size or 10 ** rng.uniform(0, 2.5)
    boxes, wide = leaf_boxes(rng, count, size, 0.3), rng.random() < 0.7
    triangles = []
    for low, high in boxes:
        if triangles and rng.random() < 0.15:                              # one there twice: two hits at one fraction
            triangles.append(triangles[-1])
        elif wide:
            middle = [(a + b) / 2 for a, b in zip(low, high)]
            one, other = shapes.direction(rng), shapes.direction(rng)
            triangles.append([[m + 40 * size * (a * p + b * q) for m, p, q in zip(middle, one, other)]
                              for a, b in ((2, -1), (-1, 2), (-1, -1))])
        else:
            triangles.append([[rng.uniform(a, b) for a, b in zip(low, high)] for _ in range(3)])
    return mesh(rng, memory, triangles, boxes, size, how, rng.choice((0.0, 0.0, 0.04)),
                rng.choice(((1.0, 1.0, 1.0), (1.0, 1.0, 1.0), (2.0, 0.5, 1.25))))


def linked(memory, tree, boxes, held):
    """The root of a btDbvt of `tree`: its leaves' boxes, and what each leaf holds."""
    def link(tree, parent):
        at = memory.put(b"", 0x30)
        if isinstance(tree, int):
            box, two = boxes[tree], (held[tree], 0)
        else:
            (first, one), (second, other) = link(tree[0], at), link(tree[1], at)
            box, two = merged(one, other), (first, second)
        memory.data[at - DATA:at - DATA + 0x2C] = floats4(*box) + struct.pack("<3I", parent, *two)
        return at, box
    return link(tree, 0)[0] if boxes else 0


def compound(memory, tree, children, boxes, size):
    """A btCompoundShape: its children (a place, a shape's address and its type each) and the tree of their boxes."""
    held = b"".join(transform(place) + struct.pack("<4I", at, kind, 0, 0) for place, at, kind in children)
    root = memory.put(struct.pack("<I", linked(memory, tree, boxes, range(len(boxes)))), 0x28)
    shape = struct.pack("<8I", 0x9E405C, COMPOUND, 0, 0, len(children), len(children), memory.put(held) if held else 0, 1)
    shape += bytes(0x20) + struct.pack("<2I", root, 1) + bytes(0x18)
    return Object(memory.put(shape), boxes, size, [size * 1e-6] * 3)


def big_compound(rng, memory, count, how, size=None):
    whole, size = size is None, size or 10 ** rng.uniform(-1, 1.5)
    boxes, children = leaf_boxes(rng, count, size, 0.1), []
    for n, (low, high) in enumerate(boxes):
        reach = math.dist(low, high) * rng.choice((0.4, 1.0, 1.0)) + 0.01
        pick = rng.random()
        if pick < (0.5 if n == count - 1 else 0.1):
            at, kind = big_mesh(rng, memory, rng.randint(1, 6), "random", reach).at, MESH
        elif whole and pick > 0.95:
            at, kind = big_compound(rng, memory, rng.randint(1, 4), "random", reach).at, COMPOUND
        else:
            shape = primitive(rng, reach)
            at, kind = memory.put(shape.bytes(0)), shape.kind
        children.append(((shapes.basis(rng), [(a + b) / 2 for a, b in zip(low, high)]), at, kind))
    return compound(memory, shaped(rng, count, how), children, boxes, size)


def world_of(at, moved, settled, listed=0):
    """A btCollisionWorld at `at`: its btAxisSweep3 and that one's btDbvtBroadphase, by the roots of its two trees.
    Where its objects are listed (laid_world_026g.py) is `listed`."""
    made = bytearray(b"\xAB" * WORLD_SIZE)
    struct.pack_into("<2I", made, laid.OWN, 0, listed)
    struct.pack_into("<I", made, 0x4C, at + AXES)
    struct.pack_into("<I", made, AXES, DATA + AXES_CLASS)
    struct.pack_into("<I", made, AXES + 0x74, at + TREES)
    struct.pack_into("<2I", made, TREES, DATA + TREES_CLASS, moved)
    struct.pack_into("<I", made, TREES + 0x2C, settled)
    return bytes(made)


def object_of(place, proxy, shape, user=0xABABABAB, leaf=0):
    """A btCollisionObject; `user` is what it stands for in the game, `leaf` its leaf in a laid world."""
    return (struct.pack("<4I", 0, leaf, 0, 0) + transform(place) + b"\xAB" * 0x78 + struct.pack("<4I", proxy, shape, 0xABABABAB, shape)
            + b"\xAB" * 0x20 + struct.pack("<2I", user, 0xABABABAB))


def world(rng, memory, trees, boxes, size):
    """A world of objects near their boxes, in two trees of so many each."""
    proxies = []
    for low, high in boxes:
        reach = math.dist(low, high) * rng.choice((0.4, 1.0, 1.0)) + 0.01
        pick = rng.random()
        if pick < 0.6:
            shape = memory.put(primitive(rng, reach).bytes(0))
        else:
            shape = (big_mesh if pick < 0.85 else big_compound)(rng, memory, rng.randint(1, 5), "random", reach).at
        place = (rng.choice((shapes.IDENTITY, shapes.basis(rng))), [(a + b) / 2 for a, b in zip(low, high)])
        proxy = memory.put(b"", 0x10)
        made = object_of(place, proxy, shape)
        group, mask = rng.choice((1, 1, 2, 4)), rng.choice((0xFFFF, 0xFFFF, 1))
        memory.data[proxy - DATA:proxy - DATA + 8] = struct.pack("<I2H", memory.put(made), group, mask)
        proxies.append(proxy)
    roots, at = [], 0
    for count, how in trees:
        part = slice(at, at + count)
        roots.append((shaped(rng, count, how) if count else None, boxes[part], proxies[part]))
        at += count
    return Object(laid_world(memory, *roots), boxes, size, [size * 1e-6] * 3)


def laid_world(memory, *trees, joins_later=None):
    """A world of the objects whose proxies hang in two trees: (its shape, the leaves' boxes, their proxies). The program
    itself puts the one of the proxy `joins_later` into the built exe's."""
    roots, listed = [linked(memory, *tree) for tree in trees], []
    word = lambda at: struct.unpack_from("<I", memory.data, at - DATA)[0]
    def hang(leaf):
        first, second = word(leaf + 0x24), word(leaf + 0x28)
        if second:                                                         # a query of the original meets the second first
            return hang(second) + hang(first)
        if first == joins_later:
            return []
        made = word(first)
        struct.pack_into("<I", memory.data, made + laid.LEAF - DATA, leaf)
        return [made]
    for root in roots:
        listed += hang(root) if root else []
    at = memory.put(b"", WORLD_SIZE)
    memory.data[at - DATA:at - DATA + WORLD_SIZE] = world_of(
        at, *roots, memory.put(struct.pack(f"<{1 + len(listed)}I", len(listed), *listed)))
    return at


def big_world(rng, memory, count, how):
    size, moved = 10 ** rng.uniform(0, 2.5), rng.choice((0, count, rng.randint(0, count)))
    boxes = [laid.box(*box) for box in leaf_boxes(rng, count, size, 0.1)]
    return world(rng, memory, ((moved, how), (count - moved, how)), boxes, size)


def many(rng, memory, make):
    """The big objects a group of cases shares."""
    made = []
    for n in range(40):
        count = (1, 2, 3)[n] if n < 3 else int(10 ** rng.uniform(0.6, 2.4 if n < 8 else 1.7))
        how = rng.choice(("balanced", "random"))
        if n in (8, 9):
            count, how = 200, ("first deep", "second deep")[n % 2]
        made.append(make(rng, memory, count, how))
    if make is not big_mesh:                                               # one without a leaf: a tree without a root
        none = compound(memory, None, [], [], 1.0) if make is big_compound else world(rng, memory, ((0, how),) * 2, [], 1.0)
        made.append(replace(made[0], at=none.at))
    return made


# --- the queries

@dataclass
class Case:
    what: str
    start: tuple
    end: tuple
    place: tuple
    #: the shape asked: where it is in the memory; 0 for a world's
    asked: int
    #: the shape that moves; None for a ray
    moving: object
    flags: int = 0
    #: what a hit on a child is reported as; -1 for its own number
    number: int = -1
    #: what the callback is and asks for: a group and a mask
    kinds: tuple = (1, 0xFFFF)
    #: the world asked: where it is in the memory; 0 for one of the shape asked alone
    world: int = 0

    def frame(self, mode, closest):
        kind = DATA + (RAY_CLASS if self.moving is None else SWEEP_CLASS)
        made = (struct.pack("<4I", 0, 0x811C9DC5, mode, 0) + bytes(CALLBACK - HIT)
                + struct.pack("<If4HIi", kind, closest, *self.kinds, *self.kinds, self.flags, self.number)
                + bytes(FROM - CALLBACK - 24) + transform(self.start) + transform(self.end) + transform(self.place)
                + object_of(self.place, FRAME + PROXY, self.asked, leaf=FRAME + LEAF)
                + (self.moving.bytes(0) if self.moving else bytes(0x90))
                + struct.pack("<4I", self.asked, self.world or FRAME + OWN_WORLD, 0, 0x811C9DC5)
                + struct.pack("<I2H2I", FRAME + OBJECT, 1, 0xFFFF, 0, 0)
                + floats4([-1e30] * 3, [1e30] * 3) + struct.pack("<4I", 0, FRAME + PROXY, 0, 0)
                + world_of(FRAME + OWN_WORLD, 0, FRAME + LEAF, FRAME + OWN_LIST) + struct.pack("<4I", 1, FRAME + OBJECT, 0, 0))
        assert len(made) == FRAME_SIZE
        return made


def callback_of(rng, case):
    if case.moving is None:
        case.flags = rng.choice((0, 0, 1, 2, 3, 4))
        case.number = rng.choice((-1, -1, 5))
    case.kinds = rng.choice((1, 1, 2)) if case.world else 1, rng.choice((0xFFFF, 0xFFFF, 5))
    return case


def end_basis(rng, first):
    """How the moving shape stands at the end: as at the start, a little or up to half a turn on."""
    pick = rng.random()
    return first if pick < 0.4 else times(turn(rng, 10 ** rng.uniform(-7, -2) if pick < 0.55 else
                                               rng.uniform(0, 3.1) if pick < 0.95 else math.pi), first)


def ray_at_primitive(rng, memory, _):
    size = 10 ** rng.uniform(-1, 0.7)
    shape, middle = primitive(rng, size), [rng.choice((0.0, rng.uniform(-300, 300))) for _ in range(3)]
    reach, way, pick = shape.reach(), shapes.direction(rng), rng.random()
    length = reach * 10 ** rng.uniform(-0.3, 2.0)
    if pick < 0.15:                                                        # from inside its box
        start = [m + reach * rng.uniform(-0.6, 0.6) for m in middle]
        end = [s + w * length for s, w in zip(start, way)]
    elif pick < 0.75:                                                      # at it, or by it
        aim, back, on = [m + reach * rng.uniform(-0.9, 0.9) for m in middle], rng.uniform(0.0, 1.0), rng.uniform(0.0, 1.2)
        start, end = ([a + w * length * by for a, w in zip(aim, way)] for by in (-back, on))
    elif pick < 0.93:                                                      # along an axis, on its surface or its middle
        axis, off = rng.randrange(3), rng.choice((0.0, 0.0, reach, shape.dims[0] + shape.margin))
        start, end = list(middle), list(middle)
        start[axis], end[axis] = start[axis] - length, end[axis] + length
        start[(axis + 1) % 3] += off
        end[(axis + 1) % 3] += off
    else:                                                                  # no length
        start = end = [m + reach * rng.uniform(-1, 1) for m in middle]
    turned = shapes.basis(rng) if rng.random() < 0.2 else shapes.IDENTITY  # its normals are turned by the start's basis
    return Case(shapes.NAMES[shape.kind], (turned, start), (turned, end), (shapes.basis(rng), middle),
                memory.put(shape.bytes(0)), None)


def one_triangle(rng, memory, corners, margin):
    return mesh(rng, memory, [corners], [box_of(corners)], 1.0, "balanced", margin).at


def ray_at_triangle(rng, memory, _):
    centre = [rng.choice((0.0, rng.uniform(-300, 300))) for _ in range(3)]
    size = 10 ** rng.uniform(-1.5, 1.5)
    corners = [[c + size * rng.uniform(-1, 1) for c in centre] for _ in range(3)]
    if rng.random() < 0.4:                                                 # a level floor
        for c in corners:
            c[1] = centre[1]
    pick, u, v = rng.random(), *sorted((rng.random(), rng.random()))
    what = "at a triangle"
    if pick < 0.15:
        what, v = "at its edge", u
    elif pick < 0.25:
        what, (u, v) = "at its corner", rng.choice(((0.0, 0.0), (0.0, 1.0), (1.0, 1.0)))
    elif pick < 0.4:
        what, u, v = "past it", rng.uniform(-0.5, 1.5), rng.uniform(-0.5, 1.5)
    aim = [corners[0][i] * u + corners[1][i] * (v - u) + corners[2][i] * (1 - v) for i in range(3)]
    way = shapes.direction(rng)
    if rng.random() < 0.3:                                                 # straight down
        way = [0.0, -1.0, 0.0]
    elif rng.random() < 0.05:                                              # in its plane
        way = [corners[1][i] - corners[0][i] for i in range(3)]
    before, after = 10 ** rng.uniform(-2, 2), rng.choice((0.0, 10 ** rng.uniform(-2, 2), -0.001))
    place = HERE if rng.random() < 0.5 else (shapes.basis(rng), [rng.uniform(-50, 50) for _ in range(3)])
    start, end = (placed(place, [a + w * k for a, w in zip(aim, way)]) for k in (-before, after))
    return Case(what, (shapes.IDENTITY, start), (shapes.IDENTITY, end), place, one_triangle(rng, memory, corners, 0.04), None)


def character_at_triangle(rng, memory, _):
    """A controller's sweep at a triangle: a random way, or one at it."""
    case = shapes.controller(rng)
    way = [rng.gauss(0, 1) * rng.choice((0.0, 0.3, 1.0, 3.0)) for _ in range(3)]
    if rng.random() < 0.6:
        middle = [sum(c[i] for c in case.b.corners) / 3 for i in range(3)]
        way = [(m - o) * rng.uniform(0.5, 2.5) for m, o in zip(middle, case.ta[1])]
    if case.a.kind == shapes.CYLINDER:
        case.a.up = 1
    return Case("a character", case.ta, (case.ta[0], [o + w for o, w in zip(case.ta[1], way)]), HERE,
                one_triangle(rng, memory, case.b.corners, case.b.margin), case.a)


def between(rng, what, moving, reach, asked):
    """`moving` on a way at, past or away from what stands at a place of its own."""
    way, place = shapes.direction(rng), [rng.choice((0.0, rng.uniform(-200, 200))) for _ in range(3)]
    off, far = reach * rng.uniform(0.3, 2.0), rng.choice((0.0, 1.0, 1.0, 1.0, -1.0)) * rng.uniform(0.5, 2.5)
    aside = [reach * rng.uniform(-0.4, 0.4) if far else 0.0 for _ in range(3)]
    start = [p + w * off for p, w in zip(place, way)]
    end = [s - w * off * far + m for s, w, m in zip(start, way, aside)]
    first = shapes.basis(rng)
    return Case(what, (first, start), (end_basis(rng, first), end), (shapes.basis(rng), place), asked, moving)


def shape_at_primitive(rng, memory, _):
    size = 10 ** rng.uniform(-1, 0.7)
    a, b = primitive(rng, size), primitive(rng, size * rng.uniform(0.3, 3))
    return between(rng, shapes.NAMES[b.kind], a, a.reach() + b.reach(), memory.put(b.bytes(0)))


def shape_at_triangle(rng, memory, _):
    if rng.random() < 0.6:
        return character_at_triangle(rng, memory, None)
    size = 10 ** rng.uniform(-1, 0.7)
    a, wide = primitive(rng, size), size * rng.uniform(0.3, 3)
    corners = [[wide * rng.uniform(-1, 1) for _ in range(3)] for _ in range(3)]
    return between(rng, "any shape", a, a.reach() + wide, one_triangle(rng, memory, corners, rng.choice((0.0, 0.04))))


def over_an_edge(rng, low, high):
    """A ray that meets a box in one point of an edge: as steep along two axes, so that it reaches the one's near side
    at the very number at which it leaves the other's far side. None where the numbers do not allow it."""
    a, b, _ = rng.sample(range(3), 3)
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


def way_through(rng, big):
    """(what it is, from, to) in the object's frame."""
    low, high = rng.choice(big.boxes)
    aim, way = [rng.uniform(a, b) for a, b in zip(low, high)], [rng.gauss(0, 1) for _ in range(3)]
    length, pick = big.size * 10 ** rng.uniform(-2, 1), rng.random()
    if pick < 0.25 and (edge := over_an_edge(rng, low, high)):
        return "over an edge", *edge
    if pick < 0.4:
        return "at a leaf", *([a + w * length * by for a, w in zip(aim, way)] for by in (-1, 1))
    if pick < 0.8:                                                         # along an axis, on the planes of boxes' sides
        axis, planes, far = rng.randrange(3), rng.choice((low, high)), rng.choice(rng.choice(big.boxes))
        start = [rng.choice((p, p, a)) for p, a in zip(planes, aim)]
        end = list(start)
        start[axis], end[axis] = rng.choice(((planes[axis], far[axis]), (far[axis], planes[axis]),
                                             (aim[axis] - length, planes[axis]), (planes[axis], aim[axis] + length)))
        if rng.random() < 0.6:
            return "on a box's side", start, end
        beside = [s * rng.uniform(-4, 4) for s in big.step]                # a few of a mesh's steps beside it
        return "beside a box's side", *([v + b for v, b in zip(point, beside)] for point in (start, end))
    if pick < 0.86:
        return "of no length", aim, list(aim)
    if pick < 0.94:
        what = "ends in a leaf"
        if rng.random() < 0.7:                                             # where the last bit of its length counts
            what, k = "ends on a box's side", rng.randrange(3)
            aim[k] = rng.choice((low[k], high[k]))
        return what, [a - w * length for a, w in zip(aim, way)], aim
    start = [big.size * rng.choice((-3, 3)) for _ in range(3)]
    return "past the tree", start, [s + big.size * rng.uniform(-1, 1) for s in start]


def at_big(rng, big, moving):
    what, start, end = way_through(rng, big)
    first = last = shapes.IDENTITY
    place = HERE if rng.random() < 0.6 else (shapes.basis(rng), [rng.uniform(-50, 50) for _ in range(3)])
    if moving and place is not HERE:
        first = shapes.basis(rng)
        last = end_basis(rng, first)
    return Case(what, (first, placed(place, start)), (last, placed(place, end)), place, big.at, moving)


def ray_at_big(rng, _, objects):
    return at_big(rng, rng.choice(objects), None)


def shape_at_big(rng, _, objects):
    """A box whose own box is itself, now and then of whole metres, so that boxes touch; or any primitive."""
    big = rng.choice(objects)
    if rng.random() < 0.6:
        half = rng.choice(([float(rng.randrange(3))] * 3, [big.size * 10 ** rng.uniform(-3, -0.5) for _ in range(3)]))
        return at_big(rng, big, shapes.Shape(shapes.BOX, half, 0.0))
    return at_big(rng, big, primitive(rng, big.size * 10 ** rng.uniform(-2, -0.3)))


def through_world(rng, big, moving):
    what, start, end = way_through(rng, big)
    first = shapes.basis(rng) if moving and rng.random() < 0.4 else shapes.IDENTITY
    last = end_basis(rng, first) if moving else first
    return Case(what, (first, start), (last, end), HERE, 0, moving, world=big.at)


def ray_through_world(rng, _, worlds):
    return through_world(rng, rng.choice(worlds), None)


def shape_through_world(rng, _, worlds):
    big = rng.choice(worlds)
    if rng.random() < 0.5:                                                 # its box is itself, and touches the others'
        return through_world(rng, big, shapes.Shape(shapes.BOX, [float(rng.randrange(3))] * 3, 0.0))
    return through_world(rng, big, primitive(rng, big.size * 10 ** rng.uniform(-2, -0.3)))


def broken(rng, case):
    odd = lambda v: rng.choice((math.nan, math.inf, -math.inf, 1e19, -1e30, 3e38)) if rng.random() < 0.3 else v
    which = rng.choice(("start", "end", "place"))
    basis, origin = getattr(case, which)
    return replace(case, **{which: (basis, [odd(v) for v in origin]), "what": "broken numbers"})


# --- the runs

#: the original's comparisons, each turned from "past" into "past or at", and the steps a mesh's query is rounded to,
#: moved: where, its bytes, the bytes then
MESH_WALK = (
    ("enters past the y slab's end", 0xC36CE, "77", "73"), ("the y slab past the end", 0xC36D3, "77", "73"),
    ("enters past the z slab's end", 0xC371D, "77", "73"), ("the z slab past the end", 0xC3722, "77", "73"),
    ("enters before the ray's end", 0xC373D, "76", "72"), ("leaves after its start", 0xC3742, "76", "72"),
    ("the query's lowest step, two more", 0xC336F, "6623c1", "83c002"),
    ("the query's highest step, one less", 0xC344C, "f30f58cf", "90909090"))
WORLD_WALK = (
    ("enters past the y slab's end", 0xB5E03, "0f87", "0f83"), ("the y slab past the end", 0xB5E0C, "0f87", "0f83"),
    ("enters past the z slab's end", 0xB5E58, "0f87", "0f83"), ("the z slab past the end", 0xB5E61, "0f87", "0f83"),
    ("enters before the ray's end", 0xB5E7F, "0f86", "0f82"), ("leaves after its start", 0xB5E88, "0f86", "0f82"))
GROUPS = {
    # name: (the case's maker, the big objects' maker, what is turned, the share of the cases)
    "rays at a primitive": (ray_at_primitive, None, (), 0.6),
    "rays at a mesh of one triangle": (ray_at_triangle, None, (), 0.6),
    "rays at a mesh": (ray_at_big, big_mesh, MESH_WALK, 1.0),
    "rays at a compound": (ray_at_big, big_compound, (
        ("enters past the y slab's end", 0xA5735, "0f87", "0f83"), ("the y slab past the end", 0xA573E, "0f87", "0f83"),
        ("enters past the z slab's end", 0xA578C, "0f87", "0f83"), ("the z slab past the end", 0xA5795, "0f87", "0f83"),
        ("enters before the ray's end", 0xA57B4, "0f86", "0f82"), ("leaves after its start", 0xA57C1, "0f86", "0f82"),
        ("a child's rays have flags", 0xA1457, "894c2430", "89442430"),
        ("a compound in it names its own children", 0xA144F, "89442434", "894c2434"),
        ("a child's triangle is named as the child", 0xA1083, "7507", "9090")), 1.0),
    "sweeps at a primitive": (shape_at_primitive, None, (), 0.6),
    "sweeps at a mesh of one triangle": (shape_at_triangle, None, (), 0.8),
    "sweeps at a mesh": (shape_at_big, big_mesh, (
        ("a hit as near as the closest", 0xA2A6F, "72", "76"),), 0.6),
    "sweeps at a compound": (shape_at_big, big_compound, (
        ("the node ends before the box", 0xA596A, "0fc2c101", "0fc2c102"),
        ("the node starts after the box", 0xA5973, "0fc2ca01", "0fc2ca02"),
        ("a child's triangle is named as the child", 0xA2C03, "7507", "9090")), 0.6),
    "rays through a world": (ray_through_world, big_world, WORLD_WALK + (
        ("asks on after a hit at the start", 0xA3329, "7a06", "eb06"),
        ("its length summed from y and z", 0xA31EB, "f30f58d9f30f59c251f30f58d8", "f30f59c2f30f58d851f30f58d9")), 1.0),
    "sweeps through a world": (shape_through_world, big_world, WORLD_WALK + (
        ("asks on after a hit at the start", 0xA3679, "7a06", "eb06"),
        ("its length summed from x and y", 0xA353F, "0f28c2f30f59c2f30f58d80f28c1f30f59c1",
         "0f28c1f30f59c1f30f58d80f28c2f30f59c2"),
        ("a turn makes its box smaller", 0x8E789, "f30f58c8", "f30f5cc8")), 0.8),
}


def turned(exe, va, was, now):
    exe, at = bytearray(exe), patch.file_offset(va)
    was, now = bytes.fromhex(was), bytes.fromhex(now)
    assert exe[at:at + len(was)] == was, (hex(va), exe[at:at + len(was)].hex())
    exe[at:at + len(was)] = now
    return bytes(exe)


def seen(case, frame):
    """What is compared of a frame; of broken numbers not the hits' hash, which tells not-a-numbers apart."""
    return shapes.numbers(frame[:4] + bytes(4) + frame[8:]) if case.what == "broken numbers" else frame


def check(name, seed, cases, original, built):
    """One group: its lines, and whether all is well."""
    make, make_big, turns, share = GROUPS[name]
    rng, memory, runner, lines, fine = random.Random(f"{seed} {name}"), Memory(), native.Runner(), [], True
    assert memory.put(b"", ROOM_SIZE) == ROOM
    big = many(rng, memory, make_big) if make_big else None
    asked = [callback_of(rng, make(rng, memory, big)) for _ in range(int(cases * share))]
    asked += [broken(rng, callback_of(rng, make(rng, memory, big))) for _ in range(cases // 40)]
    entry = DATA + 128 * (1 if asked[0].moving else 2 if asked[0].world else 0)
    clean = turned(original, shapes.CLOSEST_POINTS, shapes.PROLOGUE.hex()[:10],
                   (b"\xE9" + struct.pack("<I", DATA + CLEAN_SOLVER - shapes.CLOSEST_POINTS - 5 & 0xFFFFFFFF)).hex())
    held = memory.bytes()
    job = lambda frames: native.Job(entry, (), DATA, held, FRAME, frames)

    def differ(what, one, expected):
        nonlocal fine
        got = runner.run(built, one)
        failed = [n for n, (case, (a, left_a), (b, left_b)) in enumerate(zip(asked, expected, got))
                  if seen(case, a) != seen(case, b) or not native.keeps(left_a, 0) or not native.keeps(left_b, 0)]
        for kind, count in Counter(asked[n].what for n in failed).most_common(8):
            lines.append(f"  FAIL {name}, {what}: {count} of '{kind}' differ")
        for n in failed[:3]:
            a, b = expected[n][0], got[n][0]
            words = [(hex(i), struct.unpack_from("<f", a, i)[0], struct.unpack_from("<f", b, i)[0])
                     for i in range(0, len(a), 4) if a[i:i + 4] != b[i:i + 4]]
            lines.append(f"    {n} {asked[n]}: hits {struct.unpack_from('<I', a)[0]}, built {struct.unpack_from('<I', b)[0]}; "
                         f"(offset, original, built) {words[:8]}; registers {[hex(v) for v in got[n][1]]}")
        fine &= not failed

    free = job([case.frame(TAKE_ANY, 1.0) for case in asked])
    first = runner.run(clean, free)
    hits = Counter((case.what, "hit" if frame[:4] != bytes(4) else "none") for case, (frame, _) in zip(asked, first))
    most = max(struct.unpack_from("<I", frame)[0] for frame, _ in first)
    lines.append(f"{len(asked)} {name}: {dict(sorted(hits.items()))}, at most {most} hits")
    differ("every hit taken", free, first)
    left = Counter(case.what for case, (a, _), (b, _) in zip(asked, first, runner.run(original, free)) if a[:8] != b[:8])
    if left:
        lines.append(f"  the original's answer holds a point of the call before: {dict(left)}")
    fine &= set(left) <= {"broken numbers"}
    frames = []
    for case, (frame, _) in zip(asked, first):
        fraction = struct.unpack_from("<f", frame, HIT + 52)[0]
        near = bits(fraction, rng.choice((0, 1, -1))) if frame[:4] != bytes(4) and fraction > 0 and rng.random() < 0.6 else \
            rng.choice((1.0, 1.0, rng.random(), 0.0))
        frames.append(case.frame(rng.choice((TAKE_CLOSEST, TAKE_CLOSEST, ANSWER_HALF)), near))
    bound = job(frames)
    closest = runner.run(clean, bound)
    differ("the closest taken", bound, closest)

    # the check itself: a start one bit off, and each comparison turned
    some = [n for n in range(0, len(asked), 10) if first[n][0][:4] != bytes(4) and asked[n].what != "broken numbers"]
    moved = []
    for n in some:
        frame = bytearray(free.frames[n])
        for at in (FROM + 0x30, FROM + 0x34, FROM + 0x38):
            struct.pack_into("<I", frame, at, struct.unpack_from("<I", frame, at)[0] + 1)
        moved.append(bytes(frame))
    blind = runner.run(built, job(moved))
    told = sum(first[n][0][:CALLBACK] != b[0][:CALLBACK] for n, b in zip(some, blind))
    lines.append(f"  a start one bit off is told from the original in {told} of {len(some)} hits")
    fine &= told > len(some) // 4
    part = len(asked) // 3
    for what, va, was, now in turns:
        other = turned(clean, va, was, now)
        told = sum(a[0] != b[0] for one, expected in ((free, first), (bound, closest))
                   for a, b in zip(expected[:part], runner.run(other, replace(one, frames=one.frames[:part]))))
        lines.append(f"  {'told' if told else 'FAIL: NOT told'} from the original in {told} cases: {what}, turned (0x{va:X})")
        fine &= told > 0
    return lines, fine


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    parser.add_argument("--cases", type=int, default=8_000)
    parser.add_argument("--seed", type=int, default=471)
    args = parser.parse_args()
    original = args.original.read_bytes()
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section, late_join = (Path(p).read_bytes() for p in (patch.default_bin("section"), patch.late_join_bin()))
        built = bytes(patch.build(original, "section", section, None, late_join)[0])
    for va in (SWEEP, RAY, RAY_AT_ONE):
        at = patch.file_offset(va)
        assert original[at:at + 6] == PROLOGUE and (built == original or built[at] == 0xE9), (hex(va), built[at:at + 6].hex())
    with ProcessPoolExecutor(4) as pool:
        done = list(pool.map(check, GROUPS, *([v] * len(GROUPS) for v in (args.seed, args.cases, original, built))))
    for lines, _ in done:
        print("\n".join(lines))
    if not all(fine for _, fine in done):
        sys.exit(1)
    print("ok: the built exe's rays and sweeps are the original's, bit for bit")


if __name__ == "__main__":
    main()
