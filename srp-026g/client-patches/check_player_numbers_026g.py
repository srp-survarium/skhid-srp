#!/usr/bin/env python3
"""Patches 479 and 480 (the Rust modifiers and stamina over crates/game-core): what changes a player's numbers, and their
stamina, of the original exe and of the built one, on this machine's CPU (calls_026g.py):

    python check_player_numbers_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a kit with numbers of its own and with nodes of every kind that join, change and leave its lists, asked for
values, alone and several together; or a player's stamina through a life: made, started, ticked while they sprint, rest and
carry more or less, jumping, hit, out of breath, saved and loaded by another, with whoever hears that they are tired.
Compared are every answer, the kit with its lists and nodes, and the stamina."""
import struct

import calls_026g as calls
from calls_026g import BYTE, Check, Program

APPLY, TOGETHER, HAS, LINK, UNLINK = 0x2D5AE0, 0x2D5BC0, 0x2D5CD0, 0x2D5A90, 0x2D5D00
MAKE, SAVE, LOAD, START, TAKE = 0x329290, 0x329310, 0x329400, 0x3295A0, 0x3296C0
JUMP, CAN_JUMP, TICK, SPEND, BURDEN, OVERBURDENED = 0x329710, 0x2D6420, 0x329790, 0x329A20, 0x329B20, 0x329C60
KINDS, LISTS, LIST, KIT = 68, 0x110, 0x14, 0x660
PLAYER, STAMINA, STAMINA_SIZE = 0x1000, 0x6C0, 0x84
SAVED = 29
#: where a stamina keeps who hears that its player is tired, and who that is here
EVENT, HEARD = 0x28, calls.EXTRA
#: when its player last killed someone
BOOSTED = 0x7C
#: the stamina's own numbers, the config's
SETTINGS = (100.0, 15.0, 10.0, 25.0, 20.0, 40.0, 20.0, 50.0, -0.4, 0.8)
#: the kinds the stamina asks: regeneration, movement, the most weight, spending, a heavy load's cost and whether there is
#: one, sprinting with it, spending's skill; and a kill's boost: how much, how long, how often
REGENERATION, MOVEMENT, MOST_WEIGHT, SPENDING, PENALTY, CAN_SPRINT, NO_PENALTY, SPENDING_SKILL = 3, 4, 5, 19, 26, 31, 32, 67
BOOST, BOOST_TIME, BOOST_INTERVAL = 63, 28, 29
ASKED = (REGENERATION, MOVEMENT, MOST_WEIGHT, SPENDING, PENALTY, CAN_SPRINT, NO_PENALTY, SPENDING_SKILL)


def number(rng):
    return rng.choice((0.0, 0.05, -0.05, 0.25, -1.0, 1.0, rng.uniform(-1.3, 1.3), rng.uniform(-0.3, 0.3), rng.uniform(-40, 40)))


def make_kit(rng, program, given=None):
    own = [number(rng) if rng.random() < 0.4 else 0.0 for _ in range(KINDS)]
    for kind, value in (given or {}).items():
        own[kind] = value
    lists = b"".join(struct.pack("<4I2H", 0, 0, 0, 0, rng.choice((0, 1)), 0) for _ in range(KINDS))
    return program.put(struct.pack(f"<{KINDS}f", *own) + lists)


def node(rng, program, kind):
    return program.put(struct.pack("<2IIf", 0, 0, kind, number(rng)))


