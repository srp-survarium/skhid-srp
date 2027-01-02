#!/usr/bin/env python3
"""Patches 517 and 518 (what a player carries, in Rust, over crates/game-core/src/supplies.rs): of the original exe and of the
built one, on this machine's CPU (calls_026g.py):

    python check_inventory_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a player with a profile and a kit, whose items say all that they are told: they come into the world, use what is at
hand, put artefacts on, carry a battery, weigh, ask an ammo crate, die and leave. Or one player's things are saved and loaded
into another's. Or it is some items of no class of their own, which wear, are filled up, saved and loaded. Compared are every
answer, the inventories, the items with how many hold each, the profile, all that was said, and what a world has of it.

Only one thing of the original is ours before: the back has no key (patch 254)."""
import struct

import calls_026g as calls
from calls_026g import BYTE, Check, Program
from check_body_026g import LOG, empty_log, logs
from check_carried_026g import HOLDER_TABLE, thing
from check_player_numbers_026g import KINDS, LINK, LIST

GIVE, SET, REMOVE, WEIGH, JOIN, PUT_DOWN, TAKE_ARTEFACT = 0x2FC5D0, 0x2FC620, 0x2FC680, 0x2FC6E0, 0x2FC7D0, 0x2FC810, 0x2FC850
DIES, PRESS, FILL_KIT, EMPTY_KIT, RESET, SAVE, LOAD = 0x2FCA50, 0x2FCAA0, 0x2FCB70, 0x2FD2D0, 0x2FE300, 0x2FE360, 0x2FE550
AT_HAND, TO_THROW, CAN_USE, USE_INFO, FILLS = 0x2FE7F0, 0x2FE8B0, 0x2F8080, 0x2F80C0, 0x2F81A0
#: an item of no class of its own, by its methods
ITEM_TABLE, GUN_TABLE = 0xA1395C, 0xA1114C
WEAR_OF_DEATH, WEAR_OF_USE, DESCRIBE, FILL, LACKS, SAVE_ITEM, LOAD_ITEM, JOIN_ITEM = (
    0x2FFC40, 0x2FFC80, 0x2FFCC0, 0x2FFCE0, 0x2FFD50, 0x2FFDF0, 0x2FFF10, 0x2FFFD0)
#: which slots are whose
SLOTS, GUNS, ROUNDS, POCKETS, WORN, BACK = 23, (7, 10), (8, 9, 11, 12, 19, 20, 21, 22), range(13, 19), (3, 0, 1, 2, 4, 5, 6), 3
#: a large thing is made without what is before the first of it that anybody reads: its first and its size
PLAYER, INVENTORY, WORLD = (0xD0, 0x690), (0xD0, 0xC0), (0x18450, 0x710)
SLOT, ARTEFACTS_AT, ARTEFACTS, SELECTED, HOLDER, CARRIED, THROWN = 0x10C, 0x168, 0x16C, 0x170, 0x174, 0x178, 0x17C
WEIGHS, DIRTY = 0x180, 0x184
#: a profile's three kits, their numbers, and what it owns
KIT_SLOTS, NUMBERS, KIT_SIZE, OWNED, RECORD, PROFILE_SIZE = 0x98, 0xF4, 0x704, 0x1568, 0xB4, 0x1568 + SLOTS * 0xB4
ARTEFACT_SLOTS, NOTHING, NONE = 14, 0xFFFF, 0xFF
#: an item: as itself and what it answers, which nobody else reads; a gun's is 10h in it
HOLDS, COUNT, ITEM_SIZE, GUN_SIZE, GUNS_ITEM = 0xD0, 0x260, 0x290, 0x620, 0x10
AS_ARTEFACT, AS_THROWN, CRATE_SAYS, ARTEFACT_ID = 0x100, 0x104, 0x108, 0x27E
LOG_SIZE = 0x1800

