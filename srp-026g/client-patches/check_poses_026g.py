#!/usr/bin/env python3
"""Patch 560 (pose, the Rust poses over crates/animation): what the clips that play make of a body, of the original exe and of
the built one, on this machine's CPU (calls_026g.py):

    python check_poses_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a tree of a few clips as the game has it: random clips on a random skeleton, each cooked by the exe that reads it, in
layers, on parts of the body, with weights that make a whole or do not, at times within their clips, at their knots and past their
ends; two that are nearly the same; clips the tree has itself and clips made of their numbers, as a loaded world asks. All five questions are asked of it:
every bone against its object (compute_bones_matrices 0x39F750) with the clips' scales and without, every bone against its
parent (0x39F7A0) and those joined (0x39F7F0), single bones (compute_bone_matrix 0x391A20), and where the clips have brought
the object (get_object_transform 0x39F360). Compared are all their matrices, and every record, clip and reference count after
them. The bones against their parents that only the picture asks for (reader 1, without scales) are ours to work out faster: no
number of their matrices may be further than PICTURE from the original's. Not compared: who holds a clip in the middle of a
question."""
import math
import struct

import calls_026g as calls
import check_clip_cook_026g as cook
import check_object_queries_026g as queries
import laid_world_026g as laid
from calls_026g import Check, Program
from check_bullet_flight_026g import Thing, f32

OBJECT_MATRICES, PARENT_MATRICES, JOIN, ONE_BONE, STANDS = 0x39F750, 0x39F7A0, 0x39F7F0, 0x391A20, 0x39F360
#: the same four asked of the player whose tree it is, which holds the tree meanwhile
PLAYER_OBJECT, PLAYER_PARENTS, PLAYER_JOIN, PLAYER_STANDS = 0x391AF0, 0x391B40, 0x391B90, 0x3919A0
#: what stands at EXTRA: the resolver's manager and the clips it knows by number
MANAGER, KNOWN = calls.EXTRA, calls.EXTRA + 0x100
HEAP_SIZE = 0x40000
CLIPS, OBJECTS, MATRIX = 8, (0x1111, 0x2222), 0x40
#: how far a drawn bone may be from the original's: a hundredth of a millimetre at a metre
PICTURE = 1e-5


class Body:
    """A skeleton: each bone's children side by side after those of the bones before it (add_bone 0x3ACDA0)."""

    def __init__(self, rng, program):
        self.count = rng.choice((2, 3, 5, 8, 11))
        parents, children = [None], {}
        for bone in range(1, self.count):
            # the children of a bone lie together: a new bone hangs on its brother's parent or on a later bone
            last = parents[-1] or 0
            parents.append(0 if bone == 1 else rng.randrange(last, bone))
            children.setdefault(parents[-1], []).append(bone)
        made = bytearray(Thing(0x110, _108=self.count))
        at = program.put(bytes(0x110 + 0x1C * self.count))
        self.bone = lambda n: at + 0x110 + 0x1C * n
        # which of a clip's tracks each bone has, the root too
        order = list(range(self.count))
        rng.shuffle(order)
        for n in range(self.count):
            mine = children.get(n)
            parts = rng.choice((0xFFFFFFFF, 0xFFFFFFFF, 1, 2, 3, 6))
            layers = rng.choice((3, 3, 3, 3, 1, 2, 0))
            hangs_on = self.bone(parents[n]) if n else 0
            first, end = (self.bone(mine[0]), self.bone(mine[-1] + 1)) if mine else (0, 0)
            made += struct.pack("<7I", 0, hangs_on, first, end, parts, order[n], layers)
        program.fill(at, bytes(made))
        self.at = at


