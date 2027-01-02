#!/usr/bin/env python3
"""Patch 473 (the Rust walk_step over crates/physics): a body's walk step, bullet_character_controller::updateAction
0x7B730, whole, of the original exe and of the built one, on this machine's CPU (native_run_026g.py):

    python check_walk_step_026g.py <original survarium.exe> [--patched <built exe>] [--bodies <n>] [--others <n>]
                                   [--seed <n>] [--turns] [--settings]

A body is a controller the game's own constructor (0x7B150) makes, in a yard: ground that is level, sloped, bumpy or
missing, and on it boxes, stairs, walls and corners of them, ramps about the steepest slope a body stands on, low
ceilings, spheres, cylinders and capsules that stand, lie or lean, piles of them in one compound, meshes; a body's own
object and things its group does not meet too. Faces answer that they are walked by their slope, walked, or not walked.
It lives 32 steps: it walks, runs, turns, stands, crouches, stands up, sprints, jumps, falls, lands, its ticks whole or
cut in parts of 1 ms and up. Then it is ended.

The game's console variables of a walk (cc_...) are set in both exes before a body and its world are made, in the words
the original's step reads them from: for --bodies bodies as the game's startup.cfg sets them, for --others more each to
values of the body's own (OTHER). A step that took a setting from anywhere but its word parts from the original there.
The built exe reads the words where a physics world is made, so its world is made anew for every body.

Compared after every step, bit for bit: the whole controller but for what its sweeps keep for themselves, the shape
its object was given, the collision group the spotter reads, each landing its owner is told of (its speed, and the
body as it is then), and whether the body is on ground (on_ground 0x7EF90). At the end we also compare the caller's
registers, stack and floating-point modes. Unused fourth floats are skipped.

The built exe is compared with the original with the five changes its players already had, which patch 473 took in
(CHANGES), and with a clean simplex solver (check_object_queries_026g.py says why). And with the margin of its complex
move test's cylinder already the console's when a body is made (MOVE_MARGIN): the original sets cc_move_step_margin on
a shape that still has the margin it was made with, Bullet's 0.04, and takes the difference off the shape's size, so a
body's first such move is by a cylinder of another size than its later ones when the console's is not 0.04. That margin
is in no saved world; Rust's cylinder is the console's from the first (the plan's Differences). With startup.cfg's 0.040
the two are the same.

--turns checks the check: every conditional jump of the step's own code in the original (TURNED) is turned the other way,
one at a time, and the check must tell that exe from the original.

--settings checks it too: for each console variable, the original is run on the --others bodies with that one variable as
startup.cfg sets it, whatever the body asks for (a step that has the setting as a constant), and the check must tell it
from the original."""
import argparse
import math
import random
import struct
import subprocess
import sys
import tempfile
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from dataclasses import dataclass
from pathlib import Path

import check_closest_points_026g as shapes
import check_object_queries_026g as queries
import laid_world_026g as laid
import native_run_026g as native
import patch_026g as patch
from check_object_queries_026g import DATA, FRAME, SSE2_FLAG

UPDATE_ACTION, CONSTRUCTOR, DESTRUCTOR, START, ON_GROUND = 0x7B730, 0x7B150, 0x7B620, 0x7F310, 0x7EF90
PROLOGUE = bytes.fromhex("558bec83e4f0")
#: the physics allocator
ALLOCATOR = 0x1F1D384
#: the word a controller's memory is before it is made
NOBODY_WROTE = 0xCDCDCDCD
CONTROLLER_SIZE, CONTROLLER = 0x2C790, queries.OBJECTS
#: what the engine allocates in a body's life comes from here, and is never given back
HEAP, HEAP_SIZE = CONTROLLER + CONTROLLER_SIZE, 0x400000
#: and what the built exe allocates for its worlds, from here
ROOM, ROOM_SIZE = HEAP + HEAP_SIZE, 0x100000

#: the margin of the complex move test's cylinder (the tester at +5290h, its btCylinderShape at +6070h, m_collisionMargin
#: at +30h): 0.04 from its constructor (0x859CF), then what the last such sweep set (0x85C23)
MOVE_MARGIN = 0x5290 + 0x6070 + 0x30
#: where a controller and its sweeps keep the world they are in (0x7F4A0)
WORLDS = (0x14, 0x5288, 0xB3A8, 0x11438, 0x14498, 0x174F8, 0x1C560, 0x215E8, 0x26668, 0x2C6F8)

#: the game's console variables of a walk, as its startup.cfg sets them: every word the controller's code reads
#: (fields_026g.tsv, walk_settings and the rows after it)
SETTINGS = {
    0xA7AAF8: 0.03, 0xA7AAFC: 0.04, 0xA7AB00: 0.05, 0xA7AB04: 0.8, 0xA7AB08: 0.8, 0xA7AB0C: 2.0, 0xA7AB10: 4.0,
    0xA7AB14: 0.5, 0xA7AB18: 0.05, 0xA7AB1C: 0.5, 0xA7AB20: 1.0, 0xA7AB24: 0.4, 0xA7AB28: 0.5, 0xA7AB2C: 0.1,
    0xA7AB30: 0.1, 0xA7AB34: 3.0, 0xA7AB38: 0.2, 0xA7D5D8: 0.08, 0x21E51D8: 0.57358, 0x21E51DC: 0.70711, 0x1F1D388: 0.0}
FLAGS = {0xA71FA7: 1, 0xA7203E: 1, 0xA7203F: 1, 0xA7206D: 1, 0xA7206E: 1, 0xA7206F: 1, 0xA72106: 1, 0x1F1D335: 0}
#: what a body of --others may have in a number's place; a switch is turned
OTHER = {
    0xA7AAF8: (0.01, 0.1), 0xA7AAFC: (0.02, 0.08), 0xA7AB00: (0.01, 0.2), 0xA7AB04: (0.2, 1.5), 0xA7AB08: (0.3, 0.6, 1.0),
    0xA7AB0C: (0.5, 5.0), 0xA7AB10: (1.0, 8.0), 0xA7AB14: (0.2, 0.9), 0xA7AB18: (0.02, 0.2), 0xA7AB1C: (0.1, 0.9),
    0xA7AB20: (0.5, 2.0), 0xA7AB24: (0.1, 0.8), 0xA7AB28: (0.2, 0.9), 0xA7AB2C: (0.03, 0.5), 0xA7AB30: (0.02, 0.5),
    0xA7AB34: (1.0, 5.0), 0xA7AB38: (0.05, 0.6), 0xA7D5D8: (0.001, 0.3), 0x21E51D8: (0.64279, 0.42262),
    0x21E51DC: (0.76604, 0.57358), 0x1F1D388: (0.05, 0.2)}
