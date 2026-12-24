#!/usr/bin/env python3
"""Patch 496 (bullet_manager, the Rust bullets in the air over crates/game-core): the bullets of a match of the original exe,
with what we ship in it, and of the built one, on this machine's CPU (calls_026g.py):

    python check_bullet_manager_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a match of check_bullet_flight_026g.py's with room for one to nine bullets, things that earlier ones left to show,
and what happens to its bullets: more shots than there is room for, ticks, the match's end, and a world saved, and loaded where
others are in the air or none. Compared are the manager with its list, its pool and its rooms, the records, and what the
bullets' tracers, the statistics and the queue were asked, with who was in the air then."""
import struct

import calls_026g as calls
import check_bullet_flight_026g as flight
from calls_026g import Check, Program
from check_bullet_flight_026g import (AGAIN, BEGIN, BULLET, EMIT, HEAD, IGNORED, LOAD, MANAGER, OWNER, RECORD, SAID, SAVE, SAYS,
                                      STATISTICS, TICK, Match, f32, replaced, vector)

#: forgets all: what a match's end calls
FORGET = 0x322920
#: an entry of the queue: its call, whose table is there, the next entry, and what the call holds
SHOWN, ENTRY, NEXT, HOLDS = calls.EXTRA + 0xE80, 0x60, 0x4C, 0x50
FREED = 0xE0210
#: whether there are 256 bullets, for more than one thread: a match has room for 192
PARALLEL = 0x321D5E, 0x321E65


def queue(rng, program, count):
    """So many entries, one after the other: the first."""
    first = 0
    for _ in range(count):
        held = rng.choice((0, program.put(struct.pack("<I", rng.choice((1, 2)))) - 0xD0))
        # a call without a table's bit is torn down by the table's first function, if it has one
        entry = struct.pack("<2I3f", rng.choice((SHOWN, SHOWN + 1, SHOWN + 8)), 0, *vector(rng, 9)).ljust(NEXT, b"\xAB")
        first = program.put((entry + struct.pack("<2I", first, held)).ljust(ENTRY, b"\xAB"))
    return first


def of_a_match(rng):
    program = Program("a match's bullets")
    rooms = rng.choice((1, 2, 3, 3, 4, 5, 6, 7, 8, 9))
    match = Match(rng, program, rooms)
    whole = MANAGER + rooms * (4 + BULLET)
    loads = rng.random() < 0.4

    def has(at, *words):
        program.things = replaced(program.things, at, struct.pack(f"<{len(words)}I", *words))

    for stack, count in ((0x20, rng.randrange(2)), (0x30, rng.choice((0, 0, 1, 3)))):
        has(match.manager + stack, queue(rng, program, count), rng.getrandbits(32))
    for round in match.rounds:
        has(round + 0x268 + 0x48, 0xABCDEF00 | rng.choice((0, 0, 1)))
    if rng.random() < 0.2:
        has(match.core + STATISTICS, 0)
    if not loads and rng.random() < 0.2:
        has(match.manager + 0x90, 0)
    bullets = [match.manager + MANAGER + 4 * rooms + BULLET * n for n in range(rooms)]
    program.call(BEGIN, match.way(rng), bullets[0])
    now = rng.getrandbits(24)

    def shots(count):
        for _ in range(count):
            # along an axis some of its speeds are nothing, as all are of one that is over
            speed = rng.choice((300.0, -40.0, 1.2, 0.5))
            velocity = rng.choice(([speed, 0.0, 0.0], [0.0, speed, 0.0], [0.0, -0.0, speed], [0.0, -0.0, 0.0], vector(rng, 300)))
            program.call(EMIT, match.manager, program.put(f32(*vector(rng, 90))), program.put(f32(*velocity)),
                         rng.choice(match.rounds) + 0x268, now, rng.choice(match.players) + OWNER,
                         rng.choice(match.players) + IGNORED, 0xAB00 | rng.choice((0, 1)), edi=match.gun)

    def tick(ms):
        program.call(TICK, ms, now, 0xAB00 | (rng.random() < 0.9), ecx=match.manager)

    def seen(manager, size):
        if program.left + size <= calls.LEFT_SIZE - 4 * SAYS - 0x300:
            program.dump("bullets", "the bullets", size, esi=manager)

    shots(rng.randrange(1, rooms + 3))
    for bullet in rng.sample(bullets, min(rooms, 2)):
        program.write(bullet + 0x54, rng.choice((0, 0x80000000, 0x40A00000, 0xC0A00000, 0x7FC00000)))
        program.write(bullet + 0x34 + 4 * rng.randrange(3), rng.choice((0, 0x80000000, 0x3F800000, 0x7FC00000)))
    tick(0)                                                            # nobody flies: those are over that stood still
    seen(match.manager, whole)
    if rng.random() < 0.5:
        shots(rng.randrange(3))
        for _ in range(rng.randrange(1, 3)):
            step = rng.choice((50, 50, rng.randrange(1, 200)))
            now += step
            tick(step)
        seen(match.manager, whole)
    if loads:
        saved = program.put(b"", HEAD + RECORD * rooms + 3 & ~3)
        packet = program.put(struct.pack("<4I", 0, saved, HEAD + RECORD * rooms + 3 & ~3, 0))
        program.call(SAVE, program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)), edi=match.manager)
        program.dump("saved", "the bullets' record", HEAD + RECORD * rooms + 3 & ~3, esi=saved)
        program.dump("saved", "how long a record is", 4, esi=packet + 12)
        into, there = match.manager, rooms
        if rng.random() < 0.4:
            into, there = match.bullets(rng, rooms), rooms
        reader = program.put(struct.pack("<3I", saved, saved, HEAD + RECORD * rooms))
        program.call(LOAD, reader, eax=into)
        program.dump("saved", "how much of a record is read", 4, esi=reader + 4)
        seen(into, MANAGER + there * (4 + BULLET))
    if rng.random() < 0.3:
        program.call(FORGET, edi=match.manager)
        seen(match.manager, whole)
    program.dump("said", "how much was asked, and all of it", 8, esi=SAID - 8)
    program.dump("said", "what was asked", 4 * SAYS, esi=SAID)
    return program


CHECK = Check(
    kinds=((of_a_match, 1.0),),
    own={},
    ported=((0x321AF0, 0x321B86), (0x321B90, 0x321C43), (0x321C50, 0x321D08), (0x321D10, PARALLEL[0]), (PARALLEL[1], 0x321F9E),
            (0x3226F0, 0x32272A), (0x322830, 0x3228DA), (0x3228E0, 0x32291F), (0x322920, 0x3229EC), (0x322EE0, 0x322F42),
            (0x322F50, 0x3230F5), (0x161120, 0x161160)),
    entry=TICK,
    told=1.0,
    setup=flight.SETUP + f"    mov byte [{FREED:#x}], 0E9h\n    mov dword [{FREED + 1:#x}], freed - {FREED + 5:#x}\n",
    extra=flight.CHECK.extra + f"""
freed: says 0, "Zca"
shows: says 0, "Yv"
torn: says 0, "Xv-w"
stands {SHOWN}
    dd torn, shows, 0, shows
""",
    patched=flight.CHECK.patched)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 496, "the built exe's matches have the original's bullets")
