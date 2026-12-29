#!/usr/bin/env python3
"""Patch 475 (the Rust world_questions over crates/physics): what the match asks its physics world, of the original exe
and of the built one, on this machine's CPU (native_run_026g.py):

    python check_world_questions_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

Each case is a world the game's own functions make: a ground, walls and boxes, objects of many parts, controllers'
capsules, and players' hit models (new_animated_rigid_body 0x714F0 over a compound of up to 19 targets and the ball about
them), which a delegate poses when they are first asked for, as recompute_damage_collision_bones does. Then it is asked:

- ray_test 0x75E20, a ray's first hit: the same to the last bit, and the same models posed;
- ray_query 0x77560, all it goes through: the same hits, the nearest first (the original leaves 1 in each one's fraction,
  the built exe writes the hit's own);
- get_all_objects_in_radius 0x760C0: the same objects, but for those the ball only just touches; the built exe names the
  nearest first;
- recover_from_penetrations 0x763D0: the same answer and the same way out, but for a share of cases
  (docs/PLAN-RUST-ENGINE.md, Differences: the built exe looks around anew after every push);
- ghost_object_contact_test 0x357C20, whether two objects are in each other: the same, but for those that only just are.

Then the check is checked: the original with one of its own steps left out (GROUPS) must be told from the original."""
import argparse
import math
import random
import struct
import sys
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from dataclasses import dataclass
from pathlib import Path

import check_closest_points_026g as shapes
import check_object_queries_026g as queries
import check_physics_tick_026g as tick
import check_walk_step_026g as walk
import laid_world_026g as laid
import native_run_026g as native
import patch_026g as patch
from check_object_queries_026g import DATA

RAY, THROUGH, REACH, RECOVER, SENSOR = 0x75E20, 0x77560, 0x760C0, 0x763D0, 0x357C20
MAKE_MODEL, COMPOUND, ADD_CHILD, MOVE_CHILD = 0x714F0, 0x8A230, 0x8A3E0, 0x8A620

NONE, PLAIN, PARTS, MODEL = range(4)
OBJECTS, OBJECT_SIZE = 26, 0x60
RAYS, THROUGHS, REACHES, PUSHES, SENSORS = 40, 12, 10, 16, 24
RAY_SIZE, REACH_SIZE, PUSH_SIZE, SENSOR_SIZE = 0x30, 0x20, 0x50, 8
HIT = 0x28
LISTED = 24
RAY_LEFT, THROUGH_LEFT, REACH_LEFT, PUSH_LEFT, SENSOR_LEFT = 0x2C, 4 + LISTED * HIT, 4 + 4 * OBJECTS, 0x44, 4
#: a part of a compound: its shape, its place at first, its place once posed
PART_SIZE = 0x90
OWN_MODELS = 0x10000000


def offsets(*sizes):
    at, out = 0, []
    for size in sizes:
        out.append(at)
        at += size
    return *out, at


ASKED_OBJECTS, ASKED_RAYS, ASKED_THROUGHS, ASKED_REACHES, ASKED_PUSHES, ASKED_SENSORS, MADE, LEFT_RAYS, LEFT_THROUGHS, \
    LEFT_REACHES, LEFT_PUSHES, LEFT_SENSORS, FRAME_SIZE = offsets(
        OBJECTS * OBJECT_SIZE, RAYS * RAY_SIZE, THROUGHS * RAY_SIZE, REACHES * REACH_SIZE, PUSHES * PUSH_SIZE,
        SENSORS * SENSOR_SIZE, 4 * OBJECTS, RAYS * RAY_LEFT, THROUGHS * THROUGH_LEFT, REACHES * REACH_LEFT,
        PUSHES * PUSH_LEFT, SENSORS * SENSOR_LEFT)


def each(name, count, asked, asked_size, left, left_size, body):
    """Asks `count` questions of a kind: ebp at the question, edi at where its answer goes."""
    return f"""
    mov dword [which], 0
.{name}:
    imul ebp, [which], {asked_size}
    add ebp, frame + {asked}
    imul edi, [which], {left_size}
    add edi, frame + {left}
{body}
    inc dword [which]
    cmp dword [which], {count}
    jb .{name}
"""