assert OTHER.keys() == SETTINGS.keys() and not any(SETTINGS[at] in values for at, values in OTHER.items())
NAMES = {
    0xA7AAF8: "cc_wall_normal_via_ray_offset", 0xA7AAFC: "cc_move_step_margin", 0xA7AB00: "cc_ground_normal_via_ray_offset",
    0xA7AB04: "cc_round_shapes_max_radius", 0xA7AB08: "cc_step_height", 0xA7AB0C: "cc_on_ground_max_vertical_speed",
    0xA7AB10: "cc_max_vertical_speed_to_can_jump", 0xA7AB14: "cc_wall_full_slide_dot", 0xA7AB18: "cc_additional_down_speed",
    0xA7AB1C: "cc_slope_slide_bouncing_factor", 0xA7AB20: "cc_slide_coefficient",
    0xA7AB24: "cc_low_ceiling_slide_bouncing_factor", 0xA7AB28: "cc_blocking_ceiling_normal_max_dot",
    0xA7AB2C: "cc_blocking_ceiling_slide_acceleration", 0xA7AB30: "cc_blocking_ceiling_slide_slowdown",
    0xA7AB34: "cc_min_walk_speed", 0xA7AB38: "cc_already_sliding_on_slope_dp", 0xA7D5D8: "cc_wall_slide_bouncing_factor",
    0x21E51D8: "cc_max_slope_angle_cos", 0x21E51DC: "cc_idle_max_slope_angle_cos",
    0x1F1D388: "cc_impassable_slope_down_slide_offset", 0xA71FA7: "cc_wall_normal_via_ray",
    0xA7203E: "cc_prevent_slope_acceleration", 0xA7203F: "cc_wall_slide", 0xA7206D: "cc_impassable_slope_side_slide",
    0xA7206E: "cc_impassable_slope_down_slide", 0xA7206F: "cc_low_ceiling_slide", 0xA72106: "cc_stand_move_complex_test",
    0x1F1D335: "cc_crouch_move_complex_test"}
assert NAMES.keys() == SETTINGS.keys() | FLAGS.keys()

#: a body's frame: its world, its gravity, the world's objects with their laid proxies (how many, then each pair), the
#: body's own proxy, its sizes, whether it starts crouched, the words set in it at the start, the game's
#: console variables of its walk (SETTINGS' floats, then FLAGS' bytes, a word each); its steps; and after each what it
#: is, the landings told (how many, the last one's speed, the body then), the shape's settings counted, whether it is
#: on ground
STEPS, STEP_SIZE, POKES = 32, 0x34, 48
WORLD, GRAVITY, LAID, PROXY, STANDING, CROUCHING, POKED = 0, 4, 8, 0xC, 0x10, 0x18, 0x20
CONSOLE = POKED + POKES * 8
STEP = CONSOLE + 4 * (len(SETTINGS) + len(FLAGS))
#: what is kept of a controller: from, bytes
KEPT = ((0x20, 0x1F0), (0x2C700, 0x90))
TOLD, TOLD_SIZE = sum(size for _, size in KEPT), 0x54
LEFT_SIZE = TOLD + TOLD_SIZE
LEFT = STEP + STEPS * STEP_SIZE
FRAME_SIZE = LEFT + STEPS * LEFT_SIZE
#: where a landing's body is read: position, velocity, support normal, ceiling push, capsule, flags
HEARD = (0xB0, 0xB4, 0xB8, 0x2C770, 0x2C774, 0x2C778, 0x2C710, 0x2C714, 0x2C718, 0x2C730, 0x2C734, 0x2C738, 0x1D0, 0x1D4,
         0x200, 0x204)
#: the unused fourth floats
FOURTH = {at for at in (0x2C, 0x3C, 0x4C, 0x5C, 0x8C, 0x9C, 0xAC, 0xBC, 0xCC, 0xDC, 0xEC, 0xFC, 0x1DC, 0x2C71C, 0x2C72C,
                        0x2C73C, 0x2C77C)}
#: a controller's words that are addresses, and its ghost's list of what its box meets, which nobody asks: the two exes
#: keep their worlds in other memory
ADDRESSES = {0x138, 0x13C, 0x144, 0x168, 0x184, 0x188, 0x18C, 0x190, 0x1A0}
#: the unused constructor argument beside the side byte
OWN = FOURTH | ADDRESSES | {0x2C780}

#: the program's room, from DATA
CODE_ROOM = 0x2000
IDLE, STEP_END, CLEAN_SOLVER, LANDED, BY_SLOPE, BY_FACE = 0x900, 0x940, 0x9C0, 0xA00, 0xD00, 0xD40

