#!/usr/bin/env python3
"""Patch 566. A player is given one mix after another in the original and in the built exe, on this machine's CPU, and
every tree that makes is compared byte for byte.

    python check_lexeme_target_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A row is a player from its first mix on: set_target_and_tick (0x391860) with one target after another, and between two
of them the time goes on (0x3917D0). So each tree that plays is one that both exes have made themselves, with changes
inside changes, lexemes on their way out and records in the middle of a clip, as the game has them.

The converter of an expression into a target tree is not of this part. In both exes its three functions are answered
here (EXTRA). They give the tree that the row says, finished by the calls the converter ends with (0x399FD1, 0x39A222,
0x39A237), and they say when a target starts and when it is over, before the tree goes on by it: at the start the block
that the next tree goes to is filled with one word, and at the end all 7000h bytes of the player's are summed, in
0x200-byte pieces. So every byte that a new tree writes is compared, and every one that it leaves alone. Compared
besides: the answer, who heard what, what is subscribed, and what each clip's references and pins are at the end.

The targets are those the converter makes. The rules they keep, and why:

1. A target has no changes in it, no lexeme that leaves (0x399AE0 and 0x399CA2 push 0) and no weight that is nothing: a
   lexeme that weighs nothing is not in it (m_null_weight_found in the v0.100b converter).
2. Each weight of a lexeme goes by another blend: those of one blend are multiplied into one (fill_weights, 0x3980C0). A
   single weight of 1 by the blend its lexeme comes by is left out (n_ary_tree_redundant_multiplicands_detector).
3. A weight group goes by its leader's blends, and its leader is the first of it (fix_weight_driving_animations,
   0x398FB0, and sort_animations, 0x3987D0). The others are in the order of 0x39C5F0. No two lexemes are the same: the
   converter adds the weights of such up (0x3987D0).
4. A time group has one leader. The others have no speed of their own and are at its place (0x39A0A7), and all of it have
   as many intervals (9,103 of 9,103 recorded groups).
5. No joined weights, and two weights or more only in a lexeme that comes at once or has played with two already. The
   original stops at any other: it takes the count of the joined ones for their blend (0x3A46E9).
6. A group of several that comes at once also goes at once. The original counts the others by the blend in and writes
   them by the blend out (0x39CCB6, 0x3A32D8), and so writes past its arrays when the whole group goes.
7. Some blend of every tree is one at once (3,901 of 3,901 recorded trees). The original looks one up for a speed of 1
   that it makes for a leader (0x3A2A5F), and leaves none in its place in a tree that has not.
8. Those in step with each other in time come and go at once or over one length, whichever weight groups they are in
   (9,103 of 9,103 recorded groups), and none of them ends with its clip. Nothing in the builder sees to it: a leader
   that goes sooner than who goes by its time leaves them without it.

At the start of a target and before the sums, the turn and the scale of what a record has gathered are cleared: nobody
reads them, and patch 561 leaves other bytes there (the plan's "Differences", A2).
"""
import struct

import calls_026g as calls
import check_lexemes_026g as lexemes
import check_object_queries_026g as queries
import laid_world_026g as laid
from calls_026g import Check, Program
from check_bullet_flight_026g import Thing, f32
from check_lexemes_026g import ADVANCE, AT_ONCE, EVEN, SOFT, LEXEME, NEVER, STATE, STEADY_SPEED, STEADY_WEIGHT, single

