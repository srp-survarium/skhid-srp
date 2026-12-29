#!/usr/bin/env python3
"""Patches 568 and 569. Compare how the original and Rust put a player's animation tree into a world and take it out of one.

    python check_lexeme_world_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A tree is written to a world's bytes, a tree is laid out of them, it finds its player, their gun and its clips again, and
is written once more. A player's tree is copied for the past a game keeps, the player goes back to it at another time, and
back again to a copy of that. After each step every word of the block is compared, with the references to the clips. The
bytes are compared to the last one: other games read them, and a world is hashed.

SAVED_TREES names a folder of trees out of recorded worlds, a file each: with it, one row in three starts from one of them.
Every other tree is made up. The rules they keep, and where each comes from:

1. What check_lexemes_026g.py says of a tree the game's builder makes: a change goes to a plain number and is not over yet,
   joined weights stand only where a change goes from or as a lexeme's own.
2. A tree that goes into a world has no joined weight and no blend that is slow at both ends: the writer calls what is not
   there for them (0xA23D88, 0xA23DC4: 0x0FDA90 is "pure virtual function call"). Copies have both.
3. It has the blends the game asks for: at once, for a sprint jump's prepare (0xA6FB48), for a short jump (0xA6FB4C) and
   0.3 s (0x921804), each once and in that order. Every other time would be written as 0.3 (0x396357). The two are
   settings, `jump_prepare_interval_length` and `short_jump_transition_time`: 0.040 and 0.1 s in a running game, as
   startup.cfg sets them, both 0.1 in the exe alone, and from 0.01 to 0.3 s (0x859A90, 0x859B00).
4. A lexeme has one or two intervals, each one of its clip's own (create_animation_interval 0x3952A0): the writer looks for
   it among them, and writes nothing where it finds none (0x396986).
5. Nobody waits for a start (bit 1): a world is saved after its tick, which starts what waits (0x3A0360).
6. A tree in a world has 1 to 63 lexemes and one or two objects, the first lexeme's first (six bits and one). The original does not
   come back from laying out a tree of none (0x3A9ECC).
7. Lexemes come by their weight groups, lowest first and those of none last, and the first of a group that go in step leads
   it (recorded: 3,901 of 3,901 trees, 9,103 of 9,103 groups).
8. A tree that goes into a world is a kept one, whose times count from 1,000,000,000 (0x395AAA): so they lie near each
   other, and the width of the widest fits its five bits (0x396F64)."""
import os
import random
import struct
from functools import cache
from pathlib import Path

import calls_026g as calls
import check_object_queries_026g as queries
import laid_world_026g as laid
from calls_026g import Check, Program
from check_bullet_flight_026g import Thing, f32
from check_lexemes_026g import (AT_ONCE, CHANGING_SPEED, CHANGING_WEIGHT, DESTROY, DIFFERENCE, EVEN, LEXEME, NEVER, PRODUCT,
                                SECONDS_A_FRAME, SOFT, STATE, STEADY_SPEED, STEADY_WEIGHT, SUM, single)

SAVE, LOAD, COPY, RESTORE, BIND = 0x395CA0, 0x395D00, 0x395AF0, 0x395B50, 0x395690
CLOCK, ROOM = 1_000_000_000, 0x7000
HOLDER, NODE = 0x88, 0x68
JUMPS = 0xA6FB48, 0xA6FB4C
#: what the check lays out itself behind the heap: a player's animations, whose first two rooms are for trees; a room for
#: a copy, and one for a tree out of a world
HEAP_SIZE = 0x4000
PLAYER = calls.BEYOND + HEAP_SIZE
COPIED = PLAYER + 0xF000
LOADED = COPIED + ROOM
ROOMS = 0xF000 + 2 * ROOM
OBJECTS = (0x1111, 0x2222)
NO_SECONDS = 0xFDFDCDCD
#: the bytes a made-up tree can take in a world, and what is kept of a tree's block
BYTES = 0x800
FROM_WORLDS = os.environ.get("SAVED_TREES")
#: what stands at EXTRA (`extra`)
ORDER, CLIPS, TIMES, WEIGHTS, WHOSE, TRIM, SAME, GROWS = (calls.EXTRA + at for at in range(0, 0x80, 0x10))


@cache
def recorded():
    return tuple(sorted(Path(FROM_WORLDS).iterdir())) if FROM_WORLDS else ()