def code(frame, heap):
    """The program of a case: makes its world, asks it, keeps the answers."""
    ray = f"""
    lea esi, [ebp + 0x20]
    push dword [esi + 8]
    push dword [esi + 4]
    movzx eax, word [esi + 2]
    push eax
    movzx eax, word [esi]
    push eax
    push dword [ebp + 0x18]
    lea eax, [ebp + 0xC]
    push eax
    push ebp
    push edi
    mov ecx, [world]
    call {RAY}
    sub eax, edi                        ; it answers with where its answer is
    mov [edi + {HIT}], eax
"""
    through = f"""
    mov dword [list], 0
    mov dword [list + 4], 0
    mov dword [list + 8], allocator
    mov dword [list + 12], 0
    movzx eax, word [ebp + 0x22]
    push eax
    movzx eax, word [ebp + 0x20]
    push eax
    push list
    push dword [ebp + 0x18]
    lea eax, [ebp + 0xC]
    push eax
    push ebp
    mov ecx, [world]
    call {THROUGH}
    mov esi, [list]
    mov ecx, [list + 4]
    sub ecx, esi
    mov eax, ecx
    stosd
    cmp ecx, {LISTED * HIT}
    jbe .short_enough
    mov ecx, {LISTED * HIT}
.short_enough:
    shr ecx, 2
    rep movsd
"""
    reach = f"""
    mov dword [list], 0
    mov dword [list + 4], 0
    mov dword [list + 8], allocator
    mov dword [list + 12], 0
    push list
    movzx eax, word [ebp + 0x12]
    push eax
    movzx eax, word [ebp + 0x10]
    push eax
    push dword [ebp + 0xC]
    push ebp
    mov ecx, [world]
    call {REACH}
    mov esi, [list]
    mov ecx, [list + 4]
    sub ecx, esi
    mov eax, ecx
    stosd
    shr ecx, 2
    rep movsd
"""
    push = f"""
    mov eax, [ebp]
    call wrapped
    movzx ecx, word [ebp + 6]
    push ecx
    movzx ecx, word [ebp + 4]
    push ecx
    lea ecx, [edi + 4]
    push ecx
    lea ecx, [ebp + 0x10]
    push ecx
    push eax
    mov ecx, [world]
    call {RECOVER}
    movzx eax, al
    mov [edi], eax
"""
    sensor = f"""
    mov eax, [ebp]
    mov eax, [frame + {MADE} + eax * 4]
    call bullets_own
    mov dword [eax + 0xE4], 1           ; awake, as a sensor's ghost always is: two sleeping boxes are never tested
    mov [sensor + 0x18], eax
    mov eax, [world]
    mov [sensor + 0x14], eax
    mov eax, [ebp + 4]
    mov eax, [frame + {MADE} + eax * 4]
    add eax, 4
    mov [held], eax
    mov dword [held + 4], 1000
    mov esi, sensor
    push held
    call {SENSOR}
    movzx eax, al
    mov [edi], eax
"""
    return tick.world_made(frame, heap) + f"""
    mov dword [which], 0
    mov ebp, frame + {ASKED_OBJECTS}
.object:
    mov eax, [ebp]
    cmp eax, {NONE}
    je .next_object
    cmp eax, {PLAIN}
    je .plain
    call compound                       ; eax: a compound of the parts told of
    cmp dword [ebp], {MODEL}
    jne .still
    push allocator
    push eax
    call {MAKE_MODEL}
    add esp, 8
    mov ebx, eax
    mov dword [ebx + 0x10], poser + 1
    mov [ebx + 0x18], ebp
    jmp .made
.plain:
    mov eax, [ebp + 4]
.still:
    call wrapped
    mov dword [info], 0
    mov [info + 4], eax
    mov eax, info
    call {tick.MAKE_STATIC}
    mov ebx, eax
.made:
    mov ecx, [which]
    mov [frame + {MADE} + ecx * 4], ebx
    mov eax, ebx
    call bullets_own
    mov edx, eax
    lea esi, [ebp + 0x20]
    lea edi, [edx + 0x10]
    mov ecx, 16
    rep movsd
    lea esi, [ebp + 0x20]
    lea edi, [edx + 0x50]
    mov ecx, 16
    rep movsd
    movzx eax, word [ebp + 10]
    push eax
    movzx eax, word [ebp + 8]
    push eax
    push ebx
    mov ecx, [world]
    call {tick.WORLD_ADD}
.next_object:
    inc dword [which]
    add ebp, {OBJECT_SIZE}
    cmp dword [which], {OBJECTS}
    jb .object
""" + each("ray", RAYS, ASKED_RAYS, RAY_SIZE, LEFT_RAYS, RAY_LEFT, ray) + each(
        "through", THROUGHS, ASKED_THROUGHS, RAY_SIZE, LEFT_THROUGHS, THROUGH_LEFT, through) + each(
        "sensor", SENSORS, ASKED_SENSORS, SENSOR_SIZE, LEFT_SENSORS, SENSOR_LEFT, sensor) + each(
        "reach", REACHES, ASKED_REACHES, REACH_SIZE, LEFT_REACHES, REACH_LEFT, reach) + each(
        "push", PUSHES, ASKED_PUSHES, PUSH_SIZE, LEFT_PUSHES, PUSH_LEFT, push) + f"""
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret

bullets_own:                            ; the Bullet object of the game's object eax
    mov ecx, eax
    mov eax, [ecx]
    jmp [eax + 4]
compound:                               ; of the parts told of at [ebp + 4]: how many, then each
    push 0x60
    call take
    add esp, 4
    mov esi, eax
    call {COMPOUND}
    mov ebx, [ebp + 4]
    mov ecx, [ebx]
    add ebx, 0x10
.part:
    push ecx
    push 0x90                           ; a shape of its own: a model marks its last one
    call take
    add esp, 4
    push esi
    push eax
    mov edi, eax
    mov esi, [ebx]
    mov ecx, 0x90 / 4
    rep movsd
    pop edx
    pop esi
    push edx
    lea eax, [ebx + 0x10]
    call {ADD_CHILD}
    pop ecx
    add ebx, {PART_SIZE}
    dec ecx
    jnz .part
    mov eax, esi
    ret
pose:                                   ; (the bound value, who asks): 0 its own side, 1 posed now, 2 posed before
    mov eax, [esp + 4]
    mov eax, [eax]
    mov ecx, [esp + 8]
    cmp ecx, [eax + 0xC]
    je .own
    cmp dword [eax + 0x10], 0
    jne .before
    inc dword [eax + 0x10]
    push ebp
    push ebx
    push edi
    mov ebp, eax
    mov edx, [frame + {MADE}]
    mov eax, ebp
    sub eax, frame + {ASKED_OBJECTS}
    xor edx, edx
    mov ecx, {OBJECT_SIZE}
    div ecx
    mov eax, [frame + {MADE} + eax * 4]
    call bullets_own
    mov edi, [eax + 0xCC]               ; its compound
    mov ebx, [ebp + 4]
    push dword [ebx]
    add ebx, 0x10
    push 0
.child:
    push 0
    push edi
    mov eax, [esp + 8]
    lea edx, [ebx + 0x50]
    call {MOVE_CHILD}
    add ebx, {PART_SIZE}
    inc dword [esp]
    mov eax, [esp]
    cmp eax, [esp + 4]
    jb .child
    add esp, 8
    pop edi
    pop ebx
    pop ebp
    mov eax, 1
    ret
.own:
    xor eax, eax
    ret
.before:
    mov eax, 2
    ret
align 16, db 0
poser: dd 0, pose
info: dd 0, 0, 0, 0, 0.5, 0, 0.8, 1.0, 0, 0.005, 0.01, 0.01, 0.01, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0
which: dd 0
list: times 4 dd 0
held: times 4 dd 0
sensor: times 8 dd 0
""" + tick.helpers(heap)