CODE = f"""
bits 32
org {DATA}
frame equ {FRAME}
body equ {CONTROLLER}
    jmp lives
times {queries.AXES_CLASS} - ($ - $$) db 0xCC
    dd 0, 0, 0, 0, 0, {queries.AXES_RAY_TEST}, 0, 0
times {queries.TREES_CLASS} - ($ - $$) db 0xCC
    dd 0, 0, 0, 0, 0, {queries.TREES_RAY_TEST}, 0, 0
lives:
    push ebp
    push ebx
    push esi
    push edi
    mov dword [{SSE2_FLAG}], 1
    mov dword [0xA7AAF0], take
    mov dword [0xA7AAF4], give
    mov dword [heap], {HEAP}
    mov dword [{ALLOCATOR}], allocator
    mov dword [left], {DATA + 0x10000}     ; before the first step nothing is kept
{"".join(f"    mov eax, [frame + {CONSOLE + 4 * n}]" + chr(10) + f"    mov [{at}], eax" + chr(10) for n, at in enumerate(SETTINGS))}
{"".join(f"    mov al, [frame + {CONSOLE + 4 * (len(SETTINGS) + n)}]" + chr(10) + f"    mov [{at}], al" + chr(10) for n, at in enumerate(FLAGS))}
    mov edi, body
    mov ecx, {CONTROLLER_SIZE // 4}
    mov eax, {NOBODY_WROTE:#x}
    rep stosd
    push dword [frame + {GRAVITY}]
    push frame + {CROUCHING}
    push frame + {STANDING}
    push 0
    push 0
    push 0
    push body
    call {CONSTRUCTOR}
    mov eax, body
    push somewhere
    call {START}
    mov eax, [frame + {CONSOLE + 4 * list(SETTINGS).index(0xA7AAFC)}]
    mov [body + {MOVE_MARGIN}], eax     ; the move cylinder's margin is the console's from the first
    push dword [frame + {WORLD}]
    call world_asked
    mov [asked], eax
{"".join(f"    mov [body + {at}], eax" + chr(10) for at in WORLDS)}    mov eax, [frame + {PROXY}]
    mov [body + 0x138], eax
    xor eax, eax                        ; a built exe's has no pairs: who asks them stops
    cmp byte [{laid.MAKE}], 0xE9
    je .no_pairs
    mov eax, pairs                      ; its own until it ends
.no_pairs:
    xchg eax, [body + 0x1A0]
    mov [own_pairs], eax
    cmp byte [{laid.MAKE}], 0xE9
    jne .in_world
    push 0xFFFF                         ; the built exe's world has it as any other
    mov dword [body + 0x138], 0
    push 2
    push body + 0x70
    mov ecx, [asked]
    mov eax, [ecx]
    call [eax + 0x1C]
.in_world:
    xor ecx, ecx
.poke:
    mov eax, [frame + {POKED} + ecx * 8]
    test eax, eax
    jz .poked
    mov edx, [frame + {POKED} + ecx * 8 + 4]
    mov [body + eax], edx
    inc ecx
    cmp ecx, {POKES}
    jb .poke
.poked:
    mov dword [step], frame + {STEP}
    mov dword [left], frame + {LEFT}
.step:
    mov esi, [step]
    lea edi, [body + 0x20]
    lea esi, [esi + 4]
    mov ecx, 8
    rep movsd                           ; the walk and the air control
    mov eax, [esi]
    mov [body + 0x200], al              ; the crouch key
    mov [body + 0x201], ah              ; the crouch asked for
    shr eax, 16
    mov [body + 0x204], al              ; sprints
    mov [body + 0x205], ah              ; meets a player
    mov eax, [esi + 4]
    mov [body + 0x2C70C], al            ; jumps
    mov eax, [step]
    push dword [eax]
    push dword [asked]
    mov ecx, body
    call {UPDATE_ACTION}
    mov edi, [left]
    lea esi, [body + {KEPT[0][0]}]
    mov ecx, {KEPT[0][1] // 4}
    rep movsd
    lea esi, [body + {KEPT[1][0]}]
    mov ecx, {KEPT[1][1] // 4}
    rep movsd
    mov ecx, [body + 0x70 + 0xF8]      ; the ghost's user, the hit object (controller + 4)
    mov eax, [ecx]
    call [eax]                          ; get_collision_group, as the spotter asks it at 0x2D8832
    movzx eax, ax
    mov [edi + {TOLD_SIZE - 8}], eax
    mov eax, body
    call {ON_GROUND}
    movzx eax, al
    mov [edi + {TOLD_SIZE - 4}], eax
    add dword [step], {STEP_SIZE}
    add dword [left], {LEFT_SIZE}
    cmp dword [step], frame + {LEFT}
    jb .step
    cmp byte [{laid.MAKE}], 0xE9
    jne .out_of_world
    push body + 0x70
    mov ecx, [asked]
    mov eax, [ecx]
    call [eax + 0x20]
.out_of_world:
    mov eax, [own_pairs]
    mov [body + 0x1A0], eax
    mov edi, body
    call {DESTRUCTOR}
    cmp byte [{laid.MAKE}], 0xE9
    jne .ended
    push dword [frame + {WORLD}]        ; the built exe's world ends with its body: the next body's is made under the
    call world_done                     ; console variables of its own
    mov eax, [frame + {WORLD}]
    mov dword [eax + {laid.OWN}], 0
    mov esi, [frame + {LAID}]
    mov ecx, [esi]
.laid:                                  ; and its objects have their laid proxies again, which say their groups
    dec ecx
    js .ended
    mov eax, [esi + 4 + ecx * 8]
    mov edx, [esi + 8 + ecx * 8]
    mov [eax + 0xC8], edx
    jmp .laid
.ended:
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret
times {IDLE} - ($ - $$) db 0xCC
idle:                                   ; a part of a tick is idle as its tick would be: the walk at its pace
    mov eax, [ebp]
    movss xmm1, [eax + 8]
    divss xmm1, [edx + 0x2C704]
    mulss xmm1, xmm1
    movss xmm2, [esp + 0x0C]
    divss xmm2, xmm1
    movss [esp + 0x0C], xmm2
    mov eax, [esp + 0x0C]
    and eax, 0x7FFFFFFF
    jmp 0x7C82C
times {STEP_END} - ($ - $$) db 0xCC
step_end:                               ; a step that ends nowhere ends where it began
%assign lane 0
%rep 3
    mov eax, [edi + 0xB0 + lane]
    and eax, 0x7F800000
    cmp eax, 0x7F800000
    je .nowhere
%assign lane lane + 4
%endrep
.back:
    pop edi
    pop esi
    pop ebx
    mov esp, ebp
    jmp 0x7C7DC
.nowhere:
    jmp nowhere
times {CLEAN_SOLVER} - ($ - $$) db 0xCC
    push eax                            ; in front of the closest points: a simplex solver without a past
    push ecx
    push edi
    mov edi, [esp + 16]
    mov edi, [edi + 0x24]
    xor eax, eax
    mov ecx, {shapes.THRESHOLD} / 4
    rep stosd
    pop edi
    pop ecx
    pop eax
    db {", ".join(hex(b) for b in shapes.PROLOGUE)}
    jmp {shapes.CLOSEST_POINTS + len(shapes.PROLOGUE)}
times {LANDED} - ($ - $$) db 0xCC
landed: dd 0, .told                     ; the owner's delegate: its manager and what it calls (functor, speed)
.told:
    mov ecx, [left]
    inc dword [ecx + {TOLD}]
    mov eax, [esp + 8]
    mov [ecx + {TOLD} + 4], eax
{"".join(f"    mov eax, [body + {at}]" + chr(10) + f"    mov [ecx + {TOLD + 8 + n * 4}], eax" + chr(10) for n, at in enumerate(HEARD))}
    or eax, -1
    or ecx, eax
    or edx, eax
    ret
nowhere:
%assign lane 0
%rep 3
    mov eax, [edi + 0x50 + lane]
    mov [edi + 0xB0 + lane], eax
    mov [edi + 0x40 + lane], eax        ; read by nobody; the original rounds what is no number to garbage
%assign lane lane + 4
%endrep
    jmp step_end.back
pairs: dd pairs_class                   ; the original object's pairs: how often a shape was set is counted
pairs_class: times 9 dd 0
    dd .start_over
.start_over:
    mov ecx, [left]
    inc dword [ecx + {TOLD} + 8 + {len(HEARD)} * 4]
    ret 8
allocator: dd .class
.class: times 4 dd 0
    dd .take, 0, .give
.give:                                  ; (memory, what, function, line)
    ret 16
.take:
    push dword 0
    push dword [esp + 8]
    call take
    add esp, 8
    ret 20
take:                                   ; Bullet's allocator: (bytes, alignment)
    mov eax, [heap]
    mov ecx, [esp + 4]
    add ecx, 15
    and ecx, -16
    add [heap], ecx
    cmp dword [heap], {HEAP + HEAP_SIZE}
    ja .full
give:
    ret
take.full: ud2
heap: dd 0
asked: dd 0
step: dd 0
own_pairs: dd 0
left: dd 0
align 16, db 0
somewhere: dd 1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 0
times {BY_SLOPE} - ($ - $$) db 0xCC
by_slope: times 4 dd 0                  ; what an object is in the game: its material and how a face is walked
    dd material, .walked
.walked:
    xor eax, eax
    ret 8
times {BY_FACE} - ($ - $$) db 0xCC
by_face: times 4 dd 0
    dd material, .walked
.walked:
    imul eax, [esp + 4], 0x9E3779B1
    imul ecx, ecx, 0x85EBCA6B
    xor eax, ecx
    movzx ecx, byte [esp + 8]
    neg ecx
    and ecx, 0x5BD1E995
    xor eax, ecx
    shr eax, 28
    movzx eax, byte [walks + eax]
    ret 8
walks: db 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2
material:
    mov eax, [esp + 4]
    ret 8
{laid.code(ROOM, ROOM_SIZE)}"""