AT = calls.EXTRA
#: the methods of an item that says what it is told, those of a battery, and each by its place
TALKS, BATTERY, SAYS, BACK_HAS_NO_KEY = AT, AT + 0x80, AT + 0xE0, AT + 0x1D0
TELLS = {0x1C: "holder", 0x20: "dies", 0x2C: "pressed", 0x30: "taken", 0x34: "removed", 0x38: "begins", 0x3C: "reset",
         0x40: "filled", 0x44: "lacks", 0x68: "saved", 0x6C: "loaded", 0x70: "joined"}
ANSWERS = {0x28: "0x243590", 0x50: "0x300040", 0x58: "as_artefact", 0x64: "as_thrown"}
#: of a gun's own methods these are another part's
OF_A_GUN = (0x20, 0x68, 0x6C, 0x70)


def methods(slots, size):
    return "    dd " + ", ".join(str(slots.get(slot, "0")) for slot in range(0, size, 4)) + "\n"


def says(what, name, *told, gives=0):
    """What an item is told: which, how many hold it, and with what."""
    return f"{name}:\n    mov edx, esp\n    log {what}, ecx, [ecx + {HOLDS}]{''.join(f', {one}' for one in told)}\n    ret {gives}\n"


EXTRA = ("own:\n" + methods(TELLS | ANSWERS, 0x80) + methods({0x58: "battery_saved", 0x5C: "battery_loaded"}, 0x60)
         + "".join(f"    jmp {name}\nalign 16\n" for name in TELLS.values()) + f"""
times {BACK_HAS_NO_KEY - AT:#x} - ($ - own) db 0
    cmp edi, {BACK}                     ; the next slot, uncounted
    je 0x2FE837
    mov ecx, ebx
    inc ebx
    cmp ecx, [esp + 18h]
    jmp 0x2FE835
""" + logs(LOG_SIZE) + says(1, "holder") + says(2, "dies") + says(4, "taken") + says(5, "removed") + says(6, "begins") + says(7, "reset")
         + says(8, "filled", "[edx + 4]", "[edx + 8]", gives=8) + says(9, "saved", "[edx + 4]", "[edx + 8]", gives=8)
         + says(10, "loaded", "[edx + 4]", "[edx + 8]", "[edx + 12]", gives=12) + says(11, "joined", "[edx + 4]", gives=4) + f"""
pressed:                                ; a yes or a no is a byte
    mov edx, esp
    movzx eax, byte [edx + 4]
    log 3, ecx, [ecx + {HOLDS}], eax, [edx + 8]
    ret 8
lacks:                                  ; (its slot of a kit, what is owned of it, and room for both answers)
    mov edx, esp
    log 12, ecx, [edx + 4], [edx + 8]
    mov eax, [ecx + {CRATE_SAYS}]
    mov ecx, [edx + 12]
    mov [ecx], al
    mov ecx, [edx + 16]
    mov [ecx], ah
    ret 16
as_artefact: mov eax, [ecx + {AS_ARTEFACT}]
    ret
as_thrown: mov eax, [ecx + {AS_THROWN}]
    ret
battery_saved:                          ; and it is the next byte of the world
    mov edx, esp
    log 13, ecx, [edx + 4], [edx + 8]
    ret 8
battery_loaded:
    mov edx, esp
    log 14, ecx, [edx + 4], [edx + 8], [edx + 12]
    ret 12
""")


def word(rng, *often):
    return rng.choice((*often, rng.randrange(300)))


def bits(value):
    return struct.unpack("<I", struct.pack("<f", value))[0]


