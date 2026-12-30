#!/usr/bin/env python3
"""Patch 476 (the Rust world_contents over crates/physics): what is in a physics world, of the original exe and of the
built one, on this machine's CPU (native_run_026g.py):

    python check_world_contents_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

Each case is a world the game's own functions make, and a row of what a match does to it: things that stand and bodies
with a mass are put in (0x758B0), taken out (0x75A60), moved (0x750F0), sensors come (0x3080B0) and go (0x308170), and
what lies around a thing is woken (0x75130). After each of them:

- a sensor's ghosts have in their lists exactly what their boxes meet, by both sides' groups, as the game's own functions
  tell a shape's box (query_overlapping_objects 0x3078D0 up to where it reads the lists; requery_overlapping_objects
  0x308220). The original's lists have a little more now and then: its broadphase rounds the boxes outwards;
- a ray (ray_test 0x75E20) meets the same;
- the bodies have the same weight, state and time asleep;
- the world has the same number of triangles (0x784F0), but for two slips of the original's (COUNTED), which only its
  log shows.

At the end the built exe's world is taken apart (0x74F20): nothing that was in it is in one any more.

Then the check is checked: the original with one of its own steps left out (GROUPS) must be told from the original."""
import argparse
import random
import struct
import sys
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from dataclasses import dataclass, field, replace
from pathlib import Path

import check_object_queries_026g as queries
import check_physics_tick_026g as tick
import check_walk_step_026g as walk
import check_world_questions_026g as questions
import laid_world_026g as laid
import native_run_026g as native
import patch_026g as patch
from check_object_queries_026g import DATA

REMOVE, WAKE, COUNT = 0x75A60, 0x75130, 0x784F0
#: of the physics world: m_world_aabb
BOUNDS, BOUNDS_SIZE = 0x48, 24
MAKE_GHOST, SENSOR_IN, SENSOR_OUT, LOOK, LOOK_ANEW = 0x357AA0, 0x3080B0, 0x308170, 0x3078D0, 0x308220
#: what a sensor does with its lists is the game's own business: both exes stop where they are read
READS = (
    (0x307949, "751c8b4d0c", b"\xE9".hex() + struct.pack("<i", 0x307A80 - 0x30794E).hex()),
    (0x3082A9, "0f84bf010000", "90e9bf010000"),
)

# m_gravity (its weight), m_gravity_acceleration; m_activationState1, m_deactivationTime, m_collisionFlags
KEPT = ((0x180, 0x20), (0xE4, 8), (0xD8, 4))
THING_LEFT = 4 + sum(size for _, size in KEPT)
#: where its state begins and where its time asleep does, which a wake makes 0 whatever the state
STATE, ASLEEP = 0x24, 0x28

THINGS, GHOSTS, OPS = 20, 6, 48
#: count_triangles 0x78450 takes a primitive's type for how many triangles it has, and a mesh's vertices for triangles too
COUNTED = (0x78469, "0101", "9090"), (0x784DD, "03c8", "8bc8")
#: a sensor has two ghosts
SENSORS = GHOSTS // 2
THING_SIZE, OP_SIZE, LEFT_SIZE = \
    0x60, 0x90, BOUNDS_SIZE + 4 + 4 + 8 * GHOSTS + questions.RAY_LEFT + THING_LEFT * THINGS
NOTHING, STANDS, HAS_MASS = range(3)
PUT_IN, TAKE_OUT, MOVE, SLEEP, WAKE_AROUND, COME, GO, ANEW = range(8)
ASKED_THINGS, ASKED_GHOSTS, ASKED_OPS, LEFT, END, FRAME_SIZE = questions.offsets(
    THINGS * THING_SIZE, GHOSTS * THING_SIZE, OPS * OP_SIZE, OPS * LEFT_SIZE, 4)

