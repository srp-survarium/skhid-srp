#!/usr/bin/env python3
"""Patch 562 (clip_cook over crates/animation): a clip from its file to what the pose reads, by the original exe and by the built
one, on this machine's CPU (calls_026g.py):

    python check_clip_cook_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a clip's file as it lies on the disk, and what the resource manager does with it: the file is in its memory (0x3AAB90),
the config of its bones' names came too (0x3AA6B0, at times again with another config, or one of the two did not come), how
large it will be (0x3AACF0), and it is cooked into that much room (0x3AAD00). Files of up to four bones, and of 24: curves of 1 to 25
control points with knots that stand still, go on by about 1e-7 or by much, lists of marks with names of any length and
values of nought and its negative. Compared are the cooked clip with what stands around it, how large it was said to be, what
the manager is told and in which order, and everybody's counts. Not compared: the room in front of the file's curves and
lists, where the original puts addresses and ours nothing, and the word of the resource where ours has the file's length. What
the original leaves unwritten in a cooked clip must be nought in ours.

The game's own clips (2,613 in its files and patches) all have their curves and lists one behind the other to the last byte."""
import struct
import zlib

import calls_026g as calls
import resource_cooks_026g as cooks
from check_bullet_flight_026g import Thing
from resource_cooks_026g import INDEXED, NAMED, TEXT, forged, node

LOADED, NAME, MEASURE, MAKE = 0x3AAB90, 0x3AA6B0, 0x3AACF0, 0x3AAD00
HEAD, NODE = 0x110, 0x34


def names(program, values, count):
    """The config of a clip's bones' names, held `count` times."""
    array = node(program, INDEXED, [node(program, TEXT, value) for value in values], b"bones_names")
    return program.put(Thing(0x110, _D0=count, _108=program.put(node(program, NAMED, [array]))))


def curve(rng, most=25):
    # Repeated knots also carry control values. Vary the right edge, the length of the
    # unrolled counting loop, and the intervals on either side of the 1e-7 cut.
    count = rng.randint(1, most)
    t = rng.choice((0., 0., -0., rng.uniform(0., 1.)))
    points = b""
    for i in range(count):
        if i >= 4:
            t += rng.choice((0., 0., 0.9e-7, 1.e-7, 1.1e-7, 1., 2., rng.uniform(0., 10.)))
        points += struct.pack("<2f", t, rng.choice((0., -0., rng.uniform(-20., 20.), rng.uniform(-0.2, 0.2))))
    return struct.pack("<I", count) + points


def marks(rng):
    """A list's numbers and its body, which ends on a whole word from its kinds on."""
    count = rng.randrange(15)
    kinds = rng.randbytes(count + rng.choice((0, 0, 1)))
    behind = kinds + rng.choice((b"", b"step", b"intervals", b"x" * 31, b"y" * 36)) + b"\0"
    frames = b"".join(struct.pack("<f", i * 0.25) for i in range(count))
    return struct.pack("<H2B", count, len(kinds), rng.randrange(4)), frames + behind + rng.randbytes(-len(behind) % 4)


def file(rng, bones, lists):
    """A clip's file, with anything where the game puts addresses: the bytes, and where those places are."""
    head = struct.pack("<HBB", bones, lists, rng.randrange(3)) + rng.randbytes(bones * 72)
    listed = [marks(rng) for _ in range(lists)]
    slots = [(4, bones * 72)] + [(len(head) + 16 * n, 8) for n in range(lists)]
    head += b"".join(rng.randbytes(8) + numbers + rng.randbytes(4) for numbers, _ in listed)
    curves = b"".join(curve(rng, 25 if bones < 9 else 5) for _ in range(bones * 9))
    return head + curves + b"".join(body for _, body in listed), slots


def largest(clip):
    """No cooked clip is larger, whichever of its control points make a knot."""
    bones, lists = struct.unpack_from("<HB", clip)
    points = (len(clip) - 4 - bones * (72 + 36) - lists * 16) // 8
    return 28 + 144 * bones + 20 * points + 60 * lists + 32 & ~3


def goes(program, clip, slots, configs, results=None, asked_with=0):
    """The manager's four calls for a clip's file. `results`: how its names came, if they did not."""
    memory = program.put(b"\xCD" * HEAD + clip)
    first, second, third = (cooks.query(program, asked_with) for _ in range(3))
    came = [cooks.results(program, second, [memory, config], **(results or {})) for config in configs]
    around = program.put(b"\xCD" * (NODE + largest(clip)))
    program.fill(around, bytes(NODE))
    managed = program.put(Thing(0x118, _D4=around, _DC=2))
    cooks.listens(program, 64)
    program.write(cooks.MEMORY, 0)
    program.cooked = None if results else around + NODE - calls.FRAME
    program.spare = []
    cooks.everything(program, [(memory + 0x10C, 4), *((memory + HEAD + at, size) for at, size in slots if size)])
    program.call(LOADED, first, memory, HEAD + len(clip))
    for one in came:
        program.call(NAME, one, second)
    if results:
        return program
    program.gives(size := program.call(MEASURE, memory, 4, 0), "how large it is")
    program.op(calls.COPY, ecx=1, esi=size, edi=managed + 0x5C)
    program.call(MAKE, third, memory, 4, managed)
    return program


