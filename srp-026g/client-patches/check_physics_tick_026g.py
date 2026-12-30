#!/usr/bin/env python3
"""Patch 474 (the Rust world_tick over crates/physics): a tick of the physics world, bullet_physics_world::tick 0x75550,
whole, of the original exe and of the built one, on this machine's CPU (native_run_026g.py):

    python check_physics_tick_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]
    python check_physics_tick_026g.py <original survarium.exe> --crate <throws, the example of crates/physics>

The second runs the crate alone against the original, for a change of `thrown`: seconds, and no exe.

Each case is a world the game's own functions make: bullet_physics_world's constructor and initialize, level bodies
(create_static_rigid_body), things (create_dynamic_rigid_body, with the grenade's numbers of 0x303890 or the battery's of
0x300463), listeners of their contacts (subscribe_on_contact) and, in the cases of the second kind, controllers.

Things: a throw, a lob, a drop, a throw at the feet, over ground that is flat, sloped or rough, with walls and boxes; a
second thing in the way in some. 80 ticks. What must hold:
- the flight up to the tick in which one of the two first touches something is the original's, bit for bit. A tick that
  is cut into parts no longer than 50 ms flies on by itself: the original drops what is left of a sixtieth of a second;
- after that the two part, because contacts are found otherwise (docs/PLAN-RUST-ENGINE.md, Differences). So the ends are
  compared as crowds: how many stop dead, how many are lost under the ground, how far from the first touch they lie, how fast they still are,
  how many batteries sleep, whether a touch was told, and when.
- in the built game, replaying the cases in reverse order must give the same motion, activation and contact notices on
  every tick, including after a hit. No order of earlier worlds may affect the next one.

Enemies: two to four controllers walk at and past each other over flat ground. Bit for bit, every tick: a pair of one
side walks through, a pair of two sides goes back to where it stood and stands still."""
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
import check_object_queries_026g as queries
import laid_world_026g as laid
import check_walk_step_026g as walk
import native_run_026g as native
import patch_026g as patch
from check_object_queries_026g import DATA

TICK, PROLOGUE = 0x75550, bytes.fromhex("538bdc83ec08")
WORLD_CTOR, WORLD_INITIALIZE, WORLD_ADD, SUBSCRIBE = 0x74950, 0x74B20, 0x758B0, 0x78310
MAKE_STATIC, MAKE_DYNAMIC, PLACE_BODY = 0x356D60, 0x357100, 0x8C890
JOIN_WORLD, LEAVE_WORLD, PLACE_CONTROLLER, UPDATE_BOX = 0x7F4A0, 0x7F520, 0x7F6D0, 0x750F0
#: the class of the functions that listen, as boost::function keeps it: movable by its bytes
LISTENER = 0xA13FAC | 1
CODE_AT = DATA + walk.CODE_ROOM

STATICS, STATIC_SIZE = 6, 0x50
THING_SIZE, WALKER_SIZE = 0x80, 0x40
#: of a thing after a tick: its places and velocities (+10h..+B0h), its state (+E4h, +E8h), its inverse inertia in the
#: world and velocities (+110h..+160h), its weight and own inverse inertia (+180h..+1B0h), how often its listener was told, the last notice
BODY, STATE, TURNING, OWN = (0x10, 0xA0), (0xE4, 8), (0x110, 0x50), (0x180, 0x30)
TOLD = BODY[1] + STATE[1] + TURNING[1] + OWN[1]
NOTICE = 0x30
THING_LEFT = TOLD + 4 + NOTICE
WALKER_LEFT = walk.TOLD
HEAP_SIZE = 0xA00000


@dataclass
class Layout:
    things: int
    walkers: int
    ticks: int

    @property
    def statics(self):
        return 0

    @property
    def thing(self):
        return STATICS * STATIC_SIZE

    @property
    def walker(self):
        return self.thing + self.things * THING_SIZE

    @property
    def lengths(self):
        return self.walker + self.walkers * WALKER_SIZE

    @property
    def left(self):
        return self.lengths + 4 * self.ticks

    @property
    def tick_size(self):
        return self.things * THING_LEFT + self.walkers * WALKER_LEFT

    @property
    def size(self):
        return self.left + self.ticks * self.tick_size


def world_made(frame, heap):
    """The beginning of a program: the game's settings and a physics world of its own, at `world`."""
    settings = "".join(f"    mov dword [{va}], __float32__({value})\n" for va, value in walk.SETTINGS.items())
    settings += "".join(f"    mov byte [{va}], {value}\n" for va, value in walk.FLAGS.items())
    return f"""
bits 32
org {CODE_AT}
frame equ {frame}
    push ebp
    push ebx
    push esi
    push edi
    mov dword [{queries.SSE2_FLAG}], 1
    mov dword [heap], {heap}
    mov dword [{walk.ALLOCATOR}], allocator
{settings}
    or dword [0x2261864], 1             ; the dispatcher's empty algorithm, made without the C library's exit list
    mov dword [0x2261320], 0x9E43EC
    or dword [0xA264C80], 1             ; the tick's own capsule, by which it tells two bodies in one place (0x75670)
    mov dword [0xA264460], 0x9E48A4
    mov dword [0xA264464], 10
    mov eax, [0xA70884]
    mov [0xA264470], eax
    mov [0xA264474], eax
    mov [0xA264478], eax
    mov eax, [0xA2DBAC]
    mov [0xA264480], eax
    mov [0xA264488], eax
    mov eax, [0xA2DBB0]
    mov [0xA264484], eax
    mov eax, [0xA2D7DC]
    mov [0xA264490], eax
    mov dword [0xA2644A0], 1
    mov dword [nodes], nodes + 0x20     ; the listeners' map takes its nodes from the C++ library's list of free ones
    mov dword [nodes + 0x20], nodes + 0x40
    mov dword [nodes + 0x40], 0
    mov dword [0xAF00F0], nodes
    call heap_anew                      ; our own world asks the process's heap
    push 0x100
    call take
    add esp, 4
    mov [world], eax
    push 0
    call {WORLD_CTOR}
    mov ecx, [world]
    mov dword [ecx + 0x24], allocator
    call {WORLD_INITIALIZE}
"""