def curve(rng, first, last, constant, spread):
    """A channel's control points: one number all the time, or some about it. It stays between them within its clip, and does not
    go far from them just before and behind it."""
    points = lambda frames, value: [(frame, value()) for frame in (*(first,) * 4, *sorted(frames), *(last,) * rng.randint(1, 3))]
    if constant is not None and rng.random() < 0.7:
        return points((), lambda: constant)
    inner = [rng.uniform(first + 1, last - 1) for _ in range(rng.choice((0, 0, 1, 2, 5, 9)))] if last - first > 2 else []
    inner = [rng.choice((frame, float(math.ceil(frame)))) for frame in inner]
    return points(inner * rng.choice((1, 1, 1, 2)), lambda: (constant or 0.0) + rng.uniform(-spread, spread))


def curves(rng, bones, first, last):
    """Those of a clip, nine a bone, which begin and end together."""
    # 34 of the game's 2,613 clips have an angle of nought below nought, and its sine has that sign
    turned = lambda: rng.choice((None, None, 0.0, -0.0, rng.uniform(-math.pi, math.pi)))
    return [curve(rng, first, last, *((0.0, 0.5), (turned(), math.pi), (1.0, 0.15))[number // 3])
            for _ in range(bones) for number in range(cook.CHANNELS)]


class Tree:
    """The tree of what plays, as the game's own lies in memory."""

    def __init__(self, rng, program, body):
        self.rng, self.program, self.pins, self.waiting = rng, program, [], []
        called = [f"bone {n}".encode() for n in range(body.count)]
        rng.shuffle(called)
        self.clips, ends = [], []
        for _ in range(rng.choice((1, 2, 2, 3))):
            # all of the game's begin at nought
            first = rng.choice((0.0, 0.0, 0.0, rng.uniform(0, 5)))
            last = first + rng.choice((30.0, 60.0, 0.5, rng.uniform(1, 40)))
            ends.append((first / 30, last / 30))
            self.clips.append(self.resource(called, curves(rng, body.count, first, last)))
        # a number's low word is the clip
        numbers = [2 * n + rng.randrange(2) | rng.choice((0, 0x30000)) for n in range(len(self.clips))]
        self.known = list(zip((number & 0xFFFF for number in numbers), self.clips))
        self.count = rng.choice((0, 1, 1, 2, 2, 3, 4, 6))
        layers = [rng.choice((0, 0, 0, 1, 1, 2, 3)) for _ in range(self.count)]
        shares = [rng.random() + 0.01 for _ in layers]
        whole = sum(share for share, layer in zip(shares, layers) if layer == 0) or 1.0
        exact = rng.random() < 0.6
        states, twin = b"", None
        for layer, share in zip(layers, shares):
            weight = share / whole if exact or layer else share
            if rng.random() < 0.3:
                weight = rng.choice((1.0, 0.0, 1e-6, share))
            which = rng.randrange(len(self.clips))
            # the game keeps a moment within its clip (0x39FFD0); some are just before or behind it here. Further off a scale may
            # go under nought, whose power is an error of the C library's
            first, last = ends[which]
            seconds = rng.choice((rng.uniform(first, last), rng.uniform(first, last), first, last,
                                  first + rng.randrange(12) / 30 % (last - first), rng.choice((first, last)) + rng.uniform(-0.002, 0.002)))
            if twin and rng.random() < 0.3:
                which, seconds = twin[0], twin[1] + rng.choice((0.0, 1e-4))
            twin = which, seconds
            intervals = [(rng.randrange(len(self.clips)) if other != 1 else which) for other in range(rng.choice((2, 3)))]
            whose = rng.choice((*(OBJECTS[0],) * 5, OBJECTS[1]))
            if whose == OBJECTS[0] and rng.random() < 0.1:
                # somebody waits for nobody to hold the clip's memory any more: their count (+28h) goes up then
                self.waiting.append(program.put(bytes(0x30)))
                program.fill(self.pins[which] + 0x10, struct.pack("<I", self.waiting[-1]))
            interval = program.put(b"".join(struct.pack("<5I", self.clips[one], 0, numbers[one], 0, 0) for one in intervals))
            node = program.put(Thing(0x68, _18=interval, _30=whose, _48=len(intervals), _54=layer,
                                     _58=rng.choice((0xFFFFFFFF, 0xFFFFFFFF, 1, 2, 5)), _64=rng.choice((0, 1, 0xFF))))
            before, gathered = (f32(*(rng.uniform(-size, size) for _ in range(10))) for size in (1, 3))
            states += bytes(Thing(0xB0, _0=before, _28=gathered,
                                  _5C=1, _60=1, _64=seconds, _68=weight, _6C=seconds, _74=rng.choice((0, 0, 0xFF)), _A8=node))
        self.states = program.put(states or bytes(0x10))
        holders = b"".join(bytes(Thing(0x88, _0=self.stood(rng), _40=self.stood(rng), _80=one)) for one in OBJECTS)
        nothing_plays = not self.count and rng.random() < 0.5
        self.at = program.put(Thing(0x30, _0=1, _10=0 if nothing_plays else self.states, _18=program.put(holders), _20=self.count, _24=len(OBJECTS)))

    @staticmethod
    def stood(rng):
        """Where an object was set: any turn, any place."""
        angle = rng.uniform(-4, 4)
        turn = rng.choice(((1.0, 0.0), (math.cos(angle), math.sin(angle)), (math.cos(angle), math.sin(angle))))
        return f32(turn[0], 0, -turn[1], 0, 0, 1, 0, 0, turn[1], 0, turn[0], 0, *(rng.uniform(-200, 200) for _ in range(3)), 1)

    def resource(self, called, made):
        resource, pins = cook.hold(self.program, called, made, self.rng.choice((0, 0, 0, 1, 2)))
        self.pins.append(pins)
        return resource


def of_a_body(rng):
    program = Program("the clips of a body")
    body = Body(rng, program)
    tree = Tree(rng, program, body)
    for number, made in tree.known:
        program.write(KNOWN + 4 * number, made)
    asked = [program.put(bytes(0x20)), program.put(Thing(0x20, _0=MANAGER | 1))]
    size = MATRIX * (body.count - 1)
    room = lambda: program.put(b"", size)

    def every(what, at):
        program.keep("a pose", f"the bones {what}", at, size)

    # half of the questions go to the player whose tree it is: only a byte of what it hands on in a register counts
    player = program.put(struct.pack("<I", tree.at)) - 0xE100
    by_player = lambda: rng.random() < 0.5

    def against_object(out, resolver, readers, scaled):
        if by_player():
            program.call(PLAYER_OBJECT, body.at, out, OBJECTS[0], resolver, scaled | 0x5A00, eax=player, ecx=readers | 0x7700)
        else:
            program.call(OBJECT_MATRICES, OBJECTS[0], body.at, out, resolver, readers, ecx=tree.at, eax=scaled)

    def against_parents(out, resolver, readers, scaled):
        if by_player():
            program.call(PLAYER_PARENTS, body.at, out, OBJECTS[0], resolver, readers | 0x7700, eax=player, ecx=scaled | 0x5A00)
        else:
            program.call(PARENT_MATRICES, OBJECTS[0], body.at, out, readers, scaled, ecx=tree.at, eax=resolver)

    for scaled in (0, 1):
        out = room()
        against_object(out, rng.choice(asked), rng.choice((1, 2, 3)), scaled)
        every(f"against the object, scaled: {scaled}", out)
    out = room()
    against_parents(out, rng.choice(asked), 1, 0)
    program.keep("the picture", "the bones the picture draws, against their parents", out, size)
    out, (readers, scaled) = room(), rng.choice(((1, 1), (2, 0), (2, 1), (3, 0), (3, 1)))
    against_parents(out, rng.choice(asked), readers, scaled)
    program.dump("a pose", "the bones against their parents", size, esi=out)
    if by_player():
        program.call(PLAYER_JOIN, body.at, OBJECTS[0], readers | 0x7700, eax=player, ecx=out)
    else:
        program.call(JOIN, OBJECTS[0], body.at, out, ecx=tree.at, eax=readers)
    every("joined", out)
    for _ in range(2):
        out, bone = program.put(b"", MATRIX), rng.randrange(1, body.count)
        plays = program.put(struct.pack("<I", tree.at if rng.random() < 0.95 else 0)) - 0xE100
        # it gives back where it wrote: who asks for a player's head reads the matrix through that (0x2DA4F8)
        program.gives(program.call(ONE_BONE, out, body.at, OBJECTS[0], rng.choice(asked), eax=plays, edx=body.bone(bone)),
                      "where the bone's matrix is")
        program.keep("a pose", f"bone {bone}", out, MATRIX)
    for one in OBJECTS:
        out = program.put(b"", MATRIX)
        if by_player():
            program.gives(program.call(PLAYER_STANDS, eax=player, ecx=one, edi=out), "where it stands")
        else:
            program.gives(program.call(STANDS, tree.at, out, one), "where it stands")
        program.keep("a pose", "where its clips have brought it", out, MATRIX)
    program.keep("the tree", "the tree", tree.at, 0x30)
    if tree.count:
        program.keep("records", "the records of its clips", tree.states, 0xB0 * tree.count)
    for made in tree.clips:
        program.keep("a clip", "a clip's resource", made, 0xE0)
    for waits in tree.waiting:
        program.keep("a clip", "who waits for a clip's memory", waits, 0x30)
    for pins in tree.pins:
        program.keep("a clip", "a clip's pins", pins, 0x34)
    return program


class Poses(cook.HoldsClips, Check):
    pass


CHECK = Poses(
    kinds=((of_a_body, 1.0),),
    own={"a clip": {0x5C}},                                                # how large it is
    ported=((0x3919A0, 0x3919D3), (0x391A20, 0x391AE2), (0x391AF0, 0x391B3B), (0x391B40, 0x391B8B), (0x391B90, 0x391BD1), (0x39F360, 0x39F44C), (0x39F750, 0x39F796), (0x39F7A0, 0x39F7E6), (0x39F7F0, 0x39F85E),
            (0x3B1910, 0x3B1AAA), (0x3B1B60, 0x3B1C04), (0x3B1C10, 0x3B1FAA), (0x3B1FB0, 0x3B2044), (0x3B2050, 0x3B2320),
            (0x3B23A0, 0x3B277B), (0x3B2780, 0x3B28CC), (0x3B28D0, 0x3B298E), (0x3B2990, 0x3B2A9A), (0x3B2AA0, 0x3B2B32),
            (0x3B2B40, 0x3B2BE9), (0x3B2BF0, 0x3B2C8D), (0x3B2C90, 0x3B2D15), (0x3B2D20, 0x3B2E8D)),
    entry=OBJECT_MATRICES,
    told=1.0,
    untold=frozenset((
        # the constructor's own hold of a clip ends while the record has one: nobody hears of it before that one's end
        0x3B1A45, 0x3B1A4B,
        0x39F40F,  # an empty resolver is let go: nothing to let go, either way
        # whether a layer's weights were more than a whole, which nobody reads (the computer's +14h)
        0x3B22BD, 0x3B22C8, 0x3B22D1, 0x3B22DA, 0x3B22DF, 0x3B2300)),
    near={"the picture": PICTURE},
    # the C library's powers and angles are SSE2's, as on every machine that runs the game; ours asks the process's heap, and
    # keeps what it has of it from one case to the next
    setup=f"    mov dword [{queries.SSE2_FLAG}], 1\n    call heap_once\n",
    room=HEAP_SIZE,
    extra=f"""
    dd 0, resolved                      ; the functor of a loaded world's clips: its manager (never asked), its invoker
times 0x100 - ($ - $$ - {calls.EXTRA - calls.DATA:#x}) db 0
    times {CLIPS + 1} dd 0              ; the clips by their numbers
resolved:                               ; (where the clip goes, the bound functor, the number)
    movzx ecx, word [esp + 12]
    mov ecx, [{KNOWN} + ecx * 4]
    lock inc dword [ecx + 0DCh]
    mov eax, [esp + 4]
    mov [eax], ecx
    ret
{laid.heap(calls.BEYOND, HEAP_SIZE)}""")

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 560, "the built exe's poses are the original's", cases=10_000)