class Clip:
    """A clip's resource: how long it is and its lists of marks, among them, if it has them, those of its intervals."""

    def __init__(self, rng, program, intervals=None):
        self.frames = rng.choice((3, 10, 18, 30, 31, 50))
        first = rng.choice((0.0, 0.0, 2.0))
        self.length = single(single(single(first + self.frames) - first) * SECONDS_A_FRAME)
        count = rng.choice((0, 0, 1, 2, 2, 3)) if intervals is None else intervals
        marks = sorted(rng.choice((0.0, single(rng.uniform(0, self.frames)), float(rng.randrange(self.frames))))
                       for _ in range(count))
        lists = [(b"anim_intervals", marks)] * (count > 0 or rng.random() < 0.2)
        if rng.random() < 0.5:
            lists.insert(rng.randrange(len(lists) + 1), (b"step", [1.0, 2.0]))
        heads, rows = b"", b""
        for n, (name, at) in enumerate(lists):
            here = 0x20 + 0x2C * n + 0x20
            heads += name.ljust(0x20, b"\0") + struct.pack("<3I", len(at), 0x20 + 0x2C * len(lists) + 0x48 + 40 + len(rows) - here, 0)
            rows += bytes(len(at)) + f32(*at)
        bones = 0x20 + 0x2C * len(lists)
        words = struct.pack("<8I", 0, 0, len(lists), 0x20 - 8, 0, bones, 0, 0)
        # the nine channels of its only bone share the cubics and the two knots of one that stays where it is
        channels = b"".join(struct.pack("<2I", 2, 0x48 - 8 * n) for n in range(9))
        made = words + heads + channels + bytes(32) + f32(first, first + self.frames) + rows
        # somebody may wait for its memory, and another may still read it (0x395A36)
        waits = program.put(bytes(0x30)) if rng.random() < 0.3 else 0
        if waits:
            program.keep("a clip", "who waits for its memory", waits, 0x30)
        self.pins = program.put(bytes(Thing(0x34, _10=waits, _2C=rng.randrange(2))) + made)
        self.at = program.put(Thing(0xE0, _5C=len(made), _D4=self.pins, _DC=100))
        knots = [single(mark * SECONDS_A_FRAME) for mark in marks]
        ends = knots[1:] + [single(knots[0] + self.length)] if knots else [self.length]
        self.intervals = [(start, single(end - start)) for start, end in zip(knots or [0.0], ends)]
        for what, at, size in (("a clip's resource", self.at, 0xE0), ("a clip's pins", self.pins, 0x34)):
            program.keep("a clip", what, at, size)