def of_a_kit(rng):
    program = Program("a kit")
    kit = make_kit(rng, program)
    kinds = rng.sample(range(KINDS), rng.choice((1, 2, 3)))
    linked, nodes = [], []
    for _ in range(rng.choice((2, 6, 14, 24))):
        kind = rng.choice(kinds)
        what = rng.random()
        # past 16 nodes the original orders those of one value as its quick sort leaves them: the sum is the same
        if what < 0.55 and len(linked) < 16 or not linked:
            one = node(rng, program, kind)
            nodes.append(one)
            linked.append((one, kind))
            program.call(LINK, ecx=one, edx=kit)
        elif what < 0.65:
            one, of = linked.pop(rng.randrange(len(linked)))
            program.call(UNLINK, esi=kit + LISTS + of * LIST, eax=one)
        else:
            ask(rng, program, kit, kinds)
    empty = rng.choice([kind for kind in range(KINDS) if kind not in kinds])
    program.call(UNLINK, esi=kit + LISTS + empty * LIST, eax=node(rng, program, empty))
    for _ in range(3):
        ask(rng, program, kit, kinds)
    program.dump("kit", "a kit", KIT, esi=kit)
    for one in nodes[:8]:
        program.dump("node", "a node", 16, esi=one)
    return program


def ask(rng, program, kit, kinds):
    base = rng.choice((0.0, 1.0, -1.0, rng.uniform(-50, 50), rng.uniform(0, 300)))
    kind, what = rng.choice(kinds), rng.random()
    if what < 0.6:
        program.gives_float(program.call(APPLY, base, rng.choice((1.0, 0.0, rng.uniform(0, 1))), eax=kit, esi=kind), "a value")
    elif what < 0.8:
        parts = b"".join(struct.pack("<If", rng.choice(kinds), rng.uniform(0, 1)) for _ in range(rng.choice((1, 2, 2, 5))))
        at = program.put(parts)
        list_of = program.put(struct.pack("<2I", at, at + len(parts)))
        program.gives_float(program.call(TOGETHER, kit, list_of, base), "a value of several")
    else:
        program.gives(program.call(HAS, eax=kit, esi=kind), "whether", BYTE)


def life(rng, program, at, numbers, now, steps):
    """What happens to a player in some ticks."""
    sprints = rng.random() < 0.5
    for _ in range(steps):
        what, amount = rng.random(), rng.choice((0.0, 5.0, 200.0, rng.uniform(-5, 60)))
        if what < 0.6:
            now = max(now + rng.choice((50, 50, 50, 50, 0, 1000, 5000, rng.randrange(20000), -rng.randrange(100))), 0)
            if rng.random() < 0.2:                                         # they killed someone
                program.write(at + BOOSTED, max(now - rng.randrange(3000), 0))
            sprints ^= rng.random() < 0.25
            # a yes or a no is a byte: the rest of its word is whatever it was
            told = program.call(TICK, now, 0xAB00 | sprints, 0xCD00 | rng.choice((0, 0, 1)), eax=at)
            program.gives(told, "a tick", BYTE)
        elif what < 0.64:
            program.call(TAKE, amount, ecx=at)
        elif what < 0.7:
            program.call(SPEND, amount, eax=at)
        elif what < 0.8:
            program.call(JUMP, edi=at)
        elif what < 0.9:
            program.call(BURDEN, weight(rng, numbers), eax=at)
        elif what < 0.95:
            program.gives(program.call(CAN_JUMP, edi=at), "whether one can jump", BYTE)
        else:
            program.gives(program.call(OVERBURDENED, weight(rng, numbers), edi=at), "whether it is too much", BYTE)
    return now