class Match:
    """A world with places for three players of three kits each, some batteries, and artefacts."""

    def __init__(self, rng, program):
        self.program, put = program, program.put
        self.places = put(bytes(3 * 0x30))
        self.batteries = [put(thing(0x20, {0: BATTERY, 0xC: bytes([n])})) for n in range(3)]
        self.stacks, self.lone = (put(thing(0x230, {0: struct.pack("<H", 7000 + one), 0x22A: bytes([one])})) for one in (1, 0))
        self.artefacts = [self.item(rng, 1, artefact=True, id=n) for n in range(3)]
        listed = put(struct.pack("<4I", *self.artefacts, 0))
        batteries = put(struct.pack("<3I", *self.batteries))
        first, size = WORLD
        self.at = put(thing(size, {0x18458: struct.pack("<2I", self.places, self.places + 3 * 0x30),
                                   0x18940: struct.pack("<2I", listed, listed + 16),
                                   0x18B4C: struct.pack("<2I", batteries, batteries + 12)}, first)) - first

    def item(self, rng, kind, stack=True, artefact=False, thrown=False, id=NONE, table=TALKS):
        """One that nobody has yet."""
        amount = struct.pack("<H", word(rng, 0, 1, 5)) if stack else struct.pack("<f", rng.choice((1.0, 0.0, rng.random())))
        at = self.program.put(bytes(ITEM_SIZE))
        self.program.fill(at, thing(ITEM_SIZE, {
            0: table, HOLDS: 1000, AS_ARTEFACT: at if artefact else 0, AS_THROWN: at if thrown else 0,
            CRATE_SAYS: rng.choice((0, 1, 1, 0x100, 0x101)), 0x218: rng.choice((0.0, 0.25, rng.uniform(0, 8))),
            0x234: rng.choice((0.0, 0.05, rng.random())), 0x238: rng.choice((0.0, 0.05, rng.random())), 0x24C: kind, 0x254: SLOTS,
            0x258: rng.choice((b"\1", b"\1", b"\0")), 0x25C: self.stacks if stack else self.lone, COUNT: amount,
            ARTEFACT_ID: bytes([id])}))
        return at

    def gun(self, rng, rounds):
        """One that takes the kinds in these slots, or none: its item."""
        at, put = self.program.put(bytes(GUN_SIZE)), self.program.put
        chamber = rng.choice((0, 1))
        self.program.fill(at, thing(GUN_SIZE, {
            GUNS_ITEM: GUN_TABLE, 0xE0: 1000, 0x228: rng.uniform(0, 8), 0x25C: 2, 0x264: SLOTS, 0x268: b"\1", 0x26C: self.lone,
            0x270: rng.random(), 0x5AC: put(struct.pack(f"<{len(rounds) or 1}I", *(rounds or [SLOTS]))),
            0x5B0: bytes((len(rounds), rng.randrange(len(rounds) or 1))), 0x5E4: bytes((30, rng.choice((0, 5, 30)))),
            0x5F0: bytes((chamber, chamber & rng.choice((0, 1))))}))
        return at + GUNS_ITEM


