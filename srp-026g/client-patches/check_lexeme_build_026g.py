#!/usr/bin/env python3
"""Patch 565. A clip is cut into intervals in Rust as in the original, on this machine's CPU; and expressions for
check_lexeme_target_026g.py, whose rows have both exes make trees of them.

    python check_lexeme_build_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

Each row asks for the intervals of a clip, whole or cut by its list of marks:
how many, all of them for a lexeme, and one, for a jump (0x395100) and for a
world (0x3952A0).

An expression (`Speech`) is written as game code does: up to twenty lexemes,
weighed and added in any order.

The numbers are as wide as they go. The rules an expression keeps (1 to 5, 7) and a clip (6), and why:

1. An expression is lexemes, lexemes or sums of them multiplied by a weight on
   their right, and sums. Game code has no other operator: nothing makes a
   subtraction (the vtable at 0xA24C78 is written by the simplifier alone),
   weights are only made for a product (0x341AB0, 0x3B57E0), and none is added
   to another.
2. A lexeme goes in step with one that plays, and has as many intervals as that
   one. The original looks for the leader's node and for its interval among the
   follower's own (0x39A0B0, 0x39A0EB) without asking whether they are there.
3. A weight of nought has none behind it but noughts and ones. The original
   links a weight to those read before it (0x3B02A0), so a lexeme weighed after
   it takes the nought too, is left out of the tree (0x399553) and is then
   asked for (0x39A069). Ours leaves out what weighs nothing and nothing else.
4. A lexeme that is left out and that others come and go with has blends the
   tree has, and its group is one the tree has. Else the original takes what
   stands behind the table of blends for one (0x39A6D0 gives its end when it
   finds none, 0x399D1E reads it), and writes behind its list of groups or into
   the next one (0x398F67).
5. No lexeme is said twice. The original looks for it only among those of the
   first sum it has read (0x3B0306), else its list becomes a ring. Two that are
   the same come last in the tree's order, and have one weight each, with the
   same blend. The original leaves the second of them in its list and cuts as many off the list's end instead
   (0x398CDA goes on with it, 0x398CFE links the list's start). It reads through
   0 when one has no weight (0x398770) or when two blends leave a sum of weights
   (0x3980E0). And nobody names one of them, and there are at most sixteen
   lexemes: its sort keeps two that are equal in their order only up to there
   (0x39A41C).
6. One interval is only asked of a clip whose two lengths of it agree. The
   original has two sums for the same thing, (end - start) / 30 for all of them
   (0x394F6C) and end / 30 - start / 30 for one (0x39524E); ours has the first.
   They give the same bits for all 52 clips of the game that are cut.
7. A lexeme's parameters say that it starts with the first interval at nought
   before its intervals are made, as every caller has it (0x296A1B).
"""
import random
import struct

import calls_026g as calls
import check_clip_cook_026g as cook
import check_object_queries_026g as queries
import laid_world_026g as laid
from calls_026g import Check, Program
from check_bullet_flight_026g import Thing, f32
from check_lexemes_026g import AT_ONCE, EVEN, SECONDS_A_FRAME, SOFT, Clip, single

COUNT, MAKE, OF_PAIR, OF_WORLD = 0x395070, 0x394E20, 0x395100, 0x3952A0
CLIP, WEIGHT, PRODUCT, SUM = 0xA0B4EC, 0xA1CEAC, 0xA1CECC, 0xA111E4
HEAP_SIZE = 0x40000
NONE, NODE = 0xFFFFFFFF, 0x90
LEXEMES = 20
#: what two lexemes that are the same have in common, besides that neither follows another (0x398400)
SAME = ("_70", "_6C", "_68", "_38", "_78", "_7C", "_7F", "_54", "_28", "_58", "_5C")


class Lexeme:
    """One of an expression: its node, and whether it is left out for weighing nothing."""

    def __init__(self, speech):
        self.at, self.plays, self.shares = speech.program.put(bytes(NODE)), True, []