def jump(to):
    return (lambda at: b"\xE9" + struct.pack("<i", DATA + to - at - 5))


#: what the original's players already had and patch 473 took in: where, its bytes, the bytes then
CHANGES = (
    # patch 72: a fall gains the speed of the step's own time
    (0x7E6E6, "f30f108308c70200f30f109b04c70200", "8d8304c70200f30f104004eb59cccccc"),
    (0x7E720, "f30f109b70c70200f30f5cd9f30f108b74c70200f30f5ccaf30f118b74c70200"
              "f30f108b78c70200f30f5cc8f30f119b70c70200f30f118b78c70200",
     "f30f10586cf30f5cd9f30f104870f30f5ccaf30f114870f30f104874f30f5cc8"
     "f30f11586cf30f114874eb108b4d00f30f105908f30f5d18eb9ccccc"),
    # patch 166: a part of a tick moves a body at rest
    (0x7B76B, "7b3c", "eb3c"),
    # patch 168: a part of a tick is idle as its tick would be
    (0x7C823, "8b44240c25ffffff7f", jump(IDLE)(0x7C823).hex() + "90909090"),
    # patch 118: a step that ends nowhere ends where it began
    (0x7C7D7, "5f5e5b8be5", jump(STEP_END)(0x7C7D7).hex()),
    # its closest points start without a past
    (shapes.CLOSEST_POINTS, shapes.PROLOGUE.hex()[:10], jump(CLEAN_SOLVER)(shapes.CLOSEST_POINTS).hex()),
)

#: the step's own code in the original, but for its caches': player_step, the steps, the slides, the sweeps, their callbacks
TURNED = ((0x7B7F0, 0x7EF90), (0x7F7B0, 0x7F7F0), (0x83FD0, 0x85310), (0x85A90, 0x86760), (0x868D0, 0x86E80),
          (0x873C0, 0x87640), (0x87B40, 0x87D50), (0x88280, 0x88830), (0x88C90, 0x88F20), (0x894D0, 0x89F00))


# --- the yards

@dataclass
class Yard:
    at: int
    middle: tuple
    #: what stands in it: where from the middle, how far it reaches
    things: list
    ground: object
    #: the places under a low ceiling
    low: list
    #: the proxy of the body's own object
    own: int
    #: its objects, each with its laid proxy; and where that list is in the memory (how many, then each pair)
    objects: list
    laid: int = 0


@dataclass
class Thing:
    """An object that will be placed: a shape's address, its place, half the box about it."""
    shape: int
    place: tuple
    half: tuple


def yaw(angle):
    c, s = math.cos(angle), math.sin(angle)
    return ((c, 0.0, s), (0.0, 1.0, 0.0), (-s, 0.0, c))


def tilt(angle):
    c, s = math.cos(angle), math.sin(angle)
    return ((1.0, 0.0, 0.0), (0.0, c, -s), (0.0, s, c))


def reach_of(basis, half):
    return tuple(sum(abs(row[k]) * half[k] for k in range(3)) + 0.05 for row in basis)


def shape_of(kind, half):
    """A shape of the game's about a box of these halves (its margin inside, as the game makes them)."""
    x, y, z = half
    if kind == shapes.SPHERE:
        return shapes.Shape(shapes.SPHERE, (x, x, x), x), (x, x, x)
    if kind == shapes.CAPSULE:
        return shapes.Shape(shapes.CAPSULE, (x, y, x), x), (x, y + x, x)
    within = [max(h - 0.04, 0.0) for h in ((x, y, x) if kind == shapes.CYLINDER else half)]
    return shapes.Shape(kind, within, 0.04), tuple(w + 0.04 for w in within)


def flat_mesh(rng, memory, triangles, size):
    return queries.mesh(memory, triangles, size, rng.choice((0.04, 0.04, 0.0))).at


