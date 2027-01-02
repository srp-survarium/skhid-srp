#!/usr/bin/env python3
"""Patch 492 (the Rust armour over crates/game-core): what a worn piece does to its wearer, of the original exe and of the
built one, on this machine's CPU (calls_026g.py):

    python check_armour_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a player with a kit and a body as check_body_026g.py makes them, who puts on a piece or two that cover some of its
parts, limbs or not, most of them as a player who is being made does, whose body does not know yet whose it is: the pieces
add to those parts, join who hears of the hits and link their modifiers into the kit; then hits on parts they cover and on
others wear them. Compared are the player, the kit, the body with its parts, the pieces, and
the locks taken on the way."""
import calls_026g as calls
import check_body_026g as body
from calls_026g import Check, Program
from check_body_026g import LOG, LOG_SIZE, Body, words
from check_player_numbers_026g import number

ASSIGN, SLOT, LINK, HIT = 0x33F0C0, 0x33F370, 0x33F3A0, 0x33F440
#: a player as what holds things, and the table of that: it gives the player and their body
HOLDER, HOLDS = 0x108, 0x9FB3B8
#: a body's list of who hears of its hits last: how many, the first and the last
HEARS_LATER, FIRST, LAST = 0x2F8, 0x24, 0x28
#: a piece: the condition a point of damage takes, who has it, its condition, what it covers, its listener, its modifiers
PIECE, WEAR, INVENTORY, CONDITION, COVERS, LISTENER, NODES = 0x840, 0x230, 0x250, 0x260, 0x268, 0x808, 0x838
COVER, HIT_KINDS = 0x44, 8
LIMB_REGENERATION = 35
LIMBS = ["left_leg", "right_leg", "left_arm", "right_arm"]
#: names that are not a limb's, by a letter
OTHERS = ["head", "body", "left_le", "left_legs", "right_lef", "left_ark", "right_ar", "right_armor", "Left_leg"]


class Wearer(Body):
    def __init__(self, rng, program):
        names = rng.sample(LIMBS, rng.choice((1, 2))) + rng.sample(OTHERS, rng.choice((0, 1)))
        rng.shuffle(names)
        super().__init__(rng, program, names, {LIMB_REGENERATION: rng.choice((0.0, 0.5, -0.4, -2.0, rng.uniform(-1, 1)))})
        for part in self.parts:
            first = 0
            for kind in rng.sample(range(HIT_KINDS), HIT_KINDS):
                first = program.put(words(first, kind, rng.choice((0.0, rng.random()))))
            self.poke(part + body.HIT_KINDS, first)
        self.poke(self.player + HOLDER, HOLDS)
        self.inventory = program.put(words(self.player + HOLDER).rjust(0x178, b"\0"))
        if rng.random() < 0.3:                                             # someone hears already
            first = program.put(words(HIT_KINDS).ljust(0x2C, b"\0"))
            self.poke(self.model + HEARS_LATER, 1)
            self.poke(self.model + HEARS_LATER + FIRST, first, first)
        elif rng.random() < 0.3:                                           # nobody any more
            self.poke(self.model + HEARS_LATER + LAST, self.inventory)

    def piece(self):
        rng, program = self.rng, self.program
        at = program.put(bytes(PIECE))
        names = rng.sample(self.names, rng.choice((0, *range(1, len(self.names) + 1), len(self.names))))
        covers = program.put(bytes(COVER * len(names)) or bytes(4))
        for n, name in enumerate(names):
            text = covers + n * COVER + 12
            self.poke(text - 12, text, text + len(name), text + 16)
            program.fill(text, name.encode() + b"\0")
            numbers = [rng.choice((0.0, rng.random(), rng.uniform(-0.2, 1.5))) for _ in range(HIT_KINDS)]
            self.poke(text + 16, rng.choice((0.0, 15.0, rng.uniform(-20, 90))), rng.choice((0.0, 0.3, rng.uniform(-2, 9))), *numbers)
        if names or rng.random() < 0.5:
            self.poke(at + COVERS, covers, covers + COVER * len(names))
        self.poke(at + WEAR, rng.choice((0.0, 0.001, 0.02, rng.random())))
        self.poke(at + INVENTORY, self.inventory)
        self.poke(at + CONDITION, rng.choice((1.0, 0.0, 0.01, rng.random())))
        self.poke(at + LISTENER, HIT_KINDS)
        self.poke(at + LISTENER + LAST, self.inventory)                    # the next one's place, of the life before
        kinds = rng.sample((2, 4, 20, LIMB_REGENERATION), rng.choice((0, 1, 2, 3)))
        nodes = [value for kind in kinds for value in (self.inventory, self.inventory, kind, number(rng))]
        self.poke(at + NODES, program.put(words(*nodes)) if nodes else 0, len(kinds))
        return at


def of_a_piece(rng):
    program = Program("armour")
    wearer = Wearer(rng, program)
    pieces = [wearer.piece() for _ in range(rng.choice((1, 2)))]
    # a player who is being made: base_player's constructor gives the inventory its holder (0x2D6E80), which puts the pieces
    # on, before it tells the body whose it is (0x2D7064). Nothing else of the game puts one on: the others are of a body
    # that knows its owner, which must make no difference.
    being_made = rng.random() < 0.6
    if being_made:
        wearer.poke(wearer.model + body.OWNER, 0)
    for at in pieces:
        program.call(ASSIGN, ecx=at)
    if being_made:
        program.write(wearer.model + body.OWNER, wearer.player)
    for at in pieces:
        if rng.random() < 0.5:
            program.call(SLOT, ecx=at)
        else:
            program.call(LINK, edi=at)
    for _ in range(rng.choice((1, 3, 5))):
        name = program.put(rng.choice(wearer.names + ["head", "left_le", "left_legs"]).encode() + b"\0")
        damage = rng.choice((0.0, 5.0, 400.0, rng.uniform(-5, 60), rng.uniform(0, 60)))
        program.call(HIT, name, damage, rng.randrange(1 << 23), 0, ecx=rng.choice(pieces))
    wearer.dump()
    return program


CHECK = Check(
    kinds=((of_a_piece, 1),),
    own={},
    ported=((0x33F0C0, 0x33F36E), (0x33F3A0, 0x33F43A), (0x33F440, 0x33F4E0)),
    entry=ASSIGN,
    told=1.0,
    untold=frozenset(),
    setup=body.setup(),
    extra=body.extra(),
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 492, "what a worn piece does to its wearer is the original's")