def helpers(heap):
    """The end of a program: what puts bodies in their places, and the memory the game's functions ask for."""
    return f"""
placed:                                 ; the body of ebx at the place of esi
    push edi
    push esi
    mov edi, [ebx + 0x14]
    add edi, 0x10
    mov ecx, 16
    rep movsd
    pop esi
    mov edi, [ebx + 0x14]
    add edi, 0x50
    mov ecx, 16
    rep movsd
    pop edi
    ret
wrapped:                                ; the game's holder of the shape of eax
    push eax
    push 0x120
    call take
    add esp, 4
    pop edx
    mov dword [eax + 0xD0], 1000
    mov [eax + 0x108], edx
    ret
allocator: dd .class
.class: times 4 dd 0
    dd .take
    dd .again
    dd .give
.take:
    push dword [esp + 4]
    call take
    add esp, 4
    ret 20
.again:                                 ; (block, bytes, ...): a larger one with what was in the first
    push dword [esp + 8]
    call take
    add esp, 4
    mov edx, [esp + 4]
    test edx, edx
    jz .new
    push esi
    push edi
    mov esi, edx
    mov edi, eax
    mov ecx, [esp + 16]
    shr ecx, 3                          ; it doubles at least: half of the new one is all that can be the old one's
    rep movsd
    pop edi
    pop esi
.new:
    ret 24
.give:
    ret 16
{laid.heap(heap + HEAP_SIZE, laid.ROOM_SIZE)}
take:                                   ; (bytes): zeroed
    push edi
    mov edi, [heap]
    mov ecx, [esp + 8]
    add ecx, 15
    and ecx, -16
    add [heap], ecx
    cmp dword [heap], {heap + HEAP_SIZE}
    ja .full
    push edi
    shr ecx, 2
    xor eax, eax
    rep stosd
    pop eax
    pop edi
    ret
.full: ud2
heap: dd 0
world: dd 0
nodes: times 24 dd 0
"""


