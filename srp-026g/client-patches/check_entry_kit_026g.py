#!/usr/bin/env python3
"""Patch 424 (entry_kit): a place that enters the match spawns in the kit it
chose last, in every game (docs/notes/client_patch.md).

    python check_entry_kit_026g.py <original survarium.exe> [--patched <built exe>]

Requires Python `unicorn`. On a made-up core of 20 places with their kit
choice lists, the respawn rule's whole on_player_entered_match (0x316BC0,
ret 8), then its whole spawn_player (0x316DA0, ret 0Ch: the rule's kit_changed
and the players' initialize and insert are stand-ins that say who was told
what), and the places' own tick (apply_profile_input 0x321790, ret 0Ch) where
a game plays it:

1. A game that was there (the choices taken by the place's ticks before it
   left) and one that loaded while the place was out (its lowest kit, the
   last choice in the list) spawn the place in the same kit. In the original
   the second spawns it in its lowest kit, and its tick after the entry comes
   too late.
2. What counts as the last choice: the newest at or before the entry, of a
   kit the place has. A later one, a kit it has not, patch 180's switch and a
   desk's value are passed over; with none the next kit stays.
3. The place's respawn time is the entry's, as the original's; no other place
   changes, a place past the match's end is left alone, and the registers and
   the stack are the game's.
4. The spawn puts the player of that kit into the world, and no other: it is
   initialised at the spawn's time and inserted, the rule hears of a kit that
   is another than before, and the place waits for no respawn any more. The
   place is the low byte of its word: the original hands the rule the whole
   word on, ours the place.
"""
import random
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base

ENTERED = 0x316BC0                              # thiscall (place, time), ret 8
SPAWN = 0x316DA0                                # thiscall (place, respawn point, time), ret 0Ch
PLACE_TICK = 0x321790                           # thiscall (dt, time, on the grid), ret 0Ch
THREAD_SLOT = 0x870118

DATA, SIZE = 0x30000000, 0x100000
CORE, RULE, LISTS = DATA, DATA + 0x20000, DATA + 0x30000      # the core's lists: 480h a place
NODES, PLAYERS, THREAD = DATA + 0x50000, DATA + 0x60000, DATA + 0xF0000
# a respawn point without protection, and the stand-ins: the rule's +60h (a place's kit changed, ret 4), a player's
# +1Ch (initialize: time, position, yaw, pitch) and +20h (insert: link)
POINT, RULE_TABLE, PLAYER_TABLE, STUBS = DATA + 0xE0000, DATA + 0xE1000, DATA + 0xE2000, DATA + 0xE3000
KIT_CHANGED, INITIALIZE, INSERT = STUBS, STUBS + 0x10, STUBS + 0x20
TOLD = {KIT_CHANGED: "kit changed", INITIALIZE: "initialize", INSERT: "insert"}
PLAYER_PLACE, PLAYER_KIT, NO_TIME = 0x114, 0x115, 0xFFFFFFFF
PLACES = CORE + 0x18464
RETURN = DATA + 0xF1000
STACK = 0x21000000
SP = STACK + 0x8000
COUNT, KITS = 20, 3
SWITCH, DESK = 0x80, 0x81
KEPT = {UC_X86_REG_EBX: 0x0B0B0B0B, UC_X86_REG_ESI: 0x05050505, UC_X86_REG_EDI: 0x0E0E0E0E,
        UC_X86_REG_EBP: 0x0019FF00}