class Carrier:
    """A player of a place in a match with what they have, and what they own of it."""

    def __init__(self, rng, match, place, artefacts=None, owns=True):
        self.program, self.match, put = match.program, match, match.program.put
        self.kit, self.at, self.inventory = rng.randrange(3), self.large(PLAYER), self.large(INVENTORY)
        self.items = [0] * SLOTS
        kinds = [slot for slot in ROUNDS if rng.random() < 0.6]
        for slot in kinds:
            self.items[slot] = match.item(rng, 0)
        self.guns = {}
        for slot in GUNS:
            if rng.random() < 0.8:
                takes = rng.sample(kinds, min(len(kinds), rng.choice((0, 1, 1, 2))))
                self.guns[slot] = takes
                self.items[slot] = match.gun(rng, takes)
        self.first = rng.randrange(13, 19) if artefacts is None else 19 - artefacts
        for slot in range(13, self.first):
            if rng.random() < 0.8:
                self.items[slot] = match.item(rng, rng.choice((0, 1, 1)), rng.random() < 0.8, thrown=rng.random() < 0.4)
        for slot in WORN:
            if rng.random() < 0.6:
                # what is on the back and has a key is a tank
                self.items[slot] = match.item(rng, rng.choice((0, 0, 1)), rng.random() < 0.2)
        self.profile = put(self.a_profile(rng)) if owns else 0
        self.numbers = self.profile + NUMBERS + self.kit * KIT_SIZE
        first, _ = PLAYER
        self.program.fill(self.at + first, thing(PLAYER[1], {
            0xD0: 1000, 0x108: HOLDER_TABLE, 0x10C: self.inventory, 0x114: bytes((place, self.kit)), 0x120: match.at,
            0x6B8: self.profile}, first))
        self.program.fill(match.places + place * 0x30 + self.kit * 4, struct.pack("<I", self.at))
        selected = rng.choice([slot for slot in range(SLOTS) if self.items[slot]] or [0])
        first, _ = INVENTORY
        self.program.fill(self.inventory + first, thing(INVENTORY[1], {
            0xD0: 1000, 0x108: match.at, SLOT: struct.pack(f"<{SLOTS}I", *self.items), SELECTED: selected,
            HOLDER: self.at + 0x108, CARRIED: rng.choice((0, 0, *match.batteries)), THROWN: rng.choice((SLOTS, 13, 18)),
            WEIGHS: rng.uniform(0, 50), DIRTY: rng.choice((b"\0", b"\1"))}, first))
        self.artefact_slots = 0
        for slot, item in enumerate(self.items):
            if item:
                self.program.fill(item + 0x248, struct.pack("<I", match.at))
                self.program.fill(item + 0x250, struct.pack("<2I", self.inventory, slot))
        for slot, takes in self.guns.items():
            weapon = self.items[slot] - GUNS_ITEM
            chosen = struct.unpack_from("<B", self.program.things, weapon + 0x5B1 - calls.FRAME - calls.THINGS)[0]
            self.program.fill(weapon + 0x538, struct.pack("<I", self.items[takes[chosen]] if takes else 0))

    def large(self, of):
        first, size = of
        return self.program.put(bytes(size)) - first

    def a_profile(self, rng):
        """What they own, in no order, and the kits, of which one has what they have in its slots."""
        made, owned = bytearray(PROFILE_SIZE), rng.sample(range(SLOTS), SLOTS)
        for kit in range(3):
            for slot in range(SLOTS):
                has = self.items[slot] and (slot in GUNS or rng.random() < 0.95) if kit == self.kit else rng.random() < 0.5
                wants = word(rng, 0, 1, 5, 90)
                struct.pack_into("<2H", made, KIT_SLOTS + kit * KIT_SIZE + slot * 4, owned[slot] if has else NOTHING, wants)
            numbers = [0.0] * KINDS
            numbers[ARTEFACT_SLOTS] = rng.choice((0.0, 1.0, 2.0, 3.0, 2.75, 7.0))
            lists = b"".join(struct.pack("<4I2H", 0, 0, 0, 0, 1, 0) for _ in range(KINDS))
            at = NUMBERS + kit * KIT_SIZE
            made[at:at + 4 * KINDS + LIST * KINDS] = struct.pack(f"<{KINDS}f", *numbers) + lists
        for slot, place in enumerate(owned):
            stack = slot not in GUNS and slot not in WORN
            struct.pack_into("<2IH", made, OWNED + place * RECORD, 0, 0, 0)
            stock = word(rng, 0, 1, 1000) if stack or rng.random() < 0.1 else rng.choice((0, 1_000_000, rng.randrange(1_000_001)))
            struct.pack_into("<I", made, OWNED + place * RECORD + 8, stock)
        return bytes(made)

    def call(self, fn, *args, **held):
        return self.program.call(fn, *args, **held)

    def begins(self, rng):
        """They come into the world."""
        for _ in range(rng.choice((0, 0, 1, 2))):
            self.call(LINK, ecx=self.program.put(struct.pack("<2IIf", 0, 0, ARTEFACT_SLOTS, rng.choice((1.0, 0.5)))), edx=self.numbers)
        # al is the kit: the rest of eax is whatever it was
        self.call(FILL_KIT, self.profile, eax=0xAB00 | self.kit, edi=self.inventory)

    def leaves(self):
        self.call(EMPTY_KIT, self.inventory, self.profile, eax=0xAB00 | self.kit)

    def weighs(self):
        self.program.gives(self.call(WEIGH, esi=self.inventory), "whether it weighs otherwise", BYTE)

    def at_a_crate(self, rng):
        put = self.program.put
        crate = put(thing(0x58, {0x54: 2}))
        asks = put(struct.pack("<11I", self.at, *[0] * 10))
        self.program.gives(self.call(CAN_USE, asks, ecx=crate), "whether a crate has any")
        # and which of its three texts: that they lack nothing is not that they own no more
        self.program.gives(self.call(USE_INFO, asks, ecx=crate), "what a crate says")
        if rng.random() < 0.7:
            self.call(FILLS, self.at + 0x108, ecx=crate)

    def answers(self, rng):
        for key in range(rng.choice((3, 9))):
            self.program.gives(self.call(AT_HAND, self.inventory, key), f"the slot of key {key}")
        self.program.gives(self.call(TO_THROW, self.inventory), "the slot of what is thrown")

    def with_artefacts(self, rng, count):
        """Those slots are theirs from now on, some with an artefact that they had before."""
        self.program.fill(self.inventory + ARTEFACTS_AT, struct.pack("<IB", self.inventory + SLOT + 4 * self.first, count))
        self.artefact_slots = count
        for slot in range(self.first, self.first + count):
            if rng.random() < 0.6:
                one = self.items[slot] = self.match.item(rng, rng.choice((0, 1, 1)), artefact=True, id=rng.randrange(3))
                self.program.fill(self.inventory + SLOT + 4 * slot, struct.pack("<I", one))
                self.program.fill(one + 0x248, struct.pack("<3I", self.match.at, 1, self.inventory) + struct.pack("<I", slot))

    def dump(self):
        keep = self.program.keep
        keep("inventory", "an inventory", self.inventory + INVENTORY[0], INVENTORY[1])
        keep("player", "a player", self.at + PLAYER[0], 0x70)
        if self.profile:
            keep("profile", "a profile", self.profile, PROFILE_SIZE)
        for slot, item in enumerate(self.items):
            if slot in GUNS and item:
                keep("gun", "a gun", item - GUNS_ITEM, GUN_SIZE)
            elif item:
                keep("item", "an item", item, ITEM_SIZE)