# --- the worlds

@dataclass
class Thing:
    kind: int
    shape: int
    kinds: tuple
    place: tuple
    #: about how far its parts reach, and where its middle is over its place
    reach: float
    middle: float = 0.0
    side: int = 0

    def record(self):
        return (struct.pack("<2I2HI", self.kind, self.shape, *self.kinds, self.side) + bytes(0x10)
                + queries.transform(self.place))

    def about(self, rng, by=1.0):
        """A point in it or near it."""
        return [c + (self.middle if k == 1 else 0.0) + by * rng.gauss(0, 0.5) * self.reach
                for k, c in enumerate(self.place[1])]


#: a proxy's group and mask: the level (2 is walked on, 8 is hit), a controller, a hit model (abi_inputs.tsv, ray_test)
LEVEL, SEEN, WALKED = (0xA, 0x434), (0x8, 0x414), (0x2, 0x424)
CONTROLLER, HIT_MODEL = (0x824, 0x3), (0x40, 0x11)


def ground(rng, memory):
    """A mesh of 24 m, a triangle each 2 m, and how high it is."""
    cells, side = 12, 2.0
    half, bumps = cells * side / 2, rng.choice((0.0, 0.1, 0.8))
    high = {(i, k): rng.uniform(-bumps, bumps) for i in range(cells + 1) for k in range(cells + 1)}
    corner = lambda i, k: (i * side - half, high[i, k], k * side - half)
    triangles = [t for i in range(cells) for k in range(cells)
                 for t in ([corner(i, k), corner(i, k + 1), corner(i + 1, k)],
                           [corner(i + 1, k), corner(i, k + 1), corner(i + 1, k + 1)])]
    return tick.mesh(memory, triangles)