class Game:
    def __init__(self, data, says_the_word):
        """`says_the_word`: the rule hears of a kit's change with the whole word the spawn was given for the place, as
        the original pushes it on (0x316E13); ours says the place."""
        self.says_the_word = says_the_word
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        emu.mem_map(DATA, SIZE, UC_PROT_ALL)
        emu.mem_map(STACK, 0x10000, UC_PROT_ALL)
        emu.hook_add(UC_HOOK_CODE, self.stop)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def stop(self, emu, address, size, _):
        if address in TOLD:
            sp = emu.reg_read(UC_X86_REG_ESP)
            self.told.append((TOLD[address], emu.reg_read(UC_X86_REG_ECX), self.read(sp + 4)))
        if address == self.end:
            self.stopped = True
            emu.emu_stop()

    def fresh(self, choices, place=3, next_kit=0, kits=(0, 1, 2), places=COUNT):
        """A match of `places`; `choices` of `place`, oldest first, as (time, value)."""
        self.emu.mem_write(DATA, bytes(SIZE))
        self.emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))     # GetCurrentThreadId: mov eax,1 / ret
        self.word(THREAD_SLOT, THREAD)
        self.word(RULE + 0x134, CORE)
        self.word(RULE, RULE_TABLE)
        self.word(RULE_TABLE + 0x60, KIT_CHANGED)
        self.word(PLAYER_TABLE + 0x1C, INITIALIZE)
        self.word(PLAYER_TABLE + 0x20, INSERT)
        for at, takes in ((KIT_CHANGED, 4), (INITIALIZE, 0x10), (INSERT, 4)):
            self.emu.mem_write(at, b"\xC2" + struct.pack("<H", takes))
        for index in range(COUNT * KITS):
            self.word(self.player(*divmod(index, KITS)), PLAYER_TABLE)
            self.emu.mem_write(self.player(*divmod(index, KITS)) + PLAYER_PLACE, bytes(divmod(index, KITS)))
        self.word(CORE + 0x18458, PLACES)
        self.word(CORE + 0x1845C, PLACES + 0x30 * places)
        self.word(CORE + 0x89D8, LISTS)
        self.word(CORE + 0x18FBC, 50)             # the tick's length
        for index in range(COUNT):
            at = PLACES + 0x30 * index
            for kit in kits if index == place else range(KITS):
                self.word(at + 4 * kit, self.player(index, kit))
            self.word(at + 0x28, CORE)
            self.emu.mem_write(at + 0x2C, bytes([index]))
            self.emu.mem_write(at + 0xD, bytes([next_kit if index == place else 0]))
        newer = 0
        for index in reversed(range(len(choices))):
            node, (time, value) = NODES + 0x40 * index, choices[index]
            self.word(node, newer)
            self.word(node + 4, NODES + 0x40 * (index - 1) if index else 0)
            self.emu.mem_write(node + 8, bytes([value]))
            self.word(node + 0x20, time)
            newer = node
        if choices:
            self.word(LISTS + 0x480 * place + 4, NODES)
            self.word(LISTS + 0x480 * place + 8, NODES + 0x40 * (len(choices) - 1))

    @staticmethod
    def player(place, kit):
        return PLAYERS + 0x1000 * (place * KITS + kit)

    def call(self, start, this, *arguments):
        """A thiscall that pops its arguments; the registers a function keeps, and the stack, are the game's."""
        self.emu.mem_write(SP, struct.pack(f"<{len(arguments) + 1}I", RETURN, *arguments))
        for reg, value in {**KEPT, UC_X86_REG_EAX: 0x0A0A0A0A, UC_X86_REG_EDX: 0x0D0D0D0D, UC_X86_REG_ECX: this}.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, SP)
        self.end, self.stopped, self.told = RETURN, False, []
        self.emu.emu_start(start, 0, count=2_000_000)
        assert self.stopped, hex(start)
        assert self.emu.reg_read(UC_X86_REG_ESP) == SP + 4 * (len(arguments) + 1)
        assert all(self.emu.reg_read(reg) == value for reg, value in KEPT.items())

    def tick(self, time, place=3):
        self.call(PLACE_TICK, PLACES + 0x30 * place, 50, time, 1)

    def enter(self, time, place=3):
        """The place's entry at `time`: its next kit after it."""
        others = [bytes(self.emu.mem_read(PLACES + 0x30 * i, 0x30)) for i in range(COUNT)]
        self.call(ENTERED, RULE, 0xABCD0000 | place, time)
        assert self.read(RULE + 0x138 + 4 * place) == time
        after = [bytes(self.emu.mem_read(PLACES + 0x30 * i, 0x30)) for i in range(COUNT)]
        for i, (was, now) in enumerate(zip(others, after)):
            assert was == now if i != place else was[:0xD] + was[0xE:] == now[:0xD] + now[0xE:], i
        return after[place][0xD]

    def spawn(self, time, place=3):
        """The rule's spawn of the place at `time`: the kit it is in after it, whose player has come into the world."""
        at = PLACES + 0x30 * place
        before, others = self.emu.mem_read(at + 0xC, 1)[0], [bytes(self.emu.mem_read(PLACES + 0x30 * i, 0x30)) for i in range(COUNT)]
        given = 0xABCD0000 | place
        self.call(SPAWN, RULE, given, POINT, time)
        kit = self.emu.mem_read(at + 0xC, 1)[0]
        assert kit == others[place][0xD] and self.read(RULE + 0x138 + 4 * place) == NO_TIME
        changed = [("kit changed", RULE, given if self.says_the_word else place)] if kit != before else []
        player = self.player(place, kit)
        assert self.told == [*changed, ("initialize", player, time), ("insert", player, 1)], self.told
        after = [bytes(self.emu.mem_read(PLACES + 0x30 * i, 0x30)) for i in range(COUNT)]
        assert all(was[:0xC] + was[0xD:] == now[:0xC] + now[0xD:] for was, now in zip(others, after))
        return kit