class Speech:
    """An expression, as game code writes one."""

    def __init__(self, rng, program, numbered, drivers):
        self.rng, self.program, self.numbered, self.drivers = rng, program, numbered, drivers
        self.clips = [Clip(rng, program) for _ in range(rng.choice((1, 2, 3)))]
        self.room = program.put(b"", 0x1400)
        self.buffer = program.put(struct.pack("<2I", self.room, 0x1400))
        kinds = [struct.pack("<I2f", AT_ONCE, 0, 0), *(struct.pack("<I2f", EVEN, seconds, 0) for seconds in (0.1, 0.3, rng.random())),
                 *(struct.pack("<I2f", SOFT, seconds, edge) for seconds, edge in ((0.3, 0.01), (0.3, 0.1), (rng.random(), 0.01)))]
        # some of them twice: the tree has each once
        kinds += [struct.pack("<I2f", rng.choice((EVEN, SOFT)), rng.random(), 0.01) for _ in range(rng.choice((0, 0, 12)))]
        self.blends = [program.put(kind) for kind in rng.choices(kinds, k=rng.choice((1, 2, 4, 6, 20)))]
        self.nought, self.intervals = False, {}
        self.lexemes = [Lexeme(self) for _ in range(rng.choice((1, 2, 2, 3, 4, 5, 6, 8, 12, 17, 18, LEXEMES, LEXEMES, LEXEMES)))]
        self.at = self.said(self.lexemes)
        while not any(lexeme.plays for lexeme in self.lexemes):
            self.nought = False
            for lexeme in self.lexemes:
                lexeme.plays, lexeme.shares = True, []
            self.at = self.said(self.lexemes)
        self.twins = self.pair()
        self.describe()

    def node(self, kind, words):
        """A weight, a product or a sum, with more references than who has it as an operand, so that nothing is let go."""
        return self.program.put(struct.pack("<5I", kind, 0, 0, 0, 50) + words + struct.pack("<2I", self.buffer, 1))

    def weight(self):
        rng = self.rng
        if self.nought:
            return rng.choice((0.0, 1.0, 1.0, 1.0))
        value = rng.choice((0.0, 1.0, 0.5, 0.25, 2.0, rng.random(), rng.random(), rng.random(), rng.uniform(0, 1e-30)))
        self.nought = value == 0.0
        return value

    def said(self, lexemes):
        """The expression of some lexemes, written from left to right, as weights are read."""
        rng = self.rng
        if len(lexemes) == 1:
            made, times = lexemes[0].at, rng.choice((0, 0, 1, 1, 1, 2))
        else:
            cut = rng.randrange(1, len(lexemes))
            one, other = self.said(lexemes[:cut]), self.said(lexemes[cut:])
            made, times = self.node(SUM, struct.pack("<2I", one, other)), rng.choice((0, 0, 0, 0, 0, 1))
        for _ in range(times):
            value, blend = self.weight(), rng.choice(self.blends)
            weight = self.node(WEIGHT, struct.pack("<I2f", blend, value, value))
            made = self.node(PRODUCT, struct.pack("<2I", made, weight))
            for lexeme in lexemes:
                lexeme.plays &= value != 0.0
                if single(value) != 1.0:
                    lexeme.shares.append(self.kind(blend))
        return made

    def kind(self, blend):
        at = blend - calls.FRAME - calls.THINGS
        return self.program.things[at:at + 12]

    def pair(self):
        """Two that may be the same (rule 5)."""
        able = [lexeme for lexeme in self.lexemes if lexeme.plays and len(set(lexeme.shares)) == 1]
        if not 2 <= len(able) or len(self.lexemes) > 16 or self.rng.random() < 0.6:
            return ()
        one = self.rng.choice(able)
        return tuple(lexeme for lexeme in able if lexeme.shares[0] == one.shares[0])[:self.rng.choice((2, 2, 3))]

    def describe(self):
        rng, program = self.rng, self.program
        made = {}
        order = self.lexemes[:]
        rng.shuffle(order)
        listed = rng.choice(self.blends)
        for lexeme in order:
            twin = lexeme in self.twins
            named = [other for other in made if other not in self.twins and (other.plays or not lexeme.plays)]
            in_step = rng.choice(named) if named and not twin and rng.random() < 0.3 else None
            # none without a group when there are twins, which are to come last
            named = [other for other in made if other not in self.twins and not (self.twins and made[other]["_70"] == NONE)]
            weighs_with = rng.choice(named) if named and not twin and rng.random() < 0.3 else None
            fields = self.fields(made.get(in_step), made.get(weighs_with))
            for word, leader in (("_3C", in_step), ("_40", weighs_with)):
                fields[word] = leader.at if leader else 0
            first = lexeme.plays and not any(other.plays for other in made)
            fields["_34"] = 0 if in_step else listed if first else rng.choice(self.blends)
            if not lexeme.plays and not weighs_with:
                fields.update(_2C=listed, _30=listed)          # rule 4: the first that plays has it
            if twin:
                fields["_70"] = NONE                            # last in the tree's order
            others = [made[other] for other in self.twins if other in made]
            if twin and others:
                same = others[0]
                fields.update({word: same[word] for word in SAME})
            if lexeme.plays and not (twin or in_step or weighs_with):
                self.nearly(fields, [made[other] for other in made if other.plays and other not in self.twins])
            if self.twins and lexeme.plays and not twin and not weighs_with and fields["_70"] == NONE:
                fields["_70"] = rng.choice((0, 1, 7))
            made[lexeme] = fields
        self.keep_apart(made)
        for lexeme, fields in made.items():
            fields["_60"] %= fields["_54"]                      # what repeats is one of its own intervals
            node = Thing(NODE, _0=CLIP, _10=50, _24=self.buffer, _84=self.buffer, _88=1)
            for word, value in sorted(fields.items(), key=lambda field: int(field[0][1:], 16)):
                at = int(word[1:], 16)
                size = 1 if 0x7C <= at <= 0x80 else 4
                node[at:at + size] = struct.pack("<f", value) if isinstance(value, float) else value.to_bytes(size, "little")
            program.fill(lexeme.at, node)

    def nearly(self, fields, others):
        """Now and then one that is another but for what the order looks at last."""
        rng = self.rng
        others = [other for other in others if not other["_3C"] and not other["_40"]]
        if not others or rng.random() < 0.6:
            return
        fields.update({word: value for word, value in rng.choice(others).items() if word in SAME})
        intervals = list(self.intervals[fields["_28"]])
        what = rng.choice(("clip", "clip", "clip", "interval", "seconds", "heard", "id"))
        if what == "clip":
            at = rng.randrange(len(intervals))
            clip = rng.choice(self.clips)
            intervals[at] = clip, 0.0, clip.length
            fields["_28"] = self.cut_as(intervals)
        elif what == "interval":
            fields["_58"] = rng.randrange(len(intervals))
        elif what == "heard":
            fields["_7F"] ^= 1
        elif what == "id":
            fields["_7C"] = rng.randrange(0x100)
        fields["_5C"] = rng.choice((0.0, fields["_5C"], intervals[fields["_58"]][2])) if what != "seconds" else single(
            intervals[fields["_58"]][2] * rng.random())
        fields["_5C"] = min(fields["_5C"], intervals[fields["_58"]][2])

    def cut_as(self, intervals):
        at = self.program.put(b"".join(struct.pack("<3I2f", clip.at, 0, NONE, start, long) for clip, start, long in intervals))
        self.intervals[at] = intervals
        return at

    def keep_apart(self, made):
        """No two are the same but the twins, and who is left out has a group of the tree (rules 4 and 5)."""
        seen = set()
        for lexeme, fields in made.items():
            if not lexeme.plays or lexeme in self.twins:
                continue
            clips = self.program.things[fields["_28"] - calls.FRAME - calls.THINGS:][:20 * fields["_54"]]
            # clips are told apart by their numbers
            clips = [clips[at:at + 4] for at in range(0, len(clips), 20)] if self.numbered else ()
            key = lambda: (fields["_7C"], fields["_40"] != 0, fields["_3C"] != 0, *(fields[word] for word in (
                "_70", "_6C", "_68", "_38", "_78", "_7F", "_54", "_58", "_5C")), *clips)
            while key() in seen:
                fields["_7C"] = self.rng.randrange(0x100)
            seen.add(key())
        groups = {fields["_70"] for lexeme, fields in made.items() if lexeme.plays}
        for lexeme, fields in made.items():
            if not lexeme.plays and not fields["_40"] and fields["_70"] not in groups:
                fields["_70"] = NONE

    def fields(self, in_step, weighs_with):
        rng = self.rng
        intervals = []
        for _ in range(in_step["_54"] if in_step else rng.choice((1, 1, 1, 2, 3))):
            clip = rng.choice(self.clips)
            cut = single(clip.length * rng.choice((0.25, 0.5, rng.random())))
            intervals.append((clip, *rng.choice(((0.0, clip.length), (0.0, clip.length), (0.0, cut), (cut, clip.length),
                                                 (cut, single(clip.length - cut)), (cut, single(clip.length * 0.6))))))
        starts = rng.randrange(len(intervals))
        length = intervals[starts][2]
        driver = lambda method: (self.program.put(f32(*(rng.random() for _ in range(3)))), method) if rng.random() < 0.2 else (0, 0)
        time_driver, weight_driver = map(driver, self.drivers)
        groups = (NONE, NONE, 0, 1, 7)
        return dict(
            _14=time_driver[0], _18=time_driver[1], _1C=weight_driver[0], _20=weight_driver[1],
            _28=self.cut_as(intervals),
            _2C=0 if weighs_with else rng.choice(self.blends), _30=0 if weighs_with else rng.choice(self.blends),
            _38=rng.choice((0x1111, 0x1111, 0x2222, 0x3333)), _50=rng.getrandbits(32), _54=len(intervals), _58=starts,
            _5C=rng.choice((0.0, 0.0, 0.0, length, single(length * rng.random()))), _60=rng.randrange(len(intervals)),
            _64=float(rng.choice((1.0, 1.0, 1.0, 0.0, 0.5, 2.0, rng.uniform(0, 3)))), _68=rng.choice((0, 0, 1, 2)),
            _6C=in_step["_6C"] if in_step else rng.choice(groups), _70=weighs_with["_70"] if weighs_with else rng.choice(groups),
            _74=rng.randrange(3), _78=rng.choice((NONE, 1, 6)), _7C=rng.choice((0xFF, 0xFF, 0, 1, 0x80)), _7D=rng.randrange(2),
            _7E=rng.randrange(2), _7F=rng.randrange(2), _80=rng.randrange(2))