def code(at, frame, heap):
    """The program of a case: makes its world, asks for its ticks, keeps what each left."""
    return world_made(frame, heap) + f"""
    mov ebp, frame + {at.statics}
.static:
    cmp dword [ebp], 0
    je .statics_made
    mov eax, [ebp]
    call wrapped                        ; eax: what holds the shape
    mov dword [info], 0
    mov [info + 4], eax
    mov eax, [ebp + 4]
    mov [info + 0x10], eax
    mov eax, info
    call {MAKE_STATIC}
    mov ebx, eax
    lea esi, [ebp + 0x10]
    call placed
    movzx eax, word [ebp + 10]
    push eax
    movzx eax, word [ebp + 8]
    push eax
    push ebx
    mov ecx, [world]
    call {WORLD_ADD}
    add ebp, {STATIC_SIZE}
    cmp ebp, frame + {at.statics + STATICS * STATIC_SIZE}
    jb .static
.statics_made:

    mov dword [which], 0
    mov ebp, frame + {at.thing}
.thing:
    mov eax, [which]
    cmp eax, {at.things}
    jae .things_made
    mov dword [things + eax * 4], 0
    cmp dword [ebp], 0
    je .next_thing
    mov eax, [ebp]
    call wrapped
    push eax
    lea esi, [ebp + 4]                  ; mass, friction, the two speeds it sleeps below, the ball's two, never sleeps
    mov edi, info
    lodsd
    stosd
    mov dword [info + 4], 0
    lodsd
    mov [info + 0x10], eax
    lodsd
    mov [info + 0x18], eax
    lodsd
    mov [info + 0x1C], eax
    mov eax, [ebp + 0x1C]
    mov [info + 0x4C], al
    push info
    call {MAKE_DYNAMIC}
    add esp, 8
    mov ebx, eax
    mov edx, [which]
    mov [things + edx * 4], ebx
    lea esi, [ebp + 0x20]
    call placed
    mov edi, [ebx + 0x14]
    mov eax, [ebp + 0x14]
    mov [edi + 0x100], eax
    mov eax, [ebp + 0x18]
    mov [edi + 0x104], eax
    movups xmm0, [ebp + 0x60]
    movups [edi + 0x140], xmm0
    movups xmm0, [ebp + 0x70]
    movups [edi + 0x150], xmm0
    movups xmm0, [ebp + 0x20]           ; its velocities are told to what draws it, its inertia is turned
    movaps [place], xmm0
    movups xmm0, [ebp + 0x30]
    movaps [place + 0x10], xmm0
    movups xmm0, [ebp + 0x40]
    movaps [place + 0x20], xmm0
    movups xmm0, [ebp + 0x50]
    movaps [place + 0x30], xmm0
    mov eax, edi
    mov ecx, place
    call {native.OWN + PLACE_BODY}
    push 8
    push 0x818
    push ebx
    mov ecx, [world]
    call {WORLD_ADD}
    mov eax, [which]
    lea edx, [eax + eax * 4]
    lea edx, [listeners + edx * 4]
    mov dword [edx], {LISTENER}
    mov dword [edx + 8], told
    mov dword [edx + 12], 0
    mov [edx + 16], eax
    push edx
    push ebx
    mov ecx, [world]
    call {SUBSCRIBE}
.next_thing:
    inc dword [which]
    add ebp, {THING_SIZE}
    jmp .thing
.things_made:

    mov dword [which], 0
    mov ebp, frame + {at.walker}
.walker:
    mov eax, [which]
    cmp eax, {at.walkers}
    jae .walkers_made
    mov dword [walkers + eax * 4], 0
    cmp dword [ebp], 0
    je .next_walker
    push {walk.CONTROLLER_SIZE}
    call take
    add esp, 4
    mov ebx, eax
    mov edx, [which]
    mov [walkers + edx * 4], ebx
    push dword __float32__(9.8)
    push crouching
    push standing
    push 0
    push 0
    push 0
    push ebx
    call {walk.CONSTRUCTOR}
    mov eax, ebx
    push place_of_nobody
    call {walk.START}
    mov eax, [world]
    push dword [eax + 0x3C]
    push ebx
    call {JOIN_WORLD}
    movups xmm0, [ebp + 0x10]
    movaps [upright + 0x30], xmm0
    mov eax, upright
    push ebx
    call {PLACE_CONTROLLER}
    mov eax, [ebp + 4]
    mov [ebx + 0x2C781], al
.next_walker:
    inc dword [which]
    add ebp, {WALKER_SIZE}
    jmp .walker
.walkers_made:

    mov dword [left], frame + {at.left}
    mov dword [length], frame + {at.lengths}
.tick:
    mov dword [which], 0
    mov ebp, frame + {at.walker}
.walks:
    mov eax, [which]
    cmp eax, {at.walkers}
    jae .walk
    mov ebx, [walkers + eax * 4]
    test ebx, ebx
    jz .next_walks
    mov byte [ebx + 0x205], 0
    movups xmm0, [ebp + 0x20]
    movups [ebx + 0x20], xmm0
    mov eax, [length]
    sub eax, frame + {at.lengths}
    shr eax, 2
    jz .next_walks                      ; who leaves at 0 stays
    mov [now], eax
    cmp eax, [ebp + 8]
    jne .stays
    mov esi, ebx
    call {LEAVE_WORLD}
.stays:
    mov eax, [now]
    cmp eax, [ebp + 12]
    jne .next_walks
    mov eax, [world]
    push dword [eax + 0x3C]
    push ebx
    call {JOIN_WORLD}
.next_walks:
    inc dword [which]
    add ebp, {WALKER_SIZE}
    jmp .walks
.walk:
    mov eax, [length]
    push 0
    push dword [eax]
    mov ecx, [world]
    call {TICK}
    xor ebp, ebp
.boxes:                                 ; a thing's own tick brings its box up to date (grenade_core 0x303B20)
    cmp ebp, {at.things}
    jae .boxes_told
    mov eax, [things + ebp * 4]
    test eax, eax
    jz .next_box
    push dword [eax + 0x14]
    mov ecx, [world]
    call {UPDATE_BOX}
.next_box:
    inc ebp
    jmp .boxes
.boxes_told:
    mov edi, [left]
    xor ebp, ebp
.keep_thing:
    cmp ebp, {at.things}
    jae .things_kept
    mov ebx, [things + ebp * 4]
    test ebx, ebx
    jz .no_thing
    mov ebx, [ebx + 0x14]
{"".join(f"    lea esi, [ebx + {start}]" + chr(10) + f"    mov ecx, {size // 4}" + chr(10) + "    rep movsd" + chr(10) for start, size in (BODY, STATE, TURNING, OWN))}
    add edi, {4 + NOTICE}
    jmp .thing_kept
.no_thing:
    add edi, {THING_LEFT}
.thing_kept:
    inc ebp
    jmp .keep_thing
.things_kept:
    xor ebp, ebp
.keep_walker:
    cmp ebp, {at.walkers}
    jae .walkers_kept
    mov ebx, [walkers + ebp * 4]
    test ebx, ebx
    jz .no_walker
{"".join(f"    lea esi, [ebx + {start}]" + chr(10) + f"    mov ecx, {size // 4}" + chr(10) + "    rep movsd" + chr(10) for start, size in walk.KEPT)}
    jmp .walker_kept
.no_walker:
    add edi, {WALKER_LEFT}
.walker_kept:
    inc ebp
    jmp .keep_walker
.walkers_kept:
    mov [left], edi
    add dword [length], 4
    cmp dword [length], frame + {at.left}
    jb .tick
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret

told:                                   ; a listener's method: (this: which thing, notice)
    push esi
    push edi
    mov eax, [esp + 12]
    imul ecx, ecx, {THING_LEFT}
    add ecx, [left]
    lea edi, [ecx + {TOLD}]
    inc dword [edi]
    add edi, 4
    mov esi, eax
    mov ecx, {NOTICE // 4}
    rep movsd
    pop edi
    pop esi
    ret 4
now: dd 0
align 16, db 0
place: times 16 dd 0
place_of_nobody: dd 1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 0
upright: dd 1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 0
standing: dd 0.76, 1.8
crouching: dd 0.76, 1.1
info: dd 0, 0, 0, 0, 0.5, 0, 0.8, 1.0, 0, 0.005, 0.01, 0.01, 0.01, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0
which: dd 0
left: dd 0
length: dd 0
things: times 8 dd 0
walkers: times 8 dd 0
listeners: times 40 dd 0
""" + helpers(heap)


