#!/usr/bin/env python3
"""Patch 566. A player is given one mix after another in the original and in the built exe, on this machine's CPU, and
every tree that makes is compared byte for byte.

    python check_lexeme_target_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A row is a player from its first mix on: set_target_and_tick (0x391860) with one expression after another, as game code
writes them, and between two of them the time goes on (0x3917D0). So each tree that plays is one that both exes have made
themselves, with changes inside changes, lexemes on their way out and records in the middle of a clip, as the game has
them. Before each target the block that the next tree goes to is filled with one word, and after it all 7000h bytes of the
player's are summed, in 0x200-byte pieces: what a tree writes, where, and what it leaves alone. Compared besides: the
answer, who heard what, what is subscribed, and what each clip's references and pins are at the end.

One row in seven is a first mix alone, as wide as an expression goes (check_lexeme_build_026g.py's, with its rules):
up to twenty lexemes. The others have up to six, and what they keep to, and why:

1. No lexeme weighs nothing (rule 3 of check_lexeme_build_026g.py), and no two are the same (its rule 5), which the
   converter says of two that are cut from the same clips, however they are cut (0x398400).
2. A weight group goes by one lexeme's blends, a time group by one lexeme's time, and all of a time group have as many
   intervals (9,103 of 9,103 recorded groups). The original looks for the leader's interval among a follower's own.
3. Two weights or more, each by a blend of its own, only in a lexeme that comes at once or stays, and one that goes by
   another's blends stays with those it had. No recorded lexeme has two (0 of 32,169). The original stops where one comes
   over some time: it takes the count of the joined ones for their blend (0x3A46E9). And where one comes back, or stays
   under a new leader, all its weights would change to joined ones: the original takes an address for how much those are
   (0x3B6ADD).
4. A group of several that comes at once also goes at once. The original counts the others by the blend in and writes
   them by the blend out (0x39CCB6, 0x3A32D8), and so writes past its arrays when the whole group goes.
5. None that goes in step with others ends with its clip (playback 2). No expression says so: 0 of 16,262 recorded ones,
   and the states of a weapon and of a body say 0 or 1. The time of the others is then a dead lexeme's: the original
   reads a record that is another's by then (0x3A014A).
6. All play forwards (+62h), as every lexeme game code makes says (0x296A5A) and all 32,169 recorded ones do. One that
   changes its way gets a speed below nought, which is rule 5 of check_lexemes_026g.py.
7. Only one mix is given by who listens while a tree goes on. There are two blocks: a second one would go into that of the
   tree that goes on, which is then let go of in its place, under the player.
8. One of a time group that starts anew where it plays already (its override) has one interval. The original counts the
   tree by the interval the old leader is in (0x39C8D2) and writes it by the new one's (0x3A2942), so the size it says is
   some bytes off, and only that.
9. One that stays at its clip's end (playback 1) comes to it in its last interval, as every clip is cut (0x394E20). Else it
   stands in an interval before, and who goes by its time is further in the next one than that is long.

The original does not come back from a row now and then: it looks for the next event for ever, as in
check_lexemes_026g.py. Those are counted, not compared, and the built exe must come back from each.

Before a target and before the sums, what nobody reads of a record is cleared, because patch 561 leaves other bytes there
(the plan's "Differences", A2): the turn and the scale of what it has gathered, the place too while nothing is gathered,
and all of a record whose lexeme has left. The first tree goes into a block of noughts: ours writes nought where the original leaves what there was.
"""
import copy
import struct

import calls_026g as calls
import check_clip_cook_026g as cook
import check_lexeme_build_026g as build
import check_lexemes_026g as lexemes
import check_object_queries_026g as queries
import laid_world_026g as laid
from calls_026g import Check, Program
from check_bullet_flight_026g import Thing, f32
from check_lexemes_026g import ADVANCE, AT_ONCE, EVEN, SOFT, NEVER, STATE, single

SET = 0x391860
#: the same of what stands in one place, with the functor's own five that the original makes for it
SET_AT = 0x3918F0
#: what stands at EXTRA after the listeners' manager and the log (check_lexemes_026g has them there too)
MANAGER, RANK, LOG, TIME_DRIVER, WEIGHT_DRIVER, PLACES, NESTED, NUMBERS, ROLES, CLEAN, SUM, BEGUN = (
    calls.EXTRA + at for at in range(0, 0xC0, 0x10))
