#!/usr/bin/env python3
"""Patch 562. Size and cook animation curves in both 0.26g executables.

    python check_clip_cook_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

The game and the port both receive a fixed-up spline clip and a binary config resource
containing its bone names. Compare all defined bytes, the input, both return values and
the guards. Verify that the port initializes padding that the game leaves unspecified.
"""
import struct
import zlib

import calls_026g as calls

SIZE, COOK = 0x3B50D0, 0x3B4F40


def names(program, values):
    """The loaded .bones_names resource. Each config node occupies 24 bytes."""
    def node(data, kind, n, key=None):
        tag = program.put(key + b"\0") if key else 0
        return struct.pack("<6I", data, 0, tag, 0, zlib.crc32(key) if key else 0, n << 16 | kind)

    entries = program.put(b"".join(node(program.put(value + b"\0"), 5, len(value) + 1) for value in values))
    table = program.put(node(entries, 4, len(values), b"bones_names"))
    root = program.put(node(table, 3, 1))
    handle = bytearray(0x10C)
    struct.pack_into("<I", handle, 0xD0, 3)
    struct.pack_into("<I", handle, 0x108, root)
    return program.put(handle)


def track(rng):
    # Repeated knots also carry control values. Vary the right edge, the length of the
    # unrolled counting loop, and the intervals on either side of the 1e-7 cut.
    count = rng.randint(1, 25)
    t = rng.choice((0., 0., -0., rng.uniform(0., 1.)))
    values = bytearray(struct.pack("<I", count))
    for i in range(count):
        if i >= 4:
            t += rng.choice((0., 0., 0.9e-7, 1.e-7, 1.1e-7, 1., 2., rng.uniform(0., 10.)))
        value = rng.choice((0., -0., rng.uniform(-20., 20.), rng.uniform(-0.2, 0.2)))
        values += struct.pack("<ff", t, value)
    return values, count


def cook(rng):
    bones = rng.choice((0, 1, 1, 2, 3, 4))
    events = rng.randrange(4)
    program = calls.Program("clips with marks" if events else "clips without marks")
    raw = bytearray(0x110) + struct.pack("<HBB", bones, events, rng.randrange(3))
    values = [str(n).encode() + b"x" * rng.choice((0, 3, 27, 62, 70)) for n in range(bones)]
    rng.shuffle(values)
    struct.pack_into("<I", raw, 0x108, names(program, values))
    # Bound the allocation by the number of input points. Do not rely on either
    # implementation's count or its choice of which spans to keep.
    size = 28 + 144 * bones
    for _ in range(bones * 9):
        points, count = track(rng)
        raw += struct.pack("<II", program.put(points), len(points))
        size += count * 20
    for _ in range(events):
        count = rng.randrange(15)
        name = rng.choice((b"", b"step", b"intervals", b"fire", b"x" * 31, b"x" * 36)) + b"\0"
        marks = b"".join(struct.pack("<f", i * 0.25) for i in range(count))
        domains = count + rng.choice((0, 0, 1))
        body = marks + rng.randbytes(domains) + name
        raw += struct.pack("<IIHBBI", program.put(body), 0, count, domains, rng.randrange(4), 0)
        size += 44 + count * 5
    source = program.put(raw)
    start = calls.FRAME + calls.THINGS
    program.keep(calls.WORD, "all input bytes", start, len(program.things))
    size += 32 + (-size % 4)
    allocation = program.put(b"\xCD" * size)
    program.gives(program.call(SIZE, source), "computed size")
    program.gives(program.call(COOK, source, esi=allocation + 16), "created clip")
    program.output = allocation + 16 - calls.FRAME
    program.keep(calls.WORD, "allocation", allocation, size)
    return program


def padding(frame, clip):
    """Locate only the unspecified bytes, using the original result's own layout."""
    table, tracks, lists, at, bones, channels, _ = struct.unpack_from("<7I", frame, clip)

    def label(start, width):
        return slice(frame.index(0, start, start + width) + 1, start + width)

    for i in range(tracks):
        yield label(clip + table + 72 * i, 64)
    for i in range(bones * 9):
        head = clip + channels + i * 8
        count, data = struct.unpack_from("<II", frame, head)
        end = head + data + 16 * count
        yield slice(end - 16, end)
    for i in range(lists):
        yield label(clip + 8 + at + 44 * i, 32)


class Cooks(calls.Check):
    def make(self, seed, group):
        programs, job = super().make(seed, group)
        for program in programs:
            program.mutation = group in calls.TURN_GROUPS
        return programs, job

    def difference(self, program, one, other):
        # The real port must zero the padding. Mutation runs compare two
        # native writers, both of which leave it unspecified.
        one = bytearray(one)
        if program.mutation:
            other = bytearray(other)
        for slot in padding(one, program.output):
            one[slot] = bytes(slot.stop - slot.start)
            if program.mutation:
                other[slot] = one[slot]
        return super().difference(program, one, other)


CHECK = Cooks(
    kinds=((cook, 1),), own={}, entry=SIZE, told=0.9,
    ported=((0x3A84A0, 0x3A85B3), (0x3A8620, 0x3A86B7), (0x3B3050, 0x3B317F),
            (0x3B3200, 0x3B324E), (0x3B3250, 0x3B3333), (0x3B33B0, 0x3B3811),
            (COOK, 0x3B50CB), (SIZE, 0x3B5194), (0x3B7050, 0x3B7081), (0x3B7090, 0x3B7258)),
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 562, "track lookup, packed curves, event lists, sizes and surrounding bytes agree", cases=10_000)
