#!/usr/bin/env python3
"""Patches 526 and 501 (the Rust medicines and oxygen tanks over crates/game-core): what a player carries and uses, of the
original exe and of the built one, on this machine's CPU (calls_026g.py):

    python check_carried_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a player with a kit, a body of four parts and two medicines or oxygen tanks: they come into a world, are
pressed, ticked while they are in use, asked about hits, saved and loaded, by a player who may die on the way; tanks are
filled and shown too. Compared are every answer, the items, the kit with its lists, the parts of the body, the world's list
of ticks, and who heard of a drug's start and end.

A tank has six bytes of our own behind the last of the game's (patch 180, Oxygen Rush): the four that say until when its boost
lasts are compared, and are nought in both, as nobody here has the skill; the two that count the air it used, which ours
counts for everybody, are left out: check_technical_skills_026g.py has them, and only patch 180 reads them."""
import struct

import calls_026g as calls
from calls_026g import Check, Program
from check_player_numbers_026g import KIT, LINK, LIST, LISTS, make_kit

HOLDER_TABLE, STATISTICS_TABLE = 0xA10B04, 0xA0755C
#: a medicine asks these kinds: its use time, its activity, what it heals, what it lets through; a drug that works is a 3
USE_TIME, ACTIVITY, AMOUNT, LETS_THROUGH, WORKS = 33, 34, 57, 58, 3
#: where the skills of our own are packed among a kit's numbers: nobody has one here
SKILLS = (40, 43, 45, 47)
#: a large thing is made without what is before the first of it that anybody reads: its first and its size
PLAYER, INVENTORY, WORLD, BODY, ENTRY = (0xD0, 0x690), (0x100, 0x90), (0x18450, 0xB90), (0xD0, 0x460), (0x110, 0x120)
PROTECTION, PROTECTORS = 0x90, 0xBC
#: what is compared of a part of the body: its affects, its health and its protectors
PART, PART_SIZE = 0x30, 0x9C
ITEMS_IN_USE = 0x18840 + 6 * 0x10
#: the last is the infection or the pain
PARTS = (b"body", b"left_leg", b"left_hand")

#: who hears of a drug (the listener's own bytes: how often, and all it was told); a tick of what is in a list of ticks
#: only; and the lists that a load finds empty
HEARD, TICKED, EMPTIED = calls.EXTRA, calls.EXTRA + 0x10, calls.EXTRA + 0x20
EXTRA = f"""
    dd 0, heard
align 16
    jmp ticked
align 16
    jmp emptied
heard:
    mov eax, [esp + 4]
    inc dword [eax]
    mov ecx, [esp + 8]
    imul ecx, [eax]
    add [eax + 4], ecx
    mov ecx, [esp + 12]
    mov [eax + 8], ecx
    mov ecx, [esp + 16]
    shl dword [eax + 12], 1
    or [eax + 12], cl
    ret
ticked:                                 ; the item ecx, whose place in the ticks is eax past it
    cmp byte [ecx + eax + 14h], 0FFh
    je .not
    jmp [ecx + eax + 4]
.not: ret 12
emptied:                                ; ecx the first part of a body, edx a kit
    mov dword [ecx + {PROTECTORS}], 0
    mov dword [ecx + {PROTECTORS + 8}], 0
    mov dword [ecx + {PROTECTORS + 12}], 0
    mov ecx, [ecx]
    test ecx, ecx
    jnz emptied
    mov dword [edx + {LISTS + WORKS * LIST}], 0
    mov dword [edx + {LISTS + WORKS * LIST + 4}], 0
    mov dword [edx + {LISTS + WORKS * LIST + 8}], 0
    ret
"""


def thing(size, given, first=0):
    """A thing, 0 but for what is given by where it is: a float, a word or bytes."""
    made = bytearray(size)
    for at, value in given.items():
        value = value if isinstance(value, bytes) else struct.pack("<f" if isinstance(value, float) else "<I", value)
        assert at - first + len(value) <= size, hex(at)
        made[at - first:at - first + len(value)] = value
    return bytes(made)


def number(rng, *often):
    return rng.choice((*often, rng.uniform(0, 60)))