# --- the yards (a box has a pointer where a capsule has its axis: none)

def mesh(memory, triangles, margin=0.04):
    """A level's mesh."""
    return queries.mesh(memory, triangles, 1.0, margin).at


BOX_MARGIN = 0.04


@dataclass
class Solid:
    """What stands in a yard: its triangles, or the halves of a box without its margin."""
    at: int
    triangles: list
    half: tuple
    place: tuple = queries.HERE
    friction: float = 0.5

    def record(self):
        # a level's collision: bullets' and walkers' groups at once
        return struct.pack("<If2HI", self.at, self.friction, 0xA, 0x14, 0) + queries.transform(self.place)

    def told(self):
        """As crates/physics' throws reads it."""
        floats = [self.friction, *(v for row in self.place[0] for v in row), *self.place[1]]
        if self.half:
            return struct.pack("<13fI3f", *floats, 0, *self.half)
        corners = [v for t in self.triangles for c in t for v in c]
        return struct.pack(f"<13fI{len(corners)}f", *floats, len(self.triangles), *corners)


def sheet(rng, memory, triangles, **stands):
    return Solid(mesh(memory, triangles), triangles, (), **stands)


def box(memory, half, **stands):
    return Solid(memory.put(shapes.Shape(shapes.BOX, half, BOX_MARGIN, up=0).bytes()), [], half, **stands)


@dataclass
class Yard:
    what: str
    solids: list
    height: object
    half: float

    @property
    def statics(self):
        return [solid.record() for solid in self.solids]


def yard(rng, memory):
    what = rng.choice(("flat", "flat", "slope", "rough", "rough", "steps"))
    cells, half = {"rough": (40, 32.0)}.get(what, (15, 45.0))
    side = 2 * half / cells
    lean = [math.tan(math.radians(rng.uniform(-15, 15))) for _ in range(2)] if what == "slope" else [0.0, 0.0]
    bumps = rng.choice((0.05, 0.3)) if what == "rough" else 0.0
    high = {(i, k): lean[0] * (i * side - half) + lean[1] * (k * side - half) + rng.uniform(-bumps, bumps)
            for i in range(cells + 1) for k in range(cells + 1)}
    corner = lambda i, k: (i * side - half, high[i, k], k * side - half)
    triangles = [t for i in range(cells) for k in range(cells)
                 for t in ([corner(i, k), corner(i, k + 1), corner(i + 1, k)],
                           [corner(i + 1, k), corner(i, k + 1), corner(i + 1, k + 1)])]

    whole = rng.random() < 0.7
    if whole:                                                              # a level's one mesh has walls somewhere too
        triangles.append([(-half, -20, -half), (-half, 20, -half), (1 - half, 20, -half)])

    def height(x, z):
        i, k = (min(max(int((v + half) / side), 0), cells - 1) for v in (x, z))
        u, w = (x + half) / side - i, (z + half) / side - k
        if u + w <= 1:
            return high[i, k] + u * (high[i + 1, k] - high[i, k]) + w * (high[i, k + 1] - high[i, k])
        return (high[i + 1, k + 1] + (1 - u) * (high[i, k + 1] - high[i + 1, k + 1])
                + (1 - w) * (high[i + 1, k] - high[i + 1, k + 1]))
    solids = [sheet(rng, memory, triangles, friction=rng.choice((0.5, 0.5, 0.8)))]
    if rng.random() < 0.5:                                                 # a wall across the way, one-sided or a box
        far, turn = rng.uniform(2, 9), walk.yaw(rng.uniform(-0.6, 0.6) + math.pi / 2)
        at = [turn[r][2] * far for r in range(3)]
        at[1] = height(at[0], at[2])
        if rng.random() < 0.5:
            corners = [[(-4, -1, 0), (4, -1, 0), (4, 4, 0)], [(-4, -1, 0), (4, 4, 0), (-4, 4, 0)]]
            solids.append(sheet(rng, memory, corners, place=(turn, at)))
        else:
            solids.append(box(memory, (3.96, 1.96, 0.16), place=(turn, at)))
    if what == "steps":
        for n in range(STATICS - len(solids)):
            place = walk.yaw(math.pi / 2), (3.0 + 0.4 * n, 0.1 + 0.2 * n, 0.0)
            solids.append(box(memory, (1.96, 0.06, 0.16), place=place))
    return Yard(what if whole else f"thin {what}", solids, height, half)


# --- the cases

GRENADE, BATTERY = "grenade", "battery"
#: each one's shape: its numbers without the margin, the margin
MADE = {GRENADE: ((0.05, 0.05, 0.05), 0.05), BATTERY: ((0.11, 0.06, 0.16), 0.04)}


