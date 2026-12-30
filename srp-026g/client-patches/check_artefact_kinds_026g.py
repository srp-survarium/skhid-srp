#!/usr/bin/env python3
"""Patch 503 (a Spring, a Lifebone and an Onyx, in Rust over crates/game-core) of the original exe and of the built one, on
this machine's CPU (calls_026g.py):

    python check_artefact_kinds_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a player with one or two artefacts of a kind: they are taken, work for a time, are ticked, asked (about a hit, or
about how a part of the body regenerates), shown, given back, or saved and loaded into another one, by a player who may die
on the way. Compared are every answer, the artefacts, the kit's lists of what a Spring changes, and the parts of the body
with whom they ask.

What patches 54 and 109 gave them is another thing in ours, and nobody has it here: a Spring's own four nodes are of kinds
that are not compared, every part of the body is whole when a Lifebone's active would heal it, only one Onyx works, and none
is worn. check_artefacts_026g.py and check_artefact_skills_026g.py have that."""
import struct
from functools import partial

import calls_026g as calls
from calls_026g import Check, Program
from check_artefact_base_026g import (ACTIVE, AWAY, EXTRA, GROWING, GROWN, PASSIVE, REMOVED, TAKEN, TICK, UNREAD,
                                      Artefact, a_player, lay)
from check_carried_026g import INVENTORY, PART, PART_SIZE, PARTS, Player, thing
from check_player_numbers_026g import LIST, LISTS

#: what changes how long one works; and the kit's packed bonuses of a set, of our own
WORKS_FOR, OF_A_SET = 39, 37
#: the kinds of what a Spring changes, and those of our nodes in it
CHANGES, OURS = (4, 5, 4, 3, 19), (49, 42, 13, 13)
#: the lists of a part of the body: who protects it (how many, .., the first, the last), and whom it asks how it regenerates
#: (.., the first, the last); and where one in such a list says the next
PROTECTED, REGENERATES, NEXT_PROTECTOR, NEXT_ASKED = 0xBC, 0x2E8, 0x68, 0x20
#: how many others are in a list at most
MOST = 2
#: a second Onyx begins in the first one's hole, and both leave this of it
BESIDE, HOLE, HOLE_END = 0x350, 0x6A0, 0xC90


class Whole(Player):
    """A player whose parts of the body lack nothing, and may have others in their lists already. Of those only the links are
    read: they lie a word apart, and their links side by side."""

    def __init__(self, rng, program, skills=None):
        words = 4 * MOST * (len(PARTS) + 1)
        self.links, self.links_size = program.put(bytes(NEXT_PROTECTOR + 2 * words)) + NEXT_PROTECTOR, 2 * words
        self.free = {NEXT_PROTECTOR: self.links, NEXT_ASKED: self.links + words}
        super().__init__(rng, program, skills)

    def part(self, rng, name, after):
        at = super().part(rng, name, after)
        most = at - calls.FRAME - calls.THINGS + 0x9C
        lay(self.program, at + 0xA0, self.program.things[most:most + 4])
        others = self.others(rng, NEXT_PROTECTOR)
        lay(self.program, at + PROTECTED, struct.pack("<4I", len(others), 0, *(others[0], others[-1]) if others else (0, 0)))
        others = self.others(rng, NEXT_ASKED)
        lay(self.program, at + REGENERATES + 4, struct.pack("<2I", *(others[0], others[-1]) if others else (0, 0)))
        return at

    def others(self, rng, next_):
        """Some others in a list, each with the next one."""
        links = [self.free[next_] + 4 * n for n in range(rng.choice((0, 0, 1, MOST)))]
        self.free[next_] += 4 * len(links)
        for link, after in zip(links, links[1:]):
            lay(self.program, link, struct.pack("<I", after - next_))
        return [link - next_ for link in links]

    def dump(self):
        program = self.program
        for first, size in ((3, 3 * LIST), (19, LIST)):
            program.dump("lists", "the kit's lists of what a Spring changes", size, esi=self.kit + LISTS + first * LIST)
        for part in self.parts:
            program.dump("part", "a part of the body", PART_SIZE, esi=part + PART)
            program.dump("asked", "whom a part of the body asks", 12, esi=part + REGENERATES)
        program.dump("others", "the links of the others in the lists of the body", self.links_size, esi=self.links)
        program.dump("inventory", "an inventory", INVENTORY[1], esi=self.inventory + INVENTORY[0])


