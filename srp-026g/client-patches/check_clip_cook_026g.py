#!/usr/bin/env python3
"""Patch 562 (clip_cook over crates/animation): a clip from its file to what the pose reads, by the original exe and by the built
one, on this machine's CPU (calls_026g.py):

    python check_clip_cook_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a clip's file as it lies on the disk, and what the resource manager does with it: the file is in its memory (0x3AAB90),
the config of its bones' names came too (0x3AA6B0, at times again with another config, or one of the two did not come), how
large it will be (0x3AACF0), and it is cooked into that much room (0x3AAD00). Then it plays alone on a skeleton with its bones,
at a few moments, and each exe says where the bones are (0x39F7A0, as for a bullet; the scales are asked by check_poses). Files of
up to four bones, and of 24: curves of up to 60 control points with knots that stand still, go on by about 1e-7 or by much; curves
that stand still themselves; lists of marks with names of any length; and values of nought and its negative.

What the manager is told and in which order, everybody's counts and every matrix are the original's bits. The cooked clips are
not the same bytes: ours have a layout of their own (crates/animation, clip.rs), which is read here a second time. Compared are

- each channel: its knots and its cubics to the last bit, or that every cubic of the original's is the one number ours has kept.
  So it has the original's value at every moment;
- the guide to those cubics: for every slot of time the last record that holds before any moment of the slot;
- how long the clip is, its kind and its lists of marks, read in both the way the game's code reads them;
- how large it was said to be, and that nothing is written behind that.

Of the original's cooked clip one thing is left out, a last knot that is not its first channel's: no cubic begins there, and a
moment past it is asked of the cubic before.

Two rules, which all 2,613 clips in the game's files keep: a curve goes on in time (one that does not has no cubic, and the
original leaves its room as it was), and its control points never go back."""
import bisect
import struct
import zlib

import calls_026g as calls
import check_object_queries_026g as queries
import resource_cooks_026g as cooks
from check_bullet_flight_026g import Thing, f32
from resource_cooks_026g import INDEXED, NAMED, TEXT, forged, node

LOADED, NAME, MEASURE, MAKE, POSE = 0x3AAB90, 0x3AA6B0, 0x3AACF0, 0x3AAD00, 0x39F7A0
HEAD, NODE = 0x110, 0x34
CHANNELS, DRAWN, MATRIX, OBJECT = 9, 6, 0x40, 0x1111
#: two knots nearer than this are one (0x3B3050)
KNOT_EPSILON, = struct.unpack("<f", f32(1e-7))


def names(program, values, count):
    """The config of a clip's bones' names, held `count` times."""
    array = node(program, INDEXED, [node(program, TEXT, value) for value in values], b"bones_names")
    return program.put(Thing(0x110, _D0=count, _108=program.put(node(program, NAMED, [array]))))


def curve(rng, most=25, first=None):
    """A curve's control points, from the frame `first` on if it is given."""
    # Repeated knots also carry control values. Vary the right edge, the length of the
    # unrolled counting loop, and the intervals on either side of the 1e-7 cut.
    count = rng.randint(5, most)
    t = rng.choice((0., 0., -0., rng.uniform(0., 1.))) if first is None else first
    stands = rng.choice((None, None, None, 0., -0., 1., rng.uniform(-20., 20.)))
    points = []
    for i in range(count):
        if i >= 4:
            # it goes on at least once, in single precision too
            t += rng.choice((1.3e-7, 1., 30.) if i == 4 else (0., 0., 0.9e-7, 1.e-7, 1.1e-7, 1., 2., rng.uniform(0., 10.)))
        points.append((t, rng.choice((0., -0., rng.uniform(-20., 20.), rng.uniform(-0.2, 0.2))) if stands is None else stands))
    return points


def marks(rng):
    """A list: its name, its kind, its marks' frames and what they are, more of these than of those at times."""
    count = rng.randrange(15)
    return (rng.choice((b"", b"step", b"intervals", b"x" * 31, b"y" * 36)), rng.randrange(4), [i * 0.25 for i in range(count)],
            rng.randbytes(count + rng.choice((0, 0, 1))))