def thing(kind, shapes_at, at, basis, linear, angular):
    numbers = {GRENADE: (0.3, 0.5, 0.8, 1.0, 0.04, 0.03, 1), BATTERY: (10.0, 1.0, 2.0, 4.0, 0.01, 0.01, 0)}[kind]
    made = struct.pack("<I6fI", shapes_at[kind], *numbers) + queries.transform((basis, at))
    return made + struct.pack("<8f", *linear, 0.0, *angular, 0.0)


@dataclass
class Case:
    what: str
    yard: Yard
    kinds: list
    frame: bytes


THROWN = Layout(things=2, walkers=0, ticks=80)
ENEMIES = Layout(things=1, walkers=4, ticks=24)


def framed(at, statics, things, walkers, lengths):
    out = b"".join(statics).ljust(at.thing, b"\0") + b"".join(things).ljust(at.walker - at.thing, b"\0")
    out += b"".join(walkers).ljust(at.lengths - at.walker, b"\0") + struct.pack(f"<{at.ticks}I", *lengths)
    return out + bytes(at.size - len(out))


def throw(rng, yards, shapes_at):
    where = rng.choice(yards)
    how = rng.choice(("throw", "throw", "lob", "drop", "down", "battery", "battery", "hit"))
    ahead, up = rng.uniform(-0.5, 0.5), 0.0
    speed, pitch = {"throw": (17.0, rng.uniform(-20, 40)), "lob": (6.0, rng.uniform(0, 60)), "drop": (0.0, 0.0),
                    "down": (17.0, rng.uniform(-70, -20)), "battery": (rng.choice((0.0, 3.0)), rng.uniform(-10, 30)),
                    "hit": (6.0, 0.0)}[how]
    y = where.height(0.0, 0.0)
    fly = lambda s, p, a: (s * math.cos(math.radians(p)) * math.cos(a), s * math.sin(math.radians(p)),
                           s * math.cos(math.radians(p)) * math.sin(a))
    at = (0.0, y + (rng.uniform(1.2, 1.7) if how != "hit" else 0.35), 0.0)
    basis = shapes.basis(rng) if rng.random() < 0.8 else shapes.IDENTITY
    turning = [rng.uniform(-3, 3) for _ in range(3)] if rng.random() < 0.2 else (0.0,) * 3
    kinds = [BATTERY if how == "battery" else GRENADE]
    things = [thing(kinds[0], shapes_at, at, basis, fly(speed, pitch, ahead), turning)]
    if how == "hit":                                                       # a battery lies in a slow grenade's way
        kinds.append(BATTERY)
        far = (1.2 * math.cos(ahead), 1.2 * math.sin(ahead))
        things.append(thing(BATTERY, shapes_at, (far[0], where.height(*far) + 0.12, far[1]), shapes.IDENTITY, (0.0,) * 3,
                            (0.0,) * 3))
    lengths = [50] * THROWN.ticks if rng.random() < 0.9 else [rng.choice((50, 17, 34, 33)) for _ in range(THROWN.ticks)]
    return Case(how, where, kinds, framed(THROWN, where.statics, things, [], lengths))


def enemies(rng, floor):
    """Bodies about a place, each walking at another or past it. The last may leave and come back: when another leaves, the
    original walks the last one in the place of the one who left, and the rest are not in the built exe's order any more."""
    count = rng.choice((2, 2, 3, 4))
    spots = [(rng.uniform(-1.6, 1.6), rng.uniform(-1.6, 1.6)) for _ in range(count)]
    walkers = []
    for n, (x, z) in enumerate(spots):
        to = spots[(n + 1) % count]
        heading, speed = math.atan2(to[0] - x, to[1] - z) + rng.gauss(0, 0.3), rng.choice((0.0, 1.4, 4.5, 6.2))
        step = queries.f32(0.05) * speed
        side = rng.choice((0, 1))
        leaves, comes_back = rng.choice(((0, 0), (5, 0), (5, 11), (9, 10))) if n == count - 1 else (0, 0)
        walkers.append(struct.pack("<4I4f4f16x", 1, side, leaves, comes_back, x, 0.02 + rng.choice((0.0, 0.0, 0.3)), z, 1.0,
                                   step * math.sin(heading), 0.0, step * math.cos(heading), 0.0))
    return Case(f"{count} enemies", floor, [], framed(ENEMIES, floor.statics, [], walkers, [50] * ENEMIES.ticks))


# --- the runs

GROUP = 120


def make(seed, group, at):
    rng, memory = random.Random(f"{seed} {group} {at.walkers}"), queries.Memory(walk.CODE, walk.CODE_ROOM)
    frame, heap = memory.put(b"", at.size), memory.put(b"", HEAP_SIZE + laid.ROOM_SIZE)
    made = laid.assembled(code(at, frame, heap))
    assert CODE_AT + len(made) < queries.FRAME
    memory.data[CODE_AT - DATA:CODE_AT - DATA + len(made)] = made
    shapes_at = {GRENADE: memory.put(shapes.Shape(shapes.CAPSULE, *MADE[GRENADE]).bytes()),
                 BATTERY: memory.put(shapes.Shape(shapes.BOX, *MADE[BATTERY], up=0).bytes())}
    if at.walkers:
        flat = [[(-9.0, 0.0, -9.0), (-9.0, 0.0, 9.0), (9.0, 0.0, -9.0)], [(9.0, 0.0, -9.0), (-9.0, 0.0, 9.0), (9.0, 0.0, 9.0)]]
        floor = Yard("flat", [sheet(rng, memory, flat)], lambda x, z: 0.0, 9.0)
        cases = [enemies(rng, floor) for _ in range(GROUP)]
    else:
        yards = [yard(rng, memory) for _ in range(12)]
        cases = [throw(rng, yards, shapes_at) for _ in range(GROUP)]
    return cases, lambda exe: native.Job(CODE_AT, (), DATA, memory.made(exe), frame, [c.frame for c in cases])