def code(frame, heap):
    """The program of a case: makes its world and its things, does what is to be done, and keeps what each left."""
    return tick.world_made(frame, heap) + f"""
    mov edi, state                      ; nothing is left of the case before
    mov ecx, (state_end - state) / 4
    xor eax, eax
    rep stosd
    mov dword [which], 0
    mov ebp, frame + {ASKED_THINGS}
.make:
    mov eax, [ebp]
    test eax, eax
    jz .next_made
    mov eax, [ebp + 4]
    call wrapped
    cmp dword [ebp], {HAS_MASS}
    je .with_mass
    mov dword [info], 0
    mov [info + 4], eax
    mov eax, info
    call {tick.MAKE_STATIC}
    jmp .made
.with_mass:
    push eax
    mov dword [info], __float32__(2.5)
    mov dword [info + 4], 0
    push info
    call {tick.MAKE_DYNAMIC}
    add esp, 8
.made:
    mov ebx, eax
    mov ecx, [which]
    mov [things + ecx * 4], ebx
    mov eax, [ebx + 0x14]
    mov [bodies + ecx * 4], eax
    lea esi, [ebp + 0x20]
    call placed
.next_made:
    inc dword [which]
    add ebp, {THING_SIZE}
    cmp dword [which], {THINGS}
    jb .make

    mov dword [which], 0
    mov ebp, frame + {ASKED_GHOSTS}
.ghost:
    mov eax, [ebp + 4]
    call wrapped
    push unit
    push eax
    call {MAKE_GHOST}
    add esp, 8
    mov ecx, [which]
    mov edx, [eax + 0x18]
    mov [bodies + {THINGS * 4} + ecx * 4], edx
    push edx
    lea edi, [edx + 0x10]
    lea esi, [ebp + 0x20]
    mov ecx, 16
    rep movsd
    pop edx
    lea edi, [edx + 0x50]
    lea esi, [ebp + 0x20]
    mov ecx, 16
    rep movsd
    mov ecx, [which]                    ; its geometry
    imul edx, ecx, 0x24
    add edx, geometries
    mov [pointers + ecx * 4], edx
    mov [edx + 0x18], eax
    imul eax, ecx, 0x20                 ; the sensors that are in it: a room for some
    add eax, rooms
    mov [edx + 0xC], eax
    mov [edx + 0x10], eax
    add eax, 0x20
    mov [edx + 0x14], eax
    mov eax, [ebp + 8]
    mov [edx + 0x20], eax
    inc dword [which]
    add ebp, {THING_SIZE}
    cmp dword [which], {GHOSTS}
    jb .ghost
%assign n 0
%rep {SENSORS}
    mov dword [sensors + n * 0x20 + 0x14], pointers + n * 8
    mov dword [sensors + n * 0x20 + 0x18], 2
%assign n n + 1
%endrep

    mov dword [which], 0
.op:
    imul ebp, [which], {OP_SIZE}
    add ebp, frame + {ASKED_OPS}
    mov ecx, [ebp + 4]
    mov ebx, [things + ecx * 4]
    imul esi, ecx, {THING_SIZE}
    add esi, frame + {ASKED_THINGS}
    imul edi, ecx, 0x20
    add edi, sensors
    mov edx, [ebp]
    jmp [.does + edx * 4]
.does: dd .put_in, .take_out, .move, .sleep, .wake, .come, .go, .anew
.put_in:
    mov eax, [world]                    ; the original's world grows by what is thrown too, and a built one's does not
%assign at {BOUNDS + BOUNDS_SIZE}
%rep {BOUNDS_SIZE // 4}
    %assign at at - 4
    push dword [eax + at]
%endrep
    movzx eax, word [esi + 10]
    push eax
    movzx eax, word [esi + 8]
    push eax
    push ebx
    mov ecx, [world]
    call {tick.WORLD_ADD}
    mov eax, [world]
    mov ecx, esp
    add esp, {BOUNDS_SIZE}
    cmp byte [{laid.MAKE}], 0xE9
    je .done
    test word [esi + 8], 0x800
    jz .done
%assign at 0
%rep {BOUNDS_SIZE // 4}
    mov edx, [ecx + at]
    mov [eax + {BOUNDS} + at], edx
    %assign at at + 4
%endrep
    jmp .done
.take_out:
    mov esi, [ebx + 0x14]
    call met
    mov [told], eax
    push dword [ebp + 8]                ; and wakes what is around it, or does not
    push ebx
    mov ecx, [world]
    call {REMOVE}
    jmp .done
.move:
    lea esi, [ebp + 0x20]
    call placed
    push dword [ebx + 0x14]
    mov ecx, [world]
    call {tick.UPDATE_BOX}
    jmp .done
.sleep:
    mov eax, [ebx + 0x14]
    mov edx, [ebp + 8]
    mov [eax + 0xE4], edx
    mov dword [eax + 0xE8], __float32__(1.75)
    jmp .done
.wake:
    mov esi, [ebx + 0x14]
    call met
    mov [told], eax
    push dword [ebx + 0x14]
    mov ecx, [world]
    call {WAKE}
    jmp .done
.come:
    push dword [world]
    push edi
    call {SENSOR_IN}
    jmp .done
.go:
    push edi
    call {SENSOR_OUT}
    jmp .done
.anew:
    push edi
    call {LOOK_ANEW}
    mov [told], eax
.done:

    imul edi, [which], {LEFT_SIZE}
    add edi, frame + {LEFT}
    mov esi, [world]                    ; the box around all that ever came to stay
    add esi, {BOUNDS}
    mov ecx, {BOUNDS_SIZE // 4}
    rep movsd
    mov ecx, [world]
    call {COUNT}
    stosd
    mov eax, [told]                     ; what its own box met before it was done, or the sum of a sensor's lists
    mov dword [told], 0
    stosd
%assign n 0
%rep {SENSORS}
    cmp byte [sensors + n * 0x20 + 0x1C], 0
    je .away_%[n]
    push edi
    push 0
    push 0
    mov eax, sensors + n * 0x20
    cmp dword [ebp], {ANEW}             ; the lists as looking anew has left them
    je .anew_%[n]
    call {LOOK}
    jmp .looked_%[n]
.anew_%[n]:
    add esp, 8
.looked_%[n]:
    pop edi
.away_%[n]:
%assign n n + 1
%endrep
    xor ebx, ebx
.list:                                  ; what is in a ghost's list, and what its box meets, each a bit
    mov esi, [bodies + {THINGS * 4} + ebx * 4]
    call listed
    stosd
    call met
    stosd
    inc ebx
    cmp ebx, {GHOSTS}
    jb .list
    lea esi, [ebp + 0x60]
    push dword [esi + 0x28]
    push dword [esi + 0x24]
    movzx eax, word [esi + 0x22]
    push eax
    movzx eax, word [esi + 0x20]
    push eax
    push dword [esi + 0x18]
    lea eax, [esi + 0xC]
    push eax
    push esi
    push edi
    mov ecx, [world]
    call {questions.RAY}
    sub eax, edi
    mov [edi + {questions.HIT}], eax
    add edi, {questions.RAY_LEFT}
    xor ebx, ebx
.body:
    mov eax, [bodies + ebx * 4]
    test eax, eax
    jz .no_body
    xor edx, edx
    cmp dword [eax + 0xC8], 0
    setne dl
    mov [edi], edx                      ; is it in the world?
    cmp dword [eax + 0xF4], 2
    jne .no_body
    push edi
    add edi, 4
{"".join(f"    lea esi, [eax + {at}]" + chr(10) + f"    mov ecx, {size // 4}" + chr(10) + "    rep movsd" + chr(10) for at, size in KEPT)}
    pop edi
.no_body:
    add edi, {THING_LEFT}
    inc ebx
    cmp ebx, {THINGS}
    jb .body
    inc dword [which]
    cmp dword [which], {OPS}
    jb .op

    cmp byte [{laid.MAKE}], 0xE9
    jne .over
    mov ecx, [world]
    call {laid.UNMAKE}
    xor ebx, ebx
.empty:
    mov eax, [bodies + ebx * 4]
    test eax, eax
    jz .no_more
    mov ecx, [eax + 0xC8]
    or [frame + {END}], ecx
    cmp ebx, {THINGS}
    jb .no_more
    mov ecx, [eax + 0x114]
    or ecx, [eax + 0x11C]
    or [frame + {END}], ecx
.no_more:
    inc ebx
    cmp ebx, {THINGS + GHOSTS}
    jb .empty
    mov eax, [world]
    mov eax, [eax + 0x3C]
    or [frame + {END}], eax
.over:
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret

listed:                                 ; the ghost of esi: eax what is in its list
    push edi
    push ebx
    xor eax, eax
    mov ecx, [esi + 0x114]
.each:
    dec ecx
    js .all
    mov edx, [esi + 0x11C]
    mov edx, [edx + ecx * 4]
    xor ebx, ebx
.which:
    cmp [bodies + ebx * 4], edx
    je .found
    inc ebx
    cmp ebx, {THINGS + GHOSTS}
    jb .which
    ud2
.found:
    bts eax, ebx
    jnc .each
    ud2                                 ; twice in it
.all:
    pop ebx
    pop edi
    ret
met:                                    ; eax what the box of the object of esi meets in the world, if it is in it
    push ebx
    push edi
    push ebp
    xor ebp, ebp
    cmp dword [esi + 0xC8], 0
    je .all
    mov eax, esi
    mov edi, ghosts_box
    call box
    mov eax, [esi + 0xC8]
    mov eax, [eax + 4]
    mov [ghosts_kinds], eax
    xor ebx, ebx
.each:
    mov eax, [bodies + ebx * 4]
    test eax, eax
    jz .next
    cmp eax, esi
    je .next
    mov ecx, [eax + 0xC8]
    test ecx, ecx
    jz .next
    mov edx, [ecx + 4]
    test [ghosts_kinds + 2], dx
    jz .next
    shr edx, 16
    test [ghosts_kinds], dx
    jz .next
    mov edi, its_box
    call box
%assign lane 0
%rep 3
    movss xmm0, [ghosts_box + lane]
    comiss xmm0, [its_box + 0x10 + lane]
    ja .next
    movss xmm0, [its_box + lane]
    comiss xmm0, [ghosts_box + 0x10 + lane]
    ja .next
%assign lane lane + 4
%endrep
    bts ebp, ebx
.next:
    inc ebx
    cmp ebx, {THINGS + GHOSTS}
    jb .each
.all:
    mov eax, ebp
    pop ebp
    pop edi
    pop ebx
    ret
box:                                    ; of the object of eax, into edi: its shape's, and the room around it
    lea ecx, [edi + 0x10]
    push ecx
    push edi
    lea ecx, [eax + 0x10]
    push ecx
    mov ecx, [eax + 0xCC]
    mov eax, [ecx]
    mov eax, [eax + 4]
    add eax, {native.OWN}
    call eax
%assign lane 0
%rep 3
    movss xmm0, [edi + lane]
    subss xmm0, [0xA7AA8C]
    movss [edi + lane], xmm0
    movss xmm0, [edi + 0x10 + lane]
    addss xmm0, [0xA7AA8C]
    movss [edi + 0x10 + lane], xmm0
%assign lane lane + 4
%endrep
    ret
align 16
ghosts_box: times 8 dd 0
its_box: times 8 dd 0
unit: dd 1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0
ghosts_kinds: dd 0
told: dd 0
info: dd 0, 0, 0, 0, 0.5, 0, 0.8, 1.0, 0, 0.005, 0.01, 0.01, 0.01, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0
state:
which: dd 0
things: times {THINGS} dd 0
bodies: times {THINGS + GHOSTS} dd 0
sensors: times {SENSORS * 8} dd 0
pointers: times {GHOSTS} dd 0
geometries: times {GHOSTS * 9} dd 0
rooms: times {GHOSTS * 8} dd 0
state_end:
""" + tick.helpers(heap)