def file(kind, curves, lists=(), anything=bytes):
    """A clip's file of these curves, nine a bone: its bytes, and where the places are that the game puts addresses in, which are
    `anything` before."""
    bones = len(curves) // CHANNELS
    head = struct.pack("<HBB", bones, len(lists), kind) + anything(bones * 72)
    slots = [(4, bones * 72)] + [(len(head) + 16 * n, 8) for n in range(len(lists))]
    bodies = b""
    for name, of, frames, kinds in lists:
        head += anything(8) + struct.pack("<H2B", len(frames), len(kinds), of) + anything(4)
        # the body ends on a whole word from its kinds on
        behind = kinds + name + b"\0"
        bodies += f32(*frames) + behind + anything(-len(behind) % 4)
    points = b"".join(struct.pack("<I", len(curve)) + f32(*(number for point in curve for number in point)) for curve in curves)
    return head + points + bodies, slots


def spans(points):
    """How many cubics a curve makes (0x3B3050)."""
    frames = struct.unpack(f"<{len(points)}f", f32(*(frame for frame, _ in points)))[3:]
    apart = [after - at for at, after in zip(frames, frames[1:])]
    return sum(between >= KNOT_EPSILON for between in struct.unpack(f"<{len(apart)}f", f32(*apart)))


def largest(curves, lists=()):
    """Room for a clip as either exe cooks it. The original's is as large as this without the last two: ours has a longer head,
    may fill up four rows and four channels of each kind, and has a guide to its cubics of an eighth as much."""
    cubics = sum(map(spans, curves))
    return (28 + 16 * len(curves) + 20 * (cubics + len(curves)) + sum(44 + 5 * len(frames) for _, _, frames, _ in lists)
            + 600 + 5 * cubics // 2 + 3 & ~3)


def makes(program, clip, room, configs, results=None, asked_with=0):
    """The manager's calls for a clip's file, with `room` bytes for what becomes of it. Answers with its memory, and with the
    managed resource, its node and how large the clip was said to be; none of these if the file or its names did not come
    (`results`)."""
    memory = program.put(b"\xCD" * HEAD + clip)
    first, second, third = (cooks.query(program, asked_with) for _ in range(3))
    came = [cooks.results(program, second, [memory, config], **(results or {})) for config in configs]
    around = program.put(b"\xCD" * (NODE + room))
    program.fill(around, bytes(NODE))
    managed = program.put(Thing(0x118, _D4=around, _DC=2))
    program.call(LOADED, first, memory, HEAD + len(clip))
    for one in came:
        program.call(NAME, one, second)
    if results:
        return memory, None
    size = program.call(MEASURE, memory, 4, 0)
    program.op(calls.COPY, ecx=1, esi=size, edi=managed + 0x5C)
    program.call(MAKE, third, memory, 4, managed)
    return memory, (managed, around, size)


def plays(rng, program, managed, bones, first, last):
    """The clip plays alone on a skeleton whose bones are its own, all of them on the root, and says where they are. It is asked
    within its time, as the game does (0x39FFD0)."""
    body = program.put(bytes(0x110 + 0x1C * (bones + 1)))
    bone = lambda n: body + 0x110 + 0x1C * n
    program.fill(body, bytes(Thing(0x110, _108=bones + 1)) + struct.pack("<7I", 0, 0, bone(1), bone(bones + 1), 0xFFFFFFFF, 0, 3)
                 + b"".join(struct.pack("<7I", 0, bone(0), 0, 0, 0xFFFFFFFF, n, 3) for n in range(bones)))
    interval = program.put(struct.pack("<5I", managed, 0, 0, 0, 0))
    a_node = program.put(Thing(0x68, _18=interval, _30=OBJECT, _48=1, _58=0xFFFFFFFF))
    state = program.put(Thing(0xB0, _68=1.0, _A8=a_node))
    tree = program.put(Thing(0x30, _0=1, _10=state, _20=1))
    nobody, out = program.put(bytes(0x20)), program.put(b"", bones * MATRIX)
    for frame in (first, last, *(rng.uniform(first, last) for _ in range(3))):
        program.write(state + 0x6C, struct.unpack("<I", f32(frame / 30))[0])
        program.call(POSE, OBJECT, body, out, 2, 0, ecx=tree, eax=nobody)
        program.dump("a pose", f"where the bones are at frame {frame:.6g}", bones * MATRIX, esi=out)


def goes(program, clip, slots, room, configs, results=None, asked_with=0, then=None):
    """What a clip's file becomes, and `then` what is asked of it; all that is there is compared, as the calls leave it."""
    program.cooked = None
    cooks.listens(program, 64)
    program.write(cooks.MEMORY, 0)
    memory, made = makes(program, clip, room, configs, results, asked_with)
    program.spare = []
    but = [(memory + 0x10C, 4), *((memory + HEAD + at, size) for at, size in slots if size)]
    if made:
        managed, around, size = made
        program.gives(size, "how large it is")
        program.cooked, program.room = around + NODE - calls.FRAME, room
        program.sizes = size - calls.FRAME, managed + 0x5C - calls.FRAME
    cooks.everything(program, but)
    if made and then:
        then(program, managed)
    return program


def cook(rng):
    # the library sorts more than 16 names in another way
    bones, lists = rng.choice((0, 1, 1, 1, 2, 2, 3, 3, 4, 4, 24)), rng.randrange(4)
    program = calls.Program("clips with marks" if lists else "clips without marks")
    # all curves of a clip begin and end together in the game; here some do not
    together = rng.random() < 0.85
    first = rng.choice((0., 0., 0., rng.uniform(0., 1.))) if together else None
    curves = [curve(rng, {1: 60, 24: 6}.get(bones, 25), first) for _ in range(bones * CHANNELS)]
    last = max((points[-1][0] for points in curves), default=0) + rng.choice((0., 1., 1.5))
    if together:
        for points in curves:
            if points[-1][0] != last:
                points.append((last, points[-1][1]))
    listed = [marks(rng) for _ in range(lists)]
    clip, slots = file(rng.randrange(3), curves, listed, rng.randbytes)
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
    twice = rng.random() < 0.2
    configs = [names(program, called, rng.randrange(2) if again else 3) for again in ((True, False) if twice else (False,))]
    then = lambda program, managed: plays(rng, program, managed, bones, first, last)
    return goes(program, clip, slots, largest(curves, listed), configs, then=then if bones and together else None)


def without(rng):
    """The file or its names did not come."""
    program = calls.Program("clips without a file")
    curves = [curve(rng) for _ in range(CHANNELS)]
    clip, slots = file(0, curves, anything=rng.randbytes)
    why = [(rng.choice((0, 0, 3, 11)), rng.choice((0, 1, 2, 3))) for _ in range(2)]
    asked_with = rng.choice((0, program.put(Thing(0x50, _4C=0)), program.put(Thing(0x50, _4C=rng.choice((1, 0x100))))))
    failed = dict(succeeded=rng.choice((0, 2, 3)), failures=why)
    return goes(program, clip, slots, largest(curves), [names(program, [b"one"], 2)], failed, asked_with)


def cooked(exe, clips):
    """What an exe makes of clips' files, each [its bytes, room for what it becomes, its bones' names]."""
    programs, made = [], []
    # a name is a value of the config and its text
    needs = [len(clip) + room + 48 * len(called) + 0x1800 for clip, room, called in clips]
    most = max([calls.THINGS_SIZE, *needs])
    for (clip, room, called), size in zip(clips, needs):
        if not programs or len(programs[-1].things) + size > most or len(programs[-1].ops) + 8 > calls.OPS:
            programs.append(calls.Program("clips", most))
            cooks.listens(programs[-1], 0x100)
        program = programs[-1]
        _, (_, around, size) = makes(program, clip, room, [names(program, called, 3)])
        made.append((len(programs) - 1, around + NODE - calls.FRAME, size - calls.FRAME))
    if not made:
        return []
    program = calls.assembled(calls.code(CHECK.setup, CHECK.extra)).ljust(calls.BEYOND + CHECK.room - calls.DATA, b"\0")
    job = calls.native.Job(calls.DATA, (), calls.DATA, program, calls.FRAME, [one.frame() for one in programs])
    frames = [frame for frame, _ in calls.native.Runner().run(CHECK.answered(exe), job)]
    out = []
    for n, at, size in made:
        size, = struct.unpack_from("<I", frames[n], size)
        out.append(frames[n][at:at + size])
    return out


class HoldsClips:
    """A check whose things hold cooked clips: each exe finds those that it cooked itself, of the same files."""

    def given(self, exe, programs, job):
        held = [getattr(program, "clips", ()) for program in programs]
        made, frames = iter(cooked(exe, [clip for clips in held for _, _, clip in clips])), []
        for clips, frame in zip(held, job.frames):
            frame = bytearray(frame)
            for resource, around, (_, room, _) in clips:
                one = next(made)
                assert len(one) <= room
                at = around + NODE - calls.FRAME
                frame[at:at + len(one)] = one
                struct.pack_into("<I", frame, resource + 0x5C - calls.FRAME, len(one))
            frames.append(bytes(frame))
        return calls.replace(job, frames=frames)


def hold(program, called, curves, kind=0, lists=(), references=1, waits=0, pins=0):
    """Room for a clip that each exe cooks itself (HoldsClips), of its bones' names and its curves, nine a bone: its resource and
    its node, whose bytes `pins` others hold where they are; `waits` is told when the last one lets go."""
    room = largest(curves, lists)
    around = program.put(Thing(NODE, _10=waits, _2C=pins) + bytes(room))
    resource = program.put(Thing(0xE0, _D4=around, _DC=references))
    program.clips = [*getattr(program, "clips", ()), (resource, around, (file(kind, curves, lists)[0], room, called))]
    return resource, around


class Channel:
    """A channel by itself: its knots but the last, its cubics, or the one number it always has."""

    def __init__(self, knots=(), cubics=(), still=None):
        self.knots, self.cubics, self.still = knots, cubics, still

    def is_as(self, original):
        if self.still is None:
            return self.knots == original.knots and self.cubics == original.cubics
        # a constant of nought below nought gives either nought, by the moment
        nought = lambda terms: all(term << 1 & 0xFFFFFFFF == 0 for term in struct.unpack("<3I", terms))
        return self.still != b"\0\0\0\x80" and all(cubic[:4] == self.still and nought(cubic[4:]) for cubic in original.cubics)


def original_channels(clip):
    """Of a clip as the original cooks it: each track's nine channels."""
    tracks, count, _, _, bones, channels, _ = struct.unpack_from("<7I", clip)
    out = []
    for track in range(count):
        bone, = struct.unpack_from("<I", clip, tracks + 72 * track + 68)
        for number in range(CHANNELS):
            head = channels + 8 * (CHANNELS * bone + number)
            knots, data = struct.unpack_from("<2I", clip, head)
            of = lambda at, size, n: [clip[head + data + at + size * k:][:size] for k in range(n)]
            out.append(Channel(of(16 * knots, 4, knots - 1), of(0, 16, knots - 1)))
    return out


def slot(first, pace, frame):
    """Which row of the guide a frame has, by our cook's arithmetic."""
    into, = struct.unpack("<f", f32(frame - first))
    return max(int(into * pace), 0)


def our_channels(clip):
    """The same of a clip as ours cooks it. Fails if its guide is wrong, or what fills up a four is not what is there already."""
    head = struct.unpack_from("<19I", clip)
    rows, slots, records = head[0], head[1], head[4]
    lone, more, first = head[9:11], head[11:13], clip[60:64]
    begins, pace = struct.unpack("<f", first)[0], struct.unpack_from("<f", clip, 68)[0]
    at = 76

    def cut(size):
        nonlocal at
        at += size
        return clip[at - size:at]

    of = lambda what, size: [what[n:n + size] for n in range(0, len(what), size)]
    fours, counts = -(-rows // 4), (DRAWN, CHANNELS - DRAWN)
    lone_drawn, still_drawn = cut(64 * lone[0]), cut(16 * fours * counts[0])
    lone_sized, still_sized = cut(64 * lone[1]), cut(16 * fours * counts[1])
    places = [[struct.unpack("<" + "H" * (4 * n), cut(8 * n)) for n in (lone[part], more[part])] for part in (0, 1)]
    width = 4 * sum(more)
    guide = [struct.unpack(f"<{width}H", cut(2 * width)) for _ in range(slots + 1)]
    kept = of(cut(20 * records), 20)
    out = {}
    for part, (cubics, still) in enumerate(((lone_drawn, still_drawn), (lone_sized, still_sized))):
        channels, numbers = {}, {}

        def put(place, number, channel):
            before = channels.setdefault(place, channel)
            assert before.knots == channel.knots and before.cubics == channel.cubics, "a channel is there twice, and not the same"
            numbers.setdefault(place, number)

        for n, place in enumerate(places[part][0]):
            block = cubics[64 * (n // 4):][:64]
            put(place, n, Channel([first], [b"".join(block[16 * power + 4 * (n % 4):][:4] for power in range(4))]))
        for n, place in enumerate(places[part][1]):
            column = [row[4 * more[0] * part + n] for row in guide]
            mine = kept[column[0]:column[-1] + 1]
            later = [slot(begins, pace, struct.unpack("<f", record[:4])[0]) for record in mine[1:]]
            assert column == [column[0] + bisect.bisect_left(later, row) for row in range(slots + 1)], "the guide"
            put(place, 0x10000 | n, Channel([record[:4] for record in mine], [record[4:] for record in mine]))
        for place, value in enumerate(of(still, 4)):
            four, number, lane = place // (4 * counts[part]), place // 4 % counts[part], place % 4
            if place in channels:
                # which of its kind it is, in what is no number
                assert struct.unpack("<I", value)[0] == 0x7FC00000 | numbers[place], "where a channel is"
            if (row := 4 * four + lane) < rows:
                out[row, part * DRAWN + number] = channels.get(place) or Channel(still=value)
            else:
                assert place not in channels and value == bytes(4), "a row of no bone"
    return [out[row, number] for row in range(rows) for number in range(CHANNELS)]


def as_the_game_reads(clip, moves):
    """What the game's own code asks of a clip, in its way: how long it is (0x3B102D), if it has a bone, its kind (0x3B5505) and
    its lists of marks (0x3A85C0, 0x3B446A)."""
    word = lambda at: struct.unpack_from("<I", clip, at)[0]
    channel, ends, lists = word(0x14), None, []
    if moves:
        count, data = word(channel), word(channel + 4)
        ends = clip[channel + data + 16 * count:][:4], clip[channel + data + 20 * count - 4:][:4]
    for n in range(word(8)):
        head = 8 + word(12) + 0x2C * n
        marks, at, of = struct.unpack_from("<3I", clip, head + 0x20)
        lists.append((clip[head:clip.index(0, head)], of, clip[head + 0x20 + at:][:5 * marks]))
    return ends, word(0x18), lists


def our_difference(original, ours, room, size):
    """How a clip that ours cooked is not the original's: what, or None. `ours`: all there is in its room."""
    if any(byte != 0xCD for byte in ours[size:room]):
        return "something is written behind the clip"
    ours = ours[:size]
    try:
        moves = struct.unpack_from("<I", original, 16)[0] > 0
        if as_the_game_reads(original, moves) != as_the_game_reads(ours, moves):
            return "what the game reads of a clip"
        channels, our = original_channels(original), our_channels(ours)
    except (AssertionError, struct.error, IndexError, ValueError) as wrong:
        return f"the layout: {wrong!r}"
    if len(channels) != len(our):
        return "how many channels it has"
    wrong = (n for n, (one, other) in enumerate(zip(channels, our)) if not other.is_as(one))
    return next((f"channel {n % CHANNELS} of row {n // CHANNELS}" for n in wrong), None)


def padding(frame, clip):
    """The bytes of a cooked clip that the original leaves as they were, by its own layout."""
    table, tracks, lists, at, bones, channels, _ = struct.unpack_from("<7I", frame, clip)

    def label(start, width):
        end = frame.index(0, start, start + width) + 1
        return end, start + width - end

    for i in range(tracks):
        yield label(clip + table + 72 * i, 64)
    for i in range(bones * CHANNELS):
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
        one, other, at = bytearray(one), bytearray(other), program.cooked
        if program.turned:
            # the original's own clips, both
            for start, size in padding(one, at):
                one[start:start + size] = other[start:start + size] = bytes(size)
            return super().difference(program, one, other)
        said, held = program.sizes
        size, ours = (struct.unpack_from("<I", frame, said)[0] for frame in (one, other))
        found = our_difference(bytes(one[at:at + size]), bytes(other[at:at + program.room]), program.room, ours)
        if found:
            return found, 0, size, ours
        for frame in one, other:
            frame[at:at + program.room] = bytes(program.room)
            frame[said:said + 4] = frame[held:held + 4] = bytes(4)
        return super().difference(program, one, other)


CHECK = Clips(
    kinds=((cook, 0.95), (without, 0.05)), own={}, entry=MAKE, told=1.0,
    setup=f"    mov dword [{queries.SSE2_FLAG}], 1\n",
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
    calls.main(CHECK, __doc__, 562, "every channel of the clips, their marks, the poses they make, what the manager is told and "
               "every count are the original's", cases=10_000)