def cook(rng):
    # the library sorts more than 16 names in another way
    bones, lists = rng.choice((0, 1, 1, 1, 2, 2, 3, 3, 4, 4, 24)), rng.randrange(4)
    program = calls.Program("clips with marks" if lists else "clips without marks")
    clip, slots = file(rng, bones, lists)
    called = [str(n).encode() + b"x" * rng.choice((0, 3, 27, 62, 70)) for n in range(bones)]
    for n in range(1, bones):
        like, how = called[rng.randrange(n)][:63], rng.random()
        if how < 0.2:
            # another name with its checksum, that may begin as it does; the game's sort says which of two like names is first
            # only of 16 at most
            name = forged(like[:rng.randrange(5)], zlib.crc32(like))
            if name and (bones <= 16 or name not in called):
                called[n] = name
        elif how < 0.25 and bones <= 16:
            called[n] = like
    rng.shuffle(called)
    # the first config is let go when the names come again, and nobody else may have it then
    configs = [names(program, called, rng.randrange(2) if again else 3) for again in ((True, False) if rng.random() < 0.2 else (False,))]
    return goes(program, clip, slots, configs)


def without(rng):
    """The file or its names did not come."""
    program = calls.Program("clips without a file")
    clip, slots = file(rng, 1, 0)
    why = [(rng.choice((0, 0, 3, 11)), rng.choice((0, 1, 2, 3))) for _ in range(2)]
    asked_with = rng.choice((0, program.put(Thing(0x50, _4C=0)), program.put(Thing(0x50, _4C=rng.choice((1, 0x100))))))
    return goes(program, clip, slots, [names(program, [b"one"], 2)], dict(succeeded=rng.choice((0, 2, 3)), failures=why), asked_with)


def padding(frame, clip):
    """The bytes of a cooked clip that the original leaves as they were, by its own layout."""
    table, tracks, lists, at, bones, channels, _ = struct.unpack_from("<7I", frame, clip)

    def label(start, width):
        end = frame.index(0, start, start + width) + 1
        return end, start + width - end

    for i in range(tracks):
        yield label(clip + table + 72 * i, 64)
    for i in range(bones * 9):
        head = clip + channels + i * 8
        count, data = struct.unpack_from("<II", frame, head)
        yield head + data + 16 * count - 16, 16
    for i in range(lists):
        yield label(clip + 8 + at + 44 * i, 32)


class Clips(cooks.Cooks):
    def make(self, seed, group):
        programs, job = super().make(seed, group)
        for program in programs:
            program.turned = group in calls.TURN_GROUPS
        return programs, job

    def difference(self, program, one, other):
        if program.cooked is None:
            return super().difference(program, one, other)
        one, other = bytearray(one), bytearray(other)
        for at, size in padding(one, program.cooked):
            one[at:at + size] = bytes(size)
            if program.turned:
                other[at:at + size] = bytes(size)
        return super().difference(program, one, other)


CHECK = Clips(
    kinds=((cook, 0.95), (without, 0.05)), own={}, entry=MAKE, told=1.0,
    ported=((NAME, 0x3AA877), (LOADED, 0x3AAC20), (MEASURE, 0x3AAD00), (MAKE, 0x3AAD83), (0x3A84A0, 0x3A85B3),
            (0x3A8620, 0x3A86B7), (0x3B3050, 0x3B317F), (0x3B3200, 0x3B324E), (0x3B3250, 0x3B3333), (0x3B33B0, 0x3B3811),
            (0x3B4EA0, 0x3B4F38), (0x3B4F40, 0x3B50CB), (0x3B50D0, 0x3B5194), (0x3B7050, 0x3B7081), (0x3B7090, 0x3B7258),
            (0x3B7260, 0x3B7B30)),
    untold=frozenset((
        0x3AABB4,  # of which file the size is asked for, which nobody reads
        # what stands in a list's, a channel's and a track's numbers until they are written, and whether there is such a place
        0x3A8632, 0x3A8647, 0x3B5003, 0x3B706C, 0x3B707A,
        0x3B307A,  # whether the spans are counted by four or one at a time
        # the library's sort of the names: whichever way these go, its last pass (0x3B7340) still puts every name where it belongs
        # whether more than 16 are parted, and after how many partings it gives up and sorts by a heap instead: no row gets there
        0x3B7206, 0x3B7284, 0x3B729A, 0x3B731E,
        # which of three names the others are parted by
        0x3B73C8, 0x3B73D5, 0x3B73D9, 0x3B73E1, 0x3B73EB, 0x3B7404, 0x3B7408, 0x3B7417, 0x3B741B, 0x3B7423, 0x3B742D, 0x3B7443,
        0x3B744B, 0x3B745F, 0x3B7473, 0x3B7484, 0x3B7488, 0x3B7490, 0x3B749A, 0x3B74B0, 0x3B74B4, 0x3B74CC,
        # on which side of it one goes
        0x3B74FC, 0x3B7514, 0x3B7518, 0x3B7520, 0x3B752A, 0x3B753C, 0x3B754B, 0x3B755C, 0x3B7560, 0x3B7568, 0x3B7572, 0x3B7584,
        0x3B7588,
        # whether one that begins as the first does is compared to its end: if not, it goes the way of the others, to the same place
        0x3B7738,
        # that heap
        0x3B7645, 0x3B765C, 0x3B766A, 0x3B7679, 0x3B767D, 0x3B7685, 0x3B768F, 0x3B76A1, 0x3B76EE, 0x3B7816, 0x3B7883, 0x3B7958,
        0x3B7992, 0x3B79B5, 0x3B79D3, 0x3B79E4, 0x3B79E8, 0x3B79F0, 0x3B79FA, 0x3B7A0C, 0x3B7A2E, 0x3B7A30, 0x3B7A95, 0x3B7AB0,
        0x3B7AC4, 0x3B7AC8, 0x3B7AD0, 0x3B7ADA, 0x3B7AEC, 0x3B7B08,
    )),
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 562, "clips, their sizes, what the manager is told and every count are the original's", cases=10_000)
