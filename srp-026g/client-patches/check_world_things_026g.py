#!/usr/bin/env python3
"""Patch 477 (the Rust world_things over crates/physics): the shapes, bodies and sensors of a physics world as they are
made, changed and ended, of the original exe and of the built one, on this machine's CPU (native_run_026g.py):

    python check_world_things_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

Each case is a row of calls into the exe: the constructors and what the game calls on what they made, with the same
numbers for both. Primitives of every size, also thinner than their margins, scaled, asked for their radius, and given to
the game's own makers of bodies (0x357100, 0x356D60), which ask them how hard they are to turn. Compounds that get
children, lose, move and scale them. Meshes. Bodies from plans of every kind, put at places, turned and pushed. Bodies
and sensors made in aligned blocks. Both paths of their deleting destructors, down to which allocation is freed.
Walkers of any size, started anew, put at places and asked where they are, on ground and in jumps, saved and loaded by
another, which saves the record again before it moves. Then all of them are ended.

Compared, bit for bit, is the memory of each before it is ended, but for the words in OWN: where each exe keeps what only
it reads. A word the original left as it was is not compared: nobody can have read it.

How a mesh and a compound are found by a ray or a sweep: check_object_queries_026g.py, which makes them the same way.

Then the check is checked: each sum and each product of the original's own code (TURNED) made another one, one at a time;
the share of them that is told from the original must not fall."""
import argparse
import random
import struct
import sys
from concurrent.futures import ProcessPoolExecutor
from dataclasses import dataclass
from pathlib import Path

import check_object_queries_026g as queries
import check_walk_step_026g as walk
import laid_world_026g as laid
import made_shapes_026g as made_shapes
import native_run_026g as native
import patch_026g as patch
from check_object_queries_026g import DATA, floats4, transform

shapes = queries.shapes
MAKE_BOX, MAKE_CYLINDER, MAKE_CAPSULE, MAKE_BALL = 0xA96D0, 0xA9D40, 0xA5E20, 0x74210
RADIUS, SCALE_SHAPE, SCALE_BALL, WEIGH_COMPOUND = 0xA9BC0, 0xA9BE0, 0x8DEF0, 0x8AC50
END_CONVEX, END_BOX, END_COMPOUND, END_MESH, END_BODY, END_SENSOR = 0xA5D80, 0x907A0, 0x8A300, 0x79FC0, 0x8B2A0, 0xA6760
MAKE_OBJECT, MAKE_BODY, TURNED_BODY, SPIN, PUSH, MAKE_SENSOR = 0x8E870, 0x8B6B0, 0x8C2E0, 0x8B220, 0xC0560, 0xA66F0
DYNAMIC, STATIC = 0x357100, 0x356D60
BODY_METHODS = 0x9E40B8
END_WALKER, START_WALKER, ON_GROUND, END_JUMP, PUT_WALKER = 0x7B600, 0x7F310, 0x7EF90, 0x7F050, 0x7F6D0
WHERE_WALKER, SAVE_WALKER, LOAD_WALKER = 0x7F5C0, 0x7F7F0, 0x7FB10

#: what a word is left at that nobody wrote
UNTOUCHED = 0xABABABAB
#: by what a dump is of, the words of it that are an exe's own
OWN = {
    "shape": (),
    # its room for children, and their address (they are dumped too), whether that is its own; its tree and the tree's count
    "compound": (0x14, 0x18, 0x1C, 0x40, 0x44),
    # a child's node in the tree
    "child": (0x4C,),
    # its tree, and whether that is its own
    "mesh": (0x40, 0x44, 0x48),
    # whether the empty list of what holds it is its own; its number among the bodies ever made
    "body": (0x208, 0x210),
    # its class, which whoever makes it names after it
    "object": (0,),
    # whether its empty list is its own; its cache of pairs
    "sensor": (0x120, 0x130),
    # a walker's (check_walk_step_026g.py), with where its step works and nobody else looks
    "walker": walk.OWN - {0x138, 0x13C, 0x144, 0x168} | {0x40, 0x44, 0x48},
    "walker's end": {at - 0x2C700 for at in walk.OWN},
    "vector": (),
}
#: a byte of a body among words: what is around it nobody writes (m_additionalDamping)
BYTE = "body", 0x1D8
CHILD = made_shapes.CHILD_SIZE