HEAP_SIZE, LOG_SIZE = 0x40000, 0x1000
#: a player's animation, past the heap; its two blocks, and where what is not they starts
PLAYER = calls.BEYOND + HEAP_SIZE
BLOCK, PLAYER_SIZE, TAIL, TAIL_SIZE = 0x7000, 0xEB20, 0xE000, 0xB20
#: a tree is summed in pieces
PIECE, SUM_SIZE = 0x200, 4 * (BLOCK // 0x200 + 1)
#: a node of an expression, and room for what the converter makes of one
NODE, SPARE = 0x90, 0x800
LIVE = 0xB19B00B5
CLIP, WEIGHT, PRODUCT, PLUS = build.CLIP, build.WEIGHT, build.PRODUCT, build.SUM
OBJECTS = (0x1111, 0x2222, 0x3333)


class Blend:
    """How a change goes, in the order of the original's comparer."""

    def __init__(self, rng, kind=None):
        kind = rng.choice((0, 1, 1, 1, 2)) if kind is None else kind
        self.key = kind, *((rng.choice((0.1, 0.3, 0.3, single(rng.uniform(0.02, 0.6)))),) * (kind > 0)), \
            *((rng.choice((0.001, 0.01)),) * (kind == 2))
        self.at_once, self.at = kind == 0, 0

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
        self.playback = rng.choice((0, 0, 0, 0, 1, 2) if step is None else (0, 0, 0, 1))      # rule 5
        self.repeats_from = rng.randrange(count)
        self.object = rng.choice(OBJECTS[:1] * 4 + OBJECTS[1:])
        self.layer, self.parts, self.id = rng.randrange(3), rng.randrange(4), rng.choice((0, 0, 0, 1, 2, 130))
        self.heard, self.moves = rng.choice((1, 1, 1, 0)), rng.choice((0, 0, 1))
        self.weight_group = rng.choice((0, 0, 1, 1, NEVER))
        self.weighed, self.driven = rng.random() < 0.08, step is None and rng.random() < 0.08

    def fits(self):
        """Rule 9."""
        if self.playback == 1:
            *cuts, last = self.intervals
            self.intervals = [(clip, 0.0, single(clip.length * 0.5)) if single(start + length) >= clip.length else (clip, start, length)
                              for clip, start, length in cuts] + [last]
        return self

    def nearly(self, rng, clips):
        """Another that is the same but for one thing the order looks at."""
        other = copy.copy(self)
        what = rng.choice(("clip", "start", "length", "playback", "repeats", "object", "parts", "id", "heard", "moves"))
        if what in ("clip", "start", "length"):
            at = rng.randrange(len(self.intervals))
            clip, start, length = self.intervals[at]
            cut = single(length * rng.choice((0.25, 0.5)))
            changed = {"clip": (rng.choice(clips), 0.0, 0.0), "start": (clip, single(start + cut), single(length - cut)),
                       "length": (clip, start, single(length - cut))}[what]
            if what == "clip":
                changed = changed[0], 0.0, changed[0].length
            other.intervals = [*self.intervals[:at], changed, *self.intervals[at + 1:]]
        elif what == "playback":
            other.playback = 1 - self.playback if self.playback < 2 else 0
        elif what == "repeats":
            other.repeats_from = rng.randrange(len(self.intervals))
        elif what == "object":
            other.object = rng.choice(OBJECTS)
        elif what in ("parts", "id"):
            setattr(other, what, getattr(self, what) + 1)
        else:
            setattr(other, what, 1 - getattr(self, what))
        return other.fits()

    @property
    def said(self):
        """What makes two of one mix the same to the converter (0x398400)."""
        return (self.weight_group, self.group, self.playback, self.object, self.parts, self.id, self.heard,
                tuple(clip.at for clip, *_ in self.intervals))

    def key(self, clips, rank, leads=None):
        """By what the comparer puts it in order (0x39C5F0), in its weight group; its override comes last."""
        group = NEVER if self.group is None else self.group
        those = tuple((clips.index(clip) + 1, start, length) for clip, start, length in self.intervals)
        return (group, *(() if leads is None else (not leads,)), self.playback, rank(self.object), self.parts, self.id, self.heard != 0,
                self.moves != 0, len(those), self.repeats_from, those)


class Played:
    """A lexeme of one mix: a part with its weights, its speed, its blends and where it starts."""

    def __init__(self, rng, part, blends):
        self.part = part
        self.comes, self.goes = rng.choice(blends), rng.choice(blends)
        self.speed = rng.choice((1.0, 1.0, 0.0, 0.5, 2.0, single(rng.uniform(0.1, 3))))
        self.speed_blend = rng.choice(blends[:1] * 2 + blends)
        self.overrides = (part.group is None or len(part.intervals) == 1) and rng.random() < 0.2      # rule 8
        self.interval = rng.randrange(len(part.intervals)) if rng.random() < 0.2 else 0
        length = part.intervals[self.interval][2]
        self.seconds = single(length * rng.random()) if self.overrides or rng.random() < 0.15 else 0.0
        self.user = rng.choice((0xFDFDCDCD, rng.getrandbits(32)))
        self.weight_leader = self.time_leader = None
        self.weights = []

    def weigh(self, rng, blends, several, had, always=False):
        """Its weights, once it is known whose blends it goes by (rule 3)."""
        if had and several and not self.comes.at_once:
            self.weights = had[:]
            if self.part.weight_group == NEVER and rng.random() < 0.5 or always == "changes":
                at = rng.randrange(len(had))
                self.weights[at] = rng.choice((0.25, 1.0, single(rng.uniform(0.01, 1)))), had[at][1]
            return
        count = rng.choice((2, 2, 3) if always else (0, 0, 1, 1, 2, 3)) if self.comes.at_once else rng.choice((0, 0, 1))
        for blend in rng.sample(blends, min(count, len(blends))):
            self.weights.append((rng.choice((1.0, 0.5, single(rng.uniform(0.01, 1)))), blend))

    @property
    def like(self):
        """What says, past its part, whether it is paired with itself in the mix before."""
        return self.overrides, self.time_leader is None

class Mix:
    """What is to play."""

    def __init__(self, rng, chosen, clips, blends, rank, two, comes=None, leads=None, weighs=True):
        played = [Played(rng, part, blends) for part in chosen]
        for one in played if comes else ():
            one.comes, one.goes, one.overrides = comes, blends[1], False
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
                leader = next((one for one in those if one.part is leads), None) or rng.choice(those)
                if len(those) > 1 and leader.comes.at_once:                                    # rule 4
                    leader.goes = leader.comes
                rest = sorted((one for one in those if one is not leader), key=lambda one: (one.part.key(clips, rank), one.overrides))
                for one in rest:
                    one.weight_leader, one.comes, one.goes = leader, leader.comes, leader.goes
                self.lexemes += [leader, *rest]
        for one in self.lexemes:
            like, had, last = two.get(one.part, (None, None, False))
            one.weigh(rng, blends, last, had if like == one.like else None, comes is not None and weighs)
            # one in step with others can have a double of itself on its way out, and be taken for that one
            if one.part.group is not None:
                one.weights = one.weights[:1]
        self.rng = rng

    def put(self, program):
        """Writes the expression, as game code does: the lexemes, each times its weights, added up in any order."""
        room = program.put(b"", SPARE)
        buffer = program.put(struct.pack("<2I", room, SPARE))
        # more references than who has one as an operand, so that nothing is let go
        node = lambda kind, words: program.put(struct.pack("<5I", kind, 0, 0, 0, 50) + words + struct.pack("<2I", buffer, 1))
        at = {one: program.put(bytes(NODE)) for one in self.lexemes}
        said = []
        for one, here in at.items():
            part = one.part
            intervals = program.put(b"".join(struct.pack("<3I2f", clip.at, 0, NEVER, *cut) for clip, *cut in part.intervals))
            driver = program.put(f32(0.3, 0.7, 0.9)) if part.weighed or part.driven else 0
            word = lambda value: struct.unpack("<I", struct.pack("<f", value))[0]
            program.fill(here, Thing(
                NODE, _0=CLIP, _10=50, _14=driver * part.driven, _18=TIME_DRIVER * part.driven, _1C=driver * part.weighed,
                _20=WEIGHT_DRIVER * part.weighed, _24=buffer, _28=intervals, _2C=0 if one.weight_leader else one.comes.at,
                _30=0 if one.weight_leader else one.goes.at, _34=0 if one.time_leader else one.speed_blend.at, _38=part.object,
                _3C=at.get(one.time_leader, 0), _40=at.get(one.weight_leader, 0), _50=one.user, _54=len(part.intervals),
                _58=one.interval, _5C=word(one.seconds), _60=part.repeats_from, _64=word(one.speed), _68=part.playback,
                _6C=NEVER if part.group is None else part.group, _70=part.weight_group, _74=part.layer, _78=part.parts,
                _7C=part.id | one.overrides << 8 | 1 << 16 | part.heard << 24, _80=part.moves, _84=buffer, _88=1))
            for weight, blend in one.weights:
                here = node(PRODUCT, struct.pack("<2I", here, node(WEIGHT, struct.pack("<I2f", blend.at, weight, weight))))
            said.append(here)
        self.rng.shuffle(said)
        while len(said) > 1:
            first = self.rng.randrange(len(said) - 1)
            said[first:first + 2] = [node(PLUS, struct.pack("<2I", *said[first:first + 2]))]
        return program.put(struct.pack("<2I", said[0], program.put(struct.pack("<2I", buffer, 1))))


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
        for blend in self.blends:
            blend.at = program.put(blend.bytes())
        self.parts, seen = [], set()
        for _ in range(rng.choice((3, 5, 8))):
            part = Part(rng, self.clips, rng.choice((None, None, 0, 0, 1))).fits()
            if self.parts and rng.random() < 0.3:
                part = rng.choice(self.parts).nearly(rng, self.clips)
            # no two of one weight group are the same (rule 3)
            key = part.weight_group, part.key(self.clips, rank_of)
            if key not in seen:
                self.parts.append(part)
                seen.add(key)
        self.alone()

    def alone(self):
        """A player nothing plays for, and where things are to be written."""
        rng, program = self.rng, self.program
        program.write(LOG, log := program.put(b"", LOG_SIZE))
        program.write(LOG + 4, log + LOG_SIZE)
        program.write(LOG + 8, 0)
        self.log, self.trees = log, 0
        for at, word in ((0xE000, NUMBERS | 1), (0xE020, ROLES | 1), (0xE040, ROLES | 1), (0xE060, RANK | 1), (0xE100, 0),
                         (0xE104, PLAYER + rng.choice((0, BLOCK))), (0xE108, 0), (0xE10C, PLAYER + 0xE118),
                         (0xE110, 0xA00), (0xE114, 1 << 16), (0xEB18, 250)):
            program.write(PLAYER + at, word)
        self.places = program.put(Thing(0x20, _0=PLACES | 1, _8=program.put(b"".join(self.stood() for _ in range(3)))))
        self.two, self.said = {}, []

    def stood(self):
        turn = self.rng.choice(((1.0, 0.0), (0.0, 1.0), (0.6, 0.8)))
        place = (self.rng.uniform(-90, 90) for _ in range(3))
        return f32(turn[0], 0, -turn[1], 0, 0, 1, 0, 0, turn[1], 0, turn[0], 0, *place, 1)

    def listen(self):
        rng, program = self.rng, self.program
        for n, name in enumerate(rng.sample((b"\1", b"\2", b"\2", b"\3", b"\3", *lexemes.LISTS), rng.choice((1, 2, 4)))):
            heard = program.put(lexemes.listener(rng, self, n, 0)[:0x20])
            program.call(lexemes.SUBSCRIBE, program.put(name + b"\0"), heard, 0x100 + n, program.put(bytes(4)),
                         rng.choice((0, 0, *OBJECTS[:2])), esi=PLAYER)

    def mix(self):
        rng = self.rng
        if len(self.said) > 1 and rng.random() < 0.25:
            # what played before the last one, which is on its way out
            chosen = [one for one in self.said[-2] if rng.random() < 0.9] or self.said[-2]
        else:
            chosen = rng.sample(self.parts, rng.randint(1, min(len(self.parts), rng.choice((2, 4, 6)))))
        chosen = self.apart(chosen)
        self.said.append(chosen)
        mix = Mix(rng, chosen, self.clips, self.blends, rank_of, self.two)
        return self.now_plays(mix)

    def now_plays(self, mix):
        """Who had several weights, and whether it was in the last mix."""
        had = {one.part: (one.like, one.weights, True) for one in mix.lexemes if len(one.weights) > 1}
        self.two = {part: (*before[:2], False) for part, before in self.two.items()} | had
        for one in mix.lexemes:
            if one.part not in had:
                self.two.pop(one.part, None)
        return mix

    @staticmethod
    def apart(parts):
        """No two of a mix are the same (rule 1)."""
        return list({part.said: part for part in parts}.values())

    def give(self, expression):
        program = self.program
        program.call(CLEAN)
        if self.rng.random() < 0.15:
            # as a map's object is given one: all that nobody has moved yet stand at one matrix
            another = program.call(SET_AT, PLAYER, expression, self.now, ecx=program.put(self.stood()))
        else:
            another = program.call(SET, expression, self.now, self.places, eax=PLAYER)
        program.gives(another, "whether another tree plays", calls.BYTE)
        self.sum()

    def sum(self):
        sums = self.program.put(b"", SUM_SIZE)
        self.program.call(SUM, sums)
        self.program.keep("a tree", f"tree {self.trees}", sums, SUM_SIZE)
        self.trees += 1

    def play(self, ms):
        self.now += ms
        self.program.gives(self.program.call(ADVANCE, self.now, esi=PLAYER), "whether a listener asked to stop", calls.BYTE)

    def end(self):
        program = self.program
        program.dump("a player", "the player but for its blocks", TAIL_SIZE, esi=PLAYER + TAIL)
        program.keep("what is heard", "what listeners and drivers were told", self.log, LOG_SIZE)
        program.dump("what is heard", "the words past the room", 4, esi=LOG + 8)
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
        mix = mix if same else stage.mix()
        stage.give(mix.put(program))
        for _ in range(rng.choice((1, 1, 2))):
            stage.play(rng.choice((0, 1, 16, 33, 50, 50, 100, 170, 240, 400)))
    stage.sum()
    stage.end()
    return program


def comes_back(rng):
    """Lexemes of several weights that come at once, go, and are asked for again before they are gone."""
    program = Program("lexemes that come back")
    stage = Stage(rng, program)
    stage.listen()
    stands = rng.random() < 0.5
    if stands:
        # they are at their end by then, and stand there
        stage.parts = [copy.copy(part) for part in stage.parts]
        for part in stage.parts:
            part.playback = 1
            part.fits()
    of_group = {part.weight_group: part for part in stage.parts if part.weight_group != NEVER}     # one of each: rule 4
    chosen = [*of_group.values(), *(part for part in stage.parts if part.weight_group == NEVER)]
    chosen = stage.apart(rng.sample(chosen, rng.randint(1, len(chosen))))
    others = stage.apart(part for part in stage.parts if part not in chosen) or stage.parts[:1]
    mixed = lambda parts, comes: stage.now_plays(Mix(rng, parts, stage.clips, stage.blends, rank_of, stage.two, comes))
    stage.give(mixed(chosen, stage.blends[0]).put(program))
    for ms in (240, 240, 240, 240) if stands else (rng.choice((0, 33, 200)),):
        stage.play(ms)
    stage.give(mixed(others, None).put(program))
    stage.play(rng.choice((0, 16, 50, 100)))
    stage.give(mixed(chosen, stage.blends[1]).put(program))
    stage.play(rng.choice((0, 33, 100)))
    stage.sum()
    stage.end()
    return program


def new_leader(rng):
    """The leader of a weight group goes and another comes, while a lexeme that stays has several weights on their way."""
    program = Program("a group's new leader")
    stage = Stage(rng, program)
    stage.listen()
    group = [copy.copy(part) for part in stage.apart(copy.copy(part) for part in stage.parts)]
    for part in group:
        part.weight_group, part.group = 0, None
        part.repeats_from %= len(part.intervals)
    first, *rest = stage.apart(group)
    last = rest.pop() if len(rest) > 1 else None
    mixed = lambda parts, comes, leads, weighs=True: stage.now_plays(
        Mix(rng, parts, stage.clips, stage.blends, rank_of, stage.two, comes, leads, weighs))
    stage.give(mixed([first, *rest], stage.blends[0], first).put(program))
    stage.play(rng.choice((0, 33, 200)))
    stage.give(mixed([first, *rest], stage.blends[1], first, "changes").put(program))
    stage.play(rng.choice((0, 0, 16, 50)))
    stage.give(mixed([*rest, *([last] if last else [])] or [first], stage.blends[1], last).put(program))
    stage.play(rng.choice((0, 33, 100)))
    stage.sum()
    stage.end()
    return program


def marks(rng):
    """A lexeme goes on in step where another one was, and both have a mark a part of a millisecond ahead."""
    program = Program("a mark right there")
    stage = Stage(rng, program)
    stage.listen()
    frame = rng.choice((1, 2, 4, 5))
    clips = [clip for clip in stage.clips if clip.lists and clip.frames > frame]
    for clip in clips:
        (_, kind, at, kinds), *others = clip.listed
        # its first list has one there, and is called as another clip's or not
        name = rng.choice((b"step", b"step", b"shot"))
        # where one of its length is by the time of one of the first's
        there = single(frame * clip.frames / clips[0].frames)
        clip.relist([(name, kind, [there] * len(at), kinds), *others])
    parts = []
    for clip in clips[:1] * 2 + clips[1:]:
        part = Part(rng, [clip], 1)
        part.intervals, part.playback, part.object, part.id = [(clip, 0.0, clip.length)], 0, OBJECTS[0], len(parts)
        part.weight_group, part.heard = NEVER, 1
        parts.append(part)
    if not parts:
        return mixes(rng)
    rng.shuffle(parts)
    for n, part in enumerate(parts):
        among = [part] + ([parts[n - 1]] if n and rng.random() < 0.6 else [])
        rng.shuffle(among)
        mix = Mix(rng, among, stage.clips, stage.blends, rank_of, {})
        for one in mix.lexemes:
            one.speed, one.overrides, one.interval, one.seconds = 1.0, False, 0, 0.0
        stage.give(mix.put(program))
        if n == 0:
            stage.play(frame * 100 // 3)
    stage.play(16)
    stage.sum()
    stage.end()
    return program


def nested(rng):
    """Whoever hears first of what plays gives the player another mix right then: while a tree goes on, or while the
    lexemes that a target ends are told."""
    program = Program("a mix given by who listens")
    stage = Stage(rng, program)
    stage.give(stage.mix().put(program))
    stage.play(rng.choice((16, 33, 100)))
    given = []
    for _ in range(2):
        stage.two = {}          # which of them comes first is not known here
        given.append(stage.mix().put(program))
    heard = program.put(struct.pack("<8I", NESTED | 1, 0, given[1], stage.places, 0, 0, 0, 0))
    program.call(lexemes.SUBSCRIBE, program.put(rng.choice((b"\3\0", b"\1\0", b"\2\0"))), heard, 0x200, program.put(bytes(4)), 0,
                 esi=PLAYER)
    stage.listen()
    if rng.random() < 0.3:
        stage.play(rng.choice((100, 200, 240)))
    stage.give(given[0])
    stage.play(50)
    stage.sum()
    stage.end()
    return program


def expressions(rng):
    """The first mix of a player, whatever an expression can say."""
    program = Program("a first mix of any expression")
    stage = object.__new__(Stage)
    stage.rng, stage.program, stage.now = rng, program, rng.choice((5000, rng.getrandbits(31)))
    given = [rng.random() < 0.8 for _ in range(4)]
    speech = build.Speech(rng, program, numbered=given[0], drivers=(TIME_DRIVER, WEIGHT_DRIVER))
    stage.clips = speech.clips
    stage.alone()
    for there, at in zip(given, (0xE000, 0xE060, 0xE020, 0xE040)):
        if not there:
            program.write(PLAYER + at, 0)
    stage.give(program.put(struct.pack("<2I", speech.at, program.put(struct.pack("<2I", speech.buffer, 1)))))
    stage.end()
    return program


#: the turns no row can tell, by why
UNTOLD = {
    "the manager of the functor that holds a map's object's matrix: the functor says it is plain bytes (0x39268B), so "
    "nobody asks its manager to copy or end it (0x391930)":
        "392717 3927D4 3927D9 3927DE 3927E3 39280C ",
    "a tree that is written has its room, which is never at 0":
        "3A31ED 3A45BF 3A5201 ",
    "a lexeme whose several weights go or come all in one change, which the original reads wrongly (rule 3)":
        "39D145 39D177 39D371 39D3A3 39DCB2 39DEF1 39DF1C 3A395F 3A397F 3A39B1 3A3DB0 3A3DD1 3A3E07 3A4EDC 3A5169 3A518E "
        "3A51C0 ",
    "a line for the log, and how many weights it is of":
        "3A3ABD 3A3AD4 3A3B0E 3A3B21 3A3F10 3A3F27 3A3F5D 3A3F70 3A5433 3A544A 3A5484 3A5497 ",
    "how deep a sort may go, of the change of target":
        "39E156 3A55F6 3A5D7D 3A5F4A 3A617B ",
    "the first lexeme of a target: there always is one":
        "39C8BE 3A2927 ",
    "an address in the exe is not 0":
        "3A18A4 ",
    "who listens to one clip alone: all that call 0x391C40 ask for any":
        "3A18B5 ",
    "the tree a player had when it has none":
        "391219 ",
    "whether the tree that played is held until all is told: what is told has its own copy":
        "3914A1 ",
    "who leads two lexemes of one weight group: it is one and the same (rule 2)":
        "39C6BF 39C6CC 39C6DC 39C6E1 ",
    "whether a lexeme of both trees says where it starts: asked for only when the old one stands, and then it is the new one's":
        "3A2CF4 3A2D13 3A30E7 3A3106 ",
    "whether the first operand is a speed, asked a second time":
        "3A3860 ",
    "a clip with a mark at this moment has lists of marks":
        "3A58D4 3A58D8 ",
    "the last pin of a clip somebody waits to unload: nobody does":
        "3A5983 3A59CE ",
    "a node of the expression let go: there always is one, whoever has it as an operand has it still, and nobody asks how many do":
        "397E35 397E3B 397E4D 397E53 397F51 397F64 398035 39827C 3982BA 398342 398358 398812 398828 3989B4 398A50 "
        "398A94 398AB5 398C29 398C2F 398C48 398C4E 398CB3 398CB8 398CC9 398CCE 398CE1 398E6C 398EC8 398EE9 39900E "
        "3990D4 39919C 399212 399228 3992C5 3992DB 3995A3 39962E 3996BE 399FFF 39A020 39A150 39A178 3AF746 3AF808 "
        "3AF80E 3AF820 3AF826 3AF86F 3AF8B1 3AF8D6 3AF93B 3AF941 3AF951 3AF96A 3AF9D8 3AF9DE 3AFA04 3AFAC9 3AFBBA "
        "3AFBE1 3AFC2C 3AFCA8 3AFCBF 3AFCD6 3AFCE9 3AFD06 3AFD19 3B007B 3B00A2 3B00ED 3B0169 3B0180 3B01A0 3B01A5 "
        "3B01B8 3B01BD 3B01D5 3B01E8 3B026C 3B02F2 3B045A 3B0479 3B047F 3B05E5 3B060A ",
    "which of the pointers a condition has made are let go again":
        "39820C 398495 39851B 3985B2 398614 398628 398E63 3996B3 399963 399D54 399E00 3AF838 ",
    "a functor let go: all that ours have are plain bytes (calls_026g.LETS_GO, with an address taken in between)":
        "398051 39805D 398078 398084 39809E 3980AA ",
    "what it says when a functor is empty or a list is full: none is, there":
        "3988B9 398902 398908 39973C 399785 39978B 39A2F0 39A334 39A33B ",
    "how deep a sort may go":
        "398AEB 3992FB 399306 399916 399EDB 39A1A6 ",
    "the sort that takes over when one goes too deep: so few things never do":
        "39A42D 39A58D 39B47C 39B494 39B4A8 39B4C8 39B4FC 39B514 39B52C 39B54C 39B92E 39B95D 39B9CD 39B9FD 39BD82 "
        "39BD9A 39BDC5 39BDDC 39BDED 39BDEF 39BE52 39BE6B 39BE95 39BEB0 39BEC1 39BEC3 39C28D 39C2A1 39C2B9 39C2EC "
        "39C305 39C31D ",
    "where a sort of more than sixteen divides them: its last pass puts them in order whatever that was":
        "39AC1A 39AC2B 39AC3F 39AC58 39AC6E 39ACE8 39AD98 39ADA7 39ADBE 39ADD7 39ADF0 39AE7D ",
    "a sort of more than sixteen weights of one lexeme, which has one for each way to change":
        "39A9A6 39A9AD 39AA02 39AA3C 39AA43 39AA5C 39AA62 39AA79 39B0AA 39B0CA 39B0DD 39B10E 39B122 39B16C 39B1A0 "
        "39B1D4 39B208 39B20C 39B74F 39B767 39B7A1 39B7C5 39BB5C 39BB8F 39C0A0 39C0BA 39C0DB 39C116 39C127 39C129 "
        "39C3BC 39C3F2 39C40A ",
    "a subtraction, which nobody says (rule 1 of check_lexeme_build_026g.py)":
        "3AFDA3 3AFDB0 3AFDBC 3AFDD9 3AFDEF 3AFE03 3AFE14 3AFE1A 3AFE2A 3AFE3B 3AFE41 3AFE6A 3AFE73 3AFE83 3AFE8C "
        "3AFEB1 3AFED2 3AFEDF 3AFEF1 3AFF02 3AFF08 3AFF19 3AFF1F 3AFF31 3AFF36 3AFF49 3AFF4E 3AFF61 3AFF66 3AFF79 "
        "3AFF7E ",
    "joined weights in a tree: a sum of two that change in two ways stops it before (its rule 5)":
        "3B09A7 3B09E7 3B0A27 ",
    "it asks the first of a weight group who leads it, and drops the answer":
        "398B1F 398B26 398B47 ",
    "a weight of 1 that changes as its lexeme does: the ones are gone by then (0x3AF8F0)":
        "398E16 ",
    "a weight on the left of a product is only what is left of a lexeme that weighs nothing, never 1":
        "3AF988 ",
    "the right of a product, a weight, stays itself":
        "3B00D4 ",
    "room in the expression's buffer is never at 0":
        "3B0292 ",
    "a lexeme said twice (its rule 5)":
        "3B0228 3B0306 ",
    "what is read behind a sum or a product that weighs nothing (its rule 3)":
        "3B037C 3B0382 3B051D ",
}


class Given(cook.HoldsClips, Check):
    """Its clips are cooked by each exe for itself."""


CHECK = Given(
    kinds=((mixes, 0.61), (comes_back, 0.05), (new_leader, 0.04), (marks, 0.04), (nested, 0.06),
           (expressions, 0.2)),
    own={"a clip": (0x5C,)},
    ported=((0x391160, 0x3915EC), (SET, 0x3918CE), (0x3918D0, 0x3918E6), (SET_AT, 0x391956), (0x392650, 0x39269F), (0x392710, 0x39273E),
            (0x392740, 0x392776), (0x3927D0, 0x392819), (0x39C4A0, 0x39C4E6), (0x39C4F0, 0x39C5BE), (0x39C5C0, 0x39C5EF),
            (0x39C5F0, 0x39C786), (0x39C790, 0x39C864), (0x39C870, 0x39CBB0),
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
            (0x3B3F00, 0x3B3F92),
            # the converter's
            (0x397E30, 0x397E6F), (0x397EC0, 0x398024), (0x398030, 0x3980BC), (0x3980C0, 0x398FA3), (0x398FB0, 0x39940A),
            (0x399410, 0x39A255), (0x39A2E0, 0x39A35B), (0x39A410, 0x39A6CD), (0x39A6D0, 0x39A7FE), (0x39A990, 0x39AAAF),
            (0x39AC00, 0x39AF63), (0x39B060, 0x39B22D), (0x39B460, 0x39B56D), (0x39B730, 0x39B85B), (0x39B920, 0x39BA5F),
            (0x39BB50, 0x39BC2F), (0x39BD50, 0x39BEEF), (0x39C070, 0x39C15F), (0x39C270, 0x39C32F), (0x39C3A0, 0x39C41F),
            (0x3AF730, 0x3B061F), (0x3B08A0, 0x3B0AF2)),
    entry=SET,
    told=1.0,
    untold=frozenset(int(at, 16) for ats in UNTOLD.values() for at in ats.split()),
    endless=True,
    # a lexeme that came back to where it stands: what the original leaves in its record is what the memory had
    patched=((0x3A5EF5, bytes.fromhex("85d2740b8b4724"), b"\xE9" + struct.pack("<i", BEGUN - 0x3A5EFA) + b"\x66\x90"),),
    # the log's lines of a tree with two weights
    both=((0x111860, b"\x31\xC0\xC3"),),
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
        "    dd 0, nested", "    dd 0, numbers", "    dd 0, roles", "    jmp clean", "    jmp sum", "    jmp begun"))) + f"""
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
    call clean
    mov eax, {PLAYER}
    call {SET}
.given:
    xor eax, eax
    ret
numbers:                                ; (the functor, a clip of an interval, the one it holds besides): its number for a world
    mov eax, [esp + 8]
    mov eax, [eax]
    shr eax, 4
    ret
roles:                                  ; (the functor, a delegate): its number for a world, by its object
    mov eax, [esp + 8]
    mov eax, [eax]
    shr eax, 4
    ret
begun:                                  ; a record has begun, in edi's lexeme, by a record in edx or none
    test edx, edx
    jz .alone
    mov eax, [edi + 24h]
    jmp 3A5EFCh
.alone:
    cmp word [ebp - 1Ch], 0
    jne .set
    mov ecx, edi
    call 39F450h                        ; nothing is about to happen to it, so its movement is set anew here
.set:
    jmp 3A5F04h
clean:                                  ; the other block filled, if no tree plays on in it further out
    push edi
    mov edi, {PLAYER}
    cmp edi, [{PLAYER + 0xE104}]
    jne .fill
    add edi, {BLOCK}
.fill:
    cmp dword [edi], {LIVE:#x}
    je .filled
    mov ecx, {BLOCK // 4}
    xor eax, eax
    cmp dword [{PLAYER + 0xE100}], 0
    je .with                            ; a first tree goes into noughts
    mov eax, 0ABABABABh
.with:
    rep stosd
.filled:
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
    js .gone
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
.gone:                                  ; and the records of those that left, and their places in the queue
    mov ebx, [{PLAYER + 0xE100}]
    mov edi, edx
    mov ecx, [ebx + 14h]
    sub ecx, edi
    shr ecx, 2
    xor eax, eax
    rep stosd
    mov edi, [ebx + 20h]
    shl edi, 2
    add edi, [ebx + 14h]
    mov ecx, [ebx + 18h]
    sub ecx, edi
    shr ecx, 2
    rep stosd
    lea edx, [ebx - 8 + {BLOCK}]
    lea edi, [ebx - 8]
.word:                                  ; and whom one that left went before in time
    cmp dword [edi], {lexemes.LEXEME:#x}
    jne .next_word
    mov eax, [ebx + 4]
.live:
    test eax, eax
    jz .left
    cmp eax, edi
    je .next_word
    mov eax, [eax + 34h]
    jmp .live
.left:
    mov [edi + 38h], eax
.next_word:
    add edi, 4
    cmp edi, edx
    jb .word
.done:
    pop ebx
    pop edi
    ret
sum:                                    ; (out): which block the player's tree is in, and the sum of each piece of it
    push esi
    push edi
    push ebx
    call unread
    mov edi, [esp + 16]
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
    pop ebx
    pop edi
    pop esi
    ret 4
{laid.heap(calls.BEYOND, HEAP_SIZE)}""")

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 566, "in the built exe a player goes over from one mix to another as in the original", cases=12_000)