def seconds(rng, *often):
    return rng.choice((*often, rng.uniform(-5, 5)))


class Kind(Artefact):
    """An artefact as its kind's constructor leaves it, or used."""

    def __init__(self, rng, player, state, held, slot, stack=None):
        super().__init__(rng, player, state, held, slot, None, stack, self.TABLE)
        self.used = False

    def left(self, rng):
        """How long it works, and how long it has left of that, ms."""
        works = rng.choice((50, 100, 100, 180, 3000, 10_000, rng.randrange(1, 1 << 20)))
        return works, rng.choice((0, 0, works, rng.randrange(works + 1)))

    def works(self, now):
        self.program.call(self.ENABLE, now, ecx=self.at)
        self.program.write(self.at + 0x280, ACTIVE)
        self.used = True

    def told(self):
        cell = self.program.put(b"", 16)
        self.program.call(self.SHOWN, cell, ecx=self.at)
        self.program.dump("cell of the screen", "its cell of the screen", 8, esi=cell)
        self.program.gives(self.program.call(self.OVER, ecx=self.at), "whether its active is over", calls.BYTE)

    def dump(self):
        for first, size in self.SPANS:
            self.program.dump(f"{self.WHAT}+{first:X}h", self.WHAT, min(size, self.COMPARED - first), esi=self.at + first)


class Spring(Kind):
    WHAT, TABLE, SPANS, COMPARED = "a Spring", 0xA05F44, ((0, 0x3F8),), 0x398
    ENABLE, OVER, SHOWN, SAVE, LOAD = 0x3118D0, 0x311990, 0x311A60, 0x3119A0, 0x3119E0

    def own(self, rng):
        works, left = self.left(rng)
        node = lambda kind: struct.pack("<2IIf", 0, 0, kind, rng.choice((0.05, 0.1, -0.05, rng.uniform(-5, 5))))
        return {0x340: b"".join(node(kind) for kind in CHANGES), 0x390: works, 0x394: left,
                0x3B8: b"".join(node(kind) for kind in OURS)}

    def asked(self, rng):
        self.told()


class Lifebone(Kind):
    WHAT, TABLE, SPANS, COMPARED = "a Lifebone", 0xA05FE4, ((0, 0x498),), 0x498
    ENABLE, OVER, SHOWN, SAVE, LOAD = 0x312250, 0x312460, 0x312520, 0x312470, 0x3124B0
    ASKED, PASSIVE_ENDS = 0x312590, 0x312370

    def own(self, rng):
        put, (works, left) = self.program.put, self.left(rng)
        some = lambda *counts: rng.sample(self.player.names, rng.choice(counts))
        numbers = lambda: struct.pack("<6f", rng.choice((0.1, 0.0, rng.uniform(-1, 1))), rng.choice((1.0, rng.uniform(0, 2))),
                                      seconds(rng, 0.0, -2.0), rng.choice((1.0, 0.5, rng.uniform(0, 2))),
                                      rng.choice((1.0, 0.0, rng.uniform(-1, 1))), rng.choice((1.0, rng.uniform(0, 2))))
        parts, affects = some(1, 2, 3), some(0, 1, 2)
        self.records = put(b"".join(thing(0x34, {0: put(name + b"\0"), 0x1C: numbers()}) for name in parts))
        ends = put(b"".join(thing(0x20, {0: put(name + b"\0"), 0x1C: rng.randrange(3)}) for name in affects) + bytes(4))
        self.nodes, self.count = put(bytes(0x28 * len(parts))), len(parts)
        return {0x354: self.records, 0x358: self.records + 0x34 * len(parts), 0x360: ends, 0x364: ends + 0x20 * len(affects),
                0x48C: works, 0x490: self.nodes, 0x494: left}

    def asked(self, rng):
        """How a part of the body regenerates."""
        part = self.program.put(struct.pack("<fIf", rng.choice((0.0, 0.03, rng.uniform(0, 1))),
                                            rng.choice((8000, 0, rng.randrange(60_000))), rng.choice((0.0, 0.5, rng.uniform(0, 1)))))
        self.program.call(self.ASKED, part, self.records + 0x34 * rng.randrange(self.count), ecx=self.at)
        self.program.dump("regeneration", "how a part of the body regenerates", 12, esi=part)

    def dump(self):
        super().dump()
        self.program.dump("nodes", "what the parts of the body ask", 0x28 * self.count, esi=self.nodes)


