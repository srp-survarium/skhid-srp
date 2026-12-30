#!/usr/bin/env python3
"""Patches 576 and 577 (scene_cook, scene_play over crates/animation): a scene of clips made of its config, asked what each of its
targets plays, and ended, by the original exe and by the built one, on this machine's CPU (resource_cooks_026g.py):

    python check_scene_cook_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a scene's life as the game gives it one: its config as the loader leaves it and the clips it asked for, handed to the
cook's callback (0x3AAFC0); each target asked for its expression (0x3B5A60), as object_skeleton_visual asks (0x292703, 0x292750);
the expressions let go by the game's own code; and the scene given back by its cook (0x3AC310). Scenes have 1 to 3 targets one
after the other, in a round or not, 1 to 5 clips of 1 to 3 intervals, and mixes of clips and of mixes, a node in several of them.
Every number is a whole one or a float, as a config may have either.

Compared are the whole scene and every expression, word by word, each address by what it leads to; what the resource manager is
told; the cook's query, the clips with their counts, and the config. Two things are an exe's own. One is how many pieces of memory a
scene is in: ours is in one, which is given back; the original loses the weight of each share of a mix and its blend (0x3B5790
gives back their list alone). The other is what stands in an expression's buffer that no part of it leads to: the original lays
each clip's intervals twice, 0x342DB5 and 0x394C04, and reads the second ones.

The game's own scenes (19 files, on maps 820 times) each have one target that plays one clip of one interval for ever.
What no row has, for ours stops at it with a report: links that lead nowhere, into a clip, out of a target into a mix or twice into
one target; a target or a mix of nothing; a mix that is a share of itself; ids or targets' numbers twice; a clip without an
interval, one that repeats from an interval it does not have, or starts behind its last one; interpolators of another type than
0, 1 and 2. The original reads what is behind, or recurses for ever, when it gets to one."""
import struct
from dataclasses import dataclass

import calls_026g as calls
import check_clip_cook_026g as cook
import check_lexeme_build_026g as build
import resource_cooks_026g as cooks
from calls_026g import Program, main
from check_bullet_flight_026g import Thing, f32
from resource_cooks_026g import FLOAT, INDEXED, INTEGER, NAMED, TEXT, node

COOK, SAY, GIVEN_BACK = 0x3AAFC0, 0x3B5A60, 0x3AC310
#: where the process's allocator takes memory from (a list's by the second, which would also make a piece longer), and gives it back
TAKE, TAKE_ANEW, GIVE = 0x106EF0, 0x107070, 0x106FC0
#: dynamic_cast, of a node to its class and to all of it: what these are asked of is that object from its start on
CASTS = tuple((at, b"\x8B\x44\x24\x04\xC3") for at in (0x42A64E, 0x42A390))
#: at EXTRA: where the next piece of memory is, where the pieces end, and what is called there
NEXT_PIECE, PIECES_END = calls.EXTRA + 0x800, calls.EXTRA + 0x804
TAKES, TAKES_ANEW, GIVES, ASKS, LETS_GO, ENDS = (calls.EXTRA + 0x808 + 5 * n for n in range(6))
#: how much room a row has for the pieces, and for each expression: where it is told, then its buffer
PIECES, SAID, BUFFER = 0x2000, 0x10, 0x1C00
# a row makes a dozen calls and keeps nothing by `dump`: its frame is its things, or 500 of them would take twice the memory
calls.OPS, calls.LEFT_SIZE, calls.THINGS_SIZE = 32, 0, 0x1C000
calls.LEFT = calls.THINGS = calls.OPS * calls.OP_SIZE
calls.FRAME_SIZE = calls.THINGS + calls.THINGS_SIZE
#: the scene of the query it was given to (0xF00B0), and in that the table of its targets (0x29222A)
RESOURCE, TARGETS = 0xDC, 0x118
#: the classes of blends with their sizes, of a clip in an expression and of a weight
BLENDS, CLIP, WEIGHT = {0xA17130: 4, 0xA0B528: 8, 0xA23DD8: 12}, 0xA0B4EC, 0xA1CEAC

