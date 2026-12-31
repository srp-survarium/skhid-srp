#!/usr/bin/env python3
"""Patch 561. Compare the original and Rust animation players on the CPU.

    python check_lexemes_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

Construct trees with whole or cut intervals, marks, changing speeds and
weights, synchronization groups and external drivers. Compare initial
movement, both linked orders, the event queue, weights, positions and
listener calls at each requested millisecond, including repeated times.
Query every object's transform through the public pose entry. Also exercise
callback replies, forgetting an object, speeds that turn, and states the
original hangs in on the port alone. What a change of target ends, what is
told of it and how two lexemes compare are check_lexeme_target_026g.py's:
nothing else asks for them any more (0x3A1830, 0x39C5F0), and what is told of
a moment (0x3A0FE0) has no other caller left than the tick.

Some trees are looked at between their ticks (0x39EDE0), as the jump and a
player who takes something in hand do: a dumper is told the tree's time, each
clip that plays until it wants no more, and that they are over. Compared is
all it is told of each (the name and the path of its clip, every number, how
many have the clip and keep it in its place right then), and the tree after.
Two looks in five are by the game's own two dumpers, with what they find.
Who looks gives no resolver: its one caller (0x2D78D5) has a tree with its
clips, and the built exe stops at one that does not.

The trees are those the game's builder can make, with every number as wide
as it goes: marks and cuts on and off the frame grid, intervals that go past
their clip's end, speeds of up to three either way, weights that pass through
nought, changes of any length that began up to a quarter of a second ago,
one inside another four deep. The rules they keep, and why:

1. What a change goes to is a plain weight or speed. The builder clones it
   from the tree it mixes towards, which has no change yet
   (new_weight_transition in the v0.100b source). The original writes a
   speed's clock into it (0x3B13B0) and reads its weight (0x3B6ADD) without
   asking what it is.
2. A change is not over before the tree's time, so none takes no time: the
   tick that passes its end takes it out (0x3B0BE0, 0x3B1300), and the
   builder makes a plain weight for a blend of no length. Nor does one
   begin after the tree's time: the builder writes the one time it has
   into both (0x3A369D, 0x3A60E1), and a long gap moves both (0x3916BC).
3. Joined weights hold plain weights, unless they are what a change goes
   from: there the builder multiplies the weights a lexeme had. No lexeme of
   two recorded matches has joined weights at all (0 of 32,169).
4. A lexeme that others go in step with does not end before them. The builder
   makes such trees only where all of them are on their way out, each over its
   own weight group's blend (what it takes out whole, 0x3A3750, is a weight
   group). check_lexeme_target_026g.py has rows of those: nobody carries the
   others on (0x3A0240), and they stand until they are out.
5. Speeds below nought, and changes across it, are in one tree in five and in
   rows of one lexeme each. No game has them (0 of 9,878 recorded speeds), and
   a steady one it cannot have: the original looks for what comes next only
   ahead, whichever way a lexeme plays (0x3B4330 hands on the interval's
   length), and never comes back. It comes back where the speed turns.
6. No record holds a clip (+50h). Only a question for a pose fills that
   (0x3B1A1A), and each of the five that ask one empties it again before
   it answers (0x3B1AF7).

The original does not come back from about a fifth of these rows: it
looks for the next event for ever (0x3B17E0, 0x3B4800, 0x3B6C90). Those
rows are counted, not compared, and the built exe must come back from each.

The accumulated movement's rotation and scale have no reader. Compare
their initial values, then the translations and actual object matrices.
A removed node has no successor, and its record is nobody's: walk the two
live lists and the live records after each removal.
"""
import random
import struct

import native_run_026g as native
import patch_026g as patch

import calls_026g as calls
import check_clip_cook_026g as cook
import check_object_queries_026g as queries
import laid_world_026g as laid
from calls_026g import Check, Program
from check_bullet_flight_026g import Thing, f32

BUILD, TICK, SET, STANDS, SORT = 0x39EC60, 0x3A19F0, 0x39F690, 0x39F360, 0x3A1BA0
FORGET = 0x3A1BF0
TELL = 0x3A0FE0
ADVANCE, REMOVE, RESET = 0x3917D0, 0x3919E0, 0x391BE0
ASK, TIME, SHIFT, DESTROY = 0x392300, 0x392370, 0x3A6CB0, 0x39ED10
SUBSCRIBE, UNSUBSCRIBE = 0x391C40, 0x3921A0
STEADY_SPEED, CHANGING_SPEED, STEADY_WEIGHT, CHANGING_WEIGHT = 0xA23F2C, 0xA245AC, 0xA24114, 0xA2456C
PRODUCT, DIFFERENCE, SUM = 0xA2452C, 0xA24D9C, 0xA24D5C
AT_ONCE, EVEN, SOFT, LEXEME = 0xA17130, 0xA0B528, 0xA23DD8, 0xA23EEC
#: what stands at EXTRA: the listeners' manager, the log's end now, the two drivers, and who writes down what a tree says
MANAGER, LOG, TIME_DRIVER, WEIGHT_DRIVER, WALK = range(calls.EXTRA, calls.EXTRA + 0x50, 0x10)
RANK, CHANGE, SHIFT_LIVE = calls.EXTRA + 8, calls.EXTRA + 0x50, calls.EXTRA + 0x58
#: who looks at a tree: its methods, and the object, with room for what it writes down of one clip
LOOK, LOOKS, LOOKER = 0x39EDE0, calls.EXTRA + 0x60, 0x110
#: an object set to a place, asked of the player whose tree it is (and of one without a tree)
PLAYER_SET = 0x391960
#: the game's two that look: supporting_leg_selector and fwd_animation_interval_end_time_calculator
LEG_LOOKS, STEP_LOOKS = 0xA135BC, 0xA1D150
HEAP_SIZE, LOG_SIZE, WALKED = 0x40000, 0x3800, 0x500
NEVER, NO_SECONDS, NO_MARK = 0xFFFFFFFF, 0xFDFDCDCD, 0xFF
OBJECTS, MATRIX, STATE = (0x1111, 0x2222), 0x40, 0xB0
#: the most lists of marks a clip of the game has is five, and the most lexemes a recorded tree has is twenty
LISTS, MOST = (b"step", b"part of it", b"shot", b"hand", b"sound"), 20
SECONDS_A_FRAME = struct.unpack("<f", struct.pack("<f", 1 / 30))[0]


def single(x):
    return struct.unpack("<f", struct.pack("<f", x))[0]


def bits(x):
    return struct.unpack("<I", struct.pack("<f", x))[0]