def pieces(rng, memory):
    """Meshes for objects: a few triangles of about a metre."""
    out = []
    for _ in range(8):
        corners = lambda: [[rng.uniform(-1, 1) for _ in range(3)] for _ in range(3)]
        out.append(tick.mesh(memory, [corners() for _ in range(rng.randint(1, 12))]))
    return out


def told_parts(memory, parts):
    """The parts of a compound as the program reads them: a shape, a place, the place once posed."""
    made = struct.pack("<I12x", len(parts))
    for shape, first, posed in parts:
        made += struct.pack("<I12x", shape) + queries.transform(first) + queries.transform(posed)
    return memory.put(made)


def near(rng, place, far):
    return queries.times(queries.turn(rng, rng.uniform(0, 1)), place[0]), [c + rng.uniform(-far, far) for c in place[1]]


def put(memory, shape):
    """A primitive as the game makes it: a box has a pointer, to nothing, where the round ones have their axis; a capsule
    (0xA5E20) is never scaled and its margin is 4 cm."""
    if shape.kind not in (shapes.CAPSULE, shapes.CYLINDER):
        shape.up = 0
    if shape.kind == shapes.CAPSULE:
        shape.margin, shape.scaling = 0.04, [1.0] * 3
    return memory.put(shape.bytes())


def primitive(rng, memory, size):
    return put(memory, queries.primitive(rng, size))


def hit_model(rng, memory):
    parts = []
    for _ in range(rng.randint(8, 19)):
        first = shapes.basis(rng), [rng.uniform(-0.3, 0.3), rng.uniform(0.1, 1.7), rng.uniform(-0.3, 0.3)]
        parts.append((primitive(rng, memory, rng.uniform(0.05, 0.2)), first, near(rng, first, 0.15)))
    ball = queries.HERE[0], (0.0, 0.9, 0.0)
    shape = shapes.Shape(shapes.SPHERE, [1.0] * 3, 1.0)
    return told_parts(memory, [*parts, (put(memory, shape), ball, ball)])


def of_parts(rng, memory, meshes):
    """A model of the level's: primitives, and often a mesh as the last."""
    parts = []
    for _ in range(rng.randint(1, 8)):
        place = shapes.basis(rng), [rng.uniform(-1, 1) for _ in range(3)]
        parts.append((primitive(rng, memory, rng.uniform(0.1, 0.8)), place, place))
    if rng.random() < 0.6:
        parts.append((rng.choice(meshes), queries.HERE, queries.HERE))
    return told_parts(memory, parts)


@dataclass
class Stock:
    grounds: list
    meshes: list
    models: list
    props: list
    capsule: int


def stock(rng, memory):
    meshes = pieces(rng, memory)
    capsule = shapes.Shape(shapes.CAPSULE, [0.38, 0.52, 0.38], 0.38, up=1)
    return Stock([ground(rng, memory) for _ in range(6)], meshes, [hit_model(rng, memory) for _ in range(12)],
                 [of_parts(rng, memory, meshes) for _ in range(12)], put(memory, capsule))