def told(program, match):
    for one in match.artefacts:
        program.keep("item", "an artefact", one, ITEM_SIZE)
    program.dump("told", "all that is told", LOG_SIZE, esi=LOG)
    return program


def of_a_life(rng):
    """A player comes into the world, asks a crate and leaves."""
    program = Program("a life")
    match = Match(rng, program)
    carrier = Carrier(rng, match, rng.randrange(3))
    if rng.random() < 0.9:
        carrier.begins(rng)
    for _ in range(rng.choice((1, 2, 3))):
        what = rng.random()
        if what < 0.4:
            carrier.weighs()
        elif what < 0.8:
            carrier.at_a_crate(rng)
        elif what < 0.9:
            carrier.answers(rng)
        else:
            carrier.call(DIES, eax=carrier.inventory)
    if rng.random() < 0.6:
        carrier.leaves()
    carrier.dump()
    return told(program, match)


def of_the_slots(rng):
    """Things come into the slots and go out of them, and their keys are pressed."""
    program = Program("the slots")
    match, put = Match(rng, program), program.put
    count = rng.choice((1, 2, 3))
    carrier = Carrier(rng, match, rng.randrange(3), count)
    carrier.with_artefacts(rng, count)
    there = {slot for slot, item in enumerate(carrier.items) if item}
    free = [match.item(rng, rng.choice((0, 1, 2)), rng.random() < 0.7, thrown=rng.random() < 0.5) for _ in range(2)]
    artefacts = [match.item(rng, 1, artefact=True, id=n) for n in range(2)]
    inventory, now = carrier.inventory, rng.randrange(1 << 30)
    for _ in range(rng.choice((6, 10, 14))):
        what = rng.random()
        if what < 0.1 and free:
            slot = rng.choice((*POCKETS[:19 - 13 - count], *WORN))
            carrier.call(SET, put(struct.pack("<I", free.pop())), esi=inventory, edi=slot)
            there.add(slot)
        elif what < 0.2 and there:
            slot = rng.choice(sorted(there))
            # of the artefacts' slots nobody here knows any more which are taken; and a gun's rounds stay as long as the gun
            if (slot < carrier.first or slot >= 19) and not any(slot in takes for takes in carrier.guns.values()):
                there.discard(slot)
                carrier.call(REMOVE, esi=inventory, eax=slot)
        elif what < 0.34 and artefacts:
            carrier.call(TAKE_ARTEFACT, put(struct.pack("<I", artefacts.pop())), eax=inventory)
        elif what < 0.6:
            now += 50
            pressed = 0xAB00 | rng.choice((0, 1, 1))
            program.gives(carrier.call(PRESS, rng.randrange(SLOTS), pressed, now, edi=inventory), "whether anything is there", BYTE)
        elif what < 0.68:
            carrier.weighs()
        elif what < 0.76:
            carrier.answers(rng)
        elif what < 0.82:
            carrier.call(PUT_DOWN, ecx=inventory)
        elif what < 0.87:
            carrier.call(DIES, eax=inventory)
        elif what < 0.92:
            carrier.call(RESET, eax=inventory)
        elif what < 0.96:
            carrier.call(GIVE, ecx=inventory, eax=carrier.at)
        else:
            carrier.call(JOIN, match.at, eax=inventory)
    if rng.random() < 0.1:
        carrier.call(GIVE, ecx=inventory, eax=0)
    carrier.dump()
    for one in (*free, *artefacts):
        program.keep("item", "an item", one, ITEM_SIZE)
    return told(program, match)