class Onyx(Kind):
    WHAT, TABLE, SPANS, COMPARED = "an Onyx", 0xA06084, ((0, 0x348), (0xC90, 0x290)), 0xF1C
    ENABLE, OVER, SHOWN, SAVE, LOAD = 0x3128C0, 0x312A50, 0x312B80, 0x312A80, 0x312AF0
    ASKED, PASSIVE_ENDS = 0x312BF0, 0x312950

    def __init__(self, rng, player, state, held, slot, stack=None, beside=None):
        self.beside = beside
        super().__init__(rng, player, state, held, slot, stack)

    def room(self):
        return self.beside.at + BESIDE if self.beside else self.program.put(b"", BESIDE + sum(self.SPANS[-1]))

    def own(self, rng):
        put, (works, left) = self.program.put, self.left(rng)
        names = rng.sample(self.player.names, rng.choice((0, 1, 2, 3)))
        share = lambda: struct.pack("<2f", rng.choice((0.0, 0.0, rng.uniform(-3, 3))), rng.choice((0.95, 0.35, rng.uniform(0, 1.2))))
        hole = self.beside.hole if self.beside else self.at + HOLE
        self.protectors, parts, self.count = hole, hole + 0x70 * len(names), len(names)
        self.hole, self.against = parts + 0x20 * len(names), rng.randrange(2)
        assert self.hole <= (self.beside or self).at + HOLE_END
        lay(self.program, self.protectors, bytes(0x70 * len(names)))
        lay(self.program, parts, b"".join(thing(0x1C, {0: put(name + b"\0")}) for name in names))
        most = rng.choice((5.0, 5.0, 0.0, rng.uniform(0, 10)))
        return {0x340: self.protectors, 0x344: self.protectors + 0x70 * len(names), 0xC90: parts,
                0xC94: parts + 0x1C * len(names), 0xEE8: self.against, 0xEEC: share() + share() + share() + share(),
                0xF0C: most, 0xF10: works, 0xF14: left, 0xF18: most}

    def asked(self, rng):
        """A hit on a part of the body that it protects."""
        put = self.program.put
        numbers = put(struct.pack("<2f", rng.choice((0.3, 10.0, rng.uniform(0, 40))), rng.choice((0.5, rng.uniform(0, 1)))))
        hit = put(thing(0x20, {0x1C: self.against if rng.random() < 0.8 else rng.randrange(3)}))
        self.program.call(self.ASKED, hit, numbers, numbers + 4, ecx=self.at)
        self.program.dump("hit", "a hit's numbers", 8, esi=numbers)

    def dump(self):
        super().dump()
        for n in range(self.count):
            self.program.dump("protector", "a protector's next", 4, esi=self.protectors + 0x70 * n + 0x68)


def begin(rng, kind, what):
    program = Program(what)
    return program, a_player(rng, program, WORKS_FOR, Whole, {OF_A_SET: 0.0})


def tick(rng, program, all_, now):
    passed = rng.choice((50, 50, 60, 130, 1))
    for one in all_:
        program.call(TICK, passed, now + passed, ecx=one.at)
    return now + passed