def things(rng, memory, stock):
    out = [Thing(PLAIN, rng.choice(stock.grounds), LEVEL, queries.HERE, 8.0)]
    spot = lambda up: [rng.uniform(-9, 9), up, rng.uniform(-9, 9)]
    for _ in range(rng.randint(3, 8)):
        turned = shapes.basis(rng) if rng.random() < 0.5 else walk.yaw(rng.uniform(-3, 3))
        out.append(Thing(PLAIN, primitive(rng, memory, rng.uniform(0.3, 3.0)), rng.choice((LEVEL, LEVEL, SEEN, WALKED)),
                         (turned, spot(rng.uniform(0, 2))), 1.5))
    for _ in range(rng.randint(1, 5)):
        out.append(Thing(PARTS, rng.choice(stock.props), rng.choice((LEVEL, LEVEL, SEEN)), (shapes.basis(rng), spot(1.0)), 1.2))
    for _ in range(rng.randint(0, 2)):
        out.append(Thing(PLAIN, rng.choice(stock.meshes), LEVEL, (shapes.basis(rng), spot(0.5)), 1.2))
    for _ in range(rng.randint(1, 5)):
        at, side = spot(rng.uniform(-0.2, 0.4)), OWN_MODELS + rng.randrange(3)
        out.append(Thing(PLAIN, stock.capsule, CONTROLLER, (shapes.IDENTITY, [at[0], at[1] + 0.9, at[2]]), 0.8))
        out.append(Thing(MODEL, rng.choice(stock.models), HIT_MODEL, (walk.yaw(rng.uniform(-3, 3)), at), 0.8, 0.9, side))
    return out[:OBJECTS]


# --- the questions, in the game's space: its z is the physics world's, negated

def flip(v):
    return [v[0], v[1], -v[2]]


def ray(rng, placed):
    to, start = rng.choice(placed), rng.choice(placed)
    aim = to.about(rng, 0.6)
    pick = rng.random()
    if pick < 0.6:
        way = [rng.gauss(0, 1), rng.gauss(0, 0.4), rng.gauss(0, 1)]
        back = rng.uniform(0, 14) / max(math.hypot(*way), 1e-3)
        origin = [a - w * back for a, w in zip(aim, way)]
    elif pick < 0.85:
        origin = start.about(rng, 1.5)
    else:                                                                  # down at what it stands on
        origin = [aim[0], aim[1] + rng.uniform(0, 3), aim[2]]
    way = [a - o for a, o in zip(aim, origin)]
    far = math.hypot(*way)
    way = [w / far for w in way] if far > 1e-6 else [0.0, -1.0, 0.0]
    length = rng.choice((far, far * rng.uniform(0.5, 3), 40.0, 0.0 if rng.random() < 0.05 else 5.0))
    kinds, asks, own_normals = rng.choice((
        ((0x10, 0x48), OWN_MODELS + rng.randrange(3), 1), ((0x10, 0x48), OWN_MODELS + rng.randrange(3), 1), ((0x10, 0x48), 0, 1),
        ((0x10, 0x8), 0, 1), ((0x24, 0x2), 0, 0), ((0xFFFF, 0xFFFF), 0, 0)))
    return struct.pack("<7f4x2H2I4x", *flip(origin), *flip(way), length, *kinds, asks, own_normals)


def reach(rng, placed):
    centre = rng.choice(placed).about(rng, 2.0)
    return struct.pack("<4f2H12x", *flip(centre), rng.choice((0.5, 2.0, 4.0, 8.0)), *rng.choice(
        ((0x10, 0x40), (0x10, 0x40), (0x10, 0x48), (0x4, 0x2))))


def push(rng, memory, placed, stock):
    """A trap or something of many parts, on or in what is there."""
    where = rng.choice(placed)
    if rng.random() < 0.7:
        half = [rng.uniform(0.03, 0.25) for _ in range(3)]
        shape = put(memory, shapes.Shape(rng.choice((shapes.BOX, shapes.BOX, shapes.CYLINDER)), half, 0.04))
    else:
        shape = primitive(rng, memory, rng.uniform(0.1, 0.5))
    basis, origin = shapes.basis(rng), where.about(rng, 0.7)
    if where.reach > 4:                                                    # on the ground
        origin = [rng.uniform(-10, 10), rng.uniform(-0.3, 0.5), rng.uniform(-10, 10)]
    rows = [[basis[r][c] * (-1 if (r == 2) != (c == 2) else 1) for r in range(3)] for c in range(3)]
    made = struct.pack("<I2H8x", shape, 0x414, 0x20A)
    return made + b"".join(struct.pack("<4f", *row, 0.0) for row in rows) + struct.pack("<4f", *flip(origin), 1.0)