EXTRA = f"""
times 0x800 - ($ - $$ - {calls.EXTRA - calls.DATA:#x}) db 0
    dd 0, 0
    jmp near takes
    jmp near takes_anew
    jmp near gives
    jmp near asks
    jmp near lets_go
    jmp near ends_scene
takes_anew:                             ; EDI the piece that is to be longer, none here; (how many bytes)
    mov eax, [esp + 4]
    test edi, edi
    jnz full
takes:                                  ; EAX how many bytes: a piece, behind its size and a word that is 1 while it is somebody's
    mov ecx, [{NEXT_PIECE}]
    lea edx, [ecx + eax + 8 + 7]
    and edx, -8
    cmp edx, [{PIECES_END}]
    ja full
    mov [{NEXT_PIECE}], edx
    mov [ecx], eax
    mov dword [ecx + 4], 1
    lea eax, [ecx + 8]
    ret
gives:                                  ; EAX a piece, or 0
    test eax, eax
    jz .none
    dec dword [eax - 4]
.none:
    ret
asks:                                   ; (the scene's query, a target's number, room for an expression, its buffer)
    mov eax, [esp + 4]
    mov eax, [eax + {RESOURCE:#x}]
    mov eax, [eax + {TARGETS:#x}]
    mov ecx, [esp + 8]
    mov ecx, [eax + ecx * 4]
    push dword [esp + 16]
    push dword [esp + 16]
    mov eax, [ecx]
    call [eax + 4]
    ret
lets_go:                                ; (an expression), as object_skeleton_visual does (0x292719)
    mov eax, [esp + 4]
    mov ecx, [eax]
    dec dword [ecx + 0x10]
    jnz .held
    mov eax, [ecx]
    push 0
    call [eax]
.held:
    ret
ends_scene:                             ; (the scene's query)
    mov eax, [esp + 4]
    push dword [eax + {RESOURCE:#x}]
    call {GIVEN_BACK}
    ret
"""


def number(rng, program, value, key):
    """A number as a config has one: a float, or a whole number where it is one."""
    if float(value).is_integer() and rng.random() < 0.7:
        return node(program, INTEGER, int(value) & 0xFFFFFFFF, key)
    return node(program, FLOAT, float(value), key)


def table(program, values, key=None):
    """Values by their names: in the order of the names' checksums, among which the game looks one up by halves."""
    return node(program, NAMED, sorted(values, key=lambda value: struct.unpack_from("<I", value, 0x10)), key)


def whole(program, value, key):
    return node(program, INTEGER, value & 0xFFFFFFFF, key)


def blend(rng, program, key):
    seconds = rng.choice((0.0, 0.3, 1.0, 2.0, rng.uniform(0, 3)))
    return table(program, [whole(program, rng.choice((0, 1, 2, 2)), b"type"), number(rng, program, seconds, b"time"),
                           number(rng, program, rng.choice((0.005, 1.0, rng.uniform(1e-4, 0.1))), b"epsilon")], key)


class Film:
    """A clip a scene asked for: a managed resource, which each exe cooks itself, and how long its intervals are."""

    def __init__(self, rng, program, cuts):
        # its intervals start in it, and it is longer than a frame
        frames = rng.choice((30.0, 60.0, 45.5, rng.uniform(5, 90)))
        first = rng.choice((0.0, 0.0, 2.0))
        marks = sorted(rng.uniform(0, frames) for _ in range(cuts)) if cuts else []
        # the clip's two lengths of each interval agree, as those of every cut clip of the game do (check_lexeme_build_026g.py, rule 6)
        while cuts and not build.agree(tuple(build.single(mark) for mark in marks), build.single(build.single(build.single(first + frames) - build.single(first)) * build.SECONDS_A_FRAME)):
            marks = sorted(rng.uniform(0, frames) for _ in range(cuts))
        length = frames / 30
        starts = [mark / 30 for mark in marks]
        self.lengths = [b - a for a, b in zip(starts, starts[1:])] + [starts[0] + length - starts[-1]] if cuts else [length]
        curves = [[(frame, 0.0) for frame in (*(first,) * 4, first + frames)]] * cook.CHANNELS
        lists = [(b"anim_intervals", 1, marks, bytes(cuts))] if cuts else []
        self.at, _ = cook.hold(program, [b"object_movement"], curves, rng.randrange(2), lists, references=rng.choice((1, 2, 5)))