class Player:
    """A player of a place in a world, with a kit, a body and an inventory."""

    def __init__(self, rng, program, skills=None):
        self.program = program
        given = {ACTIVITY: rng.choice((0.0, 0.0, 0.25, -0.3)), LETS_THROUGH: rng.choice((0.0, -0.4, -1.5, 0.2)),
                 USE_TIME: rng.choice((0.0, -0.2, 0.5)), **{kind: 0.0 for kind in SKILLS}, **(skills or {})}
        self.kit = make_kit(rng, program, given)
        for _ in range(rng.choice((0, 1, 2, 4))):
            kind = rng.choice((USE_TIME, ACTIVITY, AMOUNT, LETS_THROUGH))
            program.call(LINK, ecx=program.put(struct.pack("<2IIf", 0, 0, kind, rng.uniform(-0.2, 0.4))), edx=self.kit)
        place, which = rng.randrange(3), rng.randrange(3)
        self.at, self.inventory, self.body, self.world = (self.large(of) for of in (PLAYER, INVENTORY, BODY, WORLD))
        last = program.put(thing(0x30, {0: rng.choice((HEARD, HEARD, 0))}))
        self.listeners = rng.choice(([], [program.put(thing(0x30, {0: HEARD, 0x20: last})), last]))
        self.names = (*PARTS, rng.choice((b"infection", b"pain")))
        self.parts, after = [], 0
        for name in reversed(self.names):
            after = self.part(rng, name, after)
            self.parts.insert(0, after)
        controller = program.put(thing(0x210, {0x201: bytes([rng.choice((0, 1))])}))
        self.counter = program.put(struct.pack("<I", rng.randrange(1000)))
        self.fill(self.at, PLAYER, {
            0xD0: 1000, 0x108: HOLDER_TABLE, 0x10C: self.inventory, 0x114: bytes((place, which)), 0x2E0: self.body, 0x33C: b"\1",
            0x494: program.put(struct.pack("<4I", 0, controller, 0, 0)), 0x6B8: self.kit - 0xF4 - which * 0x704,
            0x6C0: 100.0, 0x72C: rng.uniform(0, 100)})
        self.fill(self.inventory, INVENTORY, {0x174: self.at + 0x108})
        self.fill(self.body, BODY, {0xD0: 1, 0x110: self.parts[0], 0x3B0: self.at, 0x51C: (self.listeners or [0])[0]})
        self.fill(self.world, WORLD, {
            0x18458: program.put(thing(0x90, {place * 0x30 + which * 4: self.at})),
            0x18FA8: rng.choice((0, program.put(struct.pack("<I", STATISTICS_TABLE)))), 0x18FB0: self.counter})

    def large(self, of):
        first, size = of
        return self.program.put(bytes(size)) - first

    def fill(self, at, of, given):
        first, size = of
        start = at + first - calls.FRAME - calls.THINGS
        self.program.things = self.program.things[:start] + thing(size, given, first) + self.program.things[start + size:]

    def part(self, rng, name, after):
        """A part of the body: its health, and maybe affects that somebody will end."""
        most, put = rng.choice((100.0, 40.0, 100.0)), self.program.put
        affects = [rng.randrange(3) for _ in range(rng.choice((0, 1, 2)))]
        of = put(b"".join(struct.pack("<2I", kind, 7) for kind in affects) + bytes(8))
        return put(thing(0x300, {
            0: after, 0x30: of, 0x34: of + 8 * len(affects), 0x38: of + 16, 0x7C: self.body, 0x80: put(name + b"\0"),
            0x9C: most, 0xA0: rng.choice((most, 0.0, rng.uniform(0, most))), 0xD4: 4}))

    def empty(self):
        """The lists of a kit and of a body as a load and a new life find them."""
        self.program.call(EMPTIED, ecx=self.parts[0], edx=self.kit)

    def dump(self):
        program = self.program
        program.dump("kit", "a kit", KIT, esi=self.kit)
        for part in self.parts:
            program.dump("part", "a part of the body", PART_SIZE, esi=part + PART)
        program.dump("ticks", "the world's list of ticks", 0x10, esi=self.world + ITEMS_IN_USE)
        program.dump("counter", "the world's counter", 4, esi=self.counter)
        program.dump("player", "what a player will choose again", 4, esi=self.at + 0x33C)
        program.dump("inventory", "whether an inventory weighs itself again", 4, esi=self.inventory + 0x184)
        for one in self.listeners:
            program.dump("listener", "who heard", 0x18, esi=one + 8)


