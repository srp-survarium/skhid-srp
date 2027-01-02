#!/usr/bin/env python3
"""Patch 425 (departed): what a place had left when its player went is noted
in every game, carried in the world while he is away and given back at his
return, before the tick's spawn (docs/notes/client_patch.md).

    python check_departed_026g.py <original survarium.exe> [--patched <built exe>]

Requires Python `unicorn`. Runs the game's own code on made-up objects, in
the original exe and in the build: the world's run (game_world_core::
tick_events 0x2D21E0, Rust in the build: patch 522), whole, to the time of an
input's event by which a place leaves or comes, with one rule in the core,
which stands for the respawn rule: told of the leave, it does what the
player's removal does (the kit's rest back onto the profile's items); and the
statistics' serialize (0x2F5AC0) and deserialize (0x2F5BE0), whole. A gun's
spring is what a world has of the gun (its serialize 0x2E3130 and deserialize
0x2E3490, whole: gun_user_026g.py), and a record of a drop comes with a
player's part of a world (base_player::deserialize 0x2DB490, whole:
whole_life_026g.py).

1. A game that was there and one that loaded the match while the place was
   out have the same of the place after its entry: the kit it was in, its
   items' amounts and wear, the fields a gun keeps, a Metro gun's pressure
   and heat (patch 420), the grenade slot, its record, and the next world. In
   the original they differ. A drop whose gun this game has not is asked for
   at the entry.
2. It is given back before any rule hears of the entry, whatever the game
   had of the place meanwhile, to that place alone; the note is gone then.
3. A rollback to a world of before the entry, or of before the leave, plays
   it again; a leave told again while the place is out changes nothing; a
   place that leaves again has the later note.
4. In a match whose world came without the notes (a recording of before)
   nothing is noted, nothing given back, and no block written.
5. A bad note (it does not read; its place is in the world loaded) is
   dropped at the load, whole, and the game writes a block on; one of a kit
   the place has not, or of another count of items, is ignored whole at the
   entry.
6. Every other byte of the game's objects, every register and the stack are
   the original's; a place past the match's end is left alone.
"""
import random
import struct
import sys

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_ESI,
                               UC_X86_REG_ESP)

import check_hide_ui_026g as hide
import check_weapon_stats_026g as stats
import gun_user_026g as gun_user
import patch_026g as base
import whole_life_026g as whole_life