def box_corners(half):
    x, y, z = half
    v = [(i, j, k) for i in (-x, x) for j in (-y, y) for k in (-z, z)]
    faces = ((0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3))
    return [[v[f[i]] for i in t] for f in faces for t in ((0, 1, 2), (0, 2, 3))]


def solid(rng, memory, half, kind=None):
    """A solid's shape: a primitive, or a mesh of its faces."""
    if kind is None and rng.random() < 0.35:
        return flat_mesh(rng, memory, box_corners(half), max(half)), half
    shape, half = shape_of(shapes.BOX if kind is None else kind, half)
    return memory.put(shape.bytes()), half


STEEPEST = math.degrees(math.acos(0.57358))


def slope(rng):
    return math.radians(rng.choice((5, 15, 30, 44, 46, STEEPEST - 0.5, STEEPEST - 0.01, STEEPEST + 0.01, STEEPEST + 0.5, 60,
                                    70, 80, 88, rng.uniform(0, 90))))


def ground(rng, memory):
    """(its shape or None, how high it is at a place)."""
    pick = rng.random()
    if pick < 0.08:
        return None, lambda x, z: 0.0
    rough, lean, cells = 0.0, (0.0, 0.0), rng.choice((1, 6, 12))
    if pick > 0.45:
        rough, cells = rng.choice((0.02, 0.1, 0.4, 1.0)), rng.choice((12, 20))
    if pick > 0.75:
        lean = tuple(math.tan(rng.uniform(-1, 1)) * rng.choice((0.2, 0.6, 1.0)) for _ in range(2))
    side = 24.0 / cells
    heights = {(i, k): lean[0] * (i * side - 12) + lean[1] * (k * side - 12) + rng.uniform(-rough, rough)
               for i in range(cells + 1) for k in range(cells + 1)}
    corner = lambda i, k: (i * side - 12, heights[i, k], k * side - 12)
    triangles = [t for i in range(cells) for k in range(cells)
                 for t in ([corner(i, k), corner(i, k + 1), corner(i + 1, k)],
                           [corner(i + 1, k), corner(i, k + 1), corner(i + 1, k + 1)])]

    def height(x, z):
        i, k = (min(max(int((v + 12) / side), 0), cells - 1) for v in (x, z))
        u, w = (x + 12) / side - i, (z + 12) / side - k
        if u + w <= 1:
            return heights[i, k] + u * (heights[i + 1, k] - heights[i, k]) + w * (heights[i, k + 1] - heights[i, k])
        return heights[i + 1, k + 1] + (1 - u) * (heights[i, k + 1] - heights[i + 1, k + 1]) \
            + (1 - w) * (heights[i + 1, k] - heights[i + 1, k + 1])
    return flat_mesh(rng, memory, triangles, 12.0), height


def something(rng, memory, height):
    """What stands at one place of a yard."""
    x, z = rng.uniform(-8, 8), rng.uniform(-8, 8)
    y, facing, out = height(x, z), yaw(rng.uniform(-math.pi, math.pi)), []

    def put(shape, half, at, turned=shapes.IDENTITY):
        basis = queries.times(facing, turned)
        moved = [sum(facing[r][k] * at[k] for k in range(3)) for r in range(3)]
        out.append(Thing(shape, (basis, (x + moved[0], y + moved[1], z + moved[2])), reach_of(basis, half)))

    what = rng.choice(("box", "box", "stairs", "stairs", "wall", "corner", "ramp", "ramp", "ceiling", "ceiling", "round",
                       "round", "pile", "lean", "plank"))
    if what == "box":
        half = [rng.uniform(0.2, 1.5), rng.choice((0.05, 0.2, 0.39, 0.4, 0.41, 0.6, 1.5)), rng.uniform(0.2, 1.5)]
        put(*solid(rng, memory, half), (0.0, half[1], 0.0))
    elif what == "stairs":
        rise, run = rng.choice((0.1, 0.17, 0.3, 0.45, 0.7)), rng.choice((0.25, 0.4, 0.8))
        shape, half = solid(rng, memory, [1.0, rise / 2, run / 2])
        for n in range(6):
            put(shape, half, (0.0, rise * (n + 0.5), run * n))
    elif what in ("wall", "corner"):
        half = [rng.uniform(0.6, 3.0), rng.uniform(0.5, 1.6), rng.choice((0.05, 0.2))]
        shape, box = solid(rng, memory, half)
        leans = tilt(math.radians(rng.choice((0.0, 0.0, 0.0, 3.0, -3.0, 20.0, -20.0))))
        put(shape, box, (0.0, half[1], 0.0), leans)
        if what == "corner":
            angle = rng.uniform(0.3, 2.8)
            put(shape, box, (half[0] * math.cos(angle), half[1], -half[0] * math.sin(angle)), yaw(angle))
    elif what == "ramp":
        angle, half = slope(rng), [1.2, 0.1, rng.uniform(1.0, 3.0)]
        put(*solid(rng, memory, half), (0.0, half[2] * math.sin(angle), 0.0), tilt(-angle))
    elif what == "ceiling":
        half = [rng.uniform(0.5, 2.0), 0.15, rng.uniform(0.5, 2.0)]
        leans = tilt(math.radians(rng.choice((0.0, 0.0, 10.0, 30.0, 50.0))))
        above = rng.choice((1.15, 1.3, 1.6, rng.uniform(0.9, 2.1)))
        put(*solid(rng, memory, half), (0.0, above + half[1], 0.0), leans)
    elif what == "round":
        radius = rng.choice((0.05, 0.1, 0.3, 0.6, 0.79, 0.81, 1.2))
        kind = rng.choice((shapes.SPHERE, shapes.CYLINDER, shapes.CAPSULE))
        shape, half = shape_of(kind, (radius, rng.choice((0.05, 0.3, 1.0)), radius))
        lies = tilt(rng.choice((0.0, math.pi / 2, rng.uniform(0, math.pi))))
        put(memory.put(shape.bytes()), half, (0.0, radius * rng.uniform(-0.5, 1.0), 0.0), lies)
    elif what == "pile":
        children = []
        for n in range(rng.randint(2, 7)):
            half = [rng.uniform(0.1, 0.8) for _ in range(3)]
            kind = rng.choice((shapes.BOX, shapes.BOX, shapes.SPHERE, shapes.CYLINDER, shapes.CAPSULE))
            shape, half = shape_of(kind, half)
            place = queries.times(yaw(rng.uniform(-3, 3)), tilt(rng.choice((0.0, 0.0, math.pi / 2, 0.4)))), \
                [rng.uniform(-1, 1), rng.uniform(0, 1.2), rng.uniform(-1, 1)]
            children.append((place, memory.put(shape.bytes())))
        if rng.random() < 0.5:                                             # a model's mesh is its last child
            half = [rng.uniform(0.2, 1.0) for _ in range(3)]
            children.append((queries.HERE, flat_mesh(rng, memory, box_corners(half), 1.0)))
        put(queries.compound(memory, children, 2.0).at, (3.0, 3.0, 3.0), (0.0, 0.0, 0.0))
    elif what == "lean":
        half = [rng.uniform(0.1, 0.8) for _ in range(3)]
        put(*solid(rng, memory, half), (0.0, rng.uniform(0.0, 0.8), 0.0), shapes.basis(rng))
    else:
        put(*solid(rng, memory, [0.12, 0.05, 2.0]), (0.0, rng.uniform(0.2, 2.0), 0.0))
    return out, what == "ceiling"