def some_protections(rng, player):
    """(part, kind of hit, what it lets through, the least that hurts) of a config's."""
    return [(part, rng.randrange(2), rng.uniform(0, 1), number(rng, 0.0, 5.0))
            for part in rng.sample(player.names, rng.choice((0, 1, 2, 2))) for _ in range(rng.choice((1, 1, 2)))]


class Kind:
    """What a config says of a medicine."""

    def __init__(self, rng, player):
        some = lambda *counts: rng.sample(player.names, rng.choice(counts))
        self.stack = rng.random() < 0.75
        self.influences = [(part, number(rng, 10.0, 1e-5, 0.0)) for part in some(0, 1, 2, 3)]
        self.affects = [(part, rng.randrange(3)) for part in some(0, 1, 2)]
        self.protects = some_protections(rng, player)
        self.activity = rng.choice((50, 100, 150, rng.randrange(20, 400)))
        self.share, self.delay = rng.choice((1.0, 1.0, 0.0, 0.5)), rng.choice((0, 50, 100, 120, rng.randrange(300)))


class Carried:
    """An item in a slot of its player's or nobody's, with what it keeps off the body."""

    def __init__(self, player, protects, stack, held=True):
        self.player, self.program, self.protects, self.held = player, player.program, protects, held
        self.records = self.first(b"".join(
            thing(PROTECTION, {4: self.PROTECT, 0x70: part, 0x80: hit, 0x84: lets, 0x88: least})
            for part, hit, lets, least in protects))
        entry = self.program.put(thing(ENTRY[1], {0x22A: bytes([stack])}, ENTRY[0])) - ENTRY[0]
        self.at = player.large(self.SIZE)
        player.fill(self.at, self.SIZE, {
            0: self.TABLE, 0x250: player.inventory if held else 0, 0x254: 3 if held else 23, 0x25C: entry,
            self.NODE: self.at, self.NODE + 4: self.TICK, self.NODE + 0x10: 0xFFFFFFFF, self.NODE + 0x14: b"\xFF",
            self.RECORDS: self.records, self.RECORDS + 4: bytes([len(protects)]), **self.given})
        self.program.call(self.COME, player.world, ecx=self.at)

    def first(self, made):
        return self.program.put(made) if made else 0

    def press(self, now, down=1):
        # a yes or a no is a byte: the rest of its word is whatever it was
        self.program.call(self.PRESS, 0xAB00 | down, now, ecx=self.at)

    def tick(self, passed, now):
        self.program.call(TICKED, passed, now, 1, eax=self.NODE, ecx=self.at)

    def hit(self, rng):
        put = self.program.put
        part, kind = (rng.choice(self.protects)[:2] if self.protects and rng.random() < 0.8
                      else (rng.choice(self.player.names), rng.randrange(4)))
        damage = put(struct.pack("<2f", number(rng, 5.0, 0.0), 0.5))
        self.program.call(self.PROTECT, put(thing(0x20, {0: put(part + b"\0"), 0x1C: kind})), damage, damage + 4, ecx=self.at)
        self.program.dump("damage", "a hit's damage", 8, esi=damage)

    def dump(self):
        self.program.dump(self.WHAT, f"a {self.WHAT}", self.SIZE[1], esi=self.at)
        for n in range(len(self.protects)):
            self.program.dump("protection", "a protection's next", 4, esi=self.records + n * PROTECTION + 0x68)