# game_world_core::tick_events: EAX a state the world keeps; (the core, an input's event, until when), ret 0Ch
RUN = 0x2D21E0
ENTERED, LEFT = 1, 2                     # what an input's event says of a place: it comes, it leaves
WEAPON_VTABLE = 0xA04174
# patch 420's Metro guns: weapon_core's constructor's entry, and a config's look-ups
GUN_MADE, GUN_MADE_AFTER = 0x2DF0D0, 0x2DF0D5
CONFIG_CHILD, CONFIG_HAS = 0x0F6B10, 0x0F6C00    # EAX the node, the name in EDI / in ESI; ret
CLOCKWORK, WOUND = 3, bytes([204, 0, 0])         # the Gatling's kind; its spring wound, no spin, no heat
CORE, COUNT, KITS = stats.CORE, stats.COUNT, stats.KITS
MORE, MORE_SIZE = 0x31000000, 0x200000
PROFILES = MORE                          # 5000h a place
GUNS, GUN_SIZE = MORE + 0x100000, 0x2000     # two guns a kit
RULES, RULE, RULE_VTABLE = MORE + 0x1F0000, MORE + 0x1F0100, MORE + 0x1F0200
TOLD_ENTERED, TOLD_LEFT = MORE + 0x1F1000, MORE + 0x1F1010     # the rule's slots +20h and +24h
EVENT, CONFIG = MORE + 0x1F2000, MORE + 0x1F0800
TICKED, A_PLAYER = MORE + 0x1F1020, MORE + 0x1F1100            # what a place's node calls each step (ret 0Ch); a player's class
USER = MORE + 0x1F8000                   # who has a gun, while a world takes what it has of one
# the world's: its inputs' events; who was in it when (a list, its pool's room at +38h and the entries, 10h each); its seven
# tick lists, 10h each; when its first step ends, its time, and who is in it
EVENTS, PRESENCE, ENTRIES, ENTRIES_MOST, TICK_LISTS = 0, 0x12280, 0x122C8, 40, 0x18840
FIRST_STEP, NOW, IN_IT = 0x18FBC, 0x18FC0, 0x18FD8
# an input's event: what becomes of each place (14h each), who leaves, the next one, its time
LEAVING, NEXT_EVENT, EVENT_TIME, EVENT_SIZE = 0x1A8, 0x1B4, 0x1BC, 0x1C0
# a place's node in the world's first tick list, in its entry: whose, what is called, the one before and after, its list
NODE = 0x10
# a state the world keeps, of which its run asks whether it is the newest
STATE, STATE_SIZE = 0x33000000, 0x100000
# the original's switches for a developer, which its run reads from the command line once: read, and off
SWITCHES_READ, HASHES = 0xA2B394C, 0xA2B3948
# the patches' log's kernel32: GetCurrentProcessId, CreateFileA, WriteFile, CloseHandle
FILES = MORE + 0x1F3000
LOG = ((0x8701B8, "b82a000000c3"), (0x870048, "b844000000c21c00"), (0x870108, "b801000000c21400"), (0x870040, "b801000000c20400"))
WRITE_FILE = FILES + 0x20
GRENADE_SLOT, NO_GRENADE = 0x17C, 0x17   # the inventory's chosen grenade set's slot, and of none
ITEM_COUNT, ITEMS, ITEM_SIZE, AMOUNT = 0x1564, 0x1568, 0xB4, 8
SLOTS = (7, 10)
# What a gun keeps through its player's lives, as a spawn into another kit leaves it (vostok/respawn.rs, `as_new`; the
# constructor's values, 0x2DF0D0): (where in a gun, how many bytes, what): m_last_tick_time_in_ms, m_ammo_switch_time_in_ms,
# m_current_ammo_id, m_next_ammo_id, m_ammo_in_magazine, m_fire_queue_type, m_aimed, m_is_round_chambered,
# m_need_to_auto_reload, its recoil's four numbers
KEPT_FIELDS = ((0x5A4, 4, 0xFFFFFFFF), (0x5A8, 4, 0xFFFFFFFF), (0x5B1, 1, 0), (0x5B2, 1, 0), (0x5E5, 1, 0), (0x5E6, 1, 0),
               (0x5E8, 1, 0), (0x5EC, 4, 6), (0x5F1, 1, 0), (0x5F5, 1, 0), (0x5FC, 4, 0), (0x600, 4, 0), (0x604, 4, 0),
               (0x608, 4, 0), (0x60C, 4, 0xFFFFFFFF))