class Block:
    """A tree in its block, laid out as the game lays out one that comes from a world."""

    def __init__(self, rng, program, clips, *, for_a_world, largest=14, emptied=False):
        self.rng, self.clips, self.for_a_world = rng, clips, for_a_world
        self.base, self.made = program.put(b""), bytearray()
        self.now = CLOCK if for_a_world else rng.choice((5000, rng.randrange(1 << 24), rng.randrange(1 << 32)))
        count = min(rng.choice((1, 1, 2, 3, 4, 6, 8, 8, 11, 14)), largest)
        self.count, objects = count, rng.choice((1, 2, 2))
        self.repeats = rng.random() < 0.85
        lengths = rng.choice(((0.04, 0.1), (0.04, 0.1), (0.1, 0.1), (rng.uniform(0.01, 0.29), rng.uniform(0.01, 0.29))))
        for at, length in zip(JUMPS, lengths):
            program.write(at, struct.unpack("<I", f32(length))[0])
        times = [0.0, *lengths, 0.3]
        chosen = [n for n in range(4) if rng.random() < 0.6 and times.index(times[n]) == n] or [rng.choice((0, 3))]
        self.take(struct.pack("<2I", 0xB19B00B5, 0))
        tree = self.take(bytes(0x34))
        blends = self.take(bytes(4 * len(chosen)))
        self.blends = [self.take(struct.pack("<If", EVEN, times[n]) if n else struct.pack("<I", AT_ONCE)) for n in chosen]
        self.seconds = [times[n] for n in chosen]
        self.fill(blends, struct.pack(f"<{len(chosen)}I", *self.blends))
        self.records = self.take(bytes(STATE * count))
        queue = self.take(bytes(4 * count))
        whose = [(key, role) for role, key in enumerate(OBJECTS[:objects])]
        holders = self.take(b"".join(bytes(Thing(HOLDER, _0=self.stood(), _40=self.stood(), _80=key, _84=role | rng.choice((0, 1)) << 8))
                                     for key, role in whose))
        weight_groups = sorted((rng.choice((0, 0, 1, 1, 2, NEVER, NEVER)) for _ in range(count)))
        self.nodes, leaders = [], {}
        for n, weight_group in enumerate(weight_groups):
            self.nodes.append(self.lexeme(n, weight_group, whose, leaders))
        for one, other in zip(self.nodes, self.nodes[1:]):
            self.fill(one["at"] + 0x34, struct.pack("<I", other["at"]))
        in_time = sorted(self.nodes, key=lambda node: (node["group"], not node["leads"], node["driver"] != 0, node["at"]))
        for one, other in zip(in_time, in_time[1:]):
            self.fill(one["at"] + 0x38, struct.pack("<I", other["at"]))
        order = [self.records + STATE * n for n in range(count)]
        rng.shuffle(order)
        self.fill(queue, struct.pack(f"<{count}I", *order))
        self.fill(tree, Thing(0x34, _0=1, _4=self.nodes[0]["at"], _8=in_time[0]["at"], _C=blends, _10=self.records, _14=queue,
                              _18=holders, _1C=PLAYER + 0xE060, _20=count, _24=objects, _28=len(chosen), _2C=self.now))
        if emptied:
            # what it had was taken out of it, one object after another (0x3A1BF0)
            self.fill(tree + 4, bytes(8))
            self.fill(tree + 0x20, bytes(8))
        self.size = len(self.made)
        self.fill(self.base + 4, struct.pack("<I", self.size))
        assert program.put(bytes(self.made)) == self.base
        self.at = tree

    def take(self, made):
        at = self.base + len(self.made)
        self.made += made
        return at

    def fill(self, at, made):
        at -= self.base
        self.made[at:at + len(made)] = made

    def number(self, most=90.0):
        """A float, most often with nought of either sign and the same ones again among them."""
        if not self.repeats:
            return self.rng.uniform(-most, most)
        return self.rng.choice((0.0, 0.0, -0.0, 1.0, 0.5, self.rng.uniform(-most, most), self.rng.uniform(0, 1)))

    def number_of(self, clip):
        """One of the clip's numbers: a player finds it by any that leaves its place among the clips (`clip` in `extra`)."""
        return self.clips.index(clip) + len(self.clips) * self.rng.randrange(1024 // len(self.clips))

    def stood(self):
        return f32(*(self.number() if n % 4 < 3 else float(n == 15) for n in range(16)))

    def later(self):
        return (self.now + self.rng.choice((0, 1, 16, self.rng.randrange(3000)))) % (1 << 32)

    def fade(self, since=None):
        """One of the tree's blends, or its own: how a change goes that began `since` ms ago and is not over (rule 1)."""
        rng = self.rng
        if since is None:
            return rng.choice(self.blends)
        fine = [at for at, seconds in zip(self.blends, self.seconds) if int(single(seconds) * 1000) > since]
        if self.for_a_world or fine and rng.random() < 0.6:
            return rng.choice(fine) if fine else 0
        seconds = (since + 1 + rng.randrange(400)) / 1000 + 0.001
        return self.take(rng.choice((struct.pack("<If", EVEN, seconds), struct.pack("<I2f", SOFT, seconds, 0.01))))

    def steady(self, speed):
        """A speed, or a weight. Less than all there is or nothing is as common as both."""
        rng = self.rng
        if speed:
            since = (self.now - rng.choice((0, 0, 40, rng.randrange(1 << 20)))) % (1 << 32)
            return self.take(struct.pack("<2I2fI", STEADY_SPEED, self.fade(), rng.choice((1.0, 1.0, 0.0, 0.5, rng.uniform(0, 3))),
                                         self.number(3), since))
        return self.take(struct.pack("<2If", STEADY_WEIGHT, self.fade(), rng.choice((0.0, 0.0, 1.0, 1.0, rng.random()))))

    def operand(self, speed, depth):
        rng = self.rng
        if not speed and not self.for_a_world and rng.random() < 0.3:
            parts = [self.steady(False) for _ in range(rng.choice((2, 3)))]
            made = self.take(struct.pack(f"<2I{len(parts)}I", rng.choice((PRODUCT, DIFFERENCE, SUM)), len(parts), *parts))
        else:
            made = self.steady(speed)
        changes = 0
        for _ in range(depth):
            since = rng.choice((0, 0, 0, 13, 99, 250))
            fade = self.fade(since) or self.fade(since := 0)
            if fade:
                to = self.steady(speed)
                starts = (self.now - since) % (1 << 32)
                made = self.take(struct.pack("<5I", CHANGING_SPEED if speed else CHANGING_WEIGHT, made, to, fade, starts))
                changes += 1
        return made, changes > 0

    def lexeme(self, n, weight_group, whose, leaders):
        rng = self.rng
        clip = rng.choice(self.clips)
        if rng.random() < 0.4:
            other = clip if len(clip.intervals) > 1 else rng.choice(self.clips)
            parts = [(clip, 0), (other, int(other is clip and len(clip.intervals) > 1))]
        else:
            parts = [(clip, 0)]
        intervals = self.take(b"".join(struct.pack("<3I2f", clip.at, 0, self.number_of(clip), *clip.intervals[nth])
                                       for clip, nth in parts))
        operands, changes = [], False
        if rng.random() < 0.6:
            operands.append(self.operand(True, rng.choice((0, 0, 1, 2)))[0])
        for _ in range(rng.choice((0, 1, 1, 2))):
            weight, changing = self.operand(False, rng.choice((0, 0, 1, 1, 2, 3)))
            operands.append(weight)
            changes |= changing
        group = rng.choice((NEVER, NEVER, 0, 1, rng.randrange(31)))
        leads = group == NEVER or group not in leaders
        stays = rng.random() < 0.1
        same = [node for node in self.nodes if node["weight_group"] == weight_group != NEVER][:1]
        fades = same[0]["fades"] if same else (self.fade(), self.fade())
        key, role = whose[0] if n == 0 else rng.choice(whose)
        node = dict(group=group, leads=leads, weight_group=weight_group, fades=fades,
                    driver=0 if leads or stays else leaders[group])
        record = self.records + STATE * n
        node["at"] = at = self.take(Thing(
            NODE, _0=LEXEME, _4=len(operands), _18=intervals, _1C=node["driver"], _20=same[0]["at"] if same else 0, _24=record,
            _28=fades[0], _2C=fades[1], _30=key, _3C=rng.choice((NEVER, NO_SECONDS)), _40=group, _44=weight_group, _48=len(parts),
            _50=rng.choice((0, 0, 0, 1, 2)), _54=rng.randrange(8), _58=rng.choice((NEVER, NEVER, 2, 0xFFFFFFFD, 3, 4, 0, 1, 6)),
            _5C=struct.pack("<4B", rng.choice((0xFF, 0xFF, 0, 1, 2)), role, rng.choice((0, 0, 1, 3, rng.randrange(15))), rng.randrange(2)),
            _60=struct.pack("<4B", rng.randrange(2), 0, 1, rng.randrange(2)), _64=struct.pack("<2B", rng.choice((0, 1, 0xFF)), leads))
            + struct.pack(f"<{len(operands)}I", *operands))
        if leads:
            leaders[group] = at
        clips = 0 if stays or rng.random() < 0.4 else rng.randrange(1, 0x40) << 1
        event = struct.pack("<IfIH2B", rng.randrange(len(parts)), self.number(3), self.later(), clips, rng.randrange(16),
                            rng.choice((0xFF, 0xFF, 0, 1, 3))) if clips else struct.pack("<3IH2B", NEVER, NO_SECONDS, NEVER, 0, 0, 0xFF)
        ends, rests = (self.later(), 0x100 | rng.choice((0, 2))) if changes else (NEVER, 0)
        due, = struct.unpack_from("<I", event, 8)
        sooner = struct.pack("<3IH2B", NEVER, NO_SECONDS, ends, rests, 0, 0xFF) if ends < due else (
            event[:12] + struct.pack("<H", clips | rests * (ends == due)) + event[14:])
        self.fill(record, Thing(
            STATE, _0=f32(0, 0, 0, 1), _10=f32(*(self.number() for _ in range(3))), _1C=f32(1, 1, 1), _28=f32(0, 0, 0, 1),
            _38=f32(*(self.number() for _ in range(3))), _44=f32(1, 1, 1), _5C=rng.randrange(len(parts)), _60=rng.randrange(len(parts)),
            _64=self.number(3), _68=self.number(1), _6C=self.number(3), _70=rng.choice((0.0, 0.0, clip.length)),
            _74=int(changes) | int(stays) << 8, _78=event, _88=at * bool(clips), _8C=at * changes, _90=ends, _94=rests, _98=sooner,
            _A8=at, _AC=2 if ends < due else 3 if ends == due else 1))
        return node


def player(rng, program, clips, tree=0):
    """A player's animations: who tells whose a tree is, and the tree they have."""
    table = program.put(struct.pack(f"<{len(clips) + 1}I", len(clips), *(clip.at for clip in clips)))
    for at, words in ((0xE060, (ORDER | 1 if rng.getrandbits(1) else 0,)), (0xE080, (CLIPS | 1, 0, table)), (0xE0A0, (TIMES | 1, 0, 0x100)),
                      (0xE0C0, (WEIGHTS | 1, 0, 0x200)), (0xE0E0, (WHOSE | 1,)),
                      (0xE100, (tree, PLAYER + rng.choice((0, ROOM))))):
        for n, word in enumerate(words):
            program.write(PLAYER + at + 4 * n, word)


def whole(program, what, at, size):
    """Keeps a tree's block, and behind it that nothing is written there."""
    program.dump("a tree", what, size + 0x20, esi=at)


def written(rng, program, what, slot, bytes_at, behind):
    """The tree goes into a world that has some bytes already."""
    # one that can grow is as large as it says until then
    most = rng.choice((0, 0, 0, behind, behind + 1, behind + rng.randrange(BYTES // 2)))
    memory = program.put(struct.pack("<4I", GROWS if most or not behind else 0, bytes_at, most or (BYTES if behind else 0), behind))
    writer = program.put(Thing(0x18, _14=memory))
    program.call(SAVE, slot, ecx=writer)
    program.call(TRIM, memory)
    program.keep("a world", f"{what}: the writer's memory", memory, 0x10)
    program.keep("a world", f"{what}: the bytes", bytes_at, BYTES)


def read(program, what, bytes_at, behind, size):
    """A world's bytes become a tree, which finds its player again."""
    room = program.put(struct.pack("<2I", LOADED, ROOM))
    reader = program.put(struct.pack("<3I", bytes_at, bytes_at + behind, BYTES))
    kept = program.put(struct.pack("<I", 0x1234))
    program.gives(program.call(LOAD, room, ecx=reader, esi=kept), f"{what}: who has the tree")
    program.keep("a world", f"{what}: the reader and who has the tree", reader, 0x20)
    whole(program, f"{what}: the tree of a world", LOADED, size)
    program.call(BIND, PLAYER, ecx=kept)
    whole(program, f"{what}: the tree with its clips", LOADED, size)
    return kept


def into_a_world(rng):
    program = Program("a tree into a world and out of it")
    clips = [Clip(rng, program) for _ in range(rng.choice((1, 2, 3)))]
    block = Block(rng, program, clips, for_a_world=True)
    player(rng, program, clips)
    slot = program.put(struct.pack("<I", block.at))
    behind = rng.choice((0, 7, 100))
    first, again = (program.put(b"\xAB" * BYTES) for _ in range(2))
    if rng.random() < 0.05:
        program.write(slot, 0)
        written(rng, program, "no tree", slot, first, behind)
        return program
    written(rng, program, "a tree", slot, first, behind)
    program.keep("a tree", "the tree as it was written", block.base, block.size)
    kept = read(program, "again", first, behind, block.size)
    written(rng, program, "the second time", kept, again, 0)
    program.call(DESTROY, LOADED + 8)
    whole(program, "the tree of a world, let go", LOADED, block.size)
    return program


def out_of_a_recorded_world(rng):
    path = rng.choice(recorded())
    program = Program("a recorded tree out of its world and into one")
    clips = [Clip(rng, program, intervals=2) for _ in range(5)]
    player(rng, program, clips)
    # as in the game it is of (rule 3)
    program.write(JUMPS[0], struct.unpack("<I", f32(0.04))[0])
    program.write(JUMPS[1], struct.unpack("<I", f32(0.1))[0])
    first, again = (program.put(made.ljust(BYTES, b"\0")) for made in (path.read_bytes(), b""))
    kept = read(program, path.name, first, 0, 0x2400)
    written(rng, program, path.name, kept, again, 0)
    program.gives(program.call(SAME, first, again, BYTES), f"{path.name}: the same bytes")
    return program


def kept_past(rng):
    """A player goes back to what a world has kept, and back again to what they had: each time in their other room."""
    program = Program("a past that is kept")
    clips = [Clip(rng, program) for _ in range(rng.choice((1, 2, 3)))]
    block = Block(rng, program, clips, for_a_world=False, largest=8, emptied=rng.random() < 0.05)
    has_tree = rng.random() < 0.95
    player(rng, program, clips, block.at * has_tree)
    program.write(block.at, rng.choice((1, 2)))
    used = rng.choice((0, 0x40))
    memory = program.put(struct.pack("<4I", 0, COPIED, ROOM, used))
    context = program.put(Thing(0x18, _10=0xFF, _14=memory))
    kept = program.put(struct.pack("<I", 0x1234))
    program.gives(program.call(COPY, kept, eax=PLAYER, edx=context), "who has the copy")
    program.keep("a world", "where a copy went, and who has it", memory, 0x40)
    whole(program, "a copy", COPIED + used, block.size)
    program.keep("a tree", "the player's own", block.base, block.size)
    if not has_tree:
        return program                              # and nobody goes back to that: the original does not ask (0x395C39)
    for time in (block.now, rng.randrange(1 << 32))[:rng.choice((1, 2))]:
        program.call(RESTORE, kept, time, eax=PLAYER)
        program.dump("a player", "the player's tree and which room it is in", 8, esi=PLAYER + 0xE100)
        for at in (0, ROOM):
            whole(program, f"a player's room {at:#x} at {time}", PLAYER + at, block.size)
    program.keep("a tree", "the player's own once it is not theirs", block.base, block.size)
    return program


CHECK = Check(
    kinds=((into_a_world, 0.6), (kept_past, 0.4)) + ((out_of_a_recorded_world, 0.5),) * bool(FROM_WORLDS),
    own={},
    ported=((BIND, 0x395A84), (0x395A90, 0x395AEB), (COPY, 0x395B4F), (RESTORE, 0x395C99), (SAVE, 0x395CF6), (LOAD, 0x395D6E),
            (0x392420, 0x3924B7), (0x396120, 0x396174), (0x396180, 0x3962F9), (0x396300, 0x396307), (0x396310, 0x396374),
            (0x396380, 0x3963AC), (0x3963B0, 0x396405), (0x396410, 0x39652B), (0x396530, 0x3966A2), (0x3966B0, 0x3968B1),
            (0x3968C0, 0x396AEA), (0x396AF0, 0x396B61), (0x396B70, 0x396C0D), (0x396C10, 0x396C6B), (0x396C70, 0x396CCB),
            (0x396CD0, 0x396D3C), (0x396D40, 0x39703A), (0x397040, 0x397250), (0x397250, 0x3977DB), (0x397810, 0x397873),
            (0x397880, 0x397927), (0x3A2750, 0x3A2784), (0x3A68E0, 0x3A6940), (0x3A6940, 0x3A695B), (0x3A6960, 0x3A69B1),
            (0x3A69C0, 0x3A69F8), (0x3A6A10, 0x3A6B69), (0x3A6B70, 0x3A6C40), (0x3A6D20, 0x3A6DC2), (0x3A8980, 0x3A89FE),
            (0x3A8A00, 0x3A8ADB), (0x3A8AF0, 0x3A8B96), (0x3A8BA0, 0x3A8C06), (0x3A8C10, 0x3A8D2D), (0x3A8D30, 0x3A8D5F),
            (0x3A8D60, 0x3A8F37), (0x3A8F40, 0x3A90B3), (0x3A90C0, 0x3A923D), (0x3A9250, 0x3A957C), (0x3A9580, 0x3A9713),
            (0x3A9720, 0x3A98B6), (0x3A98C0, 0x3A98FA), (0x3A9900, 0x3A99B9), (0x3A99C0, 0x3A9FBE)),
    entry=SAVE,
    told=1.0,
    untold=frozenset((
        0x395780, 0x3957CB, 0x3957D2,       # what a player says who does not know whose a tree is: each does (0x395480)
        0x395C01, 0x3A6DA9, 0x3A9F8E,       # another tree let go where there has just been put none (0x395B61, 0x3A6D2A, 0x3A99CE)
        0x395C79,                           # the memory that its own room is told as, which is nobody's to give back
        0x3961A5, 0x3961E4, 0x3961FB,       # a line of the log of a number that has more bits than are written
        0x3964D0,                           # an interval without a clip: a tree is written with all its clips
        0x39718A, 0x3A9750,                 # no float at all: twelve say where the first object stands
        0x397751, 0x39775F,                 # both lists walked to their ends for nothing
        0x3A68E6,                           # whether a record is 50h bytes before nought
        0x3A9EA8)),                         # how deep a sort may go before it takes another way: never, of 63
    # has_passed_filters: no line of the log is asked for
    both=((0x111860, b"\x31\xC0\xC3"),),
    setup=f"""    mov dword [0x1F1D60C], 1
    mov dword [{queries.SSE2_FLAG}], 1
    call heap_anew
    mov edi, {PLAYER}
    mov ecx, {ROOMS // 4}
    mov eax, {calls.UNTOUCHED:#x}
    rep stosd
""",
    room=HEAP_SIZE + ROOMS,
    extra=f"""
    dd 0, order                         ; {ORDER:#x}: the functors' tables: no manager, their invoker
times 0x10 - ($ - $$ - {calls.EXTRA - calls.DATA:#x}) db 0
    dd 0, clip
times 0x20 - ($ - $$ - {calls.EXTRA - calls.DATA:#x}) db 0
    dd 0, driver
times 0x30 - ($ - $$ - {calls.EXTRA - calls.DATA:#x}) db 0
    dd 0, driver
times 0x40 - ($ - $$ - {calls.EXTRA - calls.DATA:#x}) db 0
    dd 0, whose
times 0x50 - ($ - $$ - {calls.EXTRA - calls.DATA:#x}) db 0
    jmp trim
times 0x60 - ($ - $$ - {calls.EXTRA - calls.DATA:#x}) db 0
    jmp same
times 0x70 - ($ - $$ - {calls.EXTRA - calls.DATA:#x}) db 0
    dd .methods                         ; {GROWS:#x}: what a memory grows by, where it is
.methods:
    times 5 dd 0
    dd grow
grow:                                   ; (the bytes, how many, for whom)
    mov eax, [esp + 4]
    ret 24
same:                                   ; (some bytes, others, how many): whether they are the same
    push esi
    push edi
    mov esi, [esp + 12]
    mov edi, [esp + 16]
    mov ecx, [esp + 20]
    xor eax, eax
    repe cmpsb
    sete al
    pop edi
    pop esi
    ret
order:                                  ; (the functor, an object): the other way round
    mov eax, [esp + 8]
    not eax
    ret
clip:                                   ; (out, the functor, a number): a clip with a reference for who asks
    mov ecx, [esp + 8]
    mov ecx, [ecx]
    movzx eax, word [esp + 12]
    xor edx, edx
    div dword [ecx]
    mov ecx, [ecx + edx * 4 + 4]
    lock inc dword [ecx + 0DCh]
    mov eax, [esp + 4]
    mov [eax], ecx
    ret
driver:                                 ; (out, the functor, a role): none for nought
    mov eax, [esp + 4]
    mov ecx, [esp + 8]
    movzx edx, byte [esp + 12]
    test edx, edx
    jz .none
    mov ecx, [ecx]
    add ecx, edx
    mov [eax], ecx
    shl ecx, 4
    mov [eax + 4], ecx
    ret
.none:
    mov [eax], edx
    mov [eax + 4], edx
    ret
whose:                                  ; (the functor, a role)
    movzx eax, byte [esp + 8]
    imul eax, eax, 0x1111
    add eax, 0x1111
    ret
trim:                                   ; (a memory): the original leaves a byte of nought behind the last one, or none
    push edi
    mov edx, [esp + 8]
    mov edi, [edx + 4]
    add edi, [edx + 12]
    mov ecx, {BYTES}
    sub ecx, [edx + 12]
    xor eax, eax
    rep stosb
    pop edi
    ret
{laid.heap(calls.BEYOND, HEAP_SIZE)}""")

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 568, "in the built exe a tree goes into a world and comes out of it as in the original")