# --- the worlds

#: a sensor's group and mask, and what a body with a mass is: a battery's, a grenade's
SENSOR, THROWN = ((0x100, 0xFFFF), (0x100, 0x818), (0x200, 0x124)), ((0x18, 0x40A), (0x818, 0x8), (0x4, 0xFFFF))


@dataclass
class Case:
    things: list
    ops: list = field(default_factory=list)
    frame: bytes = b""


def about(rng, far=6.0):
    return queries.shapes.basis(rng) if rng.random() < 0.5 else walk.yaw(rng.uniform(-3, 3)), \
        [rng.uniform(-far, far), rng.uniform(-1, 3), rng.uniform(-far, far)]


def case(rng, memory, meshes, still):
    thing = lambda kind, shape, kinds, place: questions.Thing(kind, shape, kinds, place, 1.0)
    primitive = lambda size: questions.primitive(rng, memory, size)
    things = []
    for _ in range(THINGS):
        pick = rng.random()
        if pick < 0.4:
            shape = rng.choice(meshes) if rng.random() < 0.3 else rng.choice(still)
            things.append(thing(STANDS, shape, rng.choice((questions.LEVEL, questions.SEEN, questions.WALKED,
                                                           questions.CONTROLLER)), about(rng)))
        elif pick < 0.95:
            things.append(thing(HAS_MASS, rng.choice(still), rng.choice(THROWN), about(rng)))
        else:
            things.append(None)
    ghosts = [thing(STANDS, rng.choice(still), rng.choice(SENSOR), about(rng)) for _ in range(GHOSTS)]
    made = Case(list(things))
    there, on, ops = set(), set(), made.ops
    for _ in range(OPS):
        away = [n for n, t in enumerate(things) if t and n not in there]
        masses = [n for n in there if things[n].kind == HAS_MASS]
        choices = [(PUT_IN, 6)] * bool(away) + [(TAKE_OUT, 2), (MOVE, 4), (WAKE_AROUND, 2)] * bool(there) \
            + [(SLEEP, 2)] * bool(masses) + [(COME, 2)] * (len(on) < SENSORS) + [(GO, 1), (ANEW, 1)] * bool(on)
        does = rng.choices([c for c, _ in choices], [w for _, w in choices])[0]
        value, place = 0, about(rng)
        if does == PUT_IN:
            there.add(which := rng.choice(away))
        elif does == TAKE_OUT:
            there.remove(which := rng.choice(sorted(there)))
            value = rng.randrange(2)
        elif does == SLEEP:
            which, value = rng.choice(sorted(masses)), rng.choice((2, 2, 2, 4, 5, 3))
        elif does == COME:
            on.add(which := rng.choice([n for n in range(SENSORS) if n not in on]))
        elif does in (GO, ANEW):
            which = rng.choice(sorted(on))
            on -= {which} if does == GO else set()
        else:
            which = rng.choice(sorted(there))
            if does == MOVE and rng.random() < 0.5:                        # a little: its box has room in the trees
                place = things[which].place[0], [c + rng.gauss(0, 0.03) for c in things[which].place[1]]
        if does == MOVE:
            things[which] = replace(things[which], place=place)
        ask = questions.ray(rng, [t for t in things if t])
        ops.append(struct.pack("<3I20x", does, which, value) + queries.transform(place) + ask)
    first = struct.pack("<I", NOTHING) + bytes(THING_SIZE - 4)
    made.frame = b"".join(t.record() if t else first for t in made.things) + b"".join(g.record() for g in ghosts)
    made.frame += b"".join(ops) + bytes(OPS * LEFT_SIZE + 4)
    assert len(made.frame) == FRAME_SIZE, (len(made.frame), FRAME_SIZE)
    return made