def yard(rng, memory):
    middle = rng.choice(((0.0, 0.0, 0.0), [queries.f32(rng.uniform(-300, 300)) for _ in range(3)]))
    floor, height = ground(rng, memory)
    placed = [[Thing(floor, queries.HERE, (12.5, 30.0, 12.5))]] if floor else []
    stands = [something(rng, memory, height) for _ in range(rng.choice((2, 6, 14)))]
    spots = [spot for spot, _ in stands]
    boxes, proxies, objects = [], [], []
    for thing in [t for spot in placed + spots for t in spot]:
        at = tuple(a + m for a, m in zip(thing.place[1], middle))
        proxy = memory.put(b"", 0x10)
        user = memory.put(struct.pack("<I", DATA + (BY_FACE if rng.random() < 0.4 else BY_SLOPE)))
        made = memory.put(queries.object_of((thing.place[0], at), proxy, thing.shape, user))
        group, mask = rng.choice(((2, 0xFFFF),) * 8 + ((2, 0xFFFB), (1, 0xFFFF), (4, 0xFFFF)))
        memory.data[proxy - DATA:proxy - DATA + 8] = struct.pack("<I2H", made, group, mask)
        proxies.append(proxy)
        objects += [made, proxy]
        boxes.append(([a - h for a, h in zip(at, thing.half)], [a + h for a, h in zip(at, thing.half)]))
    own = memory.put(struct.pack("<I2H", CONTROLLER + 0x70, 2, 0xFFFF), 0x10)
    proxies.append(own)
    boxes.append(([m - 40.0 for m in middle], [m + 40.0 for m in middle]))
    boxes = [laid.box(*box) for box in boxes]
    moved = rng.randint(0, len(boxes))
    at = queries.laid_world(memory, *((queries.shaped(rng, len(b), "random") if b else None, b, p) for b, p in (
        (boxes[:moved], proxies[:moved]), (boxes[moved:], proxies[moved:]))), joins_later=own)
    return Yard(at, tuple(middle), [rng.choice(spot).place[1] for spot in spots], height,
                [spot[0].place[1] for spot, low in stands if low], own, objects)


# --- the bodies

@dataclass
class Body:
    what: str
    frame: bytes


def parts(rng, how):
    """A tick's steps, ms."""
    if how == "whole":
        return [50]
    if how == "cut":
        first = rng.randint(1, 49)
        return [first, 50 - first]
    out, rest = [], 50
    while rest:
        out.append(min(rest, rng.choice((1, 1, 2, 5, 17))))
        rest -= out[-1]
    return out


def console(values=SETTINGS, flags=FLAGS):
    """The console variables of a walk as a body's frame has them."""
    return struct.pack(f"<{len(values)}f", *values.values()) + struct.pack(f"<{len(flags)}I", *flags.values())


def other_console(rng):
    """Console variables of a body's own: some of them, or all, are not startup.cfg's."""
    values, flags = dict(SETTINGS), dict(FLAGS)
    places = list(SETTINGS) + list(FLAGS)
    for at in rng.sample(places, rng.choice((1, 1, 2, 4, len(places)))):
        if at in flags:
            flags[at] ^= 1
        else:
            values[at] = rng.choice(OTHER[at])
    return console(values, flags)