OPS, OP_SIZE, THINGS, THINGS_SIZE, LEFT, LEFT_SIZE = 48, 0x50, 0xF00, 0x1800, 0x2700, 0x1000
FRAME_SIZE = LEFT + LEFT_SIZE
FRAME, ROOM, ROOM_SIZE = DATA + 0x2000, DATA + 0x8000, 0x80000
ARGS, RESULT = 7, 0x40
#: what an op does: calls; calls what answers with a float; copies words; copies them from where a pointer leads, or a
#: pointer in what it leads to; takes memory
CALL, ASK, COPY, COPY_AT, COPY_AT_AT, TAKE = 1, 2, 3, 4, 5, 6

CODE = f"""
bits 32
org {DATA}
frame equ {FRAME}
    push ebp
    push ebx
    push esi
    push edi
    mov dword [{queries.SSE2_FLAG}], 1
    ; Use the same two layers as the game. A free of an interior pointer must not look like a free of the block.
    mov dword [0xA7AAE8], 0x74410
    mov dword [0xA7AAEC], 0x74440
    mov dword [0xA7AAF0], 0x8A130
    mov dword [0xA7AAF4], 0x8A170
    mov dword [{laid.HEAP_ALLOC}], heap_alloc
    mov dword [{laid.PROCESS_HEAP}], nothing
    mov dword [{laid.HEAP_FREE}], heap_free
    mov dword [{walk.ALLOCATOR}], allocator
{"".join(f"    mov dword [{at}], __float32__({value})" + chr(10) for at, value in walk.SETTINGS.items())}    mov dword [top], {ROOM}
    mov ebp, frame
.op:
    mov eax, [ebp]
    jmp [.does + eax * 4]
align 4
.does: dd .done, .call, .ask, .copy, .copy_at, .copy_at_at, .room
.room:
    mov ecx, [ebp + 12]
    call bump
    mov [ebp + {RESULT}], eax
    jmp .next
.call:
    call called
    mov [ebp + {RESULT}], eax
    jmp .next
.ask:
    call called
    fstp dword [ebp + {RESULT}]
    jmp .next
.copy_at_at:                            ; from [[eax] + edx]
    mov esi, [ebp + 8]
    mov esi, [esi]
    add esi, [ebp + 16]
    mov esi, [esi]
    jmp .copies
.copy_at:                               ; from [eax]
    mov esi, [ebp + 8]
    mov esi, [esi]
    jmp .copies
.copy:                                  ; ecx words from esi to edi
    mov esi, [ebp + 20]
.copies:
    mov ecx, [ebp + 12]
    mov edi, [ebp + 24]
    rep movsd
.next:
    add ebp, {OP_SIZE}
    jmp .op
.done:
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret
called:
    mov [stack], esp
    mov ecx, [ebp + 32]
.push:
    dec ecx
    js .go
    push dword [ebp + 36 + ecx * 4]
    jmp .push
.go:
    movss xmm2, [ebp + 28]
    mov eax, [ebp + 8]
    mov ecx, [ebp + 12]
    mov edx, [ebp + 16]
    mov esi, [ebp + 20]
    mov edi, [ebp + 24]
    call [ebp + 4]
    mov esp, [stack]
    ret
bump:
    mov eax, [top]
    add ecx, 15
    and ecx, -16
    add ecx, eax
    cmp ecx, {ROOM + ROOM_SIZE}
    ja full
    mov [top], ecx
    push edi                            ; nobody wrote in it yet
    mov edi, eax
    push eax
    sub ecx, eax
    shr ecx, 2
    mov eax, {UNTOUCHED:#x}
    rep stosd
    pop eax
    pop edi
nothing:
    ret
full: ud2
give:                                   ; what is freed is written over: nobody reads it any more
    mov eax, [esp + 4]
    test eax, eax
    jz nothing
    mov dword [eax], 0xDDDDDDDD
    mov dword [eax + 4], 0xDDDDDDDD
    ret
heap_alloc:                             ; (heap, flags, bytes)
    mov ecx, [esp + 12]
    call bump
    ret 12
heap_free:
    push dword [esp + 12]
    call give
    add esp, 4
    ret 12
align 4
top: dd 0
stack: dd 0
allocator: dd .class
.class: times 4 dd 0
    dd .take
    dd 0
    dd .give
.take:
    mov ecx, [esp + 4]
    add ecx, 8
    call bump
    add eax, 8                          ; the underlying allocator hands out a block 8 past 16
    ret 20
.give:
    push dword [esp + 4]
    call give
    add esp, 4
    ret 16
"""