def of_a_life(kind, rng):
    program, player = begin(rng, kind, kind.WHAT)
    all_ = [kind(rng, player, AWAY, True, 14)]
    if rng.random() < 0.5:
        all_.append(kind(rng, player, AWAY, True, 16, **({"beside": all_[0]} if kind is Onyx else {})))
    for one in all_:
        program.call(TAKEN, ecx=one.at)
    now, dies, lives = rng.choice((0, 1000, 1 << 30)), rng.choice((0.0, 0.0, 0.2)), True
    idle = all_[:1] if kind is Onyx else list(all_)
    for _ in range(rng.choice((2, 3, 4))):
        if idle and rng.random() < 0.6:
            idle.pop().works(now)
        if rng.random() < 0.4:
            rng.choice(all_).asked(rng)
            continue
        if rng.random() < dies:                                             # and has nothing any more
            program.write(player.at + 0x33C, 0)
            idle, lives = [], False
        now = tick(rng, program, all_, now)
    one = rng.choice(all_)
    one.told()
    if rng.random() < 0.3 and lives and not (one.stack and one.used):       # the last of a stack is nobody's by then
        program.call(REMOVED, ecx=one.at)
        if kind is not Spring and rng.random() < 0.5:                       # it is in no list any more
            program.call(kind.PASSIVE_ENDS, ecx=one.at)
    for each in all_:
        each.dump()
    player.dump()
    return program


def of_a_saved_one(kind, rng):
    program, player = begin(rng, kind, f"{kind.WHAT}, saved")
    held = rng.random() < 0.9
    one = kind(rng, player, AWAY if held else rng.choice((GROWING, GROWN)), held, 13)
    was_held = rng.random() < 0.9
    other = kind(rng, player, rng.choice((AWAY, PASSIVE, ACTIVE)) if was_held else GROWN, was_held, 15, one.stack,
                 **({"beside": one} if kind is Onyx else {}))
    if held:
        program.call(TAKEN, ecx=one.at)
        if rng.random() < 0.7:
            one.works(0)
        if rng.random() < 0.1:
            program.write(player.at + 0x33C, 0)
        tick(rng, program, [one], 0)
    saved = program.put(b"", 0x40)                                          # room for more than it writes
    packet = program.put(struct.pack("<4I", 0, saved, 0x40, 0))
    writer, reader = program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)), program.put(struct.pack("<3I", saved, saved, 0x40))
    program.call(kind.SAVE, writer, 0, ecx=one.at)
    if rng.random() < 0.1:
        program.write(player.at + 0x33C, 0)
    program.call(kind.LOAD, reader, 0, 0, ecx=other.at)
    program.dump("saved", "the start of a saved artefact", 8, esi=saved)        # ours keeps more of one that works
    program.gives(program.call(UNREAD, ecx=reader, edx=packet), "what is left of a saved artefact")
    for each in (one, other):
        each.dump()
    player.dump()
    return program


CHECK = Check(
    kinds=tuple((partial(of, kind), share) for kind in (Spring, Lifebone, Onyx)
                for of, share in ((of_a_life, 0.65), (of_a_saved_one, 0.35))),
    own={},
    ported=((0x311890, 0x3118B9), (0x3118D0, 0x311951), (0x311990, 0x31199C), (0x3119A0, 0x3119DE), (0x3119E0, 0x311A59),
            (0x311A60, 0x311AC6), (0x311AD0, 0x311BB2), (0x311BC0, 0x311D04), (0x311D10, 0x311D94), (0x311DA0, 0x311E55),
            (0x312170, 0x312199), (0x3121A0, 0x312247), (0x312250, 0x31236F), (0x312370, 0x312448), (0x312450, 0x31245B),
            (0x312460, 0x31246C), (0x312470, 0x3124AE), (0x3124B0, 0x31251B), (0x312520, 0x312586), (0x312590, 0x312608),
            (0x3127E0, 0x312809), (0x312810, 0x3128C0), (0x3128C0, 0x312946), (0x312950, 0x312A27), (0x312A30, 0x312A46),
            (0x312A50, 0x312A77), (0x312A80, 0x312AE2), (0x312AF0, 0x312B78), (0x312B80, 0x312BE6), (0x312BF0, 0x312CBC)),
    entry=0x311890,
    told=1.0,
    # a time over 2^31 ms: no artefact has one
    untold=frozenset((0x31191D, 0x311A7F, 0x3122F2, 0x31253F, 0x3125C0, 0x31290D, 0x312B9F)),
    extra=EXTRA,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 503, "the built exe's Springs, Lifebones and Onyxes are the original's")
