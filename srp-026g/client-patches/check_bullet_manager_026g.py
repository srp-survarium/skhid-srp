"""Patch 496 (bullet_manager, the Rust bullets in the air over crates/game-core): the bullets of a match of the original exe,
with what we ship in it, and of the built one, on this machine's CPU (calls_026g.py):

    python check_bullet_manager_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a match of check_bullet_flight_026g.py's (its words on what is compared hold here), things that earlier bullets left
to show, and what happens to its bullets: shots, in some cases more than a match has room for (192: the oldest gives way),
ticks, the match's end, and the world kept and loaded where others are in the air or none, or read of its bytes as another
game's with bullets changed in them. Compared are the bytes each kept world is written as (every bullet in the air in its
order, the manager's time, chance and next id), the manager's own three words, what the statistics and the queue were
asked with the record of the bullet they were handed, and which bullets have a tracer.

A state the game keeps has room for 133 bullets as bytes (2400h), so no row keeps a world with more in the air: a row that
fills the match's room shoots bullets that stand still behind those that fly, and keeps its world once a tick took them out."""
import struct

import calls_026g as calls
import check_bullet_flight_026g as flight
import check_world_026g as world
from calls_026g import Check, Program
from check_bullet_flight_026g import (BEGIN, BODY, DEALT, HEAD, KEPT_MOST, OURS, RECORD, ROOMS, SAID, SAYS, TICK, TRACERS, Match, f32,
                                      real, replaced, vector)

#: forgets all: what a match's end calls
FORGET = 0x322920
#: an entry of the queue: its call, whose table is there, the next entry, and what the call holds
SHOWN, ENTRY, NEXT, HOLDS = OURS + 0xE80, 0x60, 0x4C, 0x50
FREED = 0xE0210
#: whether there are 256 bullets, for more than one thread: a match has room for 192
PARALLEL = 0x321D5E, 0x321E65
#: the room a case's things have: a match's bullets in the original, and its world's bytes, twice
MOST = 0x14000
#: a bullet's speed at the start of its stretch, in a world's bytes
SPEED = 16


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
    program = Program("a match's bullets", MOST)
    fills = rng.random() < 0.06
    loads = rng.random() < 0.5                                         # a full match too: a load lets go of more than the
    reads = loads and not fills and rng.random() < 0.4                 # pool has left, so what it lets go of must be free again
    match = Match(rng, program, sane=reads)

    def has(at, *words):
        program.things = replaced(program.things, at, struct.pack(f"<{len(words)}I", *words))

    for stack, count in ((0x20, rng.randrange(2)), (0x30, rng.choice((0, 0, 1, 3)))):
        has(match.manager + stack, queue(rng, program, count), rng.getrandbits(32))
    for round in match.rounds:
        has(round + 0x268 + 0x48, 0xABCDEF00 | rng.choice((0, 0, 1)))
    if rng.random() < 0.2:                                             # nobody counts what the match does
        program.write(world.STATISTICS_AT, 0)
    program.call(BEGIN, match.way(rng))
    shot = 0

    def shots(count, still=None):
        nonlocal shot
        for _ in range(count):
            # along an axis some of its speeds are nothing, as all are of one that is over
            speed = rng.choice((300.0, -40.0, 1.2, 0.5))
            moving = ([speed, 0.0, 0.0], [0.0, speed, 0.0], [0.0, -0.0, speed], vector(rng, 300))
            velocity = rng.choice((*moving, *(() if reads else ([0.0, -0.0, 0.0],))))
            if still is not None:
                velocity = [0.0, -0.0, 0.0] if still else rng.choice(moving)
            match.shoot(rng, velocity, rng.choice(match.rounds) + 0x268, start=vector(rng, 90))
            shot += 1

    def kept(state, what):
        """The world is kept, and all its bullets compared: no more than were shot."""
        match.keep(state)
        written, length = match.bytes_of(state, min(shot, KEPT_MOST))
        match.compare(written, length, min(shot, KEPT_MOST), what)
        return written, length

    def words():
        program.dump("chance", "the match's chance and its next bullet's id", 8, esi=match.manager)
        program.dump("chance", "the bullets' time", 4, esi=match.manager + 0xB4)
        program.dump("tracers", "which bullets have a tracer", 32, esi=TRACERS)

    if rng.random() < 0.5:                                             # a match's start: the world is cleared before its first
        match.clear()                                                  # step, and says the bullets' time
        words()
    if reads:                                                          # every bullet of the world that is read is in the air:
        shots(rng.randrange(1, 7))                                     # no tick took one out before it is kept
    elif fills:                                                        # more than there is room for: the oldest give way
        flying = ROOMS - rng.randrange(66, 80)
        shots(flying, still=False)
        shots(ROOMS - flying + rng.randrange(1, 5), still=True)
        words()
        match.tick(0)                                                  # nobody flies: those are over that stood still
        shot = flying
        kept(0, "a world's bytes of a match that was full")
    else:
        shots(rng.randrange(1, 9))
        match.tick(0)
        kept(0, "a world's bytes after the first shots")
    words()
    if not reads and rng.random() < 0.5:
        shots(rng.randrange(3), still=False if fills else None)
        for _ in range(rng.randrange(1, 3)):
            match.tick(rng.choice((50, 50, rng.randrange(1, 200))))
        words()
    if rng.random() < 0.15:                                            # and again with bullets in the air, as before a world
        match.clear(rng.choice((50, 50, 0, 0x7FFFFFFF)))               # is read: their time is the world's, they stay
        words()
    if loads and fills:                                                # the room for what is compared holds two such worlds,
        match.keep(1)                                                  # not four: its bytes were compared when it was full
    elif loads:
        written, length = kept(1, "a world's bytes that is kept")
    if loads:
        if reads:                                                      # as another game's, with bullets that a hit or a wall changed
            for bullet in rng.sample(range(shot), min(shot, 2)):
                at = written + BODY + HEAD + RECORD * bullet
                program.write(at + DEALT, rng.choice((0, 0x80000000, real(5.0), real(-5.0))))
                program.write(at + SPEED + 4 * rng.randrange(3), rng.choice((0, 0x80000000, real(1.0))))
        how = rng.choice(("at once", "others", "none"))
        if how == "others":                                            # others are in the air where it is loaded
            shots(rng.randrange(1, 4))
            match.tick(rng.choice((0, 50)))
        elif how == "none":
            program.call(FORGET, edi=match.manager)
        if reads:
            match.read(2, written, length)
        else:
            match.become(1)
        words()
        kept(3, "a world's bytes after a load")
        if not fills and rng.random() < 0.6:
            match.tick(rng.choice((50, 50, rng.randrange(1, 200))))
            kept(4, "a world's bytes a tick after a load")
    if rng.random() < 0.3:
        program.call(FORGET, edi=match.manager)
    words()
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
    patched=flight.CHECK.patched,
    room=flight.CHECK.room,
    both=flight.CHECK.both)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 496, "the built exe's matches have the original's bullets")
