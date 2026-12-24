#!/usr/bin/env python3
"""Patch 425 (departed): what a place had left when its player went is noted
in every game, carried in the world while he is away and given back at his
return, before the tick's spawn (docs/notes/client_patch.md).

    python check_departed_026g.py <original survarium.exe>

Requires Python `unicorn`. Runs the game's own code on made-up objects, in
the original exe and in the build: game_world_core::on_player_left_match
(0x2D2040) and on_player_entered_match (0x2D1EF0), whole, with one rule in
the core, which stands for the respawn rule: told of the leave, it does what
the player's removal does (the kit's rest back onto the profile's items);
and the statistics' serialize (0x2F5AC0) and deserialize (0x2F5BE0), whole.

1. A game that was there and one that loaded the match while the place was
   out have the same of the place after its entry: the kit it was in, its
   items' amounts and wear, the fields a gun keeps, a Metro gun's pressure
   and heat (patch 420), the grenade slot, its record, and the next world. In
   the original they differ.
2. It is given back before any rule hears of the entry, whatever the game
   had of the place meanwhile, to that place alone; the note is gone then.
3. A rollback to a world of before the entry, or of before the leave, plays
   it again; a leave told again while the place is out changes nothing.
4. In a match whose world came without the notes (a recording of before)
   nothing is noted, nothing given back, and no block written.
5. Every other byte of the game's objects, every register and the stack are
   the original's; a place past the match's end is left alone.
"""
import random
import struct
import sys

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_ESI,
                               UC_X86_REG_ESP)

import check_weapon_stats_026g as stats
import patch_026g as base

ENTERED, LEFT = 0x2D1EF0, 0x2D2040       # stdcall (core, place, time), ret 0Ch
EVENT_NODE = 0x2D4350                    # the input events' pool: a node in eax; ret
WEAPON_VTABLE = 0xA04174
# patch 420's Metro guns: weapon_core's constructor's entry, the serialize's and deserialize's points, a config's look-ups
GUN_MADE, GUN_MADE_AFTER = 0x2DF0D0, 0x2DF0D5
GUN_SAVE, GUN_SAVE_AFTER = 0x2E3209, 0x2E3210
GUN_LOAD, GUN_LOAD_AFTER = 0x2E3594, 0x2E359B
CONFIG_CHILD, CONFIG_HAS = 0x0F6B10, 0x0F6C00    # EAX the node, the name in EDI / in ESI; ret
CLOCKWORK, WOUND = 3, bytes([204, 0, 0])         # the Gatling's kind; its spring wound, no spin, no heat
CORE, COUNT, KITS = stats.CORE, stats.COUNT, stats.KITS
MORE, MORE_SIZE = 0x31000000, 0x200000
PROFILES = MORE                          # 5000h a place
GUNS = MORE + 0x100000                   # 800h a gun: two a kit
RULES, RULE, RULE_VTABLE = MORE + 0x1F0000, MORE + 0x1F0100, MORE + 0x1F0200
TOLD_ENTERED, TOLD_LEFT = MORE + 0x1F1000, MORE + 0x1F1010     # the rule's slots +20h and +24h
EVENT_NODES, CONFIG = MORE + 0x1F2000, MORE + 0x1F0800
GRENADE_SLOT, NO_GRENADE = 0x17C, 0x17   # the inventory's chosen grenade set's slot, and of none
ITEM_COUNT, ITEMS, ITEM_SIZE, AMOUNT = 0x1564, 0x1568, 0xB4, 8
SLOTS = (7, 10)
# Patch 10's fields and m_last_tick_time_in_ms: what a gun keeps through its player's lives
FRESH = {0x5A4: b"\xFF" * 4, **{offset: value.to_bytes(size, "little") for offset, size, value in base.KIT_STATE_FIELDS}}
RECORD = 29
NONE = bytes([8]) + bytes(RECORD - 1)    # a record of no drop (weapon_pickup::Record::EMPTY)
# place 4's gun of its second kit's slot 7, held there, lying alone: an open drop
DROP = bytes([8, 1 | 1 << 3]) + bytes(RECORD - 3) + bytes([5 | 1 << 5])
NATIVE = 46                              # patch 165's two tables of no entries