def of_a_stamina(rng):
    saves = rng.random() < 0.3
    program = Program("a saved stamina" if saves else "a stamina")
    numbers = [one * rng.choice((1, 1, rng.uniform(0.3, 2))) for one in SETTINGS]
    if rng.random() < 0.1:
        numbers[6] = numbers[7]                                            # no room between the least weight and the most
    settings = program.put(struct.pack("<10f", *numbers))

    def made():
        boost = {BOOST: rng.uniform(0, 1), BOOST_TIME: rng.uniform(500, 5000), BOOST_INTERVAL: rng.choice((0.0, 3000.0))}
        kit = make_kit(rng, program, boost if rng.random() < 0.5 else {})
        at = program.put(bytes(PLAYER)) + STAMINA
        program.gives(program.call(MAKE, kit, eax=at, ecx=settings), "a stamina made")
        program.dump("stamina", "a stamina made", STAMINA_SIZE, esi=at)
        if rng.random() < 0.8:
            program.write(at + EVENT, HEARD)
            program.write(at + EVENT + 8, 0)
        worn(kit)
        return at, kit

    def worn(kit):
        for _ in range(rng.choice((0, 1, 2))):
            program.call(LINK, ecx=node(rng, program, rng.choice(ASKED + (MOVEMENT, SPENDING))), edx=kit)

    def joined(kit):
        """The lists the stamina's own nodes are in, before anybody asks them."""
        for kind in (MOVEMENT, SPENDING):
            program.dump("list", "a list a stamina joined", LIST, esi=kit + LISTS + kind * LIST)

    now = rng.choice((0, 1, 50, 5000, rng.randrange(1 << 23)))
    at, kit = made()
    program.call(START, eax=at, ecx=now)
    joined(kit)
    worn(kit)
    now = life(rng, program, at, numbers, now, rng.choice((3, 8) if saves else (4, 10, 24)))
    if saves:
        saved = program.put(b"", 0x30)                                     # room for more than it writes
        packet = program.put(struct.pack("<4I", 0, saved, 0x30, 0))
        program.call(SAVE, edi=at, esi=program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)))
        program.dump("saved", "a saved stamina", 0x30, esi=saved)
        program.dump("saved", "how long a saved stamina is", 4, esi=packet + 12)
        at, kit = made()
        reader = program.put(struct.pack("<3I", saved, saved, SAVED))
        program.call(LOAD, ecx=at, eax=reader)
        joined(kit)
        program.dump("saved", "how much a stamina reads", 4, esi=reader + 4)
        life(rng, program, at, numbers, now, 5)
    program.gives(program.call(CAN_JUMP, edi=at), "whether one can jump", BYTE)
    program.gives(program.call(OVERBURDENED, weight(rng, numbers), edi=at), "whether it is too much", BYTE)
    program.dump("stamina", "a stamina", STAMINA_SIZE, esi=at)
    program.dump("kit", "the stamina's kit", KIT, esi=kit)
    return program


def weight(rng, numbers):
    return rng.choice((0.0, numbers[6], numbers[7], rng.uniform(0, 80)))


CHECK = Check(
    kinds=((of_a_kit, 0.5), (of_a_stamina, 0.5)),
    own={},
    ported=((0x2D59C0, 0x2D5A83), (0x2D5A90, 0x2D5ADA), (0x2D5AE0, 0x2D5B70), (0x2D5B80, 0x2D5BC0), (0x2D5BC0, 0x2D5CC8),
            (0x2D5CD0, 0x2D5CF5), (0x2D5D00, 0x2D5D4D), (0x2D5DD0, 0x2D5E0D), (0x2D6420, 0x2D6468), (0x329290, 0x329310),
            (0x329310, 0x3293FE), (0x329400, 0x329598), (0x3295A0, 0x3296C0), (0x3296C0, 0x329707), (0x329710, 0x32978D),
            (0x329790, 0x3298BF), (0x3298C0, 0x329960), (0x329960, 0x329A1F), (0x329A20, 0x329A67), (0x329A70, 0x329B1F),
            (0x329B20, 0x329C55), (0x329C60, 0x329CC1)),
    entry=TICK,
    told=1.0,
    untold=frozenset((
        0x2D5B95, 0x2D5B97,  # a base of a whole number over 2^31: the game's are 0
        0x2D5DE9,            # how deep the quick sort may go
        0x3294FB, 0x32958E, 0x32963A, 0x3296B8,  # what follows a node that joined last
    )),
    # who hears that a player is tired: counts in its own memory
    extra="    dd 0, heard\nheard: mov eax, [esp + 4]\n    inc dword [eax]\n    ret\n",
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 480, "the built exe's modifiers and stamina are the original's")