def body(rng, yards, walks_by=console()):
    around, f32 = rng.choice(yards), queries.f32
    standing = rng.choice(((0.76, 1.8), (0.76, 1.8), (0.7, 1.75), (0.5, 1.2)))
    crouching = (standing[0], rng.choice((1.1, 1.1, 0.9)))
    starts_crouched = rng.random() < 0.2
    tall = (crouching if starts_crouched else standing)[1]
    toward = rng.choice(around.things)
    far, angle = rng.choice((0.3, 1.0, 2.0, 4.0)) * rng.uniform(0.5, 1.5), rng.uniform(-math.pi, math.pi)
    x, z = toward[0] + far * math.sin(angle), toward[2] + far * math.cos(angle)
    above = rng.choice((0.0, 0.0, 0.0, 0.001, 0.02, 0.3, 1.0, 4.0, -0.05, max(toward[1] - around.ground(x, z), 0.0) + 0.5))
    stays_low = bool(around.low) and rng.random() < 0.25                   # crouched under a ceiling, the key let go
    if stays_low:
        under = rng.choice(around.low)
        starts_crouched, tall = True, crouching[1]
        x, z, above = under[0] + rng.uniform(-0.4, 0.4), under[2] + rng.uniform(-0.4, 0.4), rng.choice((0.0, 0.02))
    pokes = {}

    def poke(at, *values):
        for n, value in enumerate(values):
            pokes[at + 4 * n] = struct.unpack("<I", struct.pack("<f", value))[0]
    poke(0xB0, *(m + v for m, v in zip(around.middle, (x, around.ground(x, z) + tall / 2 + above, z))))
    if rng.random() < 0.3:                                                 # an object that is turned, as a player's
        basis = yaw(rng.uniform(-3, 3))
        for r in range(3):
            poke(0x80 + 16 * r, *basis[r])
    if starts_crouched:
        width, height = map(f32, crouching)
        poke(0x1D0, width * 0.5, f32(height - width) * 0.5, width * 0.5)
        pokes[0x200] = 1 << 24                                             # its capsule is, and it may not stand up yet
    what = "from rest"
    if rng.random() < 0.5:
        what = "on its way"
        down = rng.choice((0.0, 0.5, 2.5, 6.0, 25.0))
        poke(0x2C770, *(rng.uniform(-1, 1) * rng.choice((0.0, 1.0, 5.0)) - (down if k == 1 else 0.0) for k in range(3)))
        normal = shapes.direction(rng)
        poke(0x2C710, normal[0], abs(normal[1]), normal[2])
    if rng.random() < 0.1:
        poke(0x2C730, *(rng.uniform(-1, 1) for _ in range(3)))
        poke(0x2C720, *shapes.direction(rng))
    if rng.random() < 0.8:                                                 # an owner who wants to be told of landings
        pokes[0x2C748] = DATA + LANDED
        poke(0x2C740, rng.choice((0.0, 1.0, 3.0, 9.0)))
    if rng.random() < 0.02:
        what = "broken numbers"
        poke(rng.choice((0x2C770, 0x2C774, 0x2C778)), rng.choice((math.nan, math.inf, -math.inf)))
    head = (struct.pack("<IfII", around.at, 9.8, around.laid, around.own) + struct.pack("<4f", *standing, *crouching)
            + b"".join(struct.pack("<2I", *p) for p in pokes.items()))
    assert len(pokes) < POKES
    head += bytes(CONSOLE - len(head)) + walks_by
    assert len(head) == STEP

    speed, heading = rng.choice((0.0, 0.9, 1.4, 3.0, 4.5, 6.2)), angle + math.pi + rng.gauss(0, 0.4)
    how = rng.choice(("whole", "whole", "cut", "bits"))
    jump_at = rng.randrange(60) if rng.random() < 0.5 else 99
    if stays_low and rng.random() < 0.6:
        speed = 0.0
    crouches, sprints, meets, tick, steps = starts_crouched and not stays_low, rng.random() < 0.3, rng.random() < 0.1, 0, []
    while len(steps) < STEPS:
        if rng.random() < 0.12:
            heading += rng.gauss(0, 1.5)
        if rng.random() < 0.06:
            speed = rng.choice((0.0, 0.0, 1.4, 4.5, 6.2, 0.05))
        if rng.random() < 0.08:
            crouches = not crouches
        jumping = jump_at <= tick < jump_at + 11
        for ms in parts(rng, how):
            dt = f32(ms * 0.001) if ms != 50 else f32(0.05)
            up = (4.2 - 0.8 * (tick - jump_at)) if jumping else 0.0
            walk = (speed * math.sin(heading) * dt, up * dt, speed * math.cos(heading) * dt)
            air = (math.sin(heading), 0.0, math.cos(heading)) if jumping and rng.random() < 0.5 else (0.0,) * 3
            asks = crouches if rng.random() < 0.9 else not crouches
            steps.append(struct.pack("<f4f4f4BI", dt, *walk, 0.0, *air, 0.0, crouches, asks, sprints, meets, jumping)
                         + bytes(STEP_SIZE - 0x2C))
        tick += 1
    made = head + b"".join(steps[:STEPS]) + bytes(STEPS * LEFT_SIZE)
    assert len(made) == FRAME_SIZE
    return Body(f"{what}, ticks {how}", made)


# --- the runs

def reference(original):
    for change in CHANGES:
        original = queries.turned(original, *change)
    return original


PLACES = [at for start, size in KEPT for at in range(start, start + size, 4)] + ["landings told", "speed told"] \
    + [f"told {at:X}" for at in HEARD] + ["shape set", "spot group", "on ground"]
assert len(PLACES) * 4 == LEFT_SIZE


def words_of(frame, n):
    at = LEFT + n * LEFT_SIZE
    return shapes.numbers(frame[at:at + LEFT_SIZE])


def first_difference(one, other):
    """(step, the places) where two bodies' lives part; None where they do not. What the first never wrote is no part of
    it."""
    if one[LEFT:] == other[LEFT:]:
        return None
    for n in range(STEPS):
        a, b = words_of(one, n), words_of(other, n)
        if a != b:
            # how often a step sets the shape is the engine's own business: the shape is compared
            places = [PLACES[i] for i in range(len(PLACES))
                      if a[4 * i:4 * i + 4] not in (b[4 * i:4 * i + 4], struct.pack("<I", NOBODY_WROTE))
                      and PLACES[i] not in OWN and PLACES[i] != "shape set"]
            if places:
                return n, places
    return None


def look(frame, n, places):
    a = words_of(frame, n)
    return [f"{struct.unpack_from('<f', a, 4 * PLACES.index(p))[0]:.7g}" for p in places[:8]]


GROUP = 250