def sensor(rng, placed):
    """Two objects, near ones mostly; what others are in is of any kind, what is in it moves: no mesh alone."""
    one = rng.randrange(len(placed))
    near = sorted(range(len(placed)), key=lambda n: math.dist(placed[n].place[1], placed[one].place[1]))
    return struct.pack("<2I", one, rng.choice(near[1:4] if rng.random() < 0.8 else near[1:]))


# --- the runs

GROUP = 60
#: a trap is put down where the player looks: never deeper than this in anything
SHALLOW_M = 0.1


def make(seed, group):
    rng, memory = random.Random(f"{seed} {group}"), queries.Memory(walk.CODE, walk.CODE_ROOM)
    frame, heap = memory.put(b"", FRAME_SIZE), memory.put(b"", tick.HEAP_SIZE + laid.ROOM_SIZE)
    made = laid.assembled(code(frame, heap))
    assert tick.CODE_AT + len(made) < queries.FRAME
    memory.data[tick.CODE_AT - DATA:tick.CODE_AT - DATA + len(made)] = made
    held, frames, worlds = stock(rng, memory), [], []
    for _ in range(GROUP):
        placed = things(rng, memory, held)
        out = b"".join(thing.record() for thing in placed).ljust(ASKED_RAYS, b"\0")
        out += b"".join(ray(rng, placed) for _ in range(RAYS + THROUGHS))
        out += b"".join(reach(rng, placed) for _ in range(REACHES))
        out += b"".join(push(rng, memory, placed, held) for _ in range(PUSHES))
        out += b"".join(sensor(rng, placed) for _ in range(SENSORS))
        assert len(out) == MADE, (len(out), MADE)
        frames.append(out + bytes(FRAME_SIZE - MADE))
        worlds.append(placed)
    return worlds, lambda exe: native.Job(tick.CODE_AT, (), DATA, memory.made(exe), frame, frames)


def numbers_of(frame):
    """The case's objects by their addresses, which are not the same in the two exes: their numbers from 1, 0 none."""
    return {0: 0} | {made: n + 1 for n, made in enumerate(struct.unpack_from(f"<{OBJECTS}I", frame, MADE)) if made}


