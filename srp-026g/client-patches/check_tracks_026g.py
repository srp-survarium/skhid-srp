#!/usr/bin/env python3
"""Patch 575 (tracks over crates/animation): the track along which a map's object goes, of the original exe and of the built one,
on this machine's CPU (calls_026g.py):

    python check_tracks_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a track's life as object_track gives it one: made (0x393CB0, 0x393DA0), read out of its object's config (0x394870),
asked when it starts (0x3943C0) and ends (0x394410) and where it is at a dozen moments, back and forth (0x394140), and taken
apart (0x393CF0). Its config is one the game can have: up to six channels of 1 to 9 keys that go up in time, whole numbers and
others, with a tangent on each side, even or steep, that goes forth or back in time or takes none.
Compared are both times, every matrix, and the config.

The game's three tracks (in 14 scenes) have six channels of 4 or 21 keys each. None has weighted tangents, a constant channel,
anything but rest before its first key and after its last, or a mark in the place of a tangent (the value stays until the next
key, or is the next one's at once): ours stops at one that has, so no row does."""
import struct

import calls_026g as calls
import check_object_queries_026g as queries
import laid_world_026g as laid
from calls_026g import Check, Program, main
from resource_cooks_026g import BOOLEAN, FLOAT, INDEXED, INTEGER, NAMED, node

MADE, EMPTY, LOAD, STARTS, ENDS, AT, GONE = 0x393CB0, 0x393DA0, 0x394870, 0x3943C0, 0x394410, 0x394140, 0x393CF0
#: the game's allocator, and what gives a type's name for its log
ALLOCATOR, TYPE_NAME = 0x1F1D9C4, 0x420789
HEAP_SIZE, MATRIX, PAIR = 0x10000, 0x40, 6
CHANNELS = b"translateX", b"translateY", b"translateZ", b"rotateX", b"rotateY", b"rotateZ"
LARGEST = struct.unpack("<f", struct.pack("<I", 0x7F7FFFFF))[0]


def number(rng, program, value, key):
    whole = rng.random() < 0.3
    return node(program, INTEGER if whole else FLOAT, int(value) & 0xFFFFFFFF if whole else float(value), key)


def pair(program, value, key):
    """Two numbers together: what a value of this kind leads to."""
    made = bytearray(node(program, INTEGER, program.put(struct.pack("<2f", *value)), key))
    struct.pack_into("<2H", made, 0x14, PAIR, 8)
    return bytes(made)


def table(program, values, key=None):
    """Values by their names: in the order of the names' checksums, among which the game looks one up by halves."""
    return node(program, NAMED, sorted(values, key=lambda value: struct.unpack_from("<I", value, 0x10)), key)


def tangent(rng, goes=False):
    """How far a handle is in time and in value; `goes`: what a key goes to the next one by, which is no mark."""
    far = rng.choice((-1, 1)) * rng.uniform(0.01, 3)
    kinds = [(far, rng.uniform(-9, 9)), (far, rng.uniform(-9, 9)), (far, 0.0), (0.0, rng.uniform(-9, 9))]
    return rng.choice(kinds if goes else [*kinds, (0.0, 0.0), (LARGEST, LARGEST)])


def channel(rng, program, name):
    times, spread = set(), rng.choice((3.0, 3.0, 20.0))
    while len(times) < rng.choice((1, 2, 3, 5, 9)):
        times.add(rng.choice((0.0, float(rng.randrange(12)), struct.unpack("<f", struct.pack("<f", rng.uniform(-1, 12)))[0])))
    keys = []
    last = max(times)
    for time in sorted(times):
        value = rng.choice((0.0, rng.uniform(-spread, spread), rng.uniform(-spread, spread)))
        said = [number(rng, program, value, b"value"), pair(program, tangent(rng), b"in_tan"),
                pair(program, tangent(rng, time != last), b"out_tan"), node(program, INTEGER, rng.randrange(4), b"type")]
        said.append(node(program, INTEGER, int(time) & 0xFFFFFFFF, b"time") if time.is_integer() else node(program, FLOAT, time, b"time"))
        keys.append(table(program, said))
    said = [node(program, INDEXED, keys, b"keys"), *(node(program, BOOLEAN, 0, key) for key in (b"is_weighted", b"is_static")),
            *(node(program, INTEGER, 0, key) for key in (b"pre_inf", b"post_inf"))]
    return table(program, said, name), sorted(times)