class Clip:
    """A clip of one bone that moves, with its lists of marks. Each exe cooks its own of it."""

    def __init__(self, rng, program, *, frames=None, mark=None):
        plain = frames is not None
        self.frames = frames = frames if plain else rng.choice((3, 6, 10, 20, 31, 50, 75))
        first = rng.choice((0.0, 2.0))
        if plain:
            first = 2.0                                       # from nought a clip's length is its last knot less or more its first
        self.length = single(single(frames) * SECONDS_A_FRAME)
        lists = LISTS[:mark is not None] if plain else rng.sample(LISTS, rng.choice((0, 0, 1, 2, 3, 5)))
        self.lists = lists

        def curve(number):
            size = (3, 1, 0)[number // 3]
            knots = sorted(first + rng.uniform(0, frames) for _ in range(rng.choice((0, 0, 1, 2))))
            return [(at, number // 6 + rng.uniform(-size, size)) for at in (*(first,) * 4, *knots, *(first + frames,) * 2)]

        def marks():
            at = [mark] if plain else sorted(rng.choice((0.0, single(frames), rng.randrange(frames + 1), rng.uniform(0, frames)))
                                             for _ in range(rng.choice((1, 1, 2, 3))))
            return at, bytes(rng.randrange(4) for _ in at)

        curves = [curve(number) for number in range(cook.CHANNELS)]
        listed = [(name, rng.choice((0, 1, 2)), *marks()) for name in lists]
        # how many others hold its bytes where they are, and the allocator that is told when the last one lets go
        waits = 0 if plain or rng.random() < 0.7 else program.put(bytes(0x30))
        if waits:
            program.keep("a clip", "who waits for its bytes", waits, 0x30)
        self.kind = rng.choice((0, 0, 0, 1))
        self.at, self.pins = cook.hold(program, [b"object_movement"], curves, self.kind, listed, references=100,
                                       waits=waits, pins=0 if plain else rng.choice((0, 0, 1, 2)))
        self.program, self.held, self.curves, self.listed = program, len(program.clips) - 1, curves, listed

    def relist(self, listed):
        """Other lists of marks, as many and as long as it had: its file is made anew, for each exe to cook."""
        assert [len(at) for _, _, at, _ in listed] == [len(at) for _, _, at, _ in self.listed]
        resource, around, (_, room, called) = self.program.clips[self.held]
        self.program.clips[self.held] = resource, around, (cook.file(self.kind, self.curves, listed)[0], room, called)
        self.listed, self.lists = listed, [name for name, *_ in listed]


class Tree:
    """A tree of lexemes, just made: something comes to each of them at its start, or has them wait for later."""

    def __init__(self, rng, program, *, turns=None, count=None):
        self.rng, self.program = rng, program
        self.turns = rng.random() < 0.2 if turns is None else turns
        self.start = rng.choice((5000, rng.randrange(1000, 1 << 20)))
        self.clips = [Clip(rng, program) for _ in range(rng.choice((1, 2, 3)))]
        self.operands, self.nodes, records = [], [], []
        #: when the last change of target was: what it began is over all at once
        self.since = rng.choice((0, 0, 13, 100, 250))
        self.common = self.blend(self.since)
        #: some trees are of one thing. "fades": what that change began is all that happens; one lexeme comes, the others leave,
        #: and their clips stand still. "stays": all go in step, and each stays at its end, a millisecond apart where their
        #: lengths round so; who does leaves the one it goes in step with, and the order they go on in is made anew.
        self.only = None if self.turns else rng.choices((None, "fades", "stays"), (8, 1, 1))[0]
        self.count = count or rng.choice((3, 4, 5) if self.only == "stays" else (1, 1, 2, 2, 3, 3, 4, 5))
        at = program.put(b"\xCD" * 0x44) + 0x10
        self.at, self.records = at, program.put(bytes(STATE * self.count))
        leaders = {}
        for n in range(self.count):
            group = {"fades": None, "stays": 0}.get(self.only, rng.choice((None, None, 0, 1)))
            node, record = self.lexeme(n, group, leaders.get(group))
            if group is not None:
                leaders.setdefault(group, node)
            records.append(record)
        program.fill(self.records, b"".join(records))
        self.in_time = sorted(self.nodes, key=lambda node: (node["group"], not node["leads"], node["driver"] != 0, node["at"]))
        for order, link in ((self.nodes, 0x34), (self.in_time, 0x38)):
            for one, other in zip(order, order[1:]):
                program.fill(one["at"] + link, struct.pack("<I", other["at"]))
        self.whose = sorted({node["object"] for node in self.nodes}, reverse=rng.random() < 0.5)
        self.holders = program.put(b"".join(bytes(Thing(0x88, _0=self.stood(), _40=self.stood(), _80=one)) for one in self.whose))
        self.queue = program.put(struct.pack(f"<{self.count}I", *(self.records + STATE * n for n in range(self.count))))
        self.order = program.put(Thing(0x20, _0=RANK | 1 if rng.getrandbits(1) else 0))
        blends = [self.common, *(self.blend(0) for _ in range(rng.choice((1, 2))))]
        result = program.call(BUILD, self.nodes[0]["at"], self.in_time[0]["at"], program.put(struct.pack(f"<{len(blends)}I", *blends)),
                              self.queue, self.holders, len(self.whose), len(blends), self.start, eax=self.count, ecx=self.records, esi=at)
        program.gives(result, "the constructed tree")
        program.dump("the header", "tree before its first reference", 0x34, esi=at)
        program.dump("all records", "initial root transforms", self.count * STATE, esi=self.records)
        program.write(at, 1)
        program.write(at + 0x1C, self.order)
        program.call(SORT, self.order, esi=self.queue, eax=self.queue + 4 * self.count)
        program.dump("the queue", "initial order", 4 * self.count, esi=self.queue)

    def stood(self):
        turn = self.rng.choice(((1.0, 0.0), (0.0, 1.0), (0.6, 0.8)))
        place = (self.rng.uniform(-90, 90) for _ in range(3))
        return f32(turn[0], 0, -turn[1], 0, 0, 1, 0, 0, turn[1], 0, turn[0], 0, *place, 1)

    def operand(self, made):
        self.operands.append(at := self.program.put(made, 0x14))
        return at

    def blend(self, since):
        """How a change that began `since` ms before the tree's time goes: it is not over yet (rule 2)."""
        seconds = 0.0
        while int(single(seconds) * 1000) <= since:
            seconds = self.rng.choice((0.05, 0.1, 0.2, 0.333, 1.0, self.rng.uniform(0, 0.5)))
        return self.program.put(self.rng.choice((
            struct.pack("<I2f", EVEN, seconds, 0), struct.pack("<I2f", EVEN, seconds, 0),
            struct.pack("<I2f", SOFT, seconds, self.rng.choice((0.001, 0.01, 0.1))))))

    def change(self, kind, one, other):
        if self.only == "fades" or self.rng.random() < 0.5:
            since, blend = self.since, self.common
        else:
            blend = self.blend(since := self.rng.choice((0, 0, 0, 13, 100, 250, self.rng.randrange(250))))
        return self.operand(struct.pack("<5I", kind, one, other, blend, self.start - since))

    def speed(self, seconds):
        """A steady speed or a change; in a tree that `turns` most change across nought (rule 5)."""
        rng = self.rng
        if self.turns:
            values = [rng.choice((1.0, -1.0, 0.0, 2.0, 0.5, -0.5, rng.uniform(-3, 3), rng.uniform(-0.1, 0.1)))
                      for _ in range(rng.choice((1, 2, 2, 2, 2, 3, 3, 4)))]
            if rng.random() < 0.8:
                values[-1] = abs(values[-1])
        else:
            values = [rng.choice((1.0, 1.0, 0.0, 2.0, 0.5, 0.5, rng.uniform(0, 3))) for _ in range(rng.choice((1, 1, 2, 2, 3)))]
        if len(values) > 1 and not any(values):
            values[0] = 1.0                                   # from nothing to nothing never ends
        steady = [self.operand(struct.pack("<2I2fI", STEADY_SPEED, 0, value, seconds, self.start)) for value in values]
        made = steady[0]
        for other in steady[1:]:
            made = self.change(CHANGING_SPEED, made, other)
        return made

    def weight(self, lasts, joins=True):
        """A weight, and whether it changes; one that `lasts` never comes to nothing."""
        rng = self.rng
        def steady(value):
            return self.operand(struct.pack("<2If", STEADY_WEIGHT, 0, value))

        def positive():
            return rng.choice((1.0, 1.0, 0.5, rng.uniform(0.01, 1)))

        def on_the_way():
            return rng.choice((0.0, positive()))

        def product(of):
            return self.operand(struct.pack(f"<2I{len(of)}I", PRODUCT, len(of), *of))

        if lasts and joins and self.only != "fades" and rng.random() < 0.2:
            parts = [steady(positive()) for _ in range(rng.choice((2, 3)))]
            words = struct.pack(f"<2I{len(parts)}I", rng.choice((PRODUCT, DIFFERENCE, SUM)), len(parts), *parts)
            return self.operand(words), False
        depth = rng.choice((0, 0, 1, 1, 2, 3)) if lasts and self.only != "fades" else 1
        made = steady(on_the_way() if depth else positive())
        for level in range(depth):
            # what a change goes from may be the weights the lexeme had, multiplied (rule 3)
            if rng.random() < 0.3:
                parts = [made, *(steady(positive()) for _ in range(rng.choice((1, 2))))]
                made = product(rng.sample(parts, len(parts)))
            last = level == depth - 1
            made = self.change(CHANGING_WEIGHT, made, steady((positive() if last else on_the_way()) if lasts else 0.0))
        return made, depth > 0

    def lexeme(self, n, group, leader):
        rng, program = self.rng, self.program
        driven = group is None and rng.random() < 0.15
        clips, intervals = [], []
        for _ in range(leader["count"] if leader else rng.choice((1, 1, 1, 2, 3))):
            clips.append(clip := rng.choice(self.clips))
            cut = rng.choice((single(rng.randint(1, clip.frames - 1) * SECONDS_A_FRAME),
                              single(clip.length * rng.choice((0.25, 0.5, rng.random())))))
            intervals.append(rng.choice(((0.0, clip.length), (0.0, clip.length), (0.0, cut), (cut, clip.length),
                                         (cut, single(clip.length - cut)), (cut, single(clip.length * 0.6)))))
        other = [rng.choice((0, 0, self.clips[0].at)) for _ in clips]
        at_intervals = program.put(b"".join(struct.pack("<3I2f", clip.at, held, rng.randrange(99), *interval)
                                            for clip, held, interval in zip(clips, other, intervals)))
        playing = leader["interval"] if leader else rng.randrange(len(intervals))
        length = intervals[playing][1]
        if leader:
            seconds = single(single(length / leader["length"]) * leader["seconds"])
        else:
            seconds = rng.choice((0.0, 0.0, 0.0, length, single(length * rng.random())))
        operands, changes = [], False
        if self.only == "fades":
            operands.append(self.operand(struct.pack("<2I2fI", STEADY_SPEED, 0, 0.0, seconds, self.start)))
        elif not leader and rng.random() < 0.7:
            operands.append(self.speed(seconds))
        leaves = n > 0 and group is None and (self.only == "fades" or rng.random() < 0.3)
        count = 1 if leaves or self.only == "fades" else rng.choice((0, 1, 1, 2, 3))
        for _ in range(count):
            weight, one_changes = self.weight(lasts=not leaves, joins=count == 1)
            operands.append(weight)
            changes |= one_changes
        whose = rng.choice((OBJECTS[0],) * 4 + (OBJECTS[1],))
        a_driver = program.put(f32(rng.random(), rng.uniform(0.1, 1), rng.uniform(0.1, 1)))
        weighed = rng.random() < 0.15
        # one that others go in step with does not end before them (rule 4)
        playback = leader["playback"] if leader else 1 if self.only == "stays" else rng.choice((0, 0, 1, 2) if group is None else (0, 1))
        node = dict(intervals=at_intervals, count=len(intervals), interval=playing, length=length, seconds=seconds, playback=playback, object=whose,
                    group=NEVER if group is None else group, leads=not leader, driver=leader["at"] if leader else 0,
                    operands=len(operands))
        node["at"] = at = program.put(Thing(
            0x68, _0=LEXEME, _4=len(operands), _8=a_driver * driven, _C=TIME_DRIVER * driven, _10=a_driver * weighed,
            _14=WEIGHT_DRIVER * weighed, _18=at_intervals, _1C=node["driver"], _24=self.records + STATE * n, _30=whose,
            _40=node["group"], _44=rng.randrange(3), _48=len(intervals), _4C=rng.randrange(len(intervals)), _50=playback,
            _54=rng.randrange(3), _58=rng.randrange(4), _5C=rng.randrange(2) | 0xFFFF0000,
            _60=0xFF * leaves | rng.choice((1, 1, 1, 0)) << 24, _64=rng.choice((0, 0xFF, 0xFF)) | 0xFF00 * (not leader))
            + struct.pack(f"<{len(operands)}I", *operands))
        self.nodes.append(node)
        waits = self.start
        what = 0x81 if changes else 1
        record = Thing(STATE, _0=f32(0, 0, 0, 1), _28=f32(0, 0, 0, 1), _5C=playing, _60=playing, _64=seconds, _68=1.0,
                       _6C=single(intervals[playing][0] + seconds), _74=int(changes and n % 2 == 0),
                       _78=playing, _7C=seconds, _80=waits, _84=1 | NO_MARK << 24, _88=at,
                       _8C=at if changes else 0, _90=waits if changes else NEVER, _94=0x80 if changes else 0,
                       _98=playing, _9C=seconds, _A0=waits, _A4=what | NO_MARK << 24, _A8=at, _AC=3 if changes else 1)
        return node, bytes(record)


def heard_in(program):
    """Room for what listeners and drivers are told."""
    log = program.put(b"", LOG_SIZE)
    program.write(LOG, log)
    program.write(LOG + 4, log + LOG_SIZE)
    program.write(LOG + 8, 0)
    return log


def heard(program, log, what):
    """What was told, and how many words more than there was room for: a long tick tells a driver every 10 ms."""
    program.keep("what is heard", what, log, LOG_SIZE)
    program.dump("what is heard", f"{what}: the words past the room", 4, esi=LOG + 8)


def listener(rng, tree, own, following):
    """Who hears: only of a clip, of an object or of a mark, or of all; by bits of two words, one for each time they hear,
    whether they leave then and what else they say."""
    leaves = rng.getrandbits(32) & rng.getrandbits(32) & rng.getrandbits(32)
    return struct.pack("<8I", MANAGER | 1, 0, own, leaves, rng.getrandbits(32), 0, 0, 0) + struct.pack(
        "<3I4x2B2x", rng.choice((0, 0, tree.clips[0].at)), rng.choice((0, 0, OBJECTS[0])), following,
        rng.choice((NO_MARK, NO_MARK, 0, 1)), 1)


def look(rng, program, tree):
    """Somebody looks at the clips that play: for all of them or the first one or two, at the tree's time or a little later."""
    who = rng.choice(("all", "all", "all", "leg", "step"))
    if who == "leg":
        # the game's own: which leg a player stands on (0x2FBA00), 1 when no clip says
        looker = program.put(Thing(0x10, _0=LEG_LOOKS, _8=1))
        program.keep("who looks", "which leg", looker, 0x10)
    elif who == "step":
        # and how much of a sprint's step is left (0x344640): of the clips of one object that are among its fifteen
        clips = ([rng.choice(tree.clips).at for _ in range(rng.randrange(1, 4))] + [0] * 15)[:15]
        rng.shuffle(clips)
        looker = program.put(Thing(0x50, _0=STEP_LOOKS, _8=struct.pack("<15I", *clips), _44=rng.choice(tree.whose), _4C=1.0))
        program.keep("who looks", "what is left of a step", looker, 0x50)
    else:
        wants = rng.choice((0x7FFFFFFF, 0x7FFFFFFF, 0x7FFFFFFF, 1, 2))
        later = rng.choice((0, 0, 0, 1, 17, 250))
        looker = program.put(Thing(LOOKER, _0=LOOKS, _8=wants, _C=later))
    program.call(LOOK, looker, program.put(bytes(0x20)), eax=tree.at)


def named(rng, program, clip):
    """A clip's resource gets what the game's has for its path: that it is a managed one (+8), and its name in the registry
    (+B0h), of any length up to what a path's room takes (0xF72F2); a few have none."""
    length = rng.choice((0, 5, 23, 40, 62, 63, 255, 256, 259))
    name = bytes(rng.choice(b"abcdefghijklmnopqrstuvwxyz_/0123456789") for _ in range(length)) + b"\0"
    entry = program.put(Thing(0xC, _8=program.put(name))) if rng.random() < 0.9 else 0
    program.write(clip.at + 8, 4)
    program.write(clip.at + 0xB0, entry)


def goes_on(rng, what="a tree goes on", steps=(0, 0, 1, 10, 16, 16, 17, 33, 33, 33, 100, 250, 700), looks=0, **made):
    program = Program(what)
    tree = Tree(rng, program, **made)
    if looks:
        for clip in tree.clips:
            named(rng, program, clip)
    log = heard_in(program)
    channels, listeners = 0, 0
    for name in rng.sample((b"\1", b"\2", b"\3", *LISTS), rng.choice((2, 4, 6))):
        first = 0
        for _ in range(rng.choice((1, 1, 2))):
            first = program.put(listener(rng, tree, listeners, first))
            program.keep("who listens", "a listener", first, 0x34)
            listeners += 1
        channels = program.put(struct.pack("<3I", program.put(name + b"\0"), channels, first))
    head = program.put(struct.pack("<I", channels))
    actual = program.put(struct.pack("<I", 1))
    time = tree.start
    for _ in range(rng.choice((3, 5, 8))):
        time += rng.choice(steps)
        program.gives(program.call(TICK, tree.at, time, head, actual), "whether a listener asked to stop", calls.BYTE)
        said = program.put(b"", WALKED)
        program.call(WALK, tree.at, said)
        program.keep("what a tree says", f"the tree at {time - tree.start} ms", said, WALKED)
        if looks and rng.random() < 0.5:
            look(rng, program, tree)
            looks -= 1
        for one in (tree.nodes[0]["object"],):
            if rng.random() < 0.15:
                by = rng.choice(("tree", "tree", "player", "player", "nobody"))
                if by == "tree":
                    program.call(SET, one, program.put(tree.stood()), eax=tree.at)
                else:
                    # the player holds its tree while it asks: the tree is the player's own from here on
                    program.write(tree.at, 1)
                    player = program.put(struct.pack("<I", tree.at if by == "player" else 0)) - 0xE100
                    program.call(PLAYER_SET, one, eax=player, edx=program.put(tree.stood()))
    # No time driver can retain a link to a removed node on a later tick.
    # An absent id, either interleaved object, then the whole tree.
    if rng.random() < 0.6:
        for obj in (0x3333, *tree.whose):
            program.call(FORGET, tree.at, program.put(struct.pack("<I", obj)))
            said = program.put(b"", WALKED)
            program.call(WALK, tree.at, said)
            program.keep("forget", f"after removing {obj:#x}", said, WALKED)
        program.gives(program.call(TICK, tree.at, time + 1, head, actual), "tick after last removal", calls.BYTE)
        program.keep("empty", "the empty tree", tree.at, 0x34)
    if looks:
        look(rng, program, tree)
    heard(program, log, "what listeners and drivers were told")
    program.keep("who listens", "whether who listens is still the same", actual, 4)
    for node in tree.nodes:
        program.keep("a lexeme", "a lexeme", node["at"], 0x68 + 4 * node["operands"])
    for operand in tree.operands:
        program.keep("an operand", "a speed or a weight", operand, 0x14)
    for clip in tree.clips:
        program.keep("a clip", "a clip's resource", clip.at, 0xE0)
        program.keep("a clip", "a clip's pins", clip.pins, 0x34)
    return program


def looked(rng):
    """A tree that goes on and is looked at, up to three times."""
    return goes_on(rng, "a tree is looked at", looks=3)


def turning(rng):
    """One lexeme whose speed goes across nought, asked at short steps."""
    return goes_on(rng, "a speed that turns", (0, 1, 3, 5, 8, 10, 16, 33, 100), turns=True, count=1)


#: speeds of one lexeme that no random row comes by: (from, to, seconds), the first of them itself a change
CHANGES = {
    # still going backwards where a pending turn was put a little behind it, with a mark between the two
    "overtaken": (-1.0, 1.0, 0.1),
    # the same from further off: it is at the mark in its third step, slower than it began
    "outrun": (-1.0, 1.0, 0.1),
    # nought now, backwards, and nought again at the very end of a step, before it goes on forwards
    "touches": ((0.0, -1.0, single(2 * single(10 * single(0.001)))), 0.5, single(2 * single(10 * single(0.001)))),
    # nought now, and backwards or forwards before it turns
    "dips": ((0.0, -1.0, 0.02), 1.0, 0.2),
    "peaks": ((0.0, 1.0, 0.02), -1.0, 0.2)}


def edge(rng, mode=None):
    """Pending boundary events after a seek or a direction change. The cases
    the original hangs in are called only in the port (Playback.exes)."""
    mode = mode or rng.choice(("turn", "back", "hold", "wrap", "zero", "late", "origin", "over", "replace", "led", *CHANGES))
    p = Program(f"one boundary ({mode})")
    now = 0 if mode == "origin" else 5000
    behind = mode in ("overtaken", "outrun")
    clip = Clip(rng, p, frames=31, mark=15.0 if behind else None)
    cut, length, seconds = 0., clip.length, 0.
    speed, since = 1., now
    what = {"pivot": 1, "stale": 1, "release": 1, "turn": 0x40, "back": 0x10, "hold": 0x10, "wrap": 0x04, "zero": 0x01,
            "late": 0x01, "origin": 0x0C, "over": 0x08, "replace": 0x08, "reverse": 0x01, "instant": 0x81, "led": 0x01}.get(mode, 0x40)
    if mode == "reverse":
        cut = single(0.86310428)
        seconds = length = single(clip.length - cut)
        speed = -1.
    elif mode == "release":
        speed, seconds = -1., 0.008
    elif mode == "pivot":
        seconds = 0.5
    elif mode == "wrap":
        cut = seconds = single(clip.length * 0.75)
    elif mode == "over":
        # Past its clip's end, and on from its start. The original finds that end again and again, unless the sum that says where
        # it is comes out a little behind it (0x3B44CA): one cut in sixty of a clip this long.
        clip = Clip(rng, p, frames=10)
        while single(cut + single(clip.length - cut)) <= clip.length:
            cut = single(clip.length * rng.random() / 4)
        seconds, length = single(clip.length - cut), clip.length
    elif mode == "zero":
        speed = 0.
    elif mode == "late":
        since += 13
        speed, seconds = 1.5, 0.2
    elif mode == "led":                                       # it starts backwards at its clip's end, and something else moves it
        speed, seconds = -1., length
    elif mode in CHANGES:
        seconds = 0.518 if mode == "outrun" else 0.503
    foreseen = 0.498 if behind else seconds
    playback = 2 if mode == "release" else int(mode in ("hold", "reverse"))
    changing = mode == "instant"
    if changing:
        zero = p.put(struct.pack("<2If", STEADY_WEIGHT, 0, 0.))
        fade = p.put(struct.pack("<3I", AT_ONCE, 0, 0))
        op = p.put(struct.pack("<5I", CHANGING_WEIGHT, zero, zero, fade, now))
    elif mode == "pivot":
        # At 5 ms the sampled speed is still positive. At the end of
        # that 10 ms step it is already negative.
        slow = p.put(struct.pack("<2I2fI", STEADY_SPEED, 0, 1., seconds, since))
        fast = p.put(struct.pack("<2I2fI", STEADY_SPEED, 0, -0.5, seconds, since))
        fade = p.put(struct.pack("<I2f", EVEN, 0.010, 0))
        op = p.put(struct.pack("<5I", CHANGING_SPEED, slow, fast, fade, now))
    else:
        def made(speed):
            if isinstance(speed, float):
                return p.put(struct.pack("<2I2fI", STEADY_SPEED, 0, speed, seconds, since))
            one, other, takes = speed
            return p.put(struct.pack("<5I", CHANGING_SPEED, made(one), made(other), p.put(struct.pack("<I2f", EVEN, takes, 0)), now))
        op = made(CHANGES.get(mode, speed))
    record = p.put(bytes(STATE))
    interval = p.put(struct.pack("<3I2f", clip.at, 0, 5, cut, length))
    driver = p.put(f32(0.3, 0.5)) if mode == "led" else 0
    if driver:
        heard_in(p)
    node = p.put(Thing(0x6C, _0=LEXEME, _4=1, _8=driver, _C=TIME_DRIVER if driver else 0, _18=interval, _24=record, _30=OBJECTS[0],
                       _40=NEVER, _44=NEVER, _48=1, _50=playback, _60=1 << 24, _64=0xFF, _68=op))
    p.fill(record, Thing(STATE, _0=f32(0, 0, 0, 1), _28=f32(0, 0, 0, 1), _64=seconds, _68=1.,
                         _6C=single(seconds + cut), _74=int(changing),
                         _7C=foreseen, _80=now, _84=(what & 0x7F) | NO_MARK << 24, _88=node,
                         _8C=node if changing else 0, _90=now if changing else NEVER, _94=what & 0x80,
                         _9C=foreseen, _A0=now, _A4=what | NO_MARK << 24, _A8=node, _AC=3 if changing else 1))
    queue = p.put(struct.pack("<I", record))
    holder = p.put(Thing(0xC8, _0=f32(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1), _80=OBJECTS[0]))
    tree = p.put(bytes(16) + Thing(0x34, _0=1, _4=node, _8=node, _10=record, _14=queue, _18=holder, _1C=p.put(bytes(32)),
                       _20=1, _24=1, _2C=now)) + 16
    if mode == "replace":
        state = p.put(bytes(0xB20))
        owner = state - 0xE100
        other = p.put(Thing(0x34, _0=1, _2C=now))
        p.fill(state, Thing(0xB20, _0=tree, _C=state + 0x18, _10=0xA00, _14=1 << 16, _A18=250))
        fn = p.put(Thing(0x20, _0=CHANGE | 1, _8=owner, _C=other, _10=rng.randrange(2)))
        p.call(SUBSCRIBE, p.put(b"\1\0"), fn, 0x345, p.put(bytes(4)), 0, esi=owner)
        p.gives(p.call(ADVANCE, now, esi=owner), "interrupt after a nested tree switch", calls.BYTE)
        p.gives(p.call(TIME, ecx=owner), "nested player time")
        p.keep("player", "original allocation after tree switch", tree - 8, 0x3C)
        p.keep("player", "replacement", other, 0x34)
        p.keep("player", "owner after nested dispatch", state, 0xB20)
        p.keep("a clip", "references after nested dispatch", clip.at, 0xE0)
        return p
    if mode == "stale":
        guard = holder + 0x88
        p.call(SET, OBJECTS[1], p.put(b"\x34" * 64), eax=tree)
        p.keep("guard", "after the holder array", guard, 64)
    head, actual = p.put(bytes(4)), p.put(struct.pack("<I", 1))
    for delta in (0, 8, 17):
        p.gives(p.call(TICK, tree, now + delta, head, actual), "tick at a boundary", calls.BYTE)
        out = p.put(b"", WALKED)
        p.call(WALK, tree, out)
        p.keep("boundary", "record after a boundary", out, WALKED)
    p.keep("a clip", "references at a boundary", clip.at, 0xE0)
    p.keep("a clip", "pin at a boundary", clip.pins, 0x34)
    p.keep("an operand", "speed after a turn", op, 0x14)
    return p


class Playback(cook.HoldsClips, Check):
    def exes(self, original, built):
        original, built = super().exes(original, built)
        if built[patch.file_offset(TICK)] != 0xE9:
            return original, built
        # The original loops at a single millisecond in each of these.
        # Never execute them on it. Require progress on the port itself.
        programs = [edge(random.Random(561), mode) for mode in ("reverse", "instant", "pivot", "stale", "release")]
        empty = Program("tick before spawn")
        state = empty.put(Thing(0xB20, _14=1 << 16))
        stop = empty.call(ADVANCE, 5, esi=state - 0xE100)
        programs.append(empty)
        code = calls.assembled(calls.code(self.setup, self.extra))
        mem = code.ljust(calls.BEYOND + self.room - calls.DATA, b"\0")
        job = native.Job(calls.DATA, (), calls.DATA, mem, calls.FRAME, [p.frame() for p in programs])
        for p, (frame, left) in zip(programs, native.Runner(seconds=2).run(built, self.given(built, programs, job)), strict=True):
            assert native.keeps(left, 0), p.what
            if p is empty:
                assert frame[stop - calls.FRAME] == 0
                assert frame[state - calls.FRAME:state - calls.FRAME + 0xB20] == p.things
                continue
            tick = next(op for op in p.ops if struct.unpack_from("<I", op, 4)[0] == TICK)
            tree, start = struct.unpack_from("<II", tick, 36)
            at = tree - calls.FRAME
            assert struct.unpack_from("<I", frame, at + 0x2C)[0] == start + 17, p.what
            if p.what.endswith("(stale)"):
                guard = next(at for at, _, of, _ in p.compared if of == "guard")
                assert frame[guard:guard + 64] == bytes(64)
            if p.what.endswith("(release)"):
                assert struct.unpack_from("<I", frame, at + 0x20)[0] == 0
            if p.what.endswith(("(reverse)", "(pivot)")):
                record = struct.unpack_from("<I", frame, at + 0x10)[0] - calls.FRAME
                seconds = struct.unpack_from("<f", frame, record + 0x64)[0]
                due = struct.unpack_from("<I", frame, record + 0xA0)[0]
                assert due > start + 17 and due != NEVER, p.what
                if p.what.endswith("(reverse)"):
                    assert abs(seconds - (single(single(31 * SECONDS_A_FRAME) - single(0.86310428)) - .017)) < 1e-6
                else:
                    assert 0.48 < seconds < 0.50
        return original, built


def player(rng):
    """The owner of a tree, across a pause, subscription changes and reset."""
    p = Program("the animation player")
    log = heard_in(p)
    # Copy only the live tail. The fields below are relative to +E100h.
    state = p.put(bytes(0xB20))
    owner = state - 0xE100
    p.fill(state, Thing(0xB20, _C=state + 0x18, _10=0xA00, _14=1 << 16, _A18=250))
    p.gives(p.call(ASK, ecx=owner), "event before spawn")
    p.gives(p.call(TIME, ecx=owner), "time before spawn")
    p.call(REMOVE, eax=owner, edx=OBJECTS[0])
    tree = Tree(rng, p)
    p.write(state, tree.at)
    p.write(tree.at - 8, 0x1234)
    for name in (b"\1", b"\2", b"\3", b"step"):
        fn = p.put(listener(rng, tree, rng.randrange(3), 0)[:0x20])
        p.call(SUBSCRIBE, p.put(name + b"\0"), fn, 0x0123, p.put(bytes(4)), 0, esi=owner)
    p.dump("player", "subscriptions before dispatch", 0xB20, esi=state)
    # In a nested dispatch even a long gap must run, and the callback
    # list has to stay where it is. Observe that before returning.
    nested = rng.randrange(4) == 0
    if nested:
        p.write(state + 0x14, 1)
    time = tree.start
    for i, dt in enumerate((0, rng.choice((8, 17, 33)), rng.choice((249, 250, 251, 500)), 17)):
        p.gives(p.call(ASK, ecx=owner), "next event")
        time += dt
        p.gives(p.call(ADVANCE, time, esi=owner), "stop the player", calls.BYTE)
        p.gives(p.call(TIME, ecx=owner), "current time")
        out = p.put(b"", WALKED)
        p.call(WALK, tree.at, out)
        p.keep("player", f"live records after advance {i}", out, WALKED)
        p.dump("player", "current channels and nesting", 0xB20, esi=state)
        if i == 2 and nested:
            p.write(state + 0x14, 0)
    # the interval's second resource, which only the end of its lexeme lets go
    p.write(tree.nodes[0]["intervals"] + 4, tree.clips[0].at)
    if rng.getrandbits(1):
        for obj in tree.whose:
            p.call(REMOVE, eax=owner, edx=obj)
            p.gives(p.call(ASK, ecx=owner), "next after forget")
            p.dump("player", "tree after forget", 0x34, esi=tree.at)
    else:
        # the first lexeme that is still there: one that left has no record of its own any more
        p.call(SHIFT_LIVE, tree.at, rng.choice((0, 101, 0xFFFFFF00)))
        out = p.put(b"", WALKED)
        p.call(WALK, tree.at, out)
        p.keep("player", "live records after rebase", out, WALKED)
    if rng.getrandbits(1):
        p.write(tree.at, 2)
        p.call(RESET, eax=owner)
        p.dump("header", "tree with one more reference", 0x3C, esi=tree.at - 8)
        p.write(tree.at, 0)
        p.call(DESTROY, tree.at)
    else:
        p.call(RESET, eax=owner)
    p.gives(p.call(TIME, ecx=owner), "time after reset")
    p.keep("player", "header and subscriptions after reset", state, 0xB20)
    p.keep("header", "tree after teardown", tree.at - 8, 0x3C)
    heard(p, log, "listeners during playback")
    for operand in tree.operands:
        p.keep("an operand", "speed and weight clocks", operand, 0x14)
    for clip in tree.clips:
        p.keep("a clip", "references after teardown", clip.at, 0xE0)
        p.keep("a clip", "pins after teardown", clip.pins, 0x34)
    return p


def queue(rng):
    """The queue of a tree of up to twenty lexemes put in order. Some come to something at the same time, and some are alike in all
    but what drives their weight, which tells lexemes apart for a change of target (0x39E520) and not for the queue (0x3B18B5)."""
    p = Program("order a queue")
    count = rng.choice((1, 2, 5, 12, 16, 17, 18, 19, 19, MOST, MOST))
    alike = [dict(_0=LEXEME, _18=p.put(struct.pack("<3I2f", 0, 0, rng.randrange(3), 0.0, 1.0)), _30=rng.choice(OBJECTS),
                  _40=rng.choice((NEVER, NEVER, 0, 1)), _44=rng.choice((NEVER, 0)), _48=1) for _ in range(rng.choice((1, 2, 5)))]
    times = [5000 + rng.randrange(rng.choice((3, 1000))) for _ in range(count)]
    if count > 18 and rng.getrandbits(1):
        # the latest at the start and in the middle, so that the sort's first cut leaves more than sixteen before it
        times.sort(reverse=True)
        times[1:count // 2 + 1] = rng.sample(times[2:count // 2 + 1], count // 2 - 1) + [times[1]]
        times.insert(16, times.pop())
    first = p.put(bytes(STATE * count))
    for n, time in enumerate(times):
        time = rng.choice((time,) * 9 + (NEVER,))
        what = 0 if time == NEVER else rng.choice((0x01, 0x04, 0x20, 0x80, 0x81, 0x102))
        node = p.put(Thing(0x68, _24=first + STATE * n, **rng.choice(alike)))
        p.fill(first + STATE * n, Thing(STATE, _A0=time, _A4=what, _A8=node))
    slots = p.put(bytes(16) + struct.pack(f"<{count}I", *(first + STATE * n for n in range(count)))) + 16
    p.call(SORT, p.put(Thing(0x20, _0=rng.choice((0, RANK | 1)))), esi=slots, eax=slots + 4 * count)
    p.keep("the queue", "its order", slots, 4 * count)
    return p


CHECK = Playback(
    kinds=((goes_on, 0.5), (looked, 0.1), (turning, 0.1), (player, 0.18), (edge, 0.08), (queue, 0.04)),
    # Destroyed operands have their base-class vtable. During removal
    # the stock player unlinks in mix order, Rust in one time-order pass.
    # A pointer left at +38h in a dead node is no longer a list link.
    # A clip is as large as its own exe cooked it.
    own={"an operand": (0,), "a lexeme": (0x38,), "a clip": (0x5C,)},
    ported=((0x3915F0, 0x3916E7), (ADVANCE, 0x391860), (REMOVE, 0x391A1F), (RESET, 0x391C3B), (ASK, 0x392361),
            (TIME, 0x3923BE), (0x3923C0, 0x392412), (DESTROY, 0x39EDDB), (0x3A6C40, 0x3A6C4D), (0x3A6C50, 0x3A6C7D),
            (0x3A6C80, 0x3A6CA9), (SHIFT, 0x3A6D19), (0x397960, 0x397A2F), (0x39EBD0, 0x39EC60), (BUILD, 0x39ED0F), (LOOK, 0x39F357), (PLAYER_SET, 0x391999), (0x39F450, 0x39F68F), (0x39F690, 0x39F6E4), (0x39F860, 0x39FCF9), (0x39FD00, 0x39FD6D), (0x39FD70, 0x39FFC5),
            (0x39FFD0, 0x3A00BE), (0x3A00C0, 0x3A0184), (0x3A0190, 0x3A0228), (0x3A0230, 0x3A025B), (0x3A0260, 0x3A02C3), (0x3A02D0, 0x3A0352),
            (0x3A0360, 0x3A0DE2), (0x3A0DF0, 0x3A0EF1), (0x3A0F00, 0x3A0FDF), (TELL, 0x3A15C4), (0x3A15D0, 0x3A1686), (0x3A1690, 0x3A182C), (0x3A19F0, 0x3A1B9F),
            (SORT, 0x3A1BE2), (FORGET, 0x3A1E3E), (0x3A1E40, 0x3A20AD), (0x3A20B0, 0x3A2106), (0x3A2110, 0x3A218E), (0x3A2190, 0x3A221F), (0x3A2220, 0x3A2290), (0x3A2290, 0x3A22E2), (0x3B0B00, 0x3B0BD9), (0x3B0BE0, 0x3B0CCC), (0x3B0CD0, 0x3B0DD2), (0x3B0DE0, 0x3B0E22), (0x3B0E30, 0x3B0E8E),
            (0x3B0E90, 0x3B0EFF), (0x3B0F00, 0x3B0F70), (0x3B1300, 0x3B1441), (0x3B1450, 0x3B1571), (0x3B1720, 0x3B173F), (0x3B17E0, 0x3B187E), (0x3B1880, 0x3B190A),
            (0x3B3180, 0x3B31FF), (0x3B3340, 0x3B33AD), (0x3B3820, 0x3B3892),
            (0x3B38A0, 0x3B38FD), (0x3B3900, 0x3B3A6F), (0x3B3A70, 0x3B3B15), (0x3B42F0, 0x3B43F3), (0x3B4400, 0x3B47F1), (0x3B4800, 0x3B4C80),
            (0x3B6960, 0x3B6A90), (0x3B6A90, 0x3B6B1D), (0x3B6B20, 0x3B6B2D), (0x3B6C00, 0x3B6C88), (0x3B6C90, 0x3B6F51), (0x3B6F60, 0x3B7003)),
    entry=TICK,
    told=1.0,
    untold=frozenset((
        # 0x39F860 from 0x39FA20 on: the turn and the scale of a lexeme's gathered movement, which nobody reads
        0x39FA5D, 0x39FA64, 0x39FA68, 0x39FA72, 0x39FA76, 0x39FA80, 0x39FA84, 0x39FA88, 0x39FA95, 0x39FA99, 0x39FA9D, 0x39FAA7,
        0x39FAB7, 0x39FAC1, 0x39FAC5, 0x39FAC9, 0x39FAD0, 0x39FAD6, 0x39FADA, 0x39FAE4, 0x39FAEE, 0x39FAF2, 0x39FAFC, 0x39FB06,
        0x39FB15, 0x39FB19, 0x39FB23, 0x39FB27, 0x39FB2B, 0x39FB4A, 0x39FB4E, 0x39FB58, 0x39FB5C, 0x39FB63, 0x39FB67, 0x39FB77,
        0x39FB7E, 0x39FB82, 0x39FB89, 0x39FB8D, 0x39FB97, 0x39FB9B, 0x39FBAB, 0x39FBB2, 0x39FBBC, 0x39FBC0, 0x39FBCA, 0x39FBCE,
        0x39FBD8, 0x39FBDC, 0x39FBE3, 0x39FBE7, 0x39FBEB, 0x39FBEF, 0x39FBFF, 0x39FC03, 0x39FC37, 0x39FC3C, 0x39FC48, 0x39FC4D,
        0x39FC54, 0x39FC63,
        # What a lexeme has moved its object by when its weights begin to change (0x3A0886) or come to rest (0x3A0B3E), +28h to
        # +4Ch of its record. The tick has asked where the object stands before (0x3A1A87), and sets it there right after
        # (0x3A1AE6): 0x39F450 writes the same words again, from the clip.
        0x3A090B, 0x3A093B, 0x3A094C, 0x3A095D, 0x3A09F9, 0x3A0A00, 0x3A0A09, 0x3A0A10, 0x3A0A19, 0x3A0A20, 0x3A0A24, 0x3A0A35,
        0x3A0A3C, 0x3A0A43, 0x3A0A47, 0x3A0A4B, 0x3A0A57, 0x3A0A5B, 0x3A0A6B, 0x3A0A74, 0x3A0A7C, 0x3A0A83, 0x3A0A87, 0x3A0A8E,
        0x3A0A92, 0x3A0AA1, 0x3A0AAA, 0x3A0AAE, 0x3A0ABD, 0x3A0AC1, 0x3A0AC5, 0x3A0AC9, 0x3A0AE7, 0x3A0AFB, 0x3A0B0F, 0x3A0BCB,
        # Since when a weight is nought, and whether it is (+18h and +20h of who works it out): none of the three that work out a
        # lexeme's weight reads them (0x39F8BC, 0x3A0104, 0x3A0CF5).
        0x3B0BFA, 0x3B0C0A, 0x3B0E01,
        # What a change that is over leaves in its place in the lexeme: 0x3B0B8D writes the same there again
        0x3B0CB6,
        # A lexeme that leaves is taken out of the queue; then all of the queue is written anew from the records (0x3A1D10, 0x3A1F80)
        0x3A1C6C, 0x3A1C78, 0x3A1ED4, 0x3A1EE0,
        # How often a sort may cut before it goes on as a heap sort, and whether it does. Neither order has ties (the last word is
        # the lexemes' addresses': 0x3B18EF, 0x39B3D8), so both ways give the same.
        0x3A0E8E, 0x3A1BBA, 0x3A1D46, 0x3A1FB6, 0x3A21B7,
        # Whether a lexeme has left who it went in step with. Turned, the lexemes are put in the order they go on in when none has:
        # they are in it, from who built the tree (0x39A1B4, 0x3A5D8B, 0x3A9EB5) or from the last that left (0x3A0E9B).
        0x3A0E39,
        # The clip a record holds, when its lexeme or its tree goes (rule 6)
        0x39ED81, 0x39ED92, 0x39EDAB, 0x39EDB1, 0x3A1D77, 0x3A1D8F, 0x3A1D95, 0x3A1FE6, 0x3A1FFE, 0x3A2004,
        # The end of each blend of a tree that goes: the destructor (0x340E60) of all three does nothing when it is not to free
        0x39ED6F,
        # What else happens at the time of an event that is known, and in which lists: both that ask in a tick (0x3A0D23,
        # 0x3A0F33) know of none (0) and ask for all eight lists (FFh). A clip of the game has five at most.
        0x3B43A9, 0x3B4675, 0x3B4BEA, 0x3B4BFE,
        # A time of 2^31 ms or more, which `fild` takes for one below nought. How long 0x39FD00 is asked for, and how long a change of
        # speed has been over, are within a step of 10 ms (0x39FDF6, 0x3B394A).
        0x39FD1E, 0x3B1377,
        # The same of how long ago a change began, which is never later (rule 2). A weight's is no longer ago than the change takes:
        # its end is an event (0x3B6960). A speed's stays past its end only where a lexeme stands at its clip's end and no longer
        # goes on (0x3A0117), and 2^31 ms are 24 days.
        0x3B0CF4, 0x3B147E,
        # Since when the first speed of a change's steps counts, which only who takes changes out of a lexeme reads (0x3B1304)
        0x3B6CE5)),
    endless=True,
    # Silence the engine log at the end of skip_time_if_needed.
    both=((0x111860, b"\x31\xC0\xC3"),),
    setup=f"    mov dword [0x1F1D60C], 1\n    mov dword [{queries.SSE2_FLAG}], 1\n    call heap_anew\n",
    room=HEAP_SIZE,
    extra=f"""
    dd 0, heard, 0, rank                   ; a listener's functor: its manager (never asked), its invoker
    dd 0, 0, 0, 0                       ; the log's end now, the end of its room, and the words that did not fit
times 0x20 - ($ - $$ - {calls.EXTRA - calls.DATA:#x}) db 0
    jmp time_driver
times 0x30 - ($ - $$ - {calls.EXTRA - calls.DATA:#x}) db 0
    jmp weight_driver
times 0x40 - ($ - $$ - {calls.EXTRA - calls.DATA:#x}) db 0
    jmp walk
times 0x50 - ($ - $$ - {calls.EXTRA - calls.DATA:#x}) db 0
    dd 0, replace
    jmp shift_live
times 0x60 - ($ - $$ - {calls.EXTRA - calls.DATA:#x}) db 0
    dd 0, looks_begin, looks_end, looks_state   ; the methods of who looks at a tree
times 0x70 - ($ - $$ - {calls.EXTRA - calls.DATA:#x}) db 0
looks_begin:                            ; ecx: who looks; (the tree's time): it asks for that time, or a little later
    push esi
    push edi
    mov eax, [esp + 12]
    add eax, [ecx + 12]
    mov [ecx + 4], eax
    lea esi, [esp + 12]
    mov ecx, 1
    call into_log
    pop edi
    pop esi
    ret 4
looks_end:                              ; ecx: who looks
    push esi
    push edi
    lea esi, [ecx + 4]
    mov ecx, 2
    call into_log
    pop edi
    pop esi
    ret
looks_state:                            ; ecx: who looks; (what it is told of one clip that plays): 1 while it wants more
    push ebx
    push esi
    push edi
    mov ebx, ecx
    mov edx, [esp + 16]
    lea edi, [ebx + 10h]
    mov ecx, 100h / 4
    xor eax, eax
    rep stosd                           ; its room for what it writes down
    mov eax, [edx]
    sub eax, edx
    mov [ebx + 10h], eax                ; where the name is in what it is told,
    mov eax, [edx + 4]
    sub eax, [edx]
    mov [ebx + 14h], eax                ; how long,
    mov eax, [edx + 8]
    sub eax, [edx]
    mov [ebx + 18h], eax                ; and how much room it has
    mov eax, [edx + 110h]
    sub eax, edx
    mov [ebx + 1Ch], eax                ; the same of the path
    mov eax, [edx + 114h]
    sub eax, [edx + 110h]
    mov [ebx + 20h], eax
    mov eax, [edx + 118h]
    sub eax, [edx + 110h]
    mov [ebx + 24h], eax
    mov esi, [edx]
    lea edi, [ebx + 28h]
    call .text
    mov esi, [edx + 110h]
    lea edi, [ebx + 68h]
    call .text
    movzx eax, word [edx + 10Ch]
    mov [ebx + 0A8h], eax
    mov eax, [edx + 258h]
    and eax, 0FFFFFFh
    mov [ebx + 0ACh], eax
    mov eax, [edx + 24Ch]
    lea eax, [eax + eax * 4]
    mov ecx, [edx + 244h]
    mov ecx, [ecx + eax * 4]            ; the clip that plays:
    mov eax, [ecx + 0DCh]
    mov [ebx + 0B0h], eax               ; how many have it now,
    mov eax, [ecx + 0D4h]
    mov eax, [eax + 2Ch]
    mov [ebx + 0B4h], eax               ; and how many keep it in its place
    push edx
    lea esi, [ebx + 10h]
    mov ecx, (0B8h - 10h) / 4
    call into_log
    pop edx
    lea esi, [edx + 21Ch]
    mov ecx, 15
    call into_log
    sub dword [ebx + 8], 1
    setnz al
    pop edi
    pop esi
    pop ebx
    ret 4
.text:                                  ; up to 63 bytes of a text, from esi to edi
    mov ecx, 63
.next:
    mov al, [esi]
    test al, al
    jz .over
    mov [edi], al
    inc esi
    inc edi
    dec ecx
    jnz .next
.over:
    ret
shift_live:                             ; (a tree, milliseconds): its first lexeme's clocks go on by that much
    mov eax, [esp + 4]
    mov eax, [eax + 4]
    test eax, eax
    jz .none
    push dword [esp + 8]
    push eax
    call {SHIFT}
    add esp, 8
.none:
    ret
replace:                                ; swap the owner's tree during a notification
    push esi
    push edi
    mov edi, [esp + 12]                 ; bound function buffer
    mov esi, [edi]                      ; owner
    mov edx, [esi + 0E100h]
    cmp dword [edx], 2                  ; owner and the outer update
    jne .bad
    cmp word [esi + 0E114h], 1
    jne .bad
    mov eax, [edi + 4]
    mov [esi + 0E100h], eax
    dec dword [edx]                     ; transfer ownership, leaving the update's reference
    mov eax, [esp + 16]
    mov byte [eax + 24h], 1
    push dword 5008
    call {ADVANCE}
    cmp word [esi + 0E114h], 1
    jne .bad
    mov eax, [edi + 8]                  ; optionally leave the channel
    pop edi
    pop esi
    ret
.bad:
    int3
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
    mov esi, [esp + 16]
    mov esi, [esi + 4]
    add esi, 0DCh
    mov ecx, 1
    call into_log
    mov esi, [esi - 12]
    add esi, 2Ch
    mov ecx, 1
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
    mov eax, [edx + 16]
    test eax, eax
    jz .listening
    mov byte [eax + 31h], 0
.listening:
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
    mov eax, [esp + 20]
    shr eax, 4
    and eax, 1
    fld dword [edx + eax * 4]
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
walk:                                   ; (a tree, where what it says goes)
    push ebp
    push ebx
    push esi
    push edi
    mov ebx, [esp + 20]
    mov edi, [esp + 24]
    mov eax, [ebx + 20h]
    stosd
    mov eax, [ebx + 24h]
    stosd
    mov eax, [ebx + 2Ch]
    stosd
    mov ecx, [ebx + 20h]                ; whose turn it is
    mov esi, [ebx + 14h]
    jecxz .in_time
.queue:
    lodsd
    mov eax, [eax + 0A8h]
    stosd
    loop .queue
.in_time:
    mov eax, [ebx + 8]
.next_in_time:
    stosd
    test eax, eax
    jz .lexemes
    mov eax, [eax + 38h]
    jmp .next_in_time
.lexemes:
    mov ebp, [ebx + 4]
.lexeme:
    mov eax, ebp
    stosd
    test ebp, ebp
    jz .objects
    mov edx, [ebp + 24h]
    mov eax, edx
    sub eax, [ebx + 10h]
    stosd
    movzx eax, word [edx + 74h]
    stosd
    test al, al                         ; where its first bone was the last time, only while weights change
    jz .steady
    lea esi, [edx + 10h]
    mov ecx, 3
    rep movsd
.steady:
    lea esi, [edx + 38h]
    mov ecx, 3
    rep movsd
    lea esi, [edx + 5Ch]
    mov ecx, 6
    rep movsd
    lea esi, [edx + 78h]
    mov ecx, 14
    rep movsd
    mov ebp, [ebp + 34h]
    jmp .lexeme
.objects:
    mov ecx, [ebx + 24h]
    imul ecx, ecx, 34
    mov esi, [ebx + 18h]
    rep movsd
    mov ebp, [ebx + 24h]
    mov esi, [ebx + 18h]
    test ebp, ebp
    jz .done
.stands:
    push dword [esi + 80h]
    push edi
    push ebx
    call {STANDS}
    add edi, 40h
    add esi, 88h
    dec ebp
    jnz .stands
.done:
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret
{laid.heap(calls.BEYOND, HEAP_SIZE)}""")

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 561, "in the built exe what plays goes on as in the original", cases=15_000)