def clip(rng, program, films):
    """A clip's node: its values, and the films it asks for."""
    cuts = rng.choice((0, 0, 0, 1, 2, 4))
    film, starts_whole = Film(rng, program, cuts), not cuts
    # the intervals of one lexeme are of one clip, or of clips that go on into each other
    asked, lengths, intervals = [], [], []
    for n in range(rng.choice((1, 1, 1, 2, 3))):
        if n and rng.random() < 0.3:
            film = Film(rng, program, rng.choice((0, 0, 1, 3)))
        which = rng.randrange(len(film.lengths))
        asked.append(film.at)
        lengths.append(film.lengths[which])
        values = [whole(program, which, b"interval_id"), node(program, TEXT, b"resources/animations/single/fx/one", b"animation")]
        intervals.append(table(program, values))
    films += asked
    through = sum(lengths) * 0.999
    # the first one's very end, where that is whole seconds in the game's numbers too
    end = lengths[0] if starts_whole and lengths[0] in (1.0, 2.0) else 0.0
    offset = rng.choice((0.0, 0.0, end, min(1.0, through), rng.uniform(0, through), -0.5))
    group = lambda: rng.choice((-1, -1, 0, 3))
    values = [
        node(program, INDEXED, intervals, b"intervals"),
        whole(program, rng.choice((-1, -1, rng.randrange(len(intervals)))), b"cycle_from_interval_id"),
        whole(program, rng.choice((0, 0, 1, 2)), b"mixing_type"), number(rng, program, offset, b"offset"),
        table(program, [number(rng, program, rng.choice((1, 1, 2, 0.5, rng.uniform(0, 3))), b"value"),
                        blend(rng, program, b"interpolator")], b"time_scale"),
        table(program, [whole(program, group(), b"time_synchronizing_group"),
                        blend(rng, program, b"time_interpolator")], b"time_synchronization"),
        table(program, [whole(program, group(), b"weight_synchronizing_group"),
                        blend(rng, program, b"weight_interpolator")], b"weight_synchronization")]
    if rng.random() < 0.4:
        values.append(whole(program, rng.randrange(3), b"playback_type"))
    if rng.random() < 0.4:
        values.append(whole(program, rng.choice((1, 6, 0xFFFFFFFF)), b"bone_mask"))
    return values


def config(rng, program):
    """A scene's config: its root's value, the clips it asks for, its targets' numbers, and how many shares its mixes have."""
    films, nodes, links, shares = [], [], [], 0
    clips, mixes, targets = rng.choice((1, 1, 2, 3, 5)), rng.choice((0, 0, 1, 2)), rng.choice((1, 1, 2, 3))
    ids = rng.sample(range(clips + mixes + targets + rng.choice((0, 0, 4))), clips + mixes + targets)
    plays, mixed, shows = ids[:clips], ids[clips:clips + mixes], ids[clips + mixes:]

    def link(source, destination, *values):
        links.append(table(program, [whole(program, source, b"src_id"), whole(program, destination, b"dst_id"), *values]))

    told = [(1, one) for one in plays] + [(2, one) for one in mixed] + [(0, one) for one in shows]
    rng.shuffle(told)
    numbers = rng.sample(range(targets + rng.choice((0, 0, 2))), targets)
    for kind, one in told:
        values = [whole(program, kind, b"type"), whole(program, one, b"id")]
        if kind == 1:
            values += clip(rng, program, films)
        elif kind == 0:
            values.append(node(program, TEXT, b"TARGET_%d" % numbers[shows.index(one)], b"caption"))
        nodes.append(table(program, values))
    # a mix is of clips and of the mixes before it
    for n, one in enumerate(mixed):
        for source in rng.choices(plays + mixed[:n], k=rng.choice((1, 2, 3) if n else (1, 2, 2, 3, 5))):
            weight = rng.choice((0.0, 1.0, 0.5, rng.random()))
            link(source, one, number(rng, program, weight, b"weight"), blend(rng, program, b"interpolator"))
            shares += 1
    for one in shows:
        link(rng.choice(mixed + plays), one)
    after = rng.random()
    for one, then in zip(shows, shows[1:] + shows[:1]):
        if rng.random() < after:
            link(one, then, number(rng, program, rng.choice((0, 1, 2.5, 0.0004, rng.uniform(0, 100), 3e6)), b"playing_time"))
    rng.shuffle(links)
    scene = table(program, [node(program, INDEXED, nodes, b"nodes"), node(program, INDEXED, links, b"links")], b"scene")
    return table(program, [scene]), films, numbers, shares