FRESH = {offset: value.to_bytes(size, "little") for offset, size, value in KEPT_FIELDS}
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
        self.emu.mem_map(STATE, STATE_SIZE, UC_PROT_ALL)
        self.emu.mem_write(TOLD_ENTERED, b"\xC2\x08\x00")
        self.emu.mem_write(TOLD_LEFT, b"\xC2\x08\x00")
        self.emu.mem_write(TICKED, b"\xC2\x0C\x00")
        self.emu.mem_write(SWITCHES_READ, b"\x01")
        self.emu.mem_write(HASHES, b"\x00")
        for at in (TOLD_ENTERED, TOLD_LEFT):
            self.emu.hook_add(UC_HOOK_CODE, self.rule, begin=at, end=at)
        self.log = []
        for n, (at, code) in enumerate(LOG):
            self.word(at, FILES + 0x10 * n)
            self.emu.mem_write(FILES + 0x10 * n, bytes.fromhex(code))
        self.emu.hook_add(UC_HOOK_CODE, self.line, begin=WRITE_FILE, end=WRITE_FILE)
        self.word(RULES, RULE)
        self.word(RULE, RULE_VTABLE)
        self.word(RULE_VTABLE + 0x20, TOLD_ENTERED)
        self.word(RULE_VTABLE + 0x24, TOLD_LEFT)
        self.word(CORE + 0x18824, RULES)
        self.word(CORE + 0x18828, RULES + 4)
        self.word(CORE + 0x1845C, stats.PLACES + 0x30 * places)
        # who was in the world when: every place from the time 0 on, which all that is known later follows; the other
        # entries are its pool's. The world's steps end at each 50 ms, and no event here is at one: a step's end keeps the
        # whole world in a state, which is check_world_026g.py's
        self.clock = 7
        entries = [CORE + ENTRIES + 0x10 * n for n in range(ENTRIES_MOST)]
        self.emu.mem_write(entries[0], struct.pack("<4I", 0, 0, (1 << COUNT) - 1, 0))
        for entry, free in zip(entries[1:], entries[2:] + [0]):
            self.word(entry, free)
        self.emu.mem_write(CORE + PRESENCE, struct.pack("<3I", 1, entries[0], entries[0]))
        self.word(CORE + PRESENCE + 0x10, CORE + PRESENCE + 0x18)
        self.emu.mem_write(CORE + PRESENCE + 0x38, struct.pack("<3I", entries[1], 1, ENTRIES_MOST))
        self.word(CORE + FIRST_STEP, 50)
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
        self.are_in((1 << COUNT) - 1)
        # a weapon config {parameters: {mechanism_kind: 3}}: the root, its table, the number
        for index, (value, kind) in enumerate(((0, 3), (0, 3), (CLOCKWORK, 1))):
            self.emu.mem_write(CONFIG + 0x20 * index, struct.pack("<I16xHH", value, kind, 0))
        self.children = {(CONFIG, b"parameters"): CONFIG + 0x20, (CONFIG + 0x20, b"mechanism_kind"): CONFIG + 0x40}
        for at in (CONFIG_CHILD, CONFIG_HAS):
            self.emu.hook_add(UC_HOOK_CODE, self.config, begin=at, end=at)

    def write(self, emu, address, *_):
        """The statistics' writer is the check's own; what a whole gun or player writes into a world is the game's."""
        if self.read(emu.reg_read(UC_X86_REG_ESP) + 4) == stats.WRITER:
            super().write(emu, address)

    def append(self, emu, *_):
        if self.read(emu.reg_read(UC_X86_REG_ESP) + 4) == stats.WRITER:
            super().append(emu)

    def line(self, emu, *_):
        """WriteFile(file, text, size, …): a line of srp_patches.log."""
        sp = emu.reg_read(UC_X86_REG_ESP)
        self.log.append(bytes(emu.mem_read(self.read(sp + 8), self.read(sp + 12))).decode())

    def config(self, emu, address, *_):
        name = self.text(emu.reg_read(UC_X86_REG_EDI if address == CONFIG_CHILD else UC_X86_REG_ESI))
        child = self.children.get((emu.reg_read(UC_X86_REG_EAX), name), 0)
        emu.reg_write(UC_X86_REG_EAX, child if address == CONFIG_CHILD else int(child != 0))
        self.ret(emu)

    def are_in(self, mask):
        """These places are in the world, and the world calls each of them at its steps, in their order."""
        self.word(CORE + IN_IT, mask)
        nodes = [stats.PLACES + 0x30 * place + NODE for place in range(COUNT) if mask >> place & 1]
        for place in range(COUNT):
            self.emu.mem_write(stats.PLACES + 0x30 * place + NODE, struct.pack("<5IB", stats.PLACES + 0x30 * place, TICKED, 0, 0, place, 0xFF))
        for node, before, after in zip(nodes, [0] + nodes, nodes[1:] + [0]):
            self.emu.mem_write(node + 8, struct.pack("<2I", before, after))
            self.emu.mem_write(node + 0x14, b"\0")
        self.emu.mem_write(CORE + TICK_LISTS, struct.pack("<3I", len(nodes), *((nodes[0], nodes[-1]) if nodes else (0, 0))))

    def metro(self, gun):
        """The gun is a Clockwork Gatling: the game's constructor is entered with its config."""
        sp = hide.STACK + 0x9000
        self.emu.mem_write(sp - 0x400, bytes(0x800))
        self.emu.mem_write(sp + 4, struct.pack("<III", gun, CONFIG, 0))
        self.run(GUN_MADE, (GUN_MADE_AFTER,), sp, dict(hide.GAME))
        assert self.stopped == GUN_MADE_AFTER, hex(self.stopped or 0)

    def kept(self):
        """The game's objects as they are, to be so again: what a world has of a gun or of a player is asked of a whole one,
        who is made of them for the question and is gone after it."""
        regions = [(begins, ends - begins + 1) for begins, ends, _ in self.emu.mem_regions()
                   if begins in (stats.DATA, MORE, stats.PLAYERS, gun_user.BODY, whole_life.ROOM)]
        return [(at, bytes(self.emu.mem_read(at, size))) for at, size in regions]

    def again(self, kept):
        for at, was in kept:
            self.emu.mem_write(at, was)

    def whole(self, start, regs, *arguments):
        """A function of the game's called whole: its registers after."""
        return self.call(start, regs, arguments)[0]

    def spring(self, gun, value=None):
        """Its pressure, spin and heat, as a world has them of the gun in nobody's hands, after its item's own and its rounds;
        `value` loaded first, where the exe reads any."""
        kept = self.kept()
        index = (gun - GUNS) // GUN_SIZE // 2
        player = self.read(stats.PLACES + 0x30 * (index // KITS) + 4 * (index % KITS))
        self.emu.mem_write(gun, bytes(GUN_SIZE))
        self.emu.mem_write(USER, bytes(gun_user.ROOM))
        user = gun_user.User(self.emu, gun, player, USER)
        user.breathes()
        user.rested()
        user.gun_does(gun_user.IDLE, gun_user.FIRE)
        self.emu.mem_write(gun + 0x5E4, b"\2\2")
        self.emu.mem_write(gun + 0x5EA, b"\1")
        user.is_loaded(speed=100.0)
        self.word(gun + 8, 0)
        before = user.item_saved() + gun_user.AFTER_ROUNDS
        if value is not None and self.is_build:
            user.is_as(self.whole, user.saved(self.whole)[:before] + value)
        world = user.saved(self.whole)
        self.again(kept)
        return world[before:]

    def grenades(self, place, slot=None):
        """The grenade slots of the place's kits; `slot` put into each first."""
        at = [self.read(self.read(stats.PLACES + 0x30 * place + 4 * kit) + 0x10C) + GRENADE_SLOT for kit in range(KITS)]
        for each in at if slot is not None else ():
            self.word(each, slot)
        return [self.read(each) for each in at]

    def gun(self, place, kit, number):
        return GUNS + GUN_SIZE * (2 * (KITS * place + kit) + number)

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

    def load(self, world, out=()):
        """The world of a match with every place in but `out` deserialized, read to its end; the stream it came in
        is no part of the game's objects. The core has the places' mask before it reads the statistics."""
        self.are_in((1 << COUNT) - 1 & ~sum(1 << place for place in out))
        assert self.deserialize(world) == len(world)
        self.emu.mem_write(stats.STREAM, bytes(len(world) + 16))
        self.emu.mem_write(stats.READER, bytes(12))

    def record(self, place, kit, data):
        """The place's weapon-pickup record as a load of its player's state takes it, whole, from a world that has the
        record before all that the player was: the bytes of it that are read."""
        kept = self.kept()
        player = self.read(stats.PLACES + 0x30 * place + 4 * kit)
        self.word(player, A_PLAYER)
        life = whole_life.Life(self.emu, player, hide.STACK + 0x8000)
        state = life.saved()
        assert len(state.guns) == len(data)
        life.loaded(state._replace(guns=data), self.clock)
        self.again(kept)
        return len(data)

    def turn(self, what, place, stays=False):
        """The world goes on to an input's event, a second after the last, by which the place leaves or comes: the registers
        and the game's bytes after. It goes a millisecond, and calls all that is in it; `stays`: it is at that time already,
        and calls nothing."""
        was, self.clock = self.read(CORE + IN_IT), self.clock + 1000
        event = bytearray(EVENT_SIZE)
        event[0x14 * place] = what
        struct.pack_into("<I", event, LEAVING, 1 << place if what == LEFT else 0)
        struct.pack_into("<I", event, EVENT_TIME, self.clock)
        self.emu.mem_write(EVENT, bytes(event))
        self.emu.mem_write(CORE + EVENTS, struct.pack("<3I", 1, EVENT, EVENT))
        self.word(CORE + NOW, self.clock - (not stays))
        registers, data = self.call(RUN, {UC_X86_REG_EAX: STATE}, (CORE, EVENT, self.clock))
        bit = 1 << place
        assert self.read(CORE + IN_IT) == (was | bit if what == ENTERED else was & ~bit)
        assert self.read(CORE + NOW) == self.clock
        assert self.told[-1] == (TOLD_ENTERED if what == ENTERED else TOLD_LEFT, place, self.clock)
        # but who counts the batteries' events in the statistics, which only the original has made (check_weapon_stats_026g.py)
        counter = stats.SHARED - stats.DATA + stats.BATTERIES_COUNTER
        return registers, data[:counter] + bytes(0x20) + data[counter + 0x20:] + self.read(MORE, MORE_SIZE)

    def leave(self, place, rest=None):
        """The place leaves; its removal puts `rest` back onto its items ({item: amount after it})."""
        self.removed = {place: rest or {}}
        return self.turn(LEFT, place)

    def enter(self, place, stays=False):
        return self.turn(ENTERED, place, stays)


def note(place, record, amounts, kit=1):
    return bytes([place, kit]) + record + bytes([len(amounts)]) + struct.pack(f"<{len(amounts)}I", *amounts)


def notes(world, native):
    """What patch 425 wrote into a world, after the original's section and patch 165's two empty tables."""
    rest = world[native + NATIVE:]
    version, length = struct.unpack_from("<BH", rest)
    assert version == 1 and length == len(rest) - 3, rest[:16].hex()
    return rest[3:]


def main():
    if len(sys.argv) not in (2, 4) or sys.argv[2:3] not in ([], ["--patched"]):
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    if len(sys.argv) == 4:
        built = open(sys.argv[3], "rb").read()
    else:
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
        newcomer.load(away, out=[4])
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
    there.load(away, out=[4])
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
    there.load(out, out=[4, 17])
    assert there.serialize() == out
    there.log.clear()
    there.enter(4)
    assert there.amounts(4) == tail and notes(there.serialize(), native) == note(17, NONE, tail[::-1], kit=2)
    # the gun lies in the world and this game has none for it: asked for at once (the made-up match has no options)
    assert len(there.log) == 1 and "FAILED to ask for" in there.log[0] and "no match options" in there.log[0], there.log
    there.leave(4)
    assert there.serialize() == out
    there.log.clear()
    there.enter(17)
    assert there.log == []                          # no drop, no gun
    there.enter(4)
    assert there.amounts(17) == tail[::-1] and there.worn(17) == 2 and notes(there.serialize(), native) == b""
    # A note of another count of items is of no profile here: the items stay, the rest is given back.
    out = in_the_match[:native + NATIVE] + bytes([1]) + struct.pack("<H", 32 + 8) + note(4, DROP, [1, 2])
    there.use(4, 5)
    idle = there.guns(4)
    there.load(out, out=[4])
    assert there.serialize() == out                 # as in every game's worlds, until the entry
    there.enter(4)
    assert there.amounts(4) == tail and there.guns(4) == idle != kept and notes(there.serialize(), native) == b""
    assert sum("place 4 came back with a note of kit 1" in line for line in there.log) == 1, there.log
    there.leave(4)
    assert notes(there.serialize(), native) == note(4, DROP, tail)      # the drop it had before, no other
    print("ok its open drop is noted and given back with it; two places out at once; a note of another profile's "
          "items changes nothing of the place")

    # The three ways a match can go on around a leave. Twice: the later note. Dead, the gun on the ground beside the
    # body: the drop, alone, as the removal of the body leaves it. At a round's change: what it had at the leave,
    # whatever the round gives the profiles while it is away.
    there.enter(4)
    for amount in (11, 12):
        there.use(4, amount)
        there.leave(4, rest={0: amount})
        assert notes(there.serialize(), native) == note(4, DROP, [amount] + tail[1:])
        there.enter(4)
        assert there.amounts(4) == [amount] + tail[1:]
    on_its_body = bytes([8, 1]) + DROP[2:]
    assert there.record(4, 1, on_its_body) == RECORD
    there.use(4, 13)
    there.leave(4, rest={0: 13})
    assert notes(there.serialize(), native) == note(4, DROP, [13] + tail[1:])
    for index in range(9):
        there.amount(4, index, 100_000 + index)
    there.enter(4)
    assert there.amounts(4) == [13] + tail[1:]
    print("ok a place that leaves twice has the later note; one that leaves dead has its gun lying alone; what a round's "
          "change gives while it is away does not matter")

    # Bad notes. The world is loaded; none of a block that does not read is kept, the next world has a block of none,
    # and the game notes on. Of a place that is in the world loaded the note is dropped, the others stay.
    good = note(4, DROP, tail) + note(17, NONE, tail[::-1], kit=2)
    head = in_the_match[:native + NATIVE]
    whole = head + bytes([1]) + struct.pack("<H", len(good)) + good
    nobody_out = head + bytes([1, 0, 0])
    bad = [whole[:len(head) + size] for size in (1, 2, 3, 40, len(good) + 2)]
    bad += [whole[:len(head) + at] + bytes([value]) + whole[len(head) + at + 1:]
            for at, value in ((0, 2), (0, 0), (1, 0xFF), (2, 0xFF), (3, 20), (3, 17), (4, 3), (5, 0xEE), (34, 70))]
    there.log.clear()
    for index, world in enumerate(bad):
        there.load(world, out=[4, 17])
        assert there.serialize() == nobody_out, index
        there.amount(4, 0, 77), there.use(4, 14)
        idle = there.guns(4)
        there.enter(4)
        assert there.amount(4, 0) == 77 and there.guns(4) == idle, index
        there.leave(4)
        assert len(notes(there.serialize(), native)) == 32 + 36, index
        there.enter(17)
    # (the log writes a line that comes again as a count)
    assert "notes that do not read" in there.log[0 if len(there.log) == 1 else 1], there.log
    there.load(whole, out=[17])
    assert "a world loaded with a note of place 4, which is in it" in there.log[-1], there.log
    assert notes(there.serialize(), native) == note(17, NONE, tail[::-1], kit=2)
    print("ok a note that does not read (%d ways) and one of a place that is in the world are dropped where the world is "
          "loaded; the game goes on noting" % len(bad))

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
            # a place that is in and comes again is the last: the world would call it for ever at its next step, in the
            # original too
            steps.append([run.leave(4, rest), run.enter(4), run.leave(9), run.enter(9), run.enter(4, stays=True)])
            run.are_in((1 << COUNT) - 1)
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
        more = len(data) - MORE_SIZE               # where the guns' memory begins in what a turn gives
        guns = [(more + run_gun - MORE, offset, len(value)) for run_gun in
                (game.gun(place, kit, number) for kit in range(KITS) for number in range(2)) for offset, value in FRESH.items()]
        allowed = {at + offset + i for at, offset, size in guns for i in range(size)} if method == "enter" else set()
        changed = {i for i in range(len(data)) if data[i] != stock_data[i]}
        assert changed <= allowed, (step, [hex(i) for i in sorted(changed - allowed)][:8])
        for run in games:                          # alike again for the next step
            for at, offset, size in guns if method == "enter" else ():
                run.emu.mem_write(at - more + MORE + offset, bytes(size))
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
        game.load(out, out=[4])
        idle = game.guns(4)
        game.enter(4)
        assert game.worn(4) == 1 and game.amounts(4) == [100_000 + index for index in range(items)] and game.guns(4) == idle
    game.reset()
    game.leave(4)
    game.reset()
    assert notes(game.serialize(), native) == b""
    print("ok a place past the match's end is left alone; a place with one kit; 69 items and none; a new match has no notes")


if __name__ == "__main__":
    main()