@dataclass
class After:
    """A thing after a tick."""
    raw: bytes

    def floats(self, at, count):
        return struct.unpack_from(f"<{count}f", self.raw, at)

    @property
    def place(self):
        return self.floats(0x30, 3)

    @property
    def linear(self):
        return self.floats(BODY[1] + STATE[1] + 0x30, 3)

    @property
    def angular(self):
        return self.floats(BODY[1] + STATE[1] + 0x40, 3)

    @property
    def activation(self):
        return struct.unpack_from("<I", self.raw, BODY[1])[0]

    @property
    def told(self):
        return struct.unpack_from("<I", self.raw, TOLD)[0]

    @property
    def notice(self):
        return struct.unpack_from("<2I6f4I", self.raw, TOLD + 4)

    def moves(self, unit="I"):
        """Basis, position and both velocities without the vectors' unused fourth floats. Default to exact bits."""
        return [v for at in (*range(0, 0x40, 0x10), BODY[1] + STATE[1] + 0x30, BODY[1] + STATE[1] + 0x40)
                for v in struct.unpack_from(f"<3{unit}", self.raw, at)]

    def outcome(self):
        """Motion, activation and deactivation timer, and the listener's count and last notice. Compare float bits."""
        return self.moves(), self.raw[BODY[1]:BODY[1] + STATE[1]], self.raw[TOLD:]


def by_crate(program, cases, was):
    """The frames `crates/physics` leaves, by its example `throws`; what a thing weighs is read from the original's."""
    told = [struct.pack("<2I", len(cases), THROWN.ticks)]
    for case, frame in zip(cases, was):
        told.append(case.frame[THROWN.lengths:THROWN.left] + struct.pack("<I", len(case.yard.solids)))
        told += [solid.told() for solid in case.yard.solids]
        told.append(struct.pack("<I", len(case.kinds)))
        for which, kind in enumerate(case.kinds):
            at = THROWN.thing + which * THING_SIZE
            mass, friction, linear, angular, ball, far, never = struct.unpack_from("<6fI", case.frame, at + 4)
            own = struct.unpack_from("<12f", lives(frame, THROWN, which)[0].raw, TOLD - OWN[1])
            floats = struct.unpack_from("<24f", case.frame, at + 0x20)
            told.append(struct.pack("<4fI", *MADE[kind][0], MADE[kind][1], kind == BATTERY)
                        + struct.pack("<6fI", 1.0 / mass, friction, linear, angular, ball, far, never)
                        + struct.pack("<6f", *own[8:11], *own[0:3])
                        + b"".join(struct.pack("<3f", *floats[n:n + 3]) for n in range(0, 24, 4)))
    with tempfile.TemporaryDirectory(prefix="throws-") as folder:
        Path(folder, "cases").write_bytes(b"".join(told))
        subprocess.run([program, "cases", "answers"], cwd=folder, check=True)
        answers = Path(folder, "answers").read_bytes()
    frames, at = [], 0
    for case in cases:
        frame = bytearray(THROWN.size)
        heard = [0] * len(case.kinds)
        for tick in range(THROWN.ticks):
            for which in range(len(case.kinds)):
                rows = struct.unpack_from("<18f2I", answers, at)
                at += 80
                to = THROWN.left + tick * THROWN.tick_size + which * THING_LEFT
                for n in range(4):
                    struct.pack_into("<3f", frame, to + 0x10 * n, *rows[3 * n:3 * n + 3])
                for n, v in enumerate((rows[12:15], rows[15:18])):
                    struct.pack_into("<3f", frame, to + BODY[1] + STATE[1] + 0x30 + 0x10 * n, *v)
                heard[which] += rows[19]
                struct.pack_into("<I", frame, to + BODY[1], 2 if rows[18] else 1)
                struct.pack_into("<I", frame, to + TOLD, heard[which])
        frames.append(bytes(frame))
    return frames


def lives(frame, at, which):
    first = at.left + which * THING_LEFT
    return [After(frame[first + n * at.tick_size:first + n * at.tick_size + THING_LEFT]) for n in range(at.ticks)]


def first_touch(life, thrown):
    """The tick in which a thing first stopped flying free: it no longer goes over the ground as it was `thrown`, or
    does not fall as it did."""
    over = lambda linear, angular: struct.pack("<5f", linear[0], linear[2], *angular)
    before = thrown[1]
    for n, after in enumerate(life):
        if over(after.linear, after.angular) != over(thrown, thrown[4:7]) or before - after.linear[1] < 0.1:
            return n
        before = after.linear[1]
    return len(life)