class Game(stats.Run):
    """A game with a profile and six guns a place, in a match of `places`."""

    def __init__(self, data, places=COUNT, items=9):
        super().__init__(data)
        self.told, self.removed, self.count = [], {}, items
        self.emu.mem_map(MORE, MORE_SIZE, UC_PROT_ALL)
        self.emu.mem_write(TOLD_ENTERED, b"\xC2\x08\x00")
        self.emu.mem_write(TOLD_LEFT, b"\xC2\x08\x00")
        for at in (TOLD_ENTERED, TOLD_LEFT):
            self.emu.hook_add(UC_HOOK_CODE, self.rule, begin=at, end=at)
        self.emu.hook_add(UC_HOOK_CODE, self.event_node, begin=EVENT_NODE, end=EVENT_NODE)
        self.word(RULES, RULE)
        self.word(RULE, RULE_VTABLE)
        self.word(RULE_VTABLE + 0x20, TOLD_ENTERED)
        self.word(RULE_VTABLE + 0x24, TOLD_LEFT)
        self.word(CORE + 0x18824, RULES)
        self.word(CORE + 0x18828, RULES + 4)
        self.word(CORE + 0x1845C, stats.PLACES + 0x30 * places)
        # the roster's first event (its mask, time 0), which every later one follows
        self.nodes, self.clock = 0, 0
        self.word(EVENT_NODES + 8, (1 << COUNT) - 1)
        for offset, value in ((0, 1), (4, EVENT_NODES), (8, EVENT_NODES)):
            self.word(CORE + 0x12280 + offset, value)
        for place in range(COUNT):
            self.word(stats.PLACES + 0x30 * place + 0x28, CORE)
            self.emu.mem_write(stats.PLACES + 0x30 * place + 0x2C, bytes([place]))
            self.emu.mem_write(PROFILES + 0x5000 * place + ITEM_COUNT, bytes([items]))
            for index in range(items + 3):
                self.amount(place, index, 100_000 + index)     # as a profile is made
            for kit in range(KITS):
                player = self.read(stats.PLACES + 0x30 * place + 4 * kit)
                self.word(player + 0x6B8, PROFILES + 0x5000 * place)
                for number, slot in enumerate(SLOTS):
                    gun = self.gun(place, kit, number)
                    self.word(gun, WEAPON_VTABLE)
                    for offset, value in FRESH.items():
                        self.emu.mem_write(gun + offset, value)
                    self.word(self.read(player + 0x10C) + 0x10C + 4 * slot, gun + 0x10)
                self.word(self.read(player + 0x10C) + GRENADE_SLOT, NO_GRENADE)
        self.word(CORE + 0x18FD8, (1 << COUNT) - 1)
        # a weapon config {parameters: {mechanism_kind: 3}}: the root, its table, the number
        for index, (value, kind) in enumerate(((0, 3), (0, 3), (CLOCKWORK, 1))):
            self.emu.mem_write(CONFIG + 0x20 * index, struct.pack("<I16xHH", value, kind, 0))
        self.children = {(CONFIG, b"parameters"): CONFIG + 0x20, (CONFIG + 0x20, b"mechanism_kind"): CONFIG + 0x40}
        for at in (CONFIG_CHILD, CONFIG_HAS):
            self.emu.hook_add(UC_HOOK_CODE, self.config, begin=at, end=at)

    def config(self, emu, address, *_):
        name = self.text(emu.reg_read(UC_X86_REG_EDI if address == CONFIG_CHILD else UC_X86_REG_ESI))
        child = self.children.get((emu.reg_read(UC_X86_REG_EAX), name), 0)
        emu.reg_write(UC_X86_REG_EAX, child if address == CONFIG_CHILD else int(child != 0))
        self.ret(emu)

    def metro(self, gun):
        """The gun is a Clockwork Gatling: the game's constructor is entered with its config."""
        self.call(GUN_MADE, {}, stop=GUN_MADE_AFTER, pushed=None, frame={4: struct.pack("<III", gun, CONFIG, 0)})

    def spring(self, gun, value=None):
        """Its pressure, spin and heat, as a world has them; `value` loaded first."""
        if value is not None:
            self.emu.mem_write(stats.STREAM, value)
            for offset, word in ((0, stats.STREAM), (4, stats.STREAM), (8, len(value))):
                self.word(stats.READER + offset, word)
            self.call(GUN_LOAD, {UC_X86_REG_EDI: gun, UC_X86_REG_EBX: stats.READER}, stop=GUN_LOAD_AFTER, pushed=None, frame={})
            self.emu.mem_write(stats.STREAM, bytes(len(value)))
            self.emu.mem_write(stats.READER, bytes(12))
        self.written = bytearray()
        self.call(GUN_SAVE, {UC_X86_REG_EBX: gun, UC_X86_REG_ESI: stats.WRITER}, stop=GUN_SAVE_AFTER, pushed=None, frame={})
        return bytes(self.written)

    def grenades(self, place, slot=None):
        """The grenade slots of the place's kits; `slot` put into each first."""
        at = [self.read(self.read(stats.PLACES + 0x30 * place + 4 * kit) + 0x10C) + GRENADE_SLOT for kit in range(KITS)]
        for each in at if slot is not None else ():
            self.word(each, slot)
        return [self.read(each) for each in at]

    def gun(self, place, kit, number):
        return GUNS + 0x800 * (2 * (KITS * place + kit) + number)

    def amount(self, place, index, value=None):
        at = PROFILES + 0x5000 * place + ITEMS + ITEM_SIZE * index + AMOUNT
        if value is not None:
            self.word(at, value)
        return self.read(at)

    def amounts(self, place):
        return [self.amount(place, index) for index in range(self.count)]

    def worn(self, place):
        """The kit the place is in."""
        return self.read(stats.PLACES + 0x30 * place + 0xC, 1)[0]

    def use(self, place, seed, kit=1):
        """The place plays in `kit`: its guns' kept fields and the rest of them are some values."""
        self.kit(place, kit)
        draw = random.Random(seed)
        for kit in range(KITS):
            for number in range(2):
                gun = self.gun(place, kit, number)
                for offset, value in FRESH.items():
                    self.emu.mem_write(gun + offset, draw.randbytes(len(value)))
                self.emu.mem_write(gun + 0x700, draw.randbytes(16))

    def guns(self, place):
        """What each of the place's guns keeps."""
        return [[self.read(self.gun(place, kit, number) + offset, len(value)) if len(value) != 4 else
                 bytes(self.emu.mem_read(self.gun(place, kit, number) + offset, 4)) for offset, value in FRESH.items()]
                for kit in range(KITS) for number in range(2)]

    def event_node(self, emu, *_):
        self.nodes += 1
        node = EVENT_NODES + 0x20 * self.nodes
        emu.mem_write(node, bytes(0x20))
        emu.reg_write(UC_X86_REG_EAX, node)
        self.ret(emu)

    def rule(self, emu, address, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        place, time = self.read(sp + 4) & 0xFF, self.read(sp + 8)
        assert emu.reg_read(UC_X86_REG_ECX) == RULE
        self.told.append((address, place, time))
        if address == TOLD_LEFT:
            for index, value in self.removed.get(place, {}).items():
                self.amount(place, index, value)
        else:
            self.at_entry = (self.worn(place), self.amounts(place), self.guns(place))

    def load(self, world):
        """The world deserialized, read to its end; the stream it came in is no part of the game's objects."""
        assert self.deserialize(world) == len(world)
        self.emu.mem_write(stats.STREAM, bytes(len(world) + 16))
        self.emu.mem_write(stats.READER, bytes(12))

    def turn(self, start, place):
        """The core told of the leave or the entry, a second after the last: the registers and the game's bytes after."""
        was, self.clock = self.read(CORE + 0x18FD8), self.clock + 1000
        registers, data = self.call(start, {}, (CORE, 0xABCD0000 | place, self.clock))
        bit = 1 << place
        assert self.read(CORE + 0x18FD8) == (was | bit if start == ENTERED else was & ~bit)
        assert self.told[-1] == (TOLD_ENTERED if start == ENTERED else TOLD_LEFT, place, self.clock)
        return registers, data + self.read(MORE, MORE_SIZE)

    def leave(self, place, rest=None):
        """The place leaves; its removal puts `rest` back onto its items ({item: amount after it})."""
        self.removed = {place: rest or {}}
        return self.turn(LEFT, place)

    def enter(self, place):
        return self.turn(ENTERED, place)


def note(place, record, amounts, kit=1):
    return bytes([place, kit]) + record + bytes([len(amounts)]) + struct.pack(f"<{len(amounts)}I", *amounts)


def notes(world, native):
    """What patch 425 wrote into a world, after the original's section and patch 165's two empty tables."""
    rest = world[native + NATIVE:]
    version, length = struct.unpack_from("<BH", rest)
    assert version == 1 and length == len(rest) - 3, rest[:16].hex()
    return rest[3:]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    built, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                          open(base.late_join_bin(), "rb").read())
    built = bytes(built)

    # A match: place 4 has used and worn things, leaves with the rest of its kit, a game loads, it is back.
    used = {1: 99_990, 2: 0x3F2B851F, 5: 0, 8: 12}
    rest = {1: 99_995, 5: 3}
    left = [used.get(index, 100_000 + index) for index in range(9)]
    left[1], left[5] = rest[1], rest[5]
    for data, same in ((built, True), (original, False)):
        there = Game(data)
        there.construct()
        native = len(there.serialize()) - (NATIVE + 3 if same else 0)
        for index, value in used.items():
            there.amount(4, index, value)
        there.use(4, 1)
        there.grenades(4, 5)
        spring = there.gun(4, 1, 0)
        there.metro(spring)
        assert there.spring(spring, bytes([90, 60, 33])) == (bytes([90, 60, 33]) if same else b"")
        before = there.serialize()
        there.leave(4, rest=rest)
        away = there.serialize()
        newcomer = Game(data)
        newcomer.construct()
        newcomer.metro(spring)
        newcomer.load(away)
        newcomer.word(CORE + 0x18FD8, there.read(CORE + 0x18FD8))
        for game in (there, newcomer):
            game.enter(4)
        assert there.amounts(4) == left and (newcomer.amounts(4) == left) == same
        assert (there.guns(4) == newcomer.guns(4)) == same and there.worn(4) == 1 and newcomer.worn(4) == int(same)
        assert there.serialize() == newcomer.serialize()
        assert (there.grenades(4) == newcomer.grenades(4)) == same and newcomer.grenades(4) == [NO_GRENADE] * 3
        if same:
            assert there.spring(spring) == newcomer.spring(spring) == WOUND
            assert notes(before, native) == b"" == notes(there.serialize(), native)
            assert notes(away, native) == note(4, NONE, left)
            assert there.guns(4) == [list(FRESH.values())] * 6
            for game in (there, newcomer):
                assert game.at_entry == (1, left, there.guns(4)), "given back before the rules hear of the entry"
    print("ok a place comes back in the same kit with the same amounts, wear, guns (a Gatling's spring and heat too) and no "
          "grenade chosen to a game that was there and to one that loaded while it was out; in the original the second has "
          "it as new")

    # Whatever a game has of the place meanwhile (a rollback past the leave leaves an earlier state): the note.
    there = Game(built)
    there.construct()
    native = len(there.serialize()) - NATIVE - 3
    others = {place: there.amounts(place) for place in range(COUNT) if place != 4}
    kept = there.guns(5)
    there.use(4, 9), there.use(5, 2)
    worn = there.guns(5)
    there.leave(4, rest=rest)
    away, noted = there.serialize(), there.amounts(4)
    there.amount(4, 0, 5), there.amount(4, 1, 6), there.use(4, 3, kit=2)
    there.leave(4, rest={3: 1})                    # told again while it is out
    assert there.serialize() == away
    there.enter(4)
    assert there.amounts(4) == noted and there.guns(4) == kept and there.worn(4) == 1
    assert {place: there.amounts(place) for place in others} == others and there.guns(5) == worn != kept
    print("ok the note alone counts, for that place alone; a leave told again changes nothing")

    # A rollback to before the entry, and to before the leave with other rests.
    there.amount(4, 0, 7), there.use(4, 4, kit=0)
    there.load(away)
    assert there.serialize() == away
    there.enter(4)
    assert there.amounts(4) == noted and there.guns(4) == kept and there.worn(4) == 1
    in_the_match = there.serialize()
    assert notes(in_the_match, native) == b""
    there.leave(4, rest={0: 1})
    there.load(in_the_match)
    there.leave(4, rest={0: 2})
    there.amount(4, 0, 9)
    there.enter(4)
    assert there.amounts(4) == [2] + noted[1:]
    print("ok a rollback has its world's notes: the entry, and the leave, are played again")

    # A drop goes with the place: the world's record at the entry is what the next leave notes. Two places out.
    tail = [1, 2, 3, 4, 5, 6, 7, 8, 9]
    out = in_the_match[:native + NATIVE] + bytes([1]) + struct.pack("<H", 2 * (32 + 36)) \
        + note(4, DROP, tail) + note(17, NONE, tail[::-1], kit=2)
    there.load(out)
    assert there.serialize() == out
    there.enter(4)
    assert there.amounts(4) == tail and notes(there.serialize(), native) == note(17, NONE, tail[::-1], kit=2)
    there.leave(4)
    assert there.serialize() == out
    there.enter(17), there.enter(4)
    assert there.amounts(17) == tail[::-1] and there.worn(17) == 2 and notes(there.serialize(), native) == b""
    # A note of another count of items is of no profile here: the items stay, the rest is given back.
    out = in_the_match[:native + NATIVE] + bytes([1]) + struct.pack("<H", 32 + 8) + note(4, DROP, [1, 2])
    there.use(4, 5)
    there.load(out)
    there.enter(4)
    assert there.amounts(4) == tail and there.guns(4) == kept
    there.leave(4)
    assert notes(there.serialize(), native) == note(4, DROP, tail)
    print("ok its open drop is noted and given back with it; two places out at once; a note of another profile's "
          "items changes no item")

    # A match whose world has none (recorded before the patch): the original's bytes in everything.
    games = []
    for data in (original, built):
        game = Game(data)
        game.construct()
        game.use(4, 6)
        games.append(game)
    stock, game = games
    older = stock.serialize()
    tables = older + bytes([1, COUNT, 0]) + bytes(COUNT) + bytes([1, COUNT, 0]) + bytes(COUNT)
    for world, written in ((older, older), (tables, tables)):
        game.load(world), stock.load(older)
        steps = []
        for run in games:
            steps.append([run.leave(4, rest), run.enter(4), run.enter(4), run.leave(9), run.enter(9)])
        for index, ((regs, data), (stock_regs, stock_data)) in enumerate(zip(steps[1], steps[0])):
            assert regs == stock_regs, (index, regs, stock_regs)
            assert data == stock_data, (index, [hex(i) for i in range(len(data)) if data[i] != stock_data[i]][:8])
        assert game.serialize() == written
    print("ok a world without the notes: nothing noted, nothing given back, none written; every register and every "
          "byte of the game's objects the original's")

    # With the notes on: a leave changes nothing of the game's, an entry the items and the guns of the place alone.
    for run in games:
        run.construct()
    for step, (method, place) in enumerate((("leave", 4), ("leave", 0), ("leave", 19), ("enter", 0), ("enter", 4), ("enter", 19))):
        (stock_regs, stock_data), (regs, data) = (getattr(run, method)(place) for run in games)
        assert regs == stock_regs, (step, regs, stock_regs)
        guns = [(stats.SIZE + run_gun - MORE, offset, len(value)) for run_gun in
                (game.gun(place, kit, number) for kit in range(KITS) for number in range(2)) for offset, value in FRESH.items()]
        allowed = {at + offset + i for at, offset, size in guns for i in range(size)} if method == "enter" else set()
        changed = {i for i in range(len(data)) if data[i] != stock_data[i]}
        assert changed <= allowed, (step, [hex(i) for i in sorted(changed - allowed)][:8])
        for run in games:                          # alike again for the next step
            for at, offset, size in guns if method == "enter" else ():
                run.emu.mem_write(at - stats.SIZE + MORE + offset, bytes(size))
    print("ok every register and every other byte of the game's objects are the original's at each leave and entry")

    # A place the match has none of, a kit it has not, a profile of the most items and of none.
    small = Game(built, places=10)
    small.construct()
    small.leave(12), small.enter(12)
    assert notes(small.serialize(), native) == b""
    for items in (69, 0):
        game = Game(built, items=items)
        game.construct()
        game.kit(4, 1)
        for kit in (0, 2):
            game.word(stats.PLACES + 0x30 * 4 + 4 * kit, 0)
        game.leave(4)
        assert notes(game.serialize(), native) == note(4, NONE, [100_000 + index for index in range(items)])
        game.use(4, 8)
        idle = game.guns(4)
        game.enter(4)
        assert game.guns(4) == idle[:2] + kept[2:4] + idle[4:] and game.worn(4) == 1
        # a note of a kit it has not: it stays in its own
        out = game.serialize()[:native + NATIVE] + bytes([1]) + struct.pack("<H", 32 + 4 * items) \
            + note(4, NONE, [5] * items, kit=2)
        game.leave(4)
        game.load(out)
        game.enter(4)
        assert game.worn(4) == 1 and game.amounts(4) == [5] * items
    game.reset()
    game.leave(4)
    game.reset()
    assert notes(game.serialize(), native) == b""
    print("ok a place past the match's end is left alone; a place with one kit; 69 items and none; a new match has no notes")


if __name__ == "__main__":
    main()