def a_writer(program, room):
    """A world's writer, where it writes, and how much it has written."""
    saved = program.put(bytes(room))
    packet = program.put(struct.pack("<4I", 0, saved, room, 0))
    return program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)), saved, packet + 12


def of_a_world(rng):
    """One's things are saved, and loaded into another's."""
    program = Program("a world")
    match = Match(rng, program)
    counts = rng.choice((0, 1, 2, 3)), rng.choice((0, 1, 2, 3))
    # what they own is nobody's concern here
    one, other = (Carrier(rng, match, place, count, owns=False) for place, count in enumerate(counts))
    for carrier, count in zip((one, other), counts):
        if count:
            carrier.with_artefacts(rng, count)
    effects, context = rng.choice((0, 0x1234)), rng.randrange(1 << 32)
    writer, saved, wrote = a_writer(program, 0x40)
    one.call(SAVE, effects, eax=one.inventory, edi=writer)
    reader = program.put(struct.pack("<3I", saved, saved, 0x40))
    other.call(LOAD, effects, context, eax=other.inventory, esi=reader)
    other.dump()
    one.program.keep("inventory", "an inventory", one.inventory + INVENTORY[0], INVENTORY[1])
    program.keep("saved", "what a world has", saved, 0x40)
    program.dump("saved", "how much it has", 4, esi=wrote)
    program.dump("saved", "how much is read", 4, esi=reader + 4)
    return told(program, match)


def of_items(rng):
    """Some of no class of their own."""
    program = Program("items")
    match, put = Match(rng, program), program.put
    carrier = Carrier(rng, match, rng.randrange(3), 0)
    answers = put(bytes(16))
    items = [match.item(rng, rng.choice((0, 1)), rng.random() < 0.6, table=ITEM_TABLE) for _ in range(4)]
    for one in items[:3]:
        program.call(0x243590, carrier.inventory, rng.randrange(SLOTS), ecx=one)
        program.call(JOIN_ITEM, match.at, ecx=one)
    for _ in range(rng.choice((6, 12))):
        one, what = rng.choice(items), rng.random()
        kit, owned = put(struct.pack("<2H", 3, word(rng, 0, 5, 90))), put(thing(0x10, {8: word(rng, 0, 1, 1000)}))
        if what < 0.2:
            program.call(rng.choice((WEAR_OF_DEATH, WEAR_OF_USE)), ecx=one)
        elif what < 0.3:
            program.call(DESCRIBE, answers, ecx=one)
            program.dump("answers", "what an item is", 8, esi=answers)
        elif what < 0.6:
            program.call(FILL, kit, owned, ecx=one)
            program.keep("owned", "what is owned of an item", owned, 0x10)
        elif what < 0.8:
            program.call(LACKS, kit, owned, answers + 8, answers + 9, ecx=one)
            program.dump("answers", "what a crate has for an item", 4, esi=answers + 8)
        else:
            writer, saved, wrote = a_writer(program, 0x10)
            program.call(SAVE_ITEM, writer, 0, ecx=one)
            reader = put(struct.pack("<3I", saved, saved, 0x10))
            stacks = [other for other in items[:3] if program.things[other + 0x25C - calls.FRAME - calls.THINGS:][:4]
                      == program.things[one + 0x25C - calls.FRAME - calls.THINGS:][:4]]
            if stacks:
                program.call(LOAD_ITEM, reader, 0, 0, ecx=rng.choice(stacks))
                program.dump("saved", "how much is read", 4, esi=reader + 4)
            program.keep("saved", "what a world has of an item", saved, 0x10)
            program.dump("saved", "how much it has", 4, esi=wrote)
    for one in items:
        program.keep("item", "an item of no class of its own", one, ITEM_SIZE)
    program.keep("inventory", "an inventory", carrier.inventory + INVENTORY[0], INVENTORY[1])
    return program


