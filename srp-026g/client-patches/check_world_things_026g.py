#!/usr/bin/env python3
"""Patch 477 (the Rust world_things over crates/physics): the shapes, bodies and sensors of a physics world as they are
made, changed and ended, of the original exe and of the built one, on this machine's CPU (calls_026g.py):

    python check_world_things_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

Each case is a row of calls into the exe: the constructors and what the game calls on what they made, with the same
numbers for both. Primitives of every size, also thinner than their margins, scaled, asked for their radius, and given to
the game's own makers of bodies (0x357100, 0x356D60), which ask them how hard they are to turn. Compounds that get
children, lose, move and scale them. Meshes. Bodies from plans of every kind, put at places, turned and pushed. Sensors.
Walkers of any size, started anew, put at places and asked where they are, on ground and in jumps, saved and loaded by
another. Then all of them are ended.

Compared, bit for bit, is the memory of each before it is ended, but for the words in OWN: where each exe keeps what only
it reads. A word the original left as it was is not compared: nobody can have read it.

How a mesh and a compound are found by a ray or a sweep: check_object_queries_026g.py, which makes them the same way.

The check itself is checked too: each sum, product and branch of the original's own code made another one (calls_026g.py)."""
import random
import struct
from dataclasses import dataclass

import calls_026g as calls
import check_object_queries_026g as queries
import check_walk_step_026g as walk
import laid_world_026g as laid
import made_shapes_026g as made_shapes
from calls_026g import COPY, COPY_AT, COPY_AT_AT, ROOM, TAKE, Check, Program
from check_object_queries_026g import floats4, transform

shapes = queries.shapes
MAKE_BOX, MAKE_CYLINDER, MAKE_CAPSULE, MAKE_BALL = 0xA96D0, 0xA9D40, 0xA5E20, 0x74210
RADIUS, SCALE_SHAPE, SCALE_BALL, WEIGH_COMPOUND = 0xA9BC0, 0xA9BE0, 0x8DEF0, 0x8AC50
END_CONVEX, END_BOX, END_COMPOUND, END_MESH, END_BODY, END_SENSOR = 0xA5D80, 0x907A0, 0x8A300, 0x79FC0, 0x8B2A0, 0xA6760
MAKE_OBJECT, MAKE_BODY, TURNED_BODY, SPIN, PUSH, MAKE_SENSOR = 0x8E870, 0x8B6B0, 0x8C2E0, 0x8B220, 0xC0560, 0xA66F0
DYNAMIC, STATIC = 0x357100, 0x356D60
BODY_METHODS = 0x9E40B8
END_WALKER, START_WALKER, ON_GROUND, END_JUMP, PUT_WALKER = 0x7B600, 0x7F310, 0x7EF90, 0x7F050, 0x7F6D0
WHERE_WALKER, SAVE_WALKER, LOAD_WALKER = 0x7F5C0, 0x7F7F0, 0x7FB10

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

# --- the program: what Bullet and its owner ask of the game's memory, which rows of calls ask too

SETUP = f"""
    mov dword [{queries.SSE2_FLAG}], 1
    mov dword [0xA7AAF0], take
    mov dword [0xA7AAF4], give
    mov dword [{laid.HEAP_ALLOC}], heap_alloc
    mov dword [{laid.PROCESS_HEAP}], nothing
    mov dword [{laid.HEAP_FREE}], heap_free
    mov dword [{walk.ALLOCATOR}], allocator
{"".join(f"    mov dword [{at}], __float32__({value})" + chr(10) for at, value in walk.SETTINGS.items())}"""
EXTRA = """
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
allocator: dd .class
.class: times 4 dd 0
    dd .take
    dd 0
    dd .give
.take:
    mov ecx, [esp + 4]
    call bump
    ret 20
.give:
    push dword [esp + 4]
    call give
    add esp, 4
    ret 16
"""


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


def of_a_body(rng):
    program = Program("a body")
    body = program.put(b"", 0x290)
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
    program.call(END_BODY, rng.choice((0, 1)), ecx=body)
    program.dump("vector", "whether a body's memory was given back", 4, esi=body + 4)
    return program


def of_a_sensor(rng):
    program = Program("a sensor")
    sensor = program.put(b"", 0x140)
    program.gives(program.call(MAKE_SENSOR, esi=sensor), "a sensor")
    program.dump("sensor", "a sensor", 0x134, esi=sensor)
    program.call(END_SENSOR, rng.choice((0, 1)), ecx=sensor)
    program.dump("vector", "whether a sensor's memory was given back", 4, esi=sensor + 4)
    return program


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

    saved = program.put(b"", 0x60)                                         # room for more than it writes
    packet = program.put(struct.pack("<4I", 0, saved, 0x60, 0))
    writer = program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet))
    program.call(SAVE_WALKER, esi=at, edi=writer)
    program.dump("vector", "a saved walker", 0x60, esi=saved)
    program.dump("vector", "how long a saved walker is", 4, esi=packet + 12)
    if rng.random() < 0.3:                                                 # any byte but 0 is a yes
        write(saved + 12, 0x01010101 * rng.choice((0x7F, 1, 0x80)))
    made(other)
    program.call(START_WALKER, places[2], eax=other)
    reader = program.put(struct.pack("<3I", saved, saved, 67))
    program.call(LOAD_WALKER, eax=other, ecx=reader)
    program.call(PUT_WALKER, other, eax=places[1])
    dump(other, "a loaded walker")
    program.dump("vector", "how much a walker reads", 4, esi=reader + 4)
    for who in (at, other):
        program.call(END_WALKER, 0, ecx=who)
    return program


KINDS = ((of_a_primitive, 0.3), (of_a_compound, 0.3), (of_a_mesh, 0.05), (of_a_body, 0.2), (of_a_sensor, 0.02),
         (of_a_walker, 0.13))


# --- the check

#: those of a walker's that change nothing while up is (0, 1, 0): with a 0 of it, or a normal's part and its 1
UPRIGHT = {0x7EFCE, 0x7EFDE, 0x7F009, 0x7F019, 0x7F029, 0x7F085, 0x7F08D, 0x7F09D, 0x7F0B3, 0x7F66F, 0x7F677, 0x7F680, 0x7F69E,
           0x7F721, 0x7F729, 0x7F732, 0x7F750}

CHECK = Check(
    kinds=KINDS, own=OWN, parts={"child": CHILD}, bytes=(BYTE,), setup=SETUP, extra=EXTRA, entry=MAKE_BODY,
    ported=((0xA96D0, 0xA97A3), (0xA97B0, 0xA9A30), (0xA9BE0, 0xA9CC8), (0xA9D40, 0xA9E24), (0xA5E20, 0xA5E8C), (0x8DEF0, 0x8DF50),
            (0x8A3E0, 0x8A61E), (0x8A620, 0x8A6EE), (0x8AC50, 0x8AD90), (0x8AD90, 0x8B0F0), (0x8B6B0, 0x8BA88),
            (0x8C2E0, 0x8C688), (0xC0560, 0xC0689), (0x7EF90, 0x7F045), (0x7F050, 0x7F0F1), (0x7F5C0, 0x7F6CD), (0x7F6D0, 0x7F7A4)),
    untold=frozenset(UPRIGHT), told=0.96)


if __name__ == "__main__":
    calls.main(CHECK, __doc__, 477, "the built exe's shapes, bodies, sensors and walkers are the original's")