class Medicine(Carried):
    """A medkit as the game's constructor leaves it, or used."""
    WHAT, TABLE, SIZE, NODE, RECORDS = "medicine", 0xA1C79C, (0, 0x2D0), 0x268, 0x294
    COME, PRESS, TICK, PROTECT, SAVE, LOAD = 0x33D360, 0x33D700, 0x33D790, 0x33DB30, 0x33DBD0, 0x33DCA0

    def __init__(self, rng, player, kind, held=True):
        self.program = player.program
        self.kind = kind
        self.healed = self.first(b"".join(struct.pack("<f", rng.choice((0.0, rng.uniform(0, 1)))) for _ in kind.influences))
        count = struct.pack("<H", rng.choice((0, 1, 2, 5, 5))) if kind.stack else struct.pack("<f", rng.choice((1.0, 0.0)))
        self.given = {
            0x260: count,
            0x280: self.first(b"".join(struct.pack("<16sf", *one) for one in kind.influences)), 0x284: self.healed,
            0x288: bytes([len(kind.influences)]),
            0x28C: self.first(b"".join(struct.pack("<16sI", *one) for one in kind.affects)), 0x290: bytes([len(kind.affects)]),
            0x29C: kind.activity, 0x2A0: kind.share, 0x2A4: kind.delay, 0x2BC: WORKS,
            0x2C0: rng.choice((1.0, 0.3))}
        super().__init__(player, kind.protects, kind.stack, held)

    def renew(self, rng, now):
        """It is used in a new life."""
        self.player.empty()
        self.press(now)

    def dump(self):
        super().dump()
        if self.healed:
            self.program.dump("healed", "what a medicine healed", 4 * len(self.kind.influences), esi=self.healed)


class Tank(Carried):
    """An oxygen tank as the game's constructor leaves it, or used."""
    WHAT, TABLE, SIZE, NODE, RECORDS = "tank", 0xA1C874, (0, 0x298), 0x274, 0x28C
    COME, PRESS, TICK, PROTECT, SAVE, LOAD = 0x33E3D0, 0x33E3A0, 0x33E5D0, 0x33E6F0, 0x33E790, 0x33E7F0
    FILL, REFILL, NEEDS, SHOW = 0x33E590, 0x33E5A0, 0x33E5B0, 0x33E740

    def __init__(self, rng, player, held=True):
        self.program = player.program
        protects, capacity = some_protections(rng, player), rng.choice((60_000, 60_000, 200, rng.randrange(1, 1 << 20)))
        self.given = {
            0x230: rng.choice((0.25, 0.0, rng.uniform(0, 1.5))), 0x260: rng.choice((1.0, rng.uniform(0, 1), 1e-3)),
            0x26C: rng.choice((capacity, capacity, rng.randrange(capacity + 1), 100, 0)), 0x270: capacity}
        super().__init__(player, protects, False, held)

    def renew(self, rng, now):
        """A spawn or a crate fills it: a spawn after the lists are emptied, and then it may be put on anew."""
        if rng.random() < 0.5:
            self.player.empty()
            for _ in range(rng.choice((0, 2))):
                self.press(now)
        self.program.call(*rng.choice(((self.FILL,), (self.REFILL, 0, 0))), ecx=self.at)

    def dump(self):
        """What it is, whether a crate has something for it, and what its cell of the screen says."""
        super().dump()
        answers = self.program.put(bytes(16))
        self.program.call(self.NEEDS, 0, 0, answers, answers + 1, ecx=self.at)
        self.program.call(self.SHOW, answers + 4, ecx=self.at)
        self.program.dump("answers", "what a tank says of itself", 12, esi=answers)


def use(rng, now, items, steps, dies=0.0):
    """Their player presses, is hit, and time passes."""
    for _ in range(steps):
        one, what = rng.choice(items), rng.random()
        if what < 0.2:
            one.press(now, rng.choice((1, 1, 1, 0)))
        elif what < 0.26:
            one.renew(rng, now)
        elif what < 0.38:
            one.hit(rng)
        else:
            passed = rng.choice((50, 50, 50, 50, 120, 1, 400))
            now += passed
            if rng.random() < dies:
                one.program.write(one.player.at + 0x33C, 0)
            for each in items:
                each.tick(passed, now)
    return now


def save_and_load(player, one, other):
    """The other is what the one was: a game's own item, when it loads the world of another."""
    program = player.program
    saved = program.put(b"", 0x40)                                         # room for more than it writes
    packet = program.put(struct.pack("<4I", 0, saved, 0x40, 0))
    program.call(one.SAVE, program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)), 0, ecx=one.at)
    reader = program.put(struct.pack("<3I", saved, saved, 0x40))
    player.empty()
    program.call(one.LOAD, reader, 0, 0, ecx=other.at)
    if one.WHAT == "tank":                                                 # ours has more after the original's
        program.dump("saved", "a saved tank", 8, esi=saved)
        program.dump("saved", "the end of a saved tank", 4, esi=saved + (8 if one.held else 6))
    else:
        program.dump("saved", "a saved medicine", 0x30, esi=saved)
        program.dump("saved", "how long a saved medicine is", 4, esi=packet + 12)
        program.dump("saved", "how much a medicine reads", 4, esi=reader + 4)