# --- the runs

GROUP = 40


def make(seed, group):
    rng, memory = random.Random(f"{seed} {group}"), queries.Memory(walk.CODE, walk.CODE_ROOM)
    frame, heap = memory.put(b"", FRAME_SIZE), memory.put(b"", tick.HEAP_SIZE + laid.ROOM_SIZE)
    made = laid.assembled(code(frame, heap))
    assert tick.CODE_AT + len(made) < queries.FRAME
    memory.data[tick.CODE_AT - DATA:tick.CODE_AT - DATA + len(made)] = made
    meshes, still = questions.pieces(rng, memory), [questions.primitive(rng, memory, rng.uniform(0.1, 2.0)) for _ in range(40)]
    cases = [case(rng, memory, meshes, still) for _ in range(GROUP)]
    return cases, lambda exe: native.Job(tick.CODE_AT, (), DATA, memory.made(exe), frame, [c.frame for c in cases])


def compare(seed, group, original, built):
    cases, job = make(seed, group)
    runner, seen, lines = native.Runner(original=original), Counter(), []

    def parted(what, line):
        seen[what] += 1
        if seen[what] <= 2:
            lines.append(f"  {what}: case {group}/{line}")
    for n, (one, (a, left_a), (b, left_b)) in enumerate(zip(cases, runner.run(original, job(original)), runner.run(built, job(built)))):
        assert native.keeps(left_a, 0) and native.keeps(left_b, 0), (left_a, left_b)
        woken = set()                                                      # by the original alone
        for op in range(OPS):
            at = LEFT + op * LEFT_SIZE
            does, thing = struct.unpack_from("<2I", one.frame, ASKED_OPS + op * OP_SIZE)
            where = f"{n} op {op} ({does})"
            seen["operations"] += 1
            old, new = (f[at:at + BOUNDS_SIZE] for f in (a, b))
            if old != new:
                parted("the world's bounds part", f"{where}: {struct.unpack('<6f', old)}, built {struct.unpack('<6f', new)}")
            at += BOUNDS_SIZE
            (triangles, told, *was), (count, tells, *now) = (struct.unpack_from(f"<{2 + 2 * GHOSTS}I", f, at) for f in (a, b))
            if triangles != count:
                parted("triangles part", f"{where}: {triangles}, built {count}")
            for ghost in range(GHOSTS):
                (old, there), (new, met) = was[2 * ghost:2 * ghost + 2], now[2 * ghost:2 * ghost + 2]
                assert there == met, "one shape, one box"
                seen["ghosts asked"] += 1
                seen["in their boxes"] += there.bit_count()
                seen["in the original's lists and in no box"] += (old & ~there).bit_count()
                if there & ~old:
                    parted("the original's lists lack something", f"{where} ghost {ghost}: {old:X}, in its box {there:X}")
                if new != met:
                    parted("lists part", f"{where} ghost {ghost}: {new:X}, in its box {met:X}")
            if does == ANEW:
                sums = [sum(v[4 * thing + 2 * k].bit_count() for k in range(2)) for v in (was, now)]
                if [told, tells] != sums:
                    parted("a sensor's sum is another", f"{where}: {told}, {tells}, not {sums}")
            at += 8 + 8 * GHOSTS
            ray, met = (struct.unpack_from("<7f", f, at) + struct.unpack_from("<xxxI", f, at + 0x25) for f in (a, b))
            seen["rays that hit"] += ray[-1] != 0
            if struct.pack("<7fI", *ray) != struct.pack("<7fI", *met):
                parted("rays part", f"{where}: {ray}, built {met}")
            at += questions.RAY_LEFT
            for which in range(THINGS):
                old, new = (f[at + which * THING_LEFT:at + (which + 1) * THING_LEFT] for f in (a, b))
                if old[STATE:] == new[STATE:]:
                    woken.discard(which)
                elif does in (TAKE_OUT, WAKE_AROUND) and old[ASLEEP:] == bytes(8) and not told >> which & 1:
                    seen["woken in the original, and in no box"] += which not in woken
                    woken.add(which)
                if old != new and (which not in woken or old[:STATE] != new[:STATE]):
                    parted("bodies part", f"{where} thing {which}: {struct.unpack('<I8f3I', old)}, built {struct.unpack('<I8f3I', new)}")
        if b[END:END + 4] != bytes(4):
            parted("something is still in a world that is no more", f"{n}")
    return seen, lines