def jumps(at, to, size):
    """The code at `at` goes on at `to`."""
    return (b"\xE9" + struct.pack("<i", to - at - 5)).ljust(size, b"\x90")


CHECK = Check(
    kinds=((of_a_life, 0.35), (of_the_slots, 0.35), (of_a_world, 0.15), (of_items, 0.15)),
    own={},
    ported=((0x2FC5D0, 0x2FC611), (0x2FC620, 0x2FC67E), (0x2FC680, 0x2FC6D8), (0x2FC6E0, 0x2FC7CB), (0x2FC7D0, 0x2FC80D),
            (0x2FC810, 0x2FC844), (0x2FC850, 0x2FCA4B), (0x2FCA50, 0x2FCA98), (0x2FCAA0, 0x2FCB6B), (0x2FCB70, 0x2FD2C6),
            (0x2FD2D0, 0x2FDC08), (0x2FDC10, 0x2FDF42), (0x2FDF50, 0x2FE2F6), (0x2FE300, 0x2FE35B), (0x2FE360, 0x2FE544),
            (0x2FE550, 0x2FE7E7), (0x2FE7F0, 0x2FE8A7), (0x2FE8B0, 0x2FE91C), (0x2FFC40, 0x2FFC74), (0x2FFC80, 0x2FFCB4),
            (0x2FFCC0, 0x2FFCDE), (0x2FFCE0, 0x2FFD47), (0x2FFD50, 0x2FFD9C), (0x2FFDF0, 0x2FFF05), (0x2FFF10, 0x2FFFCC),
            (0x2FFFD0, 0x2FFFDD)),
    entry=SET,
    told=1.0,
    untold=frozenset((
        0x2FC958, 0x2FC9FC, 0x2FE75E,                                           # what a slot had that was emptied before
        0x2FCB57,                                                               # no item is one that is gone
        0x2FCBFB, 0x2FCFE4, 0x2FD028, 0x2FD06C, 0x2FD0B0, 0x2FD0F4, 0x2FD138, 0x2FD17C,    # over 2^31 millionths of a thing
        0x2FCCB0, 0x2FCD2A, 0x2FCDA4, 0x2FCE1E, 0x2FCEAA, 0x2FCF20, 0x2FCF96, 0x2FD4D2, 0x2FD696, 0x2FDE68,   # it weighs
                                                                                # itself again in any case
        0x2FD55B, 0x2FD56E, 0x2FD58D, 0x2FD5A4, 0x2FD61B,                       # the line for the log before it ends
    )),
    setup=empty_log(LOG_SIZE),
    extra=EXTRA,
    patched=((0x2FE82E, bytes.fromhex("8bcb433b4c2418"), jumps(0x2FE82E, BACK_HAS_NO_KEY, 7)),),
    both=tuple((GUN_TABLE + slot, struct.pack("<I", SAYS + 16 * list(TELLS).index(slot))) for slot in OF_A_GUN),
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 517, "what the built exe's players carry is the original's")