def life(program, root, films, numbers, shares=0, found=1):
    """All the calls of a scene's life. While all of it is there, it is copied, with its expressions."""
    held = cooks.config(program, root)
    query = cooks.query(program)
    results = Thing(0x128 + 0x2E0 * len(films), _20=query, _38=len(films), _40=found)
    for n, film in enumerate(films):
        results.has(**{f"_{0x128 + 0x2E0 * n:X}": film})
    asked = program.put(results)
    cooks.listens(program)
    size = PIECES + len(numbers) * (SAID + BUFFER)
    here, kept = program.put(b"\xCD" * size), program.put(bytes(size))
    # where no piece is yet, its size is none
    program.fill(here, bytes(PIECES))
    said = [here + PIECES + n * (SAID + BUFFER) for n in range(len(numbers))]
    program.write(NEXT_PIECE, here)
    program.write(PIECES_END, here + PIECES)
    program.call(COOK, asked, held)
    program.scene, program.spare, program.first = None, [], None
    if found == 1:
        for number, room in zip(numbers, said):
            program.fill(room + 8, struct.pack("<2I", room + SAID, BUFFER))
            program.call(ASKS, query, number, room, room + 8)
        program.op(calls.COPY, ecx=size // 4, esi=here, edi=kept)
        for room in said:
            program.call(LETS_GO, room)
        program.call(ENDS, query)
        program.scene = Life(query + RESOURCE, here, size, kept, said, shares)
    # a clip's bytes, and how many they are, are an exe's own
    clips = [one for resource, around, (_, room, _) in program.clips for one in ((resource + 0x5C, 4), (around + cook.NODE, room))]
    cooks.everything(program, but=[(here, size), (kept, size), *clips])
    return program


def scene(rng):
    program = Program("scenes")
    return life(program, *config(rng, program))


def without(rng):
    """The clips did not come."""
    program = Program("scenes whose clips are not there")
    return life(program, *config(rng, program), found=rng.choice((0, 2, 3)))


@dataclass
class Life:
    """Where a row has its scene: the word that leads to it, its memory and its expressions, and the copy of those."""
    leads: int
    here: int
    size: int
    kept: int
    said: list
    #: how many shares its mixes have. The original loses the weight and the blend of each, two pieces, when the scene ends
    shares: int


class Unread(Exception):
    """An address that leads nowhere in the memory of a scene."""


def pieces(memory):
    """Each piece the process's allocator gave: where in `memory` it is, how large, and whether it is still somebody's."""
    at = 0
    while at < PIECES and (size := struct.unpack_from("<I", memory, at)[0]):
        yield at + 8, size, struct.unpack_from("<i", memory, at + 4)[0]
        at = at + 8 + size + 7 & -8


class Reader:
    """What a scene and its expressions were while all of it was there, read as the game reads it: `says` is each word by what it
    is, and addresses by what they lead to."""

    def __init__(self, life, frame):
        self.first, self.memory = life.here, frame[life.kept - calls.FRAME:][:life.size]
        self.read, self.says = set(), []

    def word(self, at):
        if at & 3 or not 0 <= at - self.first <= len(self.memory) - 4:
            raise Unread(f"{at:X}")
        self.read.add(at)
        return struct.unpack_from("<I", self.memory, at - self.first)[0]

    def tell(self, what, *values):
        self.says.append((what, *values))

    def words(self, what, at, *offsets):
        for offset in offsets:
            self.tell(f"{what} +{offset:X}h", self.word(at + offset))

    def low(self, what, at, count):
        """The first bytes of a word, whose others nobody writes."""
        self.tell(what, self.word(at) & (1 << 8 * count) - 1)

    def list(self, at, size):
        first, end, allocator, room = (self.word(at + 4 * n) for n in range(4))
        # no list of a scene is empty. Its ends are looked at first: a turned original leaves any number there
        self.word(first), self.word(room - 4)
        if not first <= end <= room or (end - first) % size:
            raise Unread(f"a list from {first:X} to {end:X}")
        self.read.update(range(end, room, 4))
        self.tell("how long a list is, and whose", (end - first) // size, allocator)
        return range(first, end, size)

    def blend(self, what, at):
        self.words(what, at, *range(0, BLENDS.get(self.word(at), 4), 4))

    def scene(self, at):
        for offset in range(0, 0x108, 4):
            word = self.word(at + offset)
            # a resource's head points to itself
            self.tell(f"the scene's head +{offset:X}h", word - at if at <= word < at + 0x108 else word)
        number = {self.word(one): n for n, one in enumerate(self.list(at + 0x108, 4))}
        for one in self.list(at + TARGETS, 4):
            self.tell("a target by its number", number.get(self.word(one), -self.word(one)))
        for one in number:
            self.words("a node", one, 0, 4, 8)
            kind = self.word(one + 8)
            if kind == 0:
                self.words("a target", one, 0x10, 0x18)
                for offset, what in (0xC, "what a target plays"), (0x14, "what comes after a target"):
                    self.tell(what, number.get(self.word(one + offset), -self.word(one + offset)))
            elif kind == 1:
                self.words("a clip", one, 0xC, *range(0x20, 0x34, 4), 0x38, 0x40)
                self.blend("how a clip's speed changes", self.word(one + 0x34))
                self.blend("how a clip's weight changes", self.word(one + 0x3C))
                for interval in self.list(one + 0x10, 4):
                    self.words("an interval", self.word(interval), 0, 4)
            else:
                for share in self.list(one + 0xC, 8):
                    self.tell("what is mixed", number.get(self.word(share), -1))
                    self.words("a share", self.word(share + 4), 0)
                    self.blend("how a share's weight changes", self.word(self.word(share + 4) + 4))

    def expression(self, room):
        root, owner = self.word(room), self.word(room + 4)
        self.tell("where a root says whose its buffer is", owner - root)
        self.part(root, room + 8)

    def part(self, at, buffer):
        self.words("a part of an expression", at, *range(0, 0x14, 4))
        kind = self.word(at)
        if kind == CLIP:
            self.words("a clip that plays", at, *range(0x14, 0x24, 4), *range(0x38, 0x80, 4), 0x8C)
            self.low("whether it moves its object", at + 0x80, 2)
            for offset, what in (0x2C, "how it comes"), (0x30, "how it goes"), (0x34, "how its speed changes"):
                self.blend(what, self.word(at + offset))
            for n in range(self.word(at + 0x54)):
                self.words("an interval that plays", self.word(at + 0x28) + 0x14 * n, *range(0, 0x14, 4))
            self.tell("whose its buffer is", self.word(at + 0x24) - buffer)
            whose, copied = 0x84, 0x88
        elif kind == WEIGHT:
            self.words("a weight", at, 0x18, 0x1C)
            self.blend("how a weight changes", self.word(at + 0x14))
            whose, copied = 0x20, 0x24
        else:
            self.part(self.word(at + 0x14), buffer)
            self.part(self.word(at + 0x18), buffer)
            whose, copied = 0x1C, 0x20
        self.tell("whose the buffer is", self.word(at + whose) - buffer)
        self.low("whether it lies in it", at + copied, 1)

    def all(self, life, scene):
        """All that is compared. The last of it is how many words of the scene nothing led to."""
        try:
            self.scene(scene)
            for room in life.said:
                self.expression(room)
        except (Unread, RecursionError) as error:
            self.tell(f"what cannot be read: {error}", 0)
        unread = [word for at, size, used in pieces(self.memory) if used
                  for word in range(self.first + at, self.first + at + size, 4) if word not in self.read]
        self.tell("the words nobody compares", len(unread))
        return self.says


class Scenes(cook.HoldsClips, cooks.Cooks):
    def exes(self, original, built):
        out = []
        for exe in super().exes(original, built):
            exe = bytearray(exe)
            for at, to in (TAKE, TAKES), (TAKE_ANEW, TAKES_ANEW), (GIVE, GIVES):
                place = cooks.patch.file_offset(at)
                exe[place:place + 5] = cooks.jump(at, to)
            out.append(bytes(exe))
        return tuple(out)

    @staticmethod
    def says(life, frame):
        return Reader(life, frame).all(life, struct.unpack_from("<I", frame, life.leads - calls.FRAME)[0])

    def difference(self, program, one, other):
        life = program.scene
        if life:
            # every turn of the original is compared with the same frame
            if program.first is not one:
                program.first, program.says = one, self.says(life, one)
            was, now = program.says, self.says(life, other)
            if was != now or was[-1][1]:
                at = next((n for n, (a, b) in enumerate(zip(was, now)) if a != b), min(len(was), len(now)) - 1)
                what = was[at][0] if was[at][0] == now[at][0] else f"{was[at][0]}, where the other has {now[at][0]},"
                return what, 0, *(as_word(said[at][-1]) for said in (was, now))
            was, now = (sum(used for *_, used in pieces(frame[life.here - calls.FRAME:])) for frame in (one, other))
            if was != 2 * life.shares or now not in (0, was):
                return "pieces of memory that nobody gave back", 0, as_word(was), as_word(now)
        return super().difference(program, one, other)


def as_word(value):
    return value & 0xFFFFFFFF


CHECK = Scenes(
    kinds=((scene, 0.97), (without, 0.03)),
    own={},
    ported=((0x3AAED0, 0x3AAF41), (COOK, 0x3ABF39), (0x3AC330, 0x3AC39E), (0x3AC3A0, 0x3AC69F), (0x3B51A0, 0x3B527C),
            (0x3B5280, 0x3B529F), (0x3B52A0, 0x3B52BE), (0x3B52C0, 0x3B53FE), (0x3B5400, 0x3B578B), (0x3B5790, 0x3B57D3),
            (0x3B57E0, 0x3B5A55), (SAY, 0x3B5A7B), (0x3B5B10, 0x3B5B2E), (0x3B5B30, 0x3B5C56), (0x3B5C60, 0x3B5CAC),
            (0x3B5CB0, 0x3B5D27), (0x3B5D30, 0x3B5D96)),
    entry=COOK,
    both=CASTS,
    told=1.0,
    untold=frozenset((
        # whether the nodes by their ids are cleared before they are filled: every id that a link names is there
        0x3AB90F,
        # whether a counter hears of a share's blend that got memory: the process's allocator has none (0xA8002C)
        0x3ABC28, 0x3ABCA5, 0x3ABD12,
        # an expression that is empty: every node has one
        0x3B51C0, 0x3B51EA,
        # which of two places copies a product into the buffer: the second one does when the first did not
        0x3B520F, 0x3B5CD7,
        # whether a weight that somebody still holds is ended: its end does nothing (0x340E60)
        0x3B524D, 0x3B59F2, 0x3B5A41,
        # who waits for a clip to be let go: they were told when its interval was cut (0x3952A0), a moment before
        0x3B5533,
        # what stood before in the place of a node or an expression: each place is new
        0x3B5689, 0x3B56C2, 0x3B56E1, 0x3B56E7, 0x3B570B, 0x3B5CFF, 0x3B5D75)))
CHECK.extra += EXTRA

if __name__ == "__main__":
    main(CHECK, __doc__, 576, "a scene, what its targets play, and what the manager is told of it are the original's", cases=10_000)