class Program:
    """The calls of one case, and the things they are about."""

    def __init__(self, what):
        self.what, self.ops, self.things, self.left, self.compared = what, [], b"", 0, []
        self.records = []

    def put(self, made, size=0):
        """Room for a thing, with what it holds at first."""
        at = FRAME + THINGS + len(self.things)
        self.things += made + struct.pack("<I", UNTOUCHED) * (max(size - len(made), 0) // 4)
        self.things += b"\xAB" * (-len(self.things) % 16)
        assert len(self.things) <= THINGS_SIZE
        return at

    def op(self, kind, fn=0, args=(), eax=0, ecx=0, edx=0, esi=0, edi=0, xmm2=0.0):
        assert len(self.ops) < OPS - 1 and len(args) <= ARGS
        self.ops.append(struct.pack("<7IfI", kind, fn, eax, ecx, edx, esi, edi, xmm2, len(args))
                        + b"".join(struct.pack("<f" if isinstance(arg, float) else "<I", arg) for arg in args).ljust(4 * ARGS, b"\0")
                        + struct.pack("<4I", *(UNTOUCHED,) * 4))
        return FRAME + (len(self.ops) - 1) * OP_SIZE + RESULT

    def call(self, fn, *args, **held):
        return self.op(CALL, fn, args, **held)

    def gives(self, result, what):
        """The call must answer this very thing."""
        self.compared.append((result - FRAME, 4, "vector", f"{what}'s address"))

    def ask(self, fn, what, **held):
        self.gives(self.op(ASK, fn, **held), what)

    def dump(self, of, what, size, kind=COPY, **source):
        """Keeps what a thing is now."""
        self.op(kind, ecx=size // 4, edi=FRAME + LEFT + self.left, **source)
        self.compared.append((LEFT + self.left, size, of, what))
        self.left += size
        assert self.left <= LEFT_SIZE

    def frame(self):
        made = b"".join(self.ops).ljust(THINGS, b"\0") + self.things.ljust(THINGS_SIZE, b"\0")
        return made + struct.pack("<I", UNTOUCHED) * (LEFT_SIZE // 4)


# --- the cases

def vector(program, values):
    return program.put(floats4(values))


def scaling(rng):
    one = rng.choice((0.5, 1.0, 1.5, 3.0))
    return rng.choice(([one] * 3, [rng.uniform(0.2, 3) for _ in range(3)], [1.0, 1.0, -1.0]))


def size(rng):
    return rng.choice((10 ** rng.uniform(-2.5, 1), float(rng.randint(1, 4)), 0.04))


def primitive(rng, program):
    """(its address, its kind): one made by its constructor."""
    kind = rng.choice((shapes.BOX, shapes.CYLINDER, shapes.CAPSULE, shapes.SPHERE))
    at = program.put(b"", 0x50)
    if kind == shapes.SPHERE:
        program.call(MAKE_BALL, size(rng), eax=at)
    elif kind == shapes.CAPSULE:
        program.gives(program.call(MAKE_CAPSULE, size(rng), eax=at, xmm2=2 * size(rng)), "a capsule")
    else:
        make = MAKE_BOX if kind == shapes.BOX else MAKE_CYLINDER
        program.gives(program.call(make, eax=at, edi=vector(program, [size(rng) for _ in range(3)])), "a shape")
    return at, kind


def scaled(rng, program, at, kind):
    program.call(SCALE_BALL if kind == shapes.SPHERE else SCALE_SHAPE, vector(program, scaling(rng)), ecx=at)


def end_primitive(program, at, kind):
    program.call(END_BOX if kind == shapes.BOX else END_CONVEX, 0, ecx=at)


def held(program, shape):
    """The game's holder of a shape."""
    return program.put(bytes(0xD0) + struct.pack("<I", 1000) + bytes(0x108 - 0xD4) + struct.pack("<I", shape) + bytes(0x14))


def make_body(rng, program, shape):
    """A body with a mass or without one, made by the game's maker of it."""
    if rng.random() < 0.3:
        info = program.put(struct.pack("<2I", 0, held(program, shape)))
        entity, what = program.call(STATIC, eax=info), "a static body"
    else:
        numbers = [rng.uniform(0, 1.2) for _ in range(2)] + [rng.uniform(0, 1) for _ in range(6)]
        info = program.put(struct.pack("<fI8fI", rng.choice((0.0, 0.3, 10.0, size(rng))), 0, *numbers, rng.choice((0, 1)))
                           + struct.pack("<10f", *(rng.uniform(0, 1) for _ in range(4)), *[1.0] * 6)
                           + struct.pack("<I", rng.choice((0, 1))))
        entity, what = program.call(DYNAMIC, info, held(program, shape)), "a body"
    program.dump("body", what, 0x290, COPY_AT_AT, eax=entity, edx=0x14)


def of_a_primitive(rng):
    program = Program("a primitive")
    at, kind = primitive(rng, program)
    for _ in range(rng.choice((0, 0, 1, 2))):
        scaled(rng, program, at, kind)
    if kind == shapes.CYLINDER:
        program.ask(RADIUS, "a cylinder's radius", ecx=at)
    program.dump("shape", "a primitive", 0x50, esi=at)
    make_body(rng, program, at)
    end_primitive(program, at, kind)
    return program


def place(rng, program):
    return program.put(transform((shapes.basis(rng), [rng.uniform(-30, 30) for _ in range(3)])))


def of_a_compound(rng):
    program = Program("a compound")
    children = [primitive(rng, program) for _ in range(rng.randint(1, 4))]
    at, count = program.put(b"", 0x60), 0
    program.gives(program.call(made_shapes.MAKE_COMPOUND, esi=at), "a compound")
    if rng.random() < 0.1:
        program.dump("compound", "an empty compound", 0x60, esi=at)
    for child, _ in children:
        program.call(made_shapes.ADD_CHILD, child, eax=place(rng, program), esi=at)
        count += 1
    for _ in range(rng.randint(0, 5)):
        pick = rng.random()
        if pick < 0.5 and count:
            program.call(made_shapes.MOVE_CHILD, at, rng.choice((0, 1, 1)), eax=rng.randrange(count), edx=place(rng, program))
        elif pick < 0.75:
            program.call(made_shapes.SCALE_COMPOUND, vector(program, scaling(rng)), ecx=at)
        elif count > 1:
            program.call(made_shapes.REMOVE_CHILD, rng.randrange(count), esi=at)
            count -= 1
    if rng.random() < 0.5:
        inertia = program.put(b"", 0x10)
        program.call(WEIGH_COMPOUND, size(rng), inertia, ecx=at)
        program.dump("vector", "a compound's inertia", 0x10, esi=inertia)
        program.dump("compound", "a compound", 0x60, esi=at)
    else:
        program.dump("compound", "a compound", 0x60, esi=at)
        make_body(rng, program, at)
    program.dump("child", "a compound's children", CHILD * count, COPY_AT, eax=at + 0x18)
    for child, _ in children:
        program.dump("shape", "a child", 0x50, esi=child)
    program.call(END_COMPOUND, 0, ecx=at)
    for child, kind in children[:2]:
        end_primitive(program, child, kind)
    return program


def of_a_mesh(rng):
    program = Program("a mesh")
    wide = 10 ** rng.uniform(-1, 2)
    source = made_shapes.source(program.put, [[wide * rng.uniform(-1, 1) for _ in range(3)] for _ in range(3 * rng.randint(1, 8))],
                                scaling(rng))
    at = program.put(b"", 0x60)
    program.gives(program.call(made_shapes.MAKE_MESH, eax=at, edi=source), "a mesh")
    whole = program.put(struct.pack("<I", made_shapes.MESH_METHODS))       # what the game's own class writes after it
    program.op(COPY, ecx=1, esi=whole, edi=at)
    program.op(COPY, ecx=3, esi=program.put(struct.pack("<3I", 0, 0, 1)), edi=at + 0x40)
    program.call(made_shapes.MAKE_MESH_TREE, esi=at)
    program.dump("mesh", "a mesh", 0x60, esi=at)
    make_body(rng, program, at) if rng.random() < 0.3 else None
    program.call(END_MESH, esi=at)
    return program


def aligned(program, size):
    """First allocation. The raw block starts at ROOM + 8, its aligned object at ROOM + 16."""
    program.gives(program.call(0x8A130, size, 16), "an aligned allocation")
    return ROOM + 16


def delete(program, destructor, at, flags):
    # btAlignedAllocDefault kept the block address at at-4. The allocator overwrites that word only when
    # this block goes back to it. An incorrect free of the aligned address would overwrite at+4 instead.
    result = program.call(destructor, flags, ecx=at)
    program.dump("vector", "the aligned allocation's header after deletion", 4, esi=at - 4)
    program.gives(result, "the deleted object")


def of_a_body(rng):
    program = Program("a body")
    body = aligned(program, 0x290)
    program.call(MAKE_OBJECT, eax=body)
    program.dump("object", "an object", 0x110, esi=body)
    if rng.random() < 0.1:
        return program
    program.op(COPY, ecx=1, esi=program.put(struct.pack("<I", BODY_METHODS)), edi=body)
    program.op(COPY, ecx=4, esi=program.put(struct.pack("<4I", 0, 0, 0, 1)), edi=body + 0x1FC)
    shape = program.put(shapes.Shape(shapes.BOX, [1.0] * 3).bytes()[:0x50])
    odd = lambda low, high: rng.choice((0.0, rng.uniform(low, high), rng.uniform(low, high)))
    plan = struct.pack("<2I", 0, 0) + bytes(8) + transform((shapes.basis(rng), [rng.uniform(-300, 300) for _ in range(3)]))
    plan = struct.pack("<f", odd(0.01, 90)) + plan[4:] + struct.pack("<4I", shape, 0, 0, 0)
    plan += floats4([odd(0.001, 40) for _ in range(3)])
    plan += struct.pack("<6f", odd(-0.2, 1.4), odd(-0.2, 1.4), *(odd(0, 2) for _ in range(4)))
    plan += struct.pack("<I4f", rng.choice((0, 1)), *(rng.uniform(0, 1) for _ in range(4)))
    program.call(MAKE_BODY, esi=body, edi=program.put(plan))
    program.dump("body", "a body as made", 0x290, esi=body)
    way = lambda far: vector(program, [rng.uniform(-far, far) for _ in range(3)])
    for _ in range(rng.randint(1, 6)):
        pick = rng.random()
        if pick < 0.35:
            program.op(COPY, ecx=16, esi=place(rng, program), edi=body + 0x10)
            program.call(TURNED_BODY, eax=body)
        elif pick < 0.55:
            program.call(SPIN, esi=way(9), edi=body)
        else:
            program.call(PUSH, ecx=way(50), esi=way(1), edx=body)
    program.dump("body", "a body", 0x290, esi=body)
    delete(program, END_BODY, body, rng.choice((0, 1)))
    return program


def of_a_sensor(rng):
    program = Program("a sensor")
    sensor = aligned(program, 0x140)
    program.gives(program.call(MAKE_SENSOR, esi=sensor), "a sensor")
    program.dump("sensor", "a sensor", 0x134, esi=sensor)
    delete(program, END_SENSOR, sensor, rng.choice((0, 1)))
    return program


WALKER_BYTES = 67


@dataclass(frozen=True)
class WalkerRecord:
    """Offsets in a finished frame. The first save was copied before any flags were changed."""
    first: int
    reader: int
    start: int
    again: int
    lengths: tuple
    changed_flags: bool

    def difference(self, stock, built):
        # Wire bytes are never pointers or uninitialised words. Compare even the spare room on both saves.
        original = stock[self.first:self.first + WALKER_BYTES]
        canonical = original[:12] + b"\xff" * 4 + original[16:] if self.changed_flags else original
        tail = b"\xab" * (0x60 - WALKER_BYTES)
        for label, frame in (("stock", stock), ("built", built)):
            for at in self.lengths:
                size, = struct.unpack_from("<I", frame, at)
                if size != WALKER_BYTES:
                    return f"{label} walker size", at, WALKER_BYTES, size
            cursor, = struct.unpack_from("<I", frame, self.reader)
            if cursor != self.start + WALKER_BYTES:
                return f"{label} walker cursor", self.reader, self.start + WALKER_BYTES, cursor
            for at, record, action in ((self.first, original, "save"), (self.again, canonical, "load then save")):
                expected, actual = record + tail, frame[at:at + 0x60]
                if expected != actual:
                    k = next(i for i, v in enumerate(expected) if actual[i] != v)
                    return f"{label} walker {action}", k, expected[k], actual[k]
        return None


def of_a_walker(rng):
    program = Program("a walker")
    at, other = ROOM, ROOM + (walk.CONTROLLER_SIZE + 15 & -16)
    for who in (at, other):                                                # the first memory a case takes, and the next
        program.gives(program.op(TAKE, ecx=walk.CONTROLLER_SIZE), "the memory of a walker")
    f32 = queries.f32
    width = rng.choice((0.76, 0.76, f32(rng.uniform(0.2, 2))))
    sizes = [(width, rng.choice((tall, f32(rng.uniform(1, 2) * tall)))) for tall in (1.8, 1.1)]
    standing, crouching = (program.put(struct.pack("<2f", *size)) for size in sizes)
    gravity, owner, side = f32(rng.uniform(1, 20)), rng.getrandbits(32), rng.choice((0, 1, 255))
    places = [program.put(transform((shapes.basis(rng), [rng.uniform(-300, 300) for _ in range(3)]))) for _ in range(3)]

    def dump(who, what):
        program.dump("walker", what, 0x210, esi=who)
        program.dump("walker's end", what, 0x90, esi=who + 0x2C700)

    def made(who):
        program.gives(program.call(walk.CONSTRUCTOR, who, owner, 7, side, standing, crouching, gravity), "a walker")

    def write(to, *values):
        program.op(COPY, ecx=len(values), esi=program.put(b"".join(struct.pack("<f" if isinstance(v, float) else "<I", v)
                                                                   for v in values)), edi=to)
    made(at)
    program.call(START_WALKER, places[0], eax=at)
    dump(at, "a walker that starts")
    odd = lambda far: rng.choice((0.0, -0.0, f32(rng.uniform(-far, far)), f32(rng.uniform(-far, far))))
    flag = lambda: rng.choice((0, 0, 1))
    write(at + 0x20, *(odd(3) for _ in range(8)))                          # its walk and air control, its last places
    write(at + 0x50, *(odd(300) for _ in range(3)))
    write(at + 0x200, flag() | flag() << 8 | flag() << 16, flag() | flag() << 8)
    write(at + 0x2C70C, flag())
    normal = shapes.direction(rng)
    write(at + 0x2C710, *rng.choice((normal, (odd(1), rng.uniform(0.5, 0.65), odd(1)))), 0.0, *shapes.direction(rng), 0.0,
          *(odd(4) for _ in range(3)))
    write(at + 0x2C770, *(odd(8) for _ in range(3)))
    program.gives(program.call(ON_GROUND, eax=at), "whether a walker is on ground")
    if rng.random() < 0.5:
        program.call(END_JUMP, eax=at)
        dump(at, "a walker after a jump")
    program.call(PUT_WALKER, at, eax=places[1])
    answer = program.put(b"", 0x40)
    program.gives(program.call(WHERE_WALKER, esi=at, ecx=answer), "a walker's place")
    program.dump("vector", "where a walker is", 0x40, esi=answer)

    def save(who):
        saved = program.put(b"", 0x60)
        packet = program.put(struct.pack("<4I", 0, saved, 0x60, 0))
        writer = program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet))
        program.call(SAVE_WALKER, esi=who, edi=writer)
        return saved, packet + 12 - FRAME

    saved, length = save(at)
    first = program.put(b"", 0x60)
    program.op(COPY, ecx=0x60 // 4, esi=saved, edi=first)
    changed = rng.random() < 0.3                                           # any byte but 0 is a yes
    if changed:
        write(saved + 12, 0x01010101 * rng.choice((0x7F, 1, 0x80)))
    made(other)
    program.call(START_WALKER, places[2], eax=other)
    reader = program.put(struct.pack("<3I", saved, saved, WALKER_BYTES))
    program.call(LOAD_WALKER, eax=other, ecx=reader)
    again, second_length = save(other)
    program.records.append(WalkerRecord(first - FRAME, reader + 4 - FRAME, saved, again - FRAME,
                                        (length, second_length), changed))
    program.call(PUT_WALKER, other, eax=places[1])
    dump(other, "a loaded walker")
    for who in (at, other):
        program.call(END_WALKER, 0, ecx=who)
    return program


KINDS = ((of_a_primitive, 0.3), (of_a_compound, 0.3), (of_a_mesh, 0.05), (of_a_body, 0.2), (of_a_sensor, 0.02),
         (of_a_walker, 0.13))


# --- the runs

def words(program, frame):
    """{(what, where in it): the word} of what is compared."""
    out = {}
    for n, (at, size, of, what) in enumerate(program.compared):
        step = CHILD if of == "child" else size
        for k in range(0, size, 4):
            if k % step not in OWN[of]:
                out[n, what, k], = struct.unpack_from("<B" if (of, k) == BYTE else "<I", frame, at + k)
    return out


def difference(program, one, other):
    """The first word that differs: (what, where, the original's, the built one's)."""
    for record in program.records:
        found = record.difference(one, other)
        if found:
            return found
    ours = words(program, other)
    for (n, what, at), value in words(program, one).items():
        # an address in the memory each exe hands out is another in each
        if value not in (UNTOUCHED, ours[n, what, at]) and not all(ROOM <= v < ROOM + ROOM_SIZE for v in (value, ours[n, what, at])):
            return what, at, value, ours[n, what, at]
    return None


GROUP = 500


def make(seed, group):
    rng, memory = random.Random(f"{seed} {group}"), queries.Memory(CODE, FRAME - DATA)
    memory.end = ROOM + ROOM_SIZE
    makers, shares = zip(*KINDS)
    programs = [rng.choices(makers, shares)[0](rng) for _ in range(GROUP)]
    return programs, native.Job(DATA, (), DATA, bytes(memory.data[:memory.end - DATA]), FRAME, [p.frame() for p in programs])


def check(seed, group, original, built):
    programs, job = make(seed, group)
    runner, lines = native.Runner(), []
    seen = {}
    for n, (program, (a, left_a), (b, left_b)) in enumerate(zip(programs, runner.run(original, job), runner.run(built, job))):
        seen[program.what] = seen.get(program.what, 0) + 1
        found = difference(program, a, b)
        if not native.keeps(left_a, 0) or not native.keeps(left_b, 0):
            found = "the registers", 0, 0, 0
        if found:
            what, at, was, now = found
            as_float = lambda v: struct.unpack("<f", struct.pack("<I", v))[0]
            lines.append(f"  FAIL case {group}/{n}, {program.what}: {what} +{at:X}h is {now:#x} ({as_float(now):.8g}), "
                         f"the original's {was:#x} ({as_float(was):.8g})")
    return seen, lines


#: the original's code that the built exe does without: its sums and products
TURNED = ((0xA96D0, 0xA97A3), (0xA97B0, 0xA9A30), (0xA9BE0, 0xA9CC8), (0xA9D40, 0xA9E24), (0xA5E20, 0xA5E8C), (0x8DEF0, 0x8DF50),
          (0x8A3E0, 0x8A61E), (0x8A620, 0x8A6EE), (0x8AC50, 0x8AD90), (0x8AD90, 0x8B0F0), (0x8B6B0, 0x8BA88),
          (0x8C2E0, 0x8C688), (0xC0560, 0xC0689), (0x7EF90, 0x7F045), (0x7F050, 0x7F0F1), (0x7F5C0, 0x7F6CD), (0x7F6D0, 0x7F7A4))
#: those of a walker's that change nothing while up is (0, 1, 0): with a 0 of it, or a normal's part and its 1
UPRIGHT = {0x7EFCE, 0x7EFDE, 0x7F009, 0x7F019, 0x7F029, 0x7F085, 0x7F08D, 0x7F09D, 0x7F0B3, 0x7F66F, 0x7F677, 0x7F680, 0x7F69E,
           0x7F721, 0x7F729, 0x7F732, 0x7F750}
#: addss and subss, mulss and minss
OTHERS = {0x58: 0x5C, 0x5C: 0x58, 0x59: 0x5D}
#: how many of them are told, at least
TOLD = 0.97


def turns(original):
    out = []
    for start, end in TURNED:
        code = original[patch.file_offset(start):patch.file_offset(end)]
        for at in range(len(code) - 4):
            if code[at] == 0xF3 and code[at + 1] == 0x0F and code[at + 2] in OTHERS and start + at not in UPRIGHT:
                was = code[at:at + 3]
                out.append((start + at, was.hex(), bytes((0xF3, 0x0F, OTHERS[was[2]])).hex()))
    return out


def told(seed, original, some):
    """Which of `some` turns are told."""
    programs, job = make(seed, "turns")
    runner, out = native.Runner(), []
    expected = runner.run(original, job)
    for one in some:
        try:
            got = runner.run(queries.turned(original, *one), job)
        except RuntimeError:
            out.append(one[0])
            continue
        if any(difference(program, a, b) for program, (a, _), (b, _) in zip(programs, expected, got)):
            out.append(one[0])
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    parser.add_argument("--cases", type=int, default=20_000)
    parser.add_argument("--seed", type=int, default=477)
    args = parser.parse_args()
    original = args.original.read_bytes()
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section, late_join = (Path(p).read_bytes() for p in (patch.default_bin("section"), patch.late_join_bin()))
        built = bytes(patch.build(original, "section", section, None, late_join)[0])
    assert built[patch.file_offset(MAKE_BODY)] == 0xE9, "the built exe makes its bodies as the original"
    groups = range((args.cases + GROUP - 1) // GROUP)
    every = turns(original)
    with ProcessPoolExecutor(4) as pool:
        done = list(pool.map(check, *zip(*((args.seed, group, original, built) for group in groups))))
        parts = [every[n::8] for n in range(8)]
        found = {va for part in pool.map(told, [args.seed] * 8, [original] * 8, parts) for va in part}
    seen, lines = {}, []
    for counts, failed in done:
        lines += failed
        for what, count in counts.items():
            seen[what] = seen.get(what, 0) + count
    print(", ".join(f"{count} of {what}" for what, count in sorted(seen.items())))
    print("\n".join(lines[:40]))
    share = len(found) / len(every)
    missed = [f"{va:X}" for va, _, _ in every if va not in found]
    print(f"{'' if share >= TOLD else 'FAIL: only '}{len(found)} of {len(every)} sums and products of the original's, turned one at "
          f"a time, are told; not {', '.join(missed)}")
    if lines or share < TOLD:
        sys.exit(f"{len(lines)} cases differ" if lines else 1)
    print("ok: the built exe's shapes, bodies, sensors and walkers are the original's, bit for bit")


#: those of a walker's that change nothing while up is (0, 1, 0): with a 0 of it, or a normal's part and its 1. Whether they are
#: on ground and their landing (0x7EF90 to 0x7F0F1) are check_posture_026g's, which names these as it turns that code
UPRIGHT = {0x7EFCE, 0x7EFDE, 0x7F009, 0x7F019, 0x7F029, 0x7F085, 0x7F08D, 0x7F09D, 0x7F0B3, 0x7F66F, 0x7F677, 0x7F680, 0x7F69E,
           0x7F721, 0x7F729, 0x7F732, 0x7F750}


if __name__ == "__main__":
    main()