def hits_of(frame, at):
    """A ray's hits: each its point, fraction, normal, object, part and kind."""
    size, numbers, hits = struct.unpack_from("<I", frame, at)[0], numbers_of(frame), []
    assert size % HIT == 0
    for n in range(min(size // HIT, LISTED)):
        *point, _, a, b, c, thing, part, kind = struct.unpack_from("<9IB", frame, at + 4 + n * HIT)
        hits.append((*point, a, b, c, numbers[thing], part, kind))
    return size // HIT, hits, [
        struct.unpack_from("<f", frame, at + 16 + n * HIT)[0] for n in range(min(size // HIT, LISTED))]


def number(bits):
    return struct.unpack("<f", struct.pack("<I", bits))[0]


@dataclass
class Told:
    """What a group of cases showed: how many questions of each kind, and where the two parted."""
    seen: Counter
    lines: list
    moved: list


def compare(seed, group, original, built, strict=True):
    worlds, job = make(seed, group)
    runner, told = native.Runner(), Told(Counter(), [], [])
    seen = told.seen

    def parted(what, line):
        seen[what] += 1
        if seen[what] <= 2:
            told.lines.append(f"  {what}: case {group}/{line}")
    for n, (placed, (a, left_a), (b, left_b)) in enumerate(zip(worlds, runner.run(original, job(original)), runner.run(built, job(built)))):
        assert native.keeps(left_a, 0) and native.keeps(left_b, 0), (left_a, left_b)
        numbers = numbers_of(a), numbers_of(b)
        assert sorted(numbers[0].values()) == sorted(numbers[1].values())
        what = lambda number: ("ground", "primitive", "parts", "model")[placed[number - 1].kind if number > 1 else 0]
        for which in range(RAYS):
            at = LEFT_RAYS + which * RAY_LEFT
            was, now = (struct.unpack_from("<9IB3xI", f, at) for f in (a, b))
            was, now = ((*w[:7], known[w[7]], *w[8:]) for w, known in zip((was, now), numbers))
            seen["rays"] += 1
            seen[f"rays at a {what(was[7])}" if was[7] else "rays at nothing"] += 1
            if was != now:
                parted("rays part", f"{n} ray {which}: {what(was[7])} {number(was[3])} {was[8:]}, built {what(now[7]) if now[7] else 'nothing'} "
                                    f"{number(now[3])} {now[8:]}")
        for which, thing in enumerate(placed):
            posed = [struct.unpack_from("<I", f, ASKED_OBJECTS + which * OBJECT_SIZE + 0x10)[0] for f in (a, b)]
            seen["models posed"] += posed[0]
            if posed[0] != posed[1]:
                parted("models' poses part", f"{n} object {which}: {posed}")
        for which in range(THROUGHS):
            at = LEFT_THROUGHS + which * THROUGH_LEFT
            (count, was, ones), (other, now, along) = hits_of(a, at), hits_of(b, at)
            seen["rays through"] += 1
            seen["hits on the way"] += count
            if count != other or count <= LISTED and sorted(was) != sorted(now):
                parted("rays through part", f"{n} ray {which}: {count} hits, built {other}")
            start = struct.unpack_from("<3f", a, ASKED_THROUGHS + which * RAY_SIZE)
            far = [math.dist(start, [number(v) for v in hit[:3]]) for hit in now]
            if any(y < x - 1e-4 for x, y in zip(far, far[1:])):
                parted("hits out of order", f"{n} ray {which}: {far}")
            length = struct.unpack_from("<f", a, ASKED_THROUGHS + which * RAY_SIZE + 0x18)[0]
            if built is not original and any(abs(f - part * length) > 2e-3 for f, part in zip(far, along)):
                parted("fractions wrong", f"{n} ray {which}: {far} {along}")
        for which in range(SENSORS):
            was, now = (struct.unpack_from("<I", f, LEFT_SENSORS + which * SENSOR_LEFT)[0] for f in (a, b))
            seen["sensors"] += 1
            seen["sensors touched"] += was
            if was != now:
                pair = struct.unpack_from("<2I", a, ASKED_SENSORS + which * SENSOR_SIZE)
                parted("sensors part", f"{n} sensor {which}: {[(what(p + 1), placed[p].place[1]) for p in pair]} {was}, built {now}")
        for which in range(REACHES):
            at = LEFT_REACHES + which * REACH_LEFT
            lists = [[known[o] for o in struct.unpack_from(f"<{struct.unpack_from('<I', f, at)[0] // 4}I", f, at + 4)]
                     for f, known in zip((a, b), numbers)]
            seen["blasts"] += 1
            seen["blasts' objects"] += len(lists[0])
            if sorted(lists[0]) != sorted(lists[1]):
                parted("blasts part", f"{n} blast {which}: {[what(o) for o in set(lists[0]) ^ set(lists[1])]}")
            centre = flip(struct.unpack_from("<3f", a, ASKED_REACHES + which * REACH_SIZE))
            far = [math.dist(centre, placed[o - 1].place[1]) for o in lists[1]]
            if any(y < x - 1e-4 for x, y in zip(far, far[1:])):
                parted("blasts out of order", f"{n} blast {which}: {far}")
        for which in range(PUSHES):
            at = LEFT_PUSHES + which * PUSH_LEFT
            (was, *there), (now, *here) = (struct.unpack_from("<I16f", f, at) for f in (a, b))
            start = struct.unpack_from("<16f", a, ASKED_PUSHES + which * PUSH_SIZE + 0x10)
            apart, way = math.dist(there[12:15], here[12:15]), math.dist(there[12:15], start[12:15])
            seen["pushes"] += 1
            seen["pushed"] += way > 0
            seen["pushed free"] += was and way > 0
            if there[:12] != here[:12] or there[15] != here[15]:
                parted("pushes turn", f"{n} push {which}")
            if way > 0:
                told.moved.append((apart, way))
            else:
                seen["pushes of what is in nothing"] += 1
            line = f"{n} push {which}: {was} by {way}, built {now} by {math.dist(here[12:15], start[12:15])}"
            if way == 0 and apart > 0 or way == 0 and not now:
                parted("what is in nothing pushed", line)
            seen["free where the original is not"] += now and not was
            if was and not now:
                parted("free places lost" if way <= SHALLOW_M else "free places lost deep in something", line)
    return told


#: around the box of what was moved the original's trees keep 5 cm, so a ray that misses the box by less is asked all the
#: same, and now and then its cast ends far outside the thing. The built exe asks of the box itself (Differences), and so
#: does the original here: every box is taken as that of something that has gone far.
SLACK = 0xB51B0, "0f85d5000000", "90e9d5000000"
#: the original with a step left out: what, where, its bytes, the bytes then, what must part
GROUPS = (
    ("the ball about a hit model is hit", 0x75C74, "740d", "eb0d", "rays part"),
    ("no second pass after a pose", 0x75F53, "743a", "eb3a", "rays part"),
    ("hits are not sorted", 0x77871, "e8ea100000", "9090909090", "hits out of order"),
    ("all a blast's box meets", 0x7624A, "0f84ce000000", "909090909090", "blasts part"),
    ("one push", 0x7643B, "c744244c03000000", "c744244c01000000", "free places lost"),
    ("a sensor touches all", 0x357CA1, "8a44240c", "b0019090", "sensors part"),
)


def turned(original, at, was, now):
    data, at = bytearray(original), patch.file_offset(at)
    assert data[at:at + len(was) // 2] == bytes.fromhex(was), (hex(at), data[at:at + len(was) // 2].hex())
    data[at:at + len(now) // 2] = bytes.fromhex(now)
    return bytes(data)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    parser.add_argument("--cases", type=int, default=2_400)
    parser.add_argument("--seed", type=int, default=0)
    parser.add_argument("--jobs", type=int, default=4)
    args = parser.parse_args()
    original = args.original.read_bytes()
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section, late_join = (Path(p).read_bytes() for p in (patch.default_bin("section"), patch.late_join_bin()))
        built = bytes(patch.build(original, "section", section, None, late_join)[0])
    # Only the reference world needs the broadphase adjustment. The patcher
    # verifies the input executable before building the comparison image.
    original = queries.turned(original, *SLACK)
    groups, wrong = range(max(1, args.cases // GROUP)), []
    with ProcessPoolExecutor(args.jobs) as pool:
        told = list(pool.map(compare, *zip(*((args.seed, g, original, built) for g in groups))))
        missed = [what for (what, *_, sign), shown in zip(GROUPS, pool.map(compare, *zip(*(
            (args.seed, 0, original, turned(original, at, was, now)) for _, at, was, now, _ in GROUPS)))) if not shown.seen[sign]]
    seen = sum((one.seen for one in told), Counter())
    for line in [line for one in told for line in one.lines][:12]:
        print(line)
    for what, count in sorted(seen.items()):
        print(f"  {what:24} {count}")
    moved = sorted(apart for one in told for apart, _ in one.moved)
    far = [sum(apart > by for apart in moved) for by in (1e-4, 1e-3, 1e-2, 0.1)]
    print(f"  of {len(moved)} pushes this many end more than 0.1, 1, 10, 100 mm apart: {far}")
    seen["pushed a little"] = sum(way <= SHALLOW_M for one in told for _, way in one.moved)
    seen["pushes a little part"] = sum(way <= SHALLOW_M and apart > 1e-3 for one in told for apart, way in one.moved)
    seen["pushes far part"] = sum(way > SHALLOW_M and apart > 1e-3 for one in told for apart, way in one.moved)
    for what in ("rays part", "models' poses part", "rays through part", "hits out of order", "fractions wrong",
                 "blasts out of order", "pushes turn"):
        if seen[what]:
            wrong.append(f"{seen[what]} {what}")
    for what, of, share in (("sensors part", "sensors", 1e-3), ("blasts part", "blasts' objects", 1e-3),
                            ("pushes a little part", "pushed a little", 0.01), ("pushes far part", "pushed", 0.05),
                            ("free places lost", "pushed a little", 2e-3),
                            ("what is in nothing pushed", "pushes of what is in nothing", 1e-3)):
        if seen[what] > share * seen[of]:
            wrong.append(f"{seen[what]} {what}, of {seen[of]}")
    wrong += [f"not told from the original: {what}" for what in missed]
    if wrong:
        sys.exit("FAIL: " + "; ".join(wrong))
    print("ok: the built exe's physics world answers as the original's")


if __name__ == "__main__":
    main()