#: the original with a step left out: what, where, its bytes, the bytes then, what must part
GROUPS = (
    ("what is moved keeps its box", 0x750F0, "53568bd9", "c2040090", "rays part"),
    ("half of what lies around is woken", 0x7519A, "7524", "eb24", "bodies part"),
    ("what stays leaves the world's bounds alone", 0x758E5, "0f844c010000", "90e94c010000", "the world's bounds part"),
    ("a body gets no weight", 0x9B6CF, "7516", "eb16", "bodies part"),
)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    parser.add_argument("--cases", type=int, default=2_000)
    parser.add_argument("--seed", type=int, default=0)
    args = parser.parse_args()
    original = args.original.read_bytes()
    for change in (questions.SLACK, *COUNTED):
        original = queries.turned(original, *change)
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section, late_join = (Path(p).read_bytes() for p in (patch.default_bin("section"), patch.late_join_bin()))
        built = bytes(patch.build(args.original.read_bytes(), "section", section, None, late_join)[0])
    for change in READS:
        original, built = queries.turned(original, *change), queries.turned(built, *change)
    groups = range(max(1, args.cases // GROUP))
    with ProcessPoolExecutor(4) as pool:
        told = list(pool.map(compare, *zip(*((args.seed, g, original, built) for g in groups))))
        missed = [what for what, at, was, now, sign in GROUPS if not any(shown[sign] for shown, _ in pool.map(compare, *zip(*(
            (args.seed, g, original, queries.turned(original, at, was, now)) for g in range(8)))))]
    seen = sum((one for one, _ in told), Counter())
    for line in [line for _, lines in told for line in lines][:12]:
        print(line)
    for what, count in sorted(seen.items()):
        print(f"  {what:40} {count}")
    wrong = [f"{seen[what]} {what}" for what in (
        "triangles part", "the world's bounds part", "the original's lists lack something", "lists part", "a sensor's sum is another", "rays part",
        "bodies part", "something is still in a world that is no more") if seen[what]]
    wrong += [f"not told from the original: {what}" for what in missed]
    if wrong:
        sys.exit("FAIL: " + "; ".join(wrong))
    print("ok: the built exe's physics world holds what the original's does")


if __name__ == "__main__":
    main()