def chosen(choices, time, kits, before):
    """The rule: the newest choice at or before `time` of a kit the place has, else the kit it had."""
    known = [value for at, value in choices if at <= time and value in kits]
    return known[-1] if known else before


def main():
    if len(sys.argv) not in (2, 4) or sys.argv[2:3] not in ([], ["--patched"]):
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    if len(sys.argv) == 4:
        built = open(sys.argv[3], "rb").read()
    else:
        code = open(base.default_bin("section"), "rb").read()
        built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    new, old = Game(bytes(built), False), Game(original, True)

    print("a player away while a game loads")
    for run, same in ((new, True), (old, False)):
        run.fresh([(1000, 1), (5000, 2)])
        for time in range(50, 6050, 50):
            run.tick(time)
        run.enter(10_000)
        there = run.spawn(10_000)
        run.fresh([(8050, 2)])
        run.enter(10_000)
        loaded = run.spawn(10_000)
        run.tick(10_000)
        assert there == 2 and (loaded == there) == same and loaded == (2 if same else 0), (there, loaded)
        assert run.emu.mem_read(PLACES + 0x30 * 3 + 0xD, 1)[0] == 2      # the tick after the entry knows it
    print("  ok both games spawn the player in the kit chosen last; the original's newcomer in the lowest")

    print("what is taken")
    cases = [
        ("no choice", [], (0, 1, 2), 1, 1),
        ("a later choice", [(500, 1), (1050, 2)], (0, 1, 2), 0, 1),
        ("only later ones", [(1050, 2)], (0, 1, 2), 0, 0),
        ("one at the entry's tick", [(500, 1), (1000, 2)], (0, 1, 2), 0, 2),
        ("the switch and a desk's value after a choice", [(500, 2), (600, SWITCH), (700, DESK)], (0, 1, 2), 0, 2),
        ("a kit the place has not", [(500, 1), (600, 2)], (0, 1), 0, 1),
        ("no kit it has", [(600, 2)], (0,), 0, 0),
    ]
    for name, choices, kits, before, after in cases:
        new.fresh(choices, next_kit=before, kits=kits)
        assert new.enter(1000) == after == chosen(choices, 1000, kits, before), name
    draw = random.Random(424)
    for _ in range(300):
        times = sorted(draw.sample(range(50, 4000, 50), draw.randrange(12)))
        choices = [(time, draw.choice((0, 1, 2, 3, SWITCH, DESK))) for time in times]
        kits = tuple(sorted(draw.sample(range(KITS), draw.randrange(1, 4))))
        place, before, time = draw.randrange(COUNT), draw.choice(kits), draw.randrange(50, 4000, 50)
        new.fresh(choices, place, before, kits)
        assert new.enter(time, place) == chosen(choices, time, kits, before), (choices, kits, before, time)
    print("  ok the newest choice at or before the entry of a kit the place has (7 cases, 300 drawn)")

    new.fresh([(500, 2)], place=19, places=10)
    assert new.enter(1000, 19) == 0
    print("  ok a place past the match's end is left alone")

    for run in (new, old):
        for _ in range(100):
            place, before, next_kit = draw.randrange(COUNT), draw.randrange(KITS), draw.randrange(KITS)
            run.fresh([], place, next_kit)
            run.emu.mem_write(PLACES + 0x30 * place + 0xC, bytes([before]))
            assert run.spawn(draw.randrange(50, 4000, 50), place) == next_kit
    print("  ok the spawn puts the player of the next kit into the world, in both games (100 drawn each)")


if __name__ == "__main__":
    main()