SET = 0x391860
#: the converter's constructor, what makes its tree and its end, and what they end with
READ, MAKE, END, BEGIN = 0x397EC0, 0x399410, 0x398030, 0x3B0F70
#: what stands at EXTRA after the listeners' manager and the log (check_lexemes_026g has them there too)
MANAGER, RANK, LOG, TIME_DRIVER, WEIGHT_DRIVER, PLACES, NESTED, SUMS = (calls.EXTRA + at for at in range(0, 0x80, 0x10))
HEAP_SIZE, LOG_SIZE = 0x40000, 0x1000
#: a player's animation, past the heap; its two blocks, and where what is not they starts
PLAYER = calls.BEYOND + HEAP_SIZE
BLOCK, PLAYER_SIZE, TAIL, TAIL_SIZE = 0x7000, 0xEB20, 0xE000, 0xB20
#: a tree is summed in pieces, and there are so many trees at most in a row
PIECE, SUM_SIZE, TREES = 0x200, 4 * (0x7000 // 0x200 + 1), 8
LIVE = 0xB19B00B5
OBJECTS = (0x1111, 0x2222, 0x3333)


class Blend:
    """How a change goes, in the order of the original's comparer."""

    def __init__(self, rng, kind=None):
        kind = rng.choice((0, 1, 1, 1, 2)) if kind is None else kind
        self.key = kind, *((rng.choice((0.1, 0.3, 0.3, single(rng.uniform(0.02, 0.6)))),) * (kind > 0)), \
            *((rng.choice((0.001, 0.01)),) * (kind == 2))
        self.at_once = kind == 0

    def bytes(self):
        return struct.pack("<I", (AT_ONCE, EVEN, SOFT)[self.key[0]]) + f32(*self.key[1:])


class Part:
    """What a lexeme is, whichever mix it is in: its clips, its names and its groups."""

    def __init__(self, rng, clips, step):
        #: of a time group, or alone
        self.group = step
        count = {None: rng.choice((1, 1, 2)), 0: 2, 1: 1}[step]
        self.intervals = []
        for _ in range(count):
            clip = rng.choice(clips)
            cut = single(clip.length * rng.choice((0.25, 0.5, rng.uniform(0.1, 0.9))))
            self.intervals.append((clip, *rng.choice(((0.0, clip.length), (0.0, clip.length), (0.0, cut), (cut, single(clip.length - cut))))))
        self.playback = rng.choice((0, 0, 0, 0, 1, 2) if step is None else (0, 0, 0, 1))
        self.repeats_from = rng.randrange(count)
        self.object = rng.choice(OBJECTS[:1] * 4 + OBJECTS[1:])
        self.layer, self.parts, self.id = rng.randrange(3), rng.randrange(4), rng.choice((0, 0, 0, 1, 2, 130))
        self.heard, self.moves = rng.choice((1, 1, 1, 0)), rng.choice((0, 0, 0xFF))
        # rule 8: those in step with others are in no weight group that has blends of any length
        self.weight_group = rng.choice((0, 0, 1, 1, NEVER) if step is None else (0, 0, NEVER))
        self.weighed, self.driven = rng.random() < 0.08, step is None and rng.random() < 0.08

    def key(self, clips, rank, leads=None):
        """By what the comparer puts it in order (0x39C5F0), in its weight group; its override comes last."""
        group = NEVER if self.group is None else self.group
        those = tuple((clips.index(clip) + 1, start, length) for clip, start, length in self.intervals)
        return (group, *(() if leads is None else (not leads,)), self.playback, rank(self.object), self.parts, self.id, self.heard != 0,
                self.moves != 0, len(those), self.repeats_from, those)


class Played:
    """A lexeme of one mix: a part with its weights, its speed, its blends and where it starts."""

    def __init__(self, rng, part, blends, odd):
        self.part = part
        own = blends[:2] if part.group is not None or part.weight_group == 0 else blends
        self.comes, self.goes = rng.choice(own), rng.choice(own)
        self.speed = rng.choice((1.0, 1.0, 0.0, 0.5, 2.0, single(rng.uniform(0.1, 3))))
        self.speed_blend = rng.choice(blends)
        self.overrides = rng.random() < 0.12
        self.forwards = 0 if odd and rng.random() < 0.3 else 1
        self.interval = rng.randrange(len(part.intervals)) if rng.random() < 0.2 else 0
        length = part.intervals[self.interval][2]
        self.seconds = single(length * rng.random()) if self.overrides or rng.random() < 0.15 else 0.0
        self.user = rng.choice((0xFDFDCDCD, rng.getrandbits(32)))
        self.weight_leader = self.time_leader = None
        self.weights = []

    def weigh(self, rng, blends, several):
        """Its weights, once it is known whose blends it goes by (rules 1, 2 and 5)."""
        count = rng.choice((0, 0, 1, 1, 2, 3)) if several else rng.choice((0, 0, 1))
        for blend in sorted(rng.sample(blends, min(count, len(blends))), key=lambda blend: blend.key):
            self.weights.append((rng.choice((1.0, 0.5, single(rng.uniform(0.01, 1)))), blend))
        if len(self.weights) == 1 and self.weights[0][0] == 1.0 and self.weights[0][1].key == self.comes.key:
            self.weights = []

    @property
    def like(self):
        """What says, past its part, whether it is paired with itself in the mix before."""
        return self.overrides, self.time_leader is None

    @property
    def place(self):
        if not (leader := self.time_leader):
            return self.interval, self.seconds
        longer = single(self.part.intervals[leader.interval][2] / leader.part.intervals[leader.interval][2])
        return leader.interval, single(longer * leader.seconds)


class Mix:
    """A target tree as the converter leaves it, but for what `make` in EXTRA does when it is asked for."""

    def __init__(self, rng, parts, clips, blends, rank, two=None, odd=False):
        chosen = rng.sample(parts, rng.randint(1, min(len(parts), rng.choice((2, 4, 6)))))
        played = [Played(rng, part, blends, odd) for part in chosen]
        for step in (0, 1):
            group = [one for one in played if one.part.group == step]
            for one in group[1:]:
                one.time_leader, one.speed = group[0], 1.0
        self.lexemes = []
        for group in (0, 1, NEVER):
            those = [one for one in played if one.part.weight_group == group]
            if group == NEVER:
                self.lexemes += sorted(those, key=lambda one: (one.part.key(clips, rank, one.time_leader is None), one.overrides))
            elif those:
                leader = rng.choice(those)
                if len(those) > 1 and leader.comes.at_once:                                    # rule 6
                    leader.goes = leader.comes
                rest = sorted((one for one in those if one is not leader), key=lambda one: (one.part.key(clips, rank), one.overrides))
                for one in rest:
                    one.weight_leader, one.comes, one.goes = leader, leader.comes, leader.goes
                self.lexemes += [leader, *rest]
        for one in self.lexemes:
            one.weigh(rng, blends, one.comes.at_once or (two or {}).get(one.part) == one.like)
        self.clips, self.at_once = clips, blends[0]

    def put(self, program, order, base=None):
        """Lays the tree out as if it started at `base`, or where it is put. What to ask the converter with: how long
        it is, where it is and where it goes, what to build it of and each lexeme's start."""
        used = {blend.key: blend for one in self.lexemes for blend in (one.comes, one.goes, *(b for _, b in one.weights),
                *([one.speed_blend] if one.speed != 1.0 else ()))} | {self.at_once.key: self.at_once}
        used = [used[key] for key in sorted(used)]
        count, objects = len(self.lexemes), list(dict.fromkeys(one.part.object for one in self.lexemes))
        objects.sort(key=OBJECTS.index)
        size = 0x3C + sum(4 + len(blend.bytes()) for blend in used) + count * (STATE + 4) + len(objects) * 0x88 + sum(
            0x14 * len(one.part.intervals) + 0x68 + 0x18 * (one.speed != 1.0) + 0x10 * len(one.weights) for one in self.lexemes)
        at = program.put(b"", size)
        base, here = base or at, bytearray()
        there = lambda: base + 0x3C + len(here)
        table = there()
        blends = {}
        here += bytes(4 * len(used))
        for n, blend in enumerate(used):
            blends[blend.key] = there()
            struct.pack_into("<I", here, 4 * n, there())
            here += blend.bytes()
        records = there()
        here += b"\xAB" * (STATE * count)
        queue = there()
        here += struct.pack(f"<{count}I", *(records + STATE * n for n in range(count)))
        holders = there()
        for one in objects:
            here += b"\xAB" * 0x80 + struct.pack("<I2B", one, OBJECTS.index(one), 0) + b"\xAB\xAB"
        nodes, starts = {}, []
        for n, one in enumerate(self.lexemes):
            part, intervals = one.part, there()
            for clip, start, length in part.intervals:
                here += struct.pack("<3I2f", clip.at, 0, self.clips.index(clip) + 1, start, length)
            nodes[one] = node = there()
            operands = ([(STEADY_SPEED, one.speed_blend, one.speed)] if one.speed != 1.0 else []) + [
                (STEADY_WEIGHT, blend, weight) for weight, blend in one.weights]
            ends = node + 0x68 + 4 * len(operands)
            slots, made = b"", b""
            for kind, blend, value in operands:
                slots += struct.pack("<I", ends + len(made))
                made += struct.pack("<2If", kind, blends[blend.key], value)
                made += struct.pack("<fI", one.seconds, 0xDEADDEAD) if kind == STEADY_SPEED else b""
            driver = program.put(f32(0.3, 0.7, 0.9)) if part.weighed or part.driven else 0
            here += Thing(
                0x68, _0=LEXEME, _4=len(operands), _8=driver * part.driven, _C=TIME_DRIVER * part.driven, _10=driver * part.weighed,
                _14=WEIGHT_DRIVER * part.weighed, _18=intervals, _20=0, _24=records + STATE * n, _28=blends[one.comes.key],
                _2C=blends[one.goes.key], _30=part.object, _3C=one.user, _40=NEVER if part.group is None else part.group,
                _44=part.weight_group, _48=len(part.intervals), _4C=part.repeats_from, _50=part.playback, _54=part.layer, _58=part.parts,
                _5C=part.id | OBJECTS.index(part.object) << 8 | (part.driven or 0xFF) << 16 | (part.weighed or 0xFF) << 24,
                _60=one.overrides << 8 | one.forwards << 16 | part.heard << 24,
                _64=part.moves | (one.time_leader is None) << 8) + slots + made
            interval, seconds = one.place
            weight = 1.0
            for value, _ in one.weights:
                weight = single(weight * value)
            starts.append(struct.pack("<2I2f", node, interval, seconds, weight))
        word = lambda at, value: struct.pack_into("<I", here, at - base - 0x3C, value)
        in_time = sorted(self.lexemes, key=lambda one: (one.part.group is None, one.part.group or 0, one.time_leader is not None, nodes[one]))
        for those, link in ((self.lexemes, 0x34), (in_time, 0x38)):
            for one, other in zip(those, those[1:]):
                word(nodes[one] + link, nodes[other])
        for one in self.lexemes:
            for leader, field in ((one.time_leader, 0x1C), (one.weight_leader, 0x20)):
                if leader:
                    word(nodes[one] + field, nodes[leader])
        whole = struct.pack("<2I", LIVE, size + 0x7C) + b"\xCD" * 0x34 + here
        assert len(whole) == size, (len(whole), size)
        program.fill(at, bytes(whole))
        # leaders start before those that go by their time
        starts = [start for _, start in sorted(zip([one.time_leader is not None for one in self.lexemes], starts), key=lambda pair: pair[0])]
        asked = struct.pack("<13I", size, 0 if base == at else at, base, count, nodes[self.lexemes[0]], nodes[in_time[0]], table, queue,
                            holders, len(objects), len(used), records, order) + b"".join(starts)
        return program.put(asked)


def rank_of(one):
    """The order of the objects by the functor that a player has for it (RANK below)."""
    return ~one & 0xFF


class Stage:
    """A player with nothing yet, who listens to it, and what may be mixed for it."""

    def __init__(self, rng, program):
        self.rng, self.program = rng, program
        self.clips = [lexemes.Clip(rng, program) for _ in range(rng.choice((2, 3)))]
        self.now = rng.choice((5000, rng.randrange(1000, 1 << 20)))
        blends = {blend.key: blend for blend in (Blend(rng, 0), Blend(rng, rng.choice((1, 1, 2))), *(Blend(rng) for _ in range(rng.choice((0, 1, 2)))))}
        self.blends = list(blends.values())
        self.parts, seen = [], set()
        for _ in range(rng.choice((3, 5, 8))):
            part = Part(rng, self.clips, rng.choice((None, None, 0, 0, 1)))
            # no two of one weight group are the same (rule 3)
            key = part.weight_group, part.key(self.clips, rank_of)
            if key not in seen:
                self.parts.append(part)
                seen.add(key)
        program.write(LOG, log := program.put(b"", LOG_SIZE))
        program.write(LOG + 4, log + LOG_SIZE)
        program.write(LOG + 8, 0)
        program.write(SUMS, sums := program.put(b"", TREES * SUM_SIZE))
        self.log, self.sums = log, sums
        self.order, self.last = PLAYER + 0xE060, PLAYER + rng.choice((0, BLOCK))
        for at, word in ((0xE060, RANK | 1), (0xE100, 0), (0xE104, self.last), (0xE108, 0), (0xE10C, PLAYER + 0xE118),
                         (0xE110, 0xA00), (0xE114, 1 << 16), (0xEB18, 250)):
            program.write(PLAYER + at, word)
        self.places = program.put(Thing(0x20, _0=PLACES | 1, _8=program.put(b"".join(self.stood() for _ in range(3)))))
        self.two, self.first = {}, True

    def stood(self):
        turn = self.rng.choice(((1.0, 0.0), (0.0, 1.0), (0.6, 0.8)))
        place = (self.rng.uniform(-90, 90) for _ in range(3))
        return f32(turn[0], 0, -turn[1], 0, 0, 1, 0, 0, turn[1], 0, turn[0], 0, *place, 1)

    def listen(self):
        rng, program = self.rng, self.program
        for n, name in enumerate(rng.sample((b"\1", b"\2", b"\3", b"\3", *lexemes.LISTS), rng.choice((1, 2, 4)))):
            heard = program.put(lexemes.listener(rng, self, n, 0)[:0x20])
            program.call(lexemes.SUBSCRIBE, program.put(name + b"\0"), heard, 0x100 + n, program.put(bytes(4)), 0, esi=PLAYER)

    def mix(self, odd=False):
        mix = Mix(self.rng, self.parts, self.clips, self.blends, rank_of, self.two, odd)
        self.two = {one.part: one.like for one in mix.lexemes if len(one.weights) > 1}
        return mix

    def give(self, mix):
        program = self.program
        # for a player with none the tree goes straight into the block that was not the last
        asked = mix.put(program, self.order, 2 * PLAYER + BLOCK - self.last if self.first else None)
        self.first = False
        program.gives(program.call(SET, asked, self.now, self.places, eax=PLAYER), "whether another tree plays", calls.BYTE)

    def play(self, ms):
        self.now += ms
        self.program.gives(self.program.call(ADVANCE, self.now, esi=PLAYER), "whether a listener asked to stop", calls.BYTE)

    def end(self):
        program = self.program
        program.dump("a player", "the player but for its blocks", TAIL_SIZE, esi=PLAYER + TAIL)
        program.keep("what is heard", "what listeners and drivers were told", self.log, LOG_SIZE)
        program.dump("what is heard", "the words past the room", 4, esi=LOG + 8)
        for n in range(TREES):
            program.keep("a tree", f"tree {n}", self.sums + n * SUM_SIZE, SUM_SIZE)
        for clip in self.clips:
            program.keep("a clip", "a clip's resource", clip.at, 0xE0)
            program.keep("a clip", "a clip's pins", clip.pins, 0x34)


def mixes(rng):
    """One mix after another, each while the changes to the one before are on their way, or long after."""
    program = Program("one mix after another")
    stage = Stage(rng, program)
    stage.listen()
    count = rng.choice((2, 3, 4))
    for n in range(count):
        same = n and rng.random() < 0.15
        mix = mix if same else stage.mix(odd=n == count - 1)
        stage.give(mix)
        if n < count - 1:
            for _ in range(rng.choice((1, 1, 2))):
                stage.play(rng.choice((0, 1, 16, 33, 50, 50, 100, 170, 240, 400)))
    stage.end()
    return program


def nested(rng):
    """Whoever hears first of what plays gives the player another mix right then: while a tree goes on, or while the
    lexemes that a target ends are told."""
    program = Program("a mix given by who listens")
    stage = Stage(rng, program)
    stage.give(stage.mix())
    stage.play(rng.choice((16, 33, 100)))
    given = [stage.mix() for _ in range(2)]
    heard = program.put(struct.pack("<8I", NESTED | 1, 0, given[1].put(program, stage.order), stage.places, 0, 0, 0, 0))
    for n, name in enumerate(rng.choice(((b"\3",), (b"\3", b"\1")))):
        program.call(lexemes.SUBSCRIBE, program.put(name + b"\0"), heard, 0x200 + n, program.put(bytes(4)), 0, esi=PLAYER)
    stage.listen()
    if rng.random() < 0.3:
        stage.play(rng.choice((100, 200, 240)))
    stage.give(given[0])
    stage.play(50)
    stage.end()
    return program


CHECK = Check(
    kinds=((mixes, 0.92), (nested, 0.08)),
    own={},
    ported=((0x391160, 0x3915EC), (SET, 0x3918CE), (0x39C4A0, 0x39C4E6), (0x39C5C0, 0x39C5EF), (0x39C790, 0x39C864), (0x39C870, 0x39CBB0),
            (0x39CBB0, 0x39CC97), (0x39CCA0, 0x39CF83), (0x39CF90, 0x39CFF9), (0x39D000, 0x39D21A), (0x39D220, 0x39D25A),
            (0x39D260, 0x39D446), (0x39D450, 0x39D53C), (0x39D540, 0x39D5B7), (0x39D5C0, 0x39D620), (0x39D620, 0x39D6B0),
            (0x39D6B0, 0x39D762), (0x39D770, 0x39D80B), (0x39D810, 0x39DA75), (0x39DA80, 0x39DB6E), (0x39DB70, 0x39E09F),
            (0x39E0A0, 0x39E234), (0x39E240, 0x39E301), (0x39E310, 0x39E38E), (0x39E390, 0x39E4F9), (0x39E500, 0x39E588),
            (0x39F6F0, 0x39F744), (0x3A1830, 0x3A19E4), (0x3A2110, 0x3A218E), (0x3A2750, 0x3A2784), (0x3A2790, 0x3A28C8), (0x3A28D0, 0x3A2CD8),
            (0x3A2CE0, 0x3A31BF), (0x3A31C0, 0x3A32BA), (0x3A32C0, 0x3A3746), (0x3A3750, 0x3A379B), (0x3A37A0, 0x3A3BDB),
            (0x3A3BE0, 0x3A3C27), (0x3A3C30, 0x3A4019), (0x3A4020, 0x3A41B8), (0x3A41C0, 0x3A432A), (0x3A4330, 0x3A4486),
            (0x3A4490, 0x3A4573), (0x3A4580, 0x3A46D7), (0x3A46E0, 0x3A4834), (0x3A4840, 0x3A4B2E), (0x3A4B30, 0x3A4CC1),
            (0x3A4CD0, 0x3A4D8F), (0x3A4D90, 0x3A553C), (0x3A5540, 0x3A56D1), (0x3A56E0, 0x3A579F), (0x3A57A0, 0x3A5816),
            (0x3A5820, 0x3A59F9), (0x3A5A00, 0x3A5B8D), (0x3A5B90, 0x3A5F97), (0x3A5FA0, 0x3A613C), (0x3A6140, 0x3A61B6),
            (0x3B3C60, 0x3B3D28), (0x3B3D30, 0x3B3D73), (0x3B3D80, 0x3B3DF4), (0x3B3E00, 0x3B3E9B), (0x3B3EA0, 0x3B3EF2),
            (0x3B3F00, 0x3B3F92)),
    entry=SET,
    told=1.0,
    endless=True,
    # the log's lines of a tree with two weights, and the converter's functions
    both=((0x111860, b"\x31\xC0\xC3"), *((at, b"\xE9" + struct.pack("<i", SUMS + 0x10 * (n + 1) - at - 5))
                                        for n, at in enumerate((READ, MAKE, END)))),
    setup=f"""
    mov dword [0x1F1D60C], 1
    mov dword [{queries.SSE2_FLAG}], 1
    call heap_anew
    mov edi, {PLAYER}
    mov ecx, {PLAYER_SIZE // 4}
    mov eax, {calls.UNTOUCHED:#x}
    rep stosd
""",
    room=HEAP_SIZE + PLAYER_SIZE,
    extra="".join(f"times {0x10 * n:#x} - ($ - $$ - {calls.EXTRA - calls.DATA:#x}) db 0\n{line}\n" for n, line in enumerate((
        "    dd 0, heard", "    dd 0, rank", "    dd 0, 0, 0", "    jmp time_driver", "    jmp weight_driver", "    dd 0, places",
        "    dd 0, nested", "    dd 0", "    jmp read", "    jmp make", "    jmp ended"))) + f"""
into_log:                               ; ecx words from esi, if there is room
    mov edi, [{LOG}]
    lea eax, [edi + ecx * 4]
    cmp eax, [{LOG} + 4]
    ja .full
    mov [{LOG}], eax
    rep movsd
    ret
.full:
    add [{LOG} + 8], ecx
    ret
rank:                                   ; (the functor, the object), reverse low bytes
    mov eax, [esp + 8]
    not eax
    ret
heard:                                  ; (the functor, the event)
    push esi
    push edi
    mov esi, [esp + 12]
    mov ecx, 1
    call into_log
    mov esi, [esp + 16]
    mov ecx, 9
    call into_log
    mov edx, [esp + 12]
    mov esi, [esp + 16]
    mov ecx, [edx + 12]
    inc dword [edx + 12]
    mov eax, [edx + 8]
    bt eax, ecx
    setc [esi + 23h]
    rol eax, 11
    bt eax, ecx
    setc [esi + 24h]
    mov edx, [edx + 4]
    xor eax, eax
    bt edx, ecx
    setc al
    pop edi
    pop esi
    ret
time_driver:                            ; ecx: its numbers; (length, seconds, since, now, to, speed)
    push esi
    push edi
    push ecx
    lea esi, [esp + 16]
    mov ecx, 6
    call into_log
    pop edx
    pop edi
    pop esi
    fld dword [edx]
    fmul dword [esp + 4]
    ret 24
weight_driver:                          ; ecx: its numbers; (now)
    push esi
    push edi
    push ecx
    lea esi, [esp + 16]
    mov ecx, 1
    call into_log
    pop edx
    pop edi
    pop esi
    mov eax, [esp + 4]
    shr eax, 4
    and eax, 1
    fld dword [edx + eax * 4 + 4]
    ret 4
places:                                 ; (out, the functor's own, the object): one of its three matrices
    push esi
    lea esi, [esp + 16]
    push edi
    mov ecx, 1
    call into_log
    pop edi
    mov eax, [esp + 16]
    and eax, 3
    dec eax
    shl eax, 6
    mov ecx, [esp + 12]
    add eax, [ecx]
    pop esi
    ret
nested:                                 ; (the mix and the places of who listens, the event): once
    mov eax, [esp + 4]
    cmp dword [eax], 0
    je .given
    push dword [eax + 4]
    mov ecx, [esp + 12]
    push dword [ecx + 10h]              ; the event's time
    push dword [eax]
    mov dword [eax], 0
    mov eax, {PLAYER}
    call {SET}
.given:
    xor eax, eax
    ret
ended:                                  ; the converter in esi: which block the player's tree is in, the sum of each piece
    push esi
    push edi
    push ebx
    call unread
    mov edi, [{SUMS}]
    mov eax, [{PLAYER + 0xE104}]
    mov esi, eax
    stosd
    mov ebx, {BLOCK // PIECE}
.piece:
    mov ecx, {PIECE // 4}
    mov edx, 811C9DC5h
.word:
    lodsd
    xor edx, eax
    imul edx, edx, 1000193h
    ror edx, 5
    loop .word
    mov [edi], edx
    add edi, 4
    dec ebx
    jnz .piece
    mov [{SUMS}], edi
    pop ebx
    pop edi
    pop esi
    ret
clean:                                  ; the other block filled, and what nobody reads in the records that play
    push edi
    mov edi, {PLAYER}
    cmp edi, [{PLAYER + 0xE104}]
    jne .fill
    add edi, {BLOCK}
.fill:
    mov ecx, {BLOCK // 4}
    mov eax, 0ABABABABh
    rep stosd
    call unread
    pop edi
    ret
unread:                                 ; what nobody reads in the records of the tree that plays is nought
    push edi
    push ebx
    mov edx, [{PLAYER + 0xE100}]
    test edx, edx
    jz .done
    mov ebx, [edx + 20h]
    mov edx, [edx + 10h]
.record:
    dec ebx
    js .done
    xor eax, eax
    mov edi, edx                        ; the turn it had last
    mov ecx, 4
    rep stosd
    lea edi, [edx + 1Ch]                ; the scale it had, and the turn that is gathered
    mov ecx, 7
    rep stosd
    lea edi, [edx + 44h]                ; the scale that is
    mov ecx, 3
    rep stosd
    cmp byte [edx + 74h], 0
    jne .next
    lea edi, [edx + 10h]                ; the place it had, while nothing is gathered
    mov ecx, 3
    rep stosd
.next:
    add edx, {STATE:#x}
    jmp .record
.done:
    pop ebx
    pop edi
    ret
read:                                   ; the converter in edi; (the mix, three functors)
    call clean
    mov eax, [esp + 4]
    mov [edi], eax
    mov eax, [eax]
    mov [edi + 94h], eax
    mov eax, edi
    ret 16
make:                                   ; (the converter, where the tree's address goes, the room, now)
    push ebx
    push ebp
    push esi
    push edi
    mov ebp, [esp + 20]
    mov ebp, [ebp]                      ; what was asked for
    mov esi, [ebp + 4]
    test esi, esi
    jz .there
    mov eax, [esp + 28]                 ; it goes where the player has room for it
    mov edi, [eax]
    cmp edi, [ebp + 8]
    jne .bad
    mov ecx, [ebp]
    cmp ecx, [eax + 4]
    jne .bad
    shr ecx, 2
    rep movsd
.there:
    xor ebx, ebx
.lexeme:
    mov edi, ebx
    shl edi, 4
    lea edi, [ebp + edi + 52]
    mov edx, [edi]                      ; its speed counts from now
    mov ecx, [edx + 4]
    jecxz .begin
    mov ecx, [edx + 68h]
    cmp dword [ecx], {STEADY_SPEED:#x}
    jne .begin
    mov eax, [esp + 32]
    mov [ecx + 10h], eax
.begin:
    push dword 0
    push dword 0
    push dword [edi + 12]
    push dword 0
    push dword [edi + 8]
    push dword [edi + 4]
    push dword [edi + 4]
    push dword 1
    push dword [esp + 64]
    push edx
    mov esi, [edx + 24h]
    call {BEGIN}
    inc ebx
    cmp ebx, [ebp + 12]
    jb .lexeme
    mov esi, [ebp + 8]
    add esi, 8
    push dword [esp + 32]
    push dword [ebp + 40]
    push dword [ebp + 36]
    push dword [ebp + 32]
    push dword [ebp + 28]
    push dword [ebp + 24]
    push dword [ebp + 20]
    push dword [ebp + 16]
    mov eax, [ebp + 12]
    mov ecx, [ebp + 44]
    call {lexemes.BUILD}
    mov ebx, [ebp + 8]
    add ebx, 8
    mov eax, [ebp + 48]
    mov [ebx + 1Ch], eax
    push eax
    mov esi, [ebp + 28]
    mov eax, [ebp + 12]
    lea eax, [esi + eax * 4]
    call {lexemes.SORT}
    add esp, 4
    mov dword [ebx], 1
    mov eax, [esp + 24]
    mov [eax], ebx
    pop edi
    pop esi
    pop ebp
    pop ebx
    ret 16
.bad:
    ud2
{laid.heap(calls.BEYOND, HEAP_SIZE)}""")

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 566, "in the built exe a player goes over from one mix to another as in the original", cases=12_000)