def cuts_of(program, clip):
    """The marks of a clip's list of intervals; its first list is made that."""
    (_, kind, at, kinds), *others = clip.listed
    clip.relist([(b"anim_intervals", kind, at, kinds), *others])
    return tuple(single(frame) for frame in at)


def agree(cuts, length):
    """Rule 6."""
    def bits(start, end, more):
        one = single(single(single(end - start) * SECONDS_A_FRAME) + more)
        other = single(single(single(end * SECONDS_A_FRAME) + more) - single(start * SECONDS_A_FRAME))
        return one == other
    ends = [(end, 0.0) for end in cuts[1:]] + [(cuts[0], length)]
    return all(bits(start, end, more) for start, (end, more) in zip(cuts, ends))


def cut(rng):
    while True:
        p = Program("the intervals of a clip")
        clip, other = Clip(rng, p), Clip(rng, p)
        marks = cuts_of(p, clip) if clip.lists and rng.random() < 0.8 else ()
        if agree(marks or (0.0,), clip.length):
            break
    count = len(marks) or 1
    pair = p.put(struct.pack("<2I", clip.at, rng.choice((0, clip.at, other.at))))
    p.gives(p.call(COUNT, edi=pair), "how many")
    room = p.put(bytes(0x14 * (count + 1)))
    buffer = p.put(struct.pack("<2I", room, 0x1000))
    p.call(MAKE, p.put(Thing(0x64, _0=buffer, _34=count)), pair)
    p.keep("a buffer", "the expression's buffer", buffer, 8)
    p.keep("intervals", "all of them", room, 0x14 * (count + 1))
    for which in range(count):
        number = rng.choice((0xFFFF, rng.randrange(0xFFFF))) | rng.getrandbits(16) << 16
        made = p.put(bytes(0x14))
        p.gives(p.call(OF_PAIR, which, number, eax=pair, ecx=made), "where one is")
        p.keep("intervals", "one of them", made, 0x14)
        made = p.put(bytes(0x14))
        p.gives(p.call(OF_WORLD, made, p.put(struct.pack("<I", clip.at)), ecx=which, eax=number), "where one of a world is")
        p.keep("intervals", "one of a world", made, 0x14)
    for one in (clip, other):
        p.keep("a clip", "a clip's resource", one.at, 0xE0)
        p.keep("a clip", "a clip's pins", one.pins, 0x34)
    return p


class Built(cook.HoldsClips, Check):
    """Its clips are cooked by each exe for itself."""


CHECK = Built(
    kinds=((cut, 1.0),),
    own={"a clip": (0x5C,)},
    ported=((0x394DC0, 0x394E11), (MAKE, 0x395063), (COUNT, 0x3950F9), (OF_PAIR, 0x39529C), (OF_WORLD, 0x395358),
            (0x3A85C0, 0x3A8618)),
    entry=MAKE,
    told=1.0,
    # the end of a clip's last interval, computed and dropped, and the last pin of a clip somebody waits to unload: nobody does
    untold=frozenset((0x395009, 0x395038)),
    setup=f"    mov dword [0x1F1D60C], 1\n    mov dword [{queries.SSE2_FLAG}], 1\n    call heap_anew\n",
    room=HEAP_SIZE,
    extra=laid.heap(calls.BEYOND, HEAP_SIZE))

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 565, "in the built exe a clip has its intervals")