def track(rng):
    program = Program("tracks")
    names = [name for name in CHANNELS if rng.random() < 0.9]
    channels, times = [], [0.0]
    for name in names:
        made, when = channel(rng, program, name)
        channels.append(made)
        times += when
    said = [node(program, INTEGER, 1 if rng.random() < 0.95 else 2, b"version"), table(program, channels, b"channels")]
    return life(rng, program, program.put(table(program, said, b"path")), times)


def life(rng, program, config, times):
    start = calls.FRAME + calls.THINGS
    program.keep(calls.WORD, "its config", start, len(program.things))
    at = program.put(bytes(0x14))
    program.write(ALLOCATOR, calls.EXTRA)
    program.gives(program.call(MADE, at), "the track")
    program.call(EMPTY, esi=at)
    program.call(LOAD, at, eax=config)
    program.gives_float(program.call(STARTS, edx=at), "when it starts")
    program.gives_float(program.call(ENDS, edx=at), "when it ends")
    for _ in range(12):
        near = rng.choice(times)
        when = rng.choice((near, near + rng.uniform(-0.5, 0.5), rng.uniform(-2, 14), rng.uniform(-2, 14)))
        room = program.put(b"", MATRIX)
        program.call(AT, room, float(when), eax=at)
        program.keep("a place", f"where it is at {when:.4g} s", room, MATRIX)
    program.call(GONE, at)
    return program


CHECK = Check(
    kinds=((track, 1),), own={},
    ported=((MADE, 0x393CEB), (GONE, 0x393D98), (EMPTY, 0x39405B), (0x394060, 0x394138), (AT, 0x3943B3), (STARTS, 0x394410),
            (ENDS, 0x394463), (0x394470, 0x3944C5), (LOAD, 0x39492A), (0x394930, 0x394A6D), (0x394A70, 0x394B35),
            (0x3A7CB0, 0x3A7D87), (0x3A7D90, 0x3A7E0B), (0x3A80B0, 0x3A8495)),
    entry=AT, told=1.0,
    untold=frozenset((
        # which of its memory a track gives back, and whether it has any: ours is another
        0x393D01, 0x393D0D, 0x393D16, 0x393D1D, 0x393D6B, 0x393D75,
        # what stands in its channels' places until they are made
        0x3944B1, 0x3944B5, 0x3944C2,
        # more channels than nine, and the three of a scale: every track is made with six
        0x393FE6, 0x39401A, 0x394055, 0x3940E8, 0x394100, 0x394118,
        # whether a curve has keys before it is read: each is read once
        0x39494C, 0x394952,
        0x394B12,  # whether a key says its `type`, which nobody asks for
        # whether the span next to the last one is looked at before all are searched: it is the same span
        0x3A8195, 0x3A823A,
        # whether a tangent is the largest number twice, a mark that no row has (above)
        0x3A8316, 0x3A8324,
    )),
    setup=f"    mov dword [{queries.SSE2_FLAG}], 1\n    call heap_anew\n",
    room=HEAP_SIZE,
    both=((TYPE_NAME, b"\x89\xC8\xC3"),),
    extra=f"""
    dd methods
methods: dd 0, 0, 0, 0, gives, gives_many, lets_go
gives:                                  ; (bytes, and four words for a log)
    mov ecx, [esp + 4]
    call bump
    ret 20
gives_many:                             ; (0, bytes, and four words for a log)
    mov ecx, [esp + 8]
    call bump
    ret 24
lets_go:                                ; (what, and three words for a log)
    ret 16
{laid.heap(calls.BEYOND, HEAP_SIZE)}""")

if __name__ == "__main__":
    main(CHECK, __doc__, 575, "a track's times and every place on it are the original's", cases=10_000)