def make(seed, group, others=False):
    """A group's bodies, and their job for an exe. `others`: each walks by console variables of its own."""
    rng, memory = random.Random(f"{seed} {group}"), queries.Memory(CODE, CODE_ROOM)
    assert (memory.put(b"", CONTROLLER_SIZE), memory.put(b"", HEAP_SIZE), memory.put(b"", ROOM_SIZE)) == (CONTROLLER, HEAP, ROOM)
    yards = [yard(rng, memory) for _ in range(25)]
    for one in yards:                                                      # behind the yards, which stay where they were
        one.laid = memory.put(struct.pack(f"<{1 + len(one.objects)}I", len(one.objects) // 2, *one.objects))
    if others:
        own = random.Random(f"{seed} {group} console")
        bodies = [body(rng, yards, other_console(own)) for _ in range(GROUP)]
    else:
        bodies = [body(rng, yards) for _ in range(GROUP)]
    return bodies, lambda exe, frames=None: native.Job(DATA, (), DATA, memory.made(exe), FRAME,
                                                       [b.frame for b in bodies] if frames is None else frames)


def check(seed, group, others, original, built):
    bodies, job = make(seed, group, others)
    runner, lines, fine = native.Runner(), [], True
    clean, ours = runner.run(reference(original), job(original)), runner.run(built, job(built))
    apart, seen = Counter(), Counter()
    for n, (one, (a, left_a), (b, left_b)) in enumerate(zip(bodies, clean, ours)):
        for step in range(STEPS):
            at = LEFT + step * LEFT_SIZE
            word = lambda place: struct.unpack_from("<I", a, at + 4 * PLACES.index(place))[0]
            seen["steps"] += 1
            seen["on ground"] += word("on ground")
            seen["landings told"] += word("landings told")
            seen["steps skipped"] += not word("shape set")
            seen["crouched"] += word(0x200) >> 24 & 1
        parted = first_difference(a, b)
        if parted or not native.keeps(left_a, 0) or not native.keeps(left_b, 0):
            fine = False
            step, places = parted or (-1, ["registers"])
            apart[one.what] += 1
            if apart.total() <= 4:
                lines.append(f"  body {group}/{n} ({one.what}) parts at step {step}: "
                             f"{[p if isinstance(p, str) else hex(p) for p in places[:8]]} "
                             + (f"{look(a, step, places)}, built {look(b, step, places)}" if parted else f"{left_a} {left_b}"))
    return seen, apart, lines, fine


def jumps(original):
    """Every conditional jump of the step's own code: (where, its bytes, the bytes turned)."""
    out = []
    for start, end in TURNED:
        with tempfile.NamedTemporaryFile() as code:
            at = patch.file_offset(start)
            code.write(original[at:at + end - start])
            code.flush()
            listing = subprocess.run(["ndisasm", "-b", "32", "-o", hex(start), code.name], capture_output=True, text=True,
                                     check=True).stdout
        for line in listing.splitlines():
            where, code_bytes, name = (line.split(None, 2) + ["", ""])[:3]
            va = int(where, 16) if not where.startswith("-") else 0
            if name.startswith("j") and not name.startswith("jmp") and va:
                was = code_bytes.lower()
                now = was[:3] + f"{int(was[3], 16) ^ 1:x}" + was[4:] if was.startswith("0f") else \
                    was[0] + f"{int(was[1], 16) ^ 1:x}" + was[2:]
                out.append((va, was, now))
    return out


def turn(seed, group, original, sites):
    """Which of `sites` this group's bodies tell when turned."""
    bodies, job = make(seed, group)
    runner = native.Runner(seconds=40)
    base = reference(original)
    job = job(original)
    expected = runner.run(base, job)
    told = []
    for site in sites:
        try:
            got = runner.run(queries.turned(base, *site), job)
        except (RuntimeError, subprocess.TimeoutExpired):                  # it crashed, or never came back: told
            told.append(site[0])
            continue
        if any(first_difference(a, b) for (a, _), (b, _) in zip(expected, got)):
            told.append(site[0])
    return told


def as_startup_cfg(frame, place):
    """A body's frame with one console variable as startup.cfg sets it."""
    n = (list(SETTINGS) + list(FLAGS)).index(place)
    at = CONSOLE + 4 * n
    return frame[:at] + console()[4 * n:4 * n + 4] + frame[at + 4:]


def constant(seed, group, original, places):
    """For each of `places`, how many of this group's bodies tell a step that has that console variable as a constant (as
    startup.cfg sets it) from the original, and how many ask for another value of it."""
    bodies, job = make(seed, group, True)
    runner, base = native.Runner(seconds=40), reference(original)
    expected = runner.run(base, job(original))
    out = {}
    for place in places:
        frames = [as_startup_cfg(b.frame, place) for b in bodies]
        got = runner.run(base, job(original, frames))
        out[place] = (sum(bool(first_difference(a, b)) for (a, _), (b, _) in zip(expected, got)),
                      sum(frame != b.frame for frame, b in zip(frames, bodies)))
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    parser.add_argument("--bodies", type=int, default=8_000)
    parser.add_argument("--others", type=int, default=2_000, help="more bodies, each with console variables of its own")
    parser.add_argument("--seed", type=int, default=473)
    parser.add_argument("--turns", action="store_true")
    parser.add_argument("--settings", action="store_true")
    args = parser.parse_args()
    original = args.original.read_bytes()
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section, late_join = (Path(p).read_bytes() for p in (patch.default_bin("section"), patch.late_join_bin()))
        built = bytes(patch.build(original, "section", section, None, late_join)[0])
    at = patch.file_offset(UPDATE_ACTION)
    assert original[at:at + 6] == PROLOGUE and (built == original or built[at] == 0xE9), built[at:at + 6].hex()
    if built == original:                                                  # the check alone, before an exe is built
        built = reference(original)
    groups, others = max(1, args.bodies // GROUP), args.others // GROUP
    with ProcessPoolExecutor(4) as pool:
        if args.settings:
            places, told, asked = list(SETTINGS) + list(FLAGS), Counter(), Counter()
            for some in pool.map(constant, *zip(*((args.seed, groups + g, original, places[k::4])
                                                  for g in range(others) for k in range(4)))):
                for place, (parted, asks) in some.items():
                    told[place] += parted
                    asked[place] += asks
            for place in places:
                print(f"{NAMES[place]} [{place:#X}]: {told[place]} of {asked[place]} bodies that ask for another value tell "
                      "a constant from the original")
            untold = [NAMES[place] for place in places if not told[place]]
            if untold:
                sys.exit(f"FAIL: a constant in place of {', '.join(untold)} is not told")
            print(f"ok: each of the {len(places)} console variables, as a constant, is told from the original")
            return
        if args.turns:
            sites, untold = jumps(original), None
            for group in range(groups):
                left = sites if untold is None else [s for s in sites if s[0] in untold]
                told = pool.map(turn, *zip(*((args.seed, group, original, left[k::4]) for k in range(4))))
                untold = {s[0] for s in left} - {va for some in told for va in some}
                print(f"group {group}: {len(untold)} of {len(sites)} turned jumps not told", flush=True)
            print("not told:", " ".join(f"{va:X}" for va in sorted(untold)))
            return
        done = list(pool.map(check, *zip(*((args.seed, g, g >= groups, original, built) for g in range(groups + others)))))
    seen, apart = sum((d[0] for d in done), Counter()), sum((d[1] for d in done), Counter())
    print(f"{groups * GROUP} bodies as startup.cfg sets the console variables of a walk and {others * GROUP} with their own: "
          f"{dict(seen)}")
    for lines in [d[2] for d in done if d[2]][:8]:
        print("\n".join(lines))
    if not all(d[3] for d in done):
        sys.exit(f"FAIL: {apart.total()} bodies part from the original's: {dict(apart)}")
    print("ok: every body lives in the built exe as in the original, bit for bit")


if __name__ == "__main__":
    main()