def in_both_orders(runner, built, job, cases, seed, group):
    """Run the same worlds with different predecessors, keeping the shapes and the heap at the same addresses."""
    forward = runner.run(built, job)
    backward = runner.run(built, replace(job, frames=job.frames[::-1]))
    for n, (case, (a, _), (b, kept)) in enumerate(zip(cases, forward, reversed(backward), strict=True)):
        assert native.keeps(kept, 0), (seed, group, n, kept)
        if a == b:
            continue
        for which in range(len(case.kinds)):
            for tick, (x, y) in enumerate(zip(lives(a, THROWN, which), lives(b, THROWN, which), strict=True)):
                if x.outcome() != y.outcome():
                    raise AssertionError(f"seed {seed}, case {group}/{n}, body {which}, tick {tick}: "
                                         f"{case.what} on {case.yard.what} depends on the order of earlier worlds")
    return forward


def check_thrown(seed, group, original, built, program=None):
    cases, job = make(seed, group, THROWN)
    runner, rows, lines = native.Runner(original=original), [], []
    one = runner.run(original, job(original))
    if program:
        other = [(frame, one[0][1]) for frame in by_crate(program, cases, [frame for frame, _ in one])]
    else:
        other = in_both_orders(runner, built, job(built), cases, seed, group)
    for n, (case, (a, left_a), (b, left_b)) in enumerate(zip(cases, one, other, strict=True)):
        assert native.keeps(left_a, 0) and native.keeps(left_b, 0), (case.what, left_a, left_b)
        for which, kind in enumerate(case.kinds):
            was, now = lives(a, THROWN, which), lives(b, THROWN, which)
            for tick, after in enumerate(now):
                if not all(map(math.isfinite, after.moves("f"))):
                    raise AssertionError(f"seed {seed}, case {group}/{n}, body {which}, tick {tick}: nonfinite motion")
            thrown = struct.unpack_from("<8f", case.frame, THROWN.thing + which * THING_SIZE + 0x60)
            whole = case.frame[THROWN.lengths:THROWN.left] == struct.pack("<I", 50) * THROWN.ticks
            touches = [first_touch(life, thrown) for life in (was, now)]
            touched = min(touches) if whole else 0
            free = next((t for t in range(touched) if was[t].moves() != now[t].moves()), None)
            if free is not None and len(lines) < 4:
                lines.append(f"  case {group}/{n} ({case.what}, {case.yard.what}) parts in free flight, tick {free} of "
                             f"{touched}: {was[free].place} {was[free].linear}, built {now[free].place} {now[free].linear}")
            start = was[max(min(touches) - 1, 0)].place
            ends = []
            for life, touch in zip((was, now), touches):
                end, came = life[-1], life[touch - 1].linear if touch else thrown[:3]
                then = life[min(touch + 1, THROWN.ticks - 1)].linear
                here = max(abs(end.place[0]), abs(end.place[2])) < case.yard.half - 1.0
                under = here and end.place[1] < case.yard.height(end.place[0], end.place[2]) - 0.02
                ends.append(dict(
                    here=here, under=under, dead=math.hypot(*then) < 0.35 * math.hypot(*came), far=math.dist(start, end.place), speed=math.hypot(*end.linear),
                    asleep=next((t for t, after in enumerate(life) if after.activation == 2), None),
                    told=next((t for t, after in enumerate(life) if after.told), None)))
            rows.append(dict(case=f"{group}/{n}/{which}", whole=whole, what=case.what, kind=kind, yard=case.yard.what,
                             touched=touched, touches=touches, free=free is None, was=ends[0],
                             now=ends[1], apart=math.dist(was[-1].place, now[-1].place)))
    return rows, lines


#: a controller's m_islandTag1, which only Bullet's own tick wrote and read
ISLAND = 0x14C