def of_medicines(rng, skills=None):
    program = Program("two medicines")
    player = Player(rng, program, skills)
    medicines = [Medicine(rng, player, Kind(rng, player)) for _ in range(2)]
    now = rng.choice((0, 50, rng.randrange(1 << 30)))
    for one in medicines[:rng.choice((1, 2))]:
        one.press(now)
    use(rng, now, medicines, rng.choice((3, 5, 7)), rng.choice((0.0, 0.0, 0.1)))
    for one in medicines:
        one.dump()
    player.dump()
    return program


def of_a_saved_one(rng, skills=None):
    program = Program("a saved medicine")
    player = Player(rng, program, skills)
    kind, held = Kind(rng, player), rng.random() < 0.9
    one, other = Medicine(rng, player, kind, held), Medicine(rng, player, kind)
    now = rng.randrange(1 << 20)
    if held and rng.random() < 0.7:
        one.press(now)
        now = use(rng, now, [one], rng.choice((0, 1, 3)))
    if rng.random() < 0.5:
        other.press(now)
        now = use(rng, now, [other], rng.choice((0, 2, 4)))
    save_and_load(player, one, other)
    for each in (one, other):
        each.dump()
    player.dump()
    return program


def of_a_tank(rng, skills=None):
    program = Program("oxygen tanks")
    player = Player(rng, program, skills)
    tanks = [Tank(rng, player) for _ in range(rng.choice((1, 2, 2)))]
    for tank in tanks:
        tank.press(0)
    use(rng, 0, tanks, 10 // len(tanks) - rng.choice((0, 1, 3)), rng.choice((0.0, 0.0, 0.1)))
    for tank in tanks:
        tank.dump()
    player.dump()
    return program


def of_a_saved_tank(rng, skills=None):
    program = Program("a saved oxygen tank")
    player = Player(rng, program, skills)
    held = rng.random() < 0.9
    one, other = Tank(rng, player, held), Tank(rng, player)
    if held:
        use(rng, 0, [one], rng.choice((1, 2, 3)))
    use(rng, 0, [other], rng.choice((0, 1, 2)))
    save_and_load(player, one, other)
    for each in (one, other):
        each.dump()
    player.dump()
    return program


CHECK = Check(
    kinds=((of_medicines, 0.35), (of_a_saved_one, 0.2), (of_a_tank, 0.3), (of_a_saved_tank, 0.15)),
    own={},
    # of the word with how many things a tank keeps off, the count is the game's byte; the two after it are ours (patch 180)
    bytes=(("tank", 0x290),),
    ported=((0x2E5950, 0x2E598D), (0x33D360, 0x33D383), (0x33D390, 0x33D6FA), (0x33D700, 0x33D781), (0x33D790, 0x33DA4D),
            (0x33DA50, 0x33DAB4), (0x33DAC0, 0x33DB2D), (0x33DB30, 0x33DBCE), (0x33DBD0, 0x33DC99), (0x33DCA0, 0x33DF7E),
            (0x33E3A0, 0x33E3C6), (0x33E3D0, 0x33E3F3), (0x33E400, 0x33E587), (0x33E590, 0x33E59D), (0x33E5A0, 0x33E5AF),
            (0x33E5B0, 0x33E5CF), (0x33E5D0, 0x33E678), (0x33E680, 0x33E6ED), (0x33E6F0, 0x33E738), (0x33E740, 0x33E78C),
            (0x33E790, 0x33E7EF), (0x33E7F0, 0x33E95C)),
    entry=Medicine.TICK,
    told=1.0,
    untold=frozenset((
        0x33D408, 0x33D473, 0x33D53B, 0x33D83F, 0x33D8D3, 0x33DD52, 0x33DD85,   # a time over 2^31 ms: no medicine has one
        0x33E61D, 0x33E61F, 0x33E639, 0x33E63B, 0x33E76A, 0x33E76C,             # nor a tank
        0x33D9F2,                                                               # a player without a body
    )),
    extra=EXTRA,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 526, "the built exe's medicines and oxygen tanks are the original's")