def check_enemies(seed, group, original, built):
    cases, job = make(seed, group, ENEMIES)
    runner, lines, seen = native.Runner(original=original), [], Counter()
    one, other = (runner.run(exe, job(exe)) for exe in (walk.reference(original), built))
    skipped = {i for i, place in enumerate(walk.PLACES[:WALKER_LEFT // 4]) if place in walk.OWN | {ISLAND}}
    marked = walk.PLACES.index(0x204)
    for n, (case, (a, left_a), (b, left_b)) in enumerate(zip(cases, one, other)):
        assert native.keeps(left_a, 0) and native.keeps(left_b, 0), (case.what, left_a, left_b)
        parted = None
        for tick in range(ENEMIES.ticks):
            for who in range(ENEMIES.walkers):
                at = ENEMIES.left + tick * ENEMIES.tick_size + ENEMIES.things * THING_LEFT + who * WALKER_LEFT
                was, now = (struct.unpack_from(f"<{WALKER_LEFT // 4}I", f, at) for f in (a, b))
                seen["parted from an enemy"] += was[marked] >> 8 & 0xFF
                seen["steps"] += 1
                places = [walk.PLACES[i] for i in range(len(was)) if was[i] != now[i] and i not in skipped]
                if places and parted is None:
                    parted = tick, who, places
        if parted:
            seen["cases that part"] += 1
            if len(lines) < 4:
                lines.append(f"  case {group}/{n} ({case.what}) parts at tick {parted[0]}, body {parted[1]}: "
                             f"{[hex(p) for p in parted[2][:8]]}")
    return seen, lines


def part_of(values, part):
    return sorted(values)[min(int(part * len(values)), len(values) - 1)]


def crowd(values):
    return f"{part_of(values, 0.5):.2f} {part_of(values, 0.9):.2f} {max(values):.2f}"


def feels_otherwise(rows):
    """What a player would feel of a kind of throw: how far a grenade goes on, and how often it stops where it lands."""
    for what in ("throw", "lob", "down", "drop"):
        own = [r for r in rows if r["what"] == what]
        far, dead = ([[r[side][key] for r in own] for side in ("was", "now")] for key in ("far", "dead"))
        middles, shares = [part_of(v, 0.5) for v in far], [sum(v) / len(v) for v in dead]
        print(f"  {what:6} stops dead: {shares[0]:.0%} -> {shares[1]:.0%}")
        # a crowd of a few hundred scatters by itself
        room = 0.15 + 2.0 / math.sqrt(len(own))
        if abs(middles[1] - middles[0]) > room * max(middles[0], 1.0):
            yield f"a {what} goes on {middles[1]:.2f} m, not {middles[0]:.2f}"
        if abs(shares[1] - shares[0]) > room / 3:
            yield f"{shares[1]:.0%} of all {what}s stop dead, not {shares[0]:.0%}"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    parser.add_argument("--crate", type=Path, help="throws, an example of crates/physics, in place of a built exe")
    parser.add_argument("--cases", type=int, default=4_800)
    parser.add_argument("--seed", type=int, default=0)
    args = parser.parse_args()
    original = args.original.read_bytes()
    if args.patched or args.crate:
        built = args.patched.read_bytes() if args.patched else original
    else:
        section, late_join = (Path(p).read_bytes() for p in (patch.default_bin("section"), patch.late_join_bin()))
        built = bytes(patch.build(original, "section", section, None, late_join)[0])
    at = patch.file_offset(TICK)
    assert original[at:at + 6] == PROLOGUE and (built == original or built[at] == 0xE9), built[at:at + 6].hex()
    walks = walk.reference(original) if built == original else built       # the check alone, before an exe is built
    groups, wrong = max(1, args.cases // GROUP), []
    with ProcessPoolExecutor(4) as pool:
        thrown = list(pool.map(check_thrown, *zip(*((args.seed, g, original, built, args.crate) for g in range(groups)))))
        met = list(pool.map(check_enemies, *zip(*((args.seed, g, original, walks) for g in range(max(1, groups // 4))))))
    rows = [row for one in thrown for row in one[0]]
    for lines in [one[-1] for one in thrown + met if one[-1]][:6]:
        print("\n".join(lines))
    print(f"{len(rows)} things; ticks in free flight compared: {sum(r['touched'] for r in rows)}")
    if not args.crate:
        print(f"same motion, activation and notices in reverse case order: {len(rows) * THROWN.ticks} body ticks")
    if not all(r["free"] for r in rows):
        wrong.append(f"{sum(not r['free'] for r in rows)} part in free flight")
    for side in ("was", "now"):
        print(f"{side}: {sum(not r[side]['here'] for r in rows)} outside the yard, "
              f"{sum(r[side]['under'] for r in rows)} under the ground inside it")
    lost = [r for r in rows if r["now"]["under"] and not r["was"]["under"]]
    if lost:
        wrong.append(f"{len(lost)} newly under the ground, first at seed {args.seed}, case {lost[0]['case']}")
    rows = [r for r in rows if r["was"]["here"] and r["now"]["here"] and max(r["touches"]) < THROWN.ticks]
    print("median, 90 %, most                n   far from the first touch, m             speed at the end, m/s"
          "                 apart, m")
    for what in sorted({(r["what"], r["kind"]) for r in rows}):
        own = [r for r in rows if (r["what"], r["kind"]) == what]
        far, speed = ([crowd([r[side][key] for r in own]) for side in ("was", "now")] for key in ("far", "speed"))
        print(f"  {' '.join(what):16} {len(own):15} | {far[0]:>17} -> {far[1]:>17} | {speed[0]:>17} -> {speed[1]:>17} | "
              f"{crowd([r['apart'] for r in own])}")
        for whole, label in ((True, "50 ms"), (False, "mixed")):
            some = [r for r in own if r["whole"] == whole]
            if some:
                worst = max(some, key=lambda r: r["apart"])
                print(f"    {label} ({len(some)}): apart {crowd([r['apart'] for r in some])} m, "
                      f"worst at seed {args.seed}, case {worst['case']} ({worst['yard']})")
    wrong += feels_otherwise(rows)
    batteries = [r for r in rows if r["kind"] == BATTERY]
    slept = [[r[side]["asleep"] for r in batteries if r[side]["asleep"] is not None] for side in ("was", "now")]
    print(f"batteries asleep: {len(slept[0])} -> {len(slept[1])} of {len(batteries)}, after ticks "
          f"{' -> '.join(crowd(s) for s in slept if s)}")
    sooner = Counter(r["touches"][1] - r["touches"][0] for r in rows)
    print(f"the first touch, ticks later than the original's: {dict(sooner.most_common(9))}")
    late = Counter(None if None in (r["was"]["told"], r["now"]["told"]) else r["now"]["told"] - r["was"]["told"] for r in rows)
    print(f"the first notice, ticks later than the original's: {dict(late.most_common(9))}")
    seen = sum((one[0] for one in met), Counter())
    print(f"enemies: {dict(seen)}")
    if seen["cases that part"]:
        wrong.append(f"{seen['cases that part']} crowds of enemies part")
    if wrong:
        sys.exit("FAIL: " + "; ".join(wrong))
    print("ok: bit-exact free flight on whole ticks, landing distributions within bounds, enemies part as in the original")


if __name__ == "__main__":
    main()
