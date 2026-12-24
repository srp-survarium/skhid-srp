#!/usr/bin/env python3
"""Patch 80 (artefact_score): an anomaly's artefact taken into an empty
artefact slot counts event 16 besides the game's event 5.

Runs the end of a use (use_execute 0x31C780, Rust since patch 504) in the
patched exe on made-up objects: event 16 counted in the user's place and kit
cell, and the listener told, with an empty slot; nothing with every slot full,
no slots, no statistics handler, or a place that is no record's; the
count wraps as the game's; the game's own count (the handler's slot +10h) asked
for in every one that has a handler. Then that count (0x26DAC0 -> 0x2F55F0) on
the same statistics: event 5's cell is the one our indexing gives for event 5.
And take_artefact's own slot search (0x2FC850 to its two branches) on the
same slot layouts: it takes an empty slot exactly when event 16 was counted.
"""
import struct
import sys
from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import *
import patch_026g as base
import check_hide_ui_026g as hide
import scored_026g as scored
from scored_026g import points

USE = 0x31C780                            # use_execute: ecx the container; the user, the time, what they look at; ret 0Ch
COUNT_ARTEFACT = 0x26DAC0                 # the statistics handler's slot +10h: ecx the handler; place, kit; ret 8
TAKE, TAKE_FREE, TAKE_FULL = 0x2FC850, 0x2FCA28, 0x2FC897

DATA, KIT_ROOM = 0x30000000, 0x31000000
USER, INVENTORY, SLOTS, CONTAINER = DATA, DATA + 0x1000, DATA + 0x2000, DATA + 0x3000
WHO = USER + 0x130                        # what a use knows of its user
VTABLES = DATA + 0x6000                   # the container's (+48h told of the transfer) and the handler's (+10h counts)
NOTHING, COUNTED = DATA + 0x7000, DATA + 0x7010
RETURN = DATA + 0x4000
CORE = DATA + 0x10000                     # the statistics handler at +18FA8h
HANDLER = DATA + 0x30000                  # its shared statistics at +8
SHARED = HANDLER + 8
WEIGHTS = DATA + 0x8000                   # what the events are worth
HUD = HANDLER + scored.HUD                # who hears of points
ARTEFACT = DATA + 0x5000                  # what a full slot holds and what is taken
RECORD, KITS = 0x1F8, 3


def cell(place, event, kit):
    """A count's address, as our counting indexes it: record, then (3 x event + kit) u16."""
    return SHARED + RECORD * place + 2 * (KITS * event + kit)


class Run(hide.Run):
    def __init__(self, data):
        super().__init__(data)
        self.emu.mem_map(DATA, 0x40000, UC_PROT_ALL)
        self.emu.mem_map(KIT_ROOM, 0x2000, UC_PROT_ALL)              # a profile's three kits
        self.notified, self.counted, self.taken = [], [], 0
        self.emu.hook_add(UC_HOOK_CODE, self.notify, begin=scored.TELL, end=scored.TELL)
        self.emu.hook_add(UC_HOOK_CODE, self.count, begin=COUNTED, end=COUNTED)
        self.emu.hook_add(UC_HOOK_CODE, self.take, begin=TAKE, end=TAKE)

    def notify(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        self.notified.append((emu.reg_read(UC_X86_REG_EAX), self.read(sp + 4), self.read(sp + 8)))
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))
        emu.reg_write(UC_X86_REG_ESP, sp + 12)

    def count(self, emu, *_):
        """The handler's count of a taken artefact, asked for by a use."""
        sp = emu.reg_read(UC_X86_REG_ESP)
        self.counted.append((self.read(sp + 4), self.read(sp + 8)))
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))
        emu.reg_write(UC_X86_REG_ESP, sp + 12)

    def take(self, emu, *_):
        """take_artefact asked by a use: whose it is stays as it was."""
        sp = emu.reg_read(UC_X86_REG_ESP)
        if self.stops != (RETURN,):
            return
        assert emu.reg_read(UC_X86_REG_EAX) == INVENTORY and self.read(self.read(sp + 4)) == ARTEFACT
        self.taken += 1
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))
        emu.reg_write(UC_X86_REG_ESP, sp + 8)

    def setup(self, slots, place=7, kit=2, statistics=True, listener=True):
        """A user at `place` with `kit`, its artefact slots `slots` (True holds one)."""
        self.emu.mem_write(DATA, bytes(0x40000))
        self.word(USER + 0x10C, INVENTORY)
        self.word(USER + 0x330, 1 << 21)                         # the use key is down
        self.word(USER + 0x6B8, KIT_ROOM)
        self.emu.mem_write(WHO, struct.pack("<3I", USER, CONTAINER, 0))
        self.word(CONTAINER, VTABLES)
        self.word(CONTAINER + 0x4C, ARTEFACT)
        self.word(ARTEFACT + 0xD0, 5)
        self.word(HANDLER, VTABLES + 0x80)
        self.word(VTABLES + 0x48, NOTHING)
        self.word(VTABLES + 0x80 + 0x10, COUNTED)
        self.emu.mem_write(NOTHING, b"\xC2\x04\x00")             # ret 4
        self.emu.mem_write(USER + 0x114, bytes([place, kit]))
        self.word(INVENTORY + 0x168, SLOTS)
        self.emu.mem_write(INVENTORY + 0x16C, bytes([len(slots)]))
        for i, full in enumerate(slots):
            self.word(SLOTS + 4 * i, ARTEFACT if full else 0)
        self.word(CONTAINER + 0x54, CORE)
        self.word(CORE + 0x18FA8, HANDLER if statistics else 0)
        scored.weigh(self, HANDLER, WEIGHTS, listener)

    def transfer(self):
        """A use that ends in the artefact's transfer: what changed of the statistics ({address: (before, after)} by u16)."""
        before = self.read(HANDLER, 0x10000)
        self.notified, self.counted, self.taken = [], [], 0
        sp = hide.STACK + 0x9000 - 16
        self.emu.mem_write(sp, struct.pack("<4I", RETURN, WHO, 1000, CONTAINER))
        after, sp_after = self.run(USE, (RETURN,), sp, {**hide.GAME, UC_X86_REG_ECX: CONTAINER})
        assert self.stopped == RETURN and sp_after == sp + 16, hex(self.stopped or 0)
        assert after[UC_X86_REG_EAX] & 0xFF == 0 and self.taken == 1 and self.read(CONTAINER + 0x4C) == 0
        assert all(after[reg] == hide.GAME[reg] for reg in (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP))
        user = bytes(self.emu.mem_read(USER + 0x114, 2))
        assert self.counted == ([tuple(user)] if self.read(CORE + 0x18FA8) else []), self.counted
        return diff(before, self.read(HANDLER, 0x10000), HANDLER)

    def count_artefact(self, place, kit):
        """The game's own count of a taken artefact, as use_execute calls it (0x31C845..0x31C85A)."""
        before = self.read(DATA, 0x40000)
        sp = hide.STACK + 0x9000 - 12
        self.emu.mem_write(sp, struct.pack("<III", RETURN, place, kit))
        self.notified = []
        _, sp_after = self.run(COUNT_ARTEFACT, (RETURN,), sp, {**hide.GAME, UC_X86_REG_ECX: HANDLER})
        assert self.stopped == RETURN and sp_after == sp + 12
        return diff(before, self.read(DATA, 0x40000))

    def take_search(self):
        """take_artefact to its branch: True for the empty slot's, False for the first slot's."""
        sp = hide.STACK + 0x9000 - 8
        self.emu.mem_write(sp, struct.pack("<II", RETURN, ARTEFACT))
        self.run(TAKE, (TAKE_FREE, TAKE_FULL), sp, {**hide.GAME, UC_X86_REG_EAX: INVENTORY})
        assert self.stopped in (TAKE_FREE, TAKE_FULL)
        return self.stopped == TAKE_FREE


def won(place, before, after):
    """The place's points."""
    return {scored.score(HANDLER, place): (before, after)}


def diff(before, after, start=DATA):
    return {start + i: (struct.unpack_from("<H", before, i)[0], struct.unpack_from("<H", after, i)[0])
            for i in range(0, len(before), 2) if before[i:i + 2] != after[i:i + 2]}


def main():
    original = open(sys.argv[1], 'rb').read()
    patched, _ = base.build(original, 'section', open(base.default_bin('section'), 'rb').read(), None,
                            open(base.late_join_bin(), 'rb').read())
    r = Run(patched)

    for label, slots in [('empty middle slot', [True, False, True]), ('every slot empty', [False, False]),
                         ('one slot, empty', [False]), ('last slot empty', [True, True, True, False])]:
        r.setup(slots)
        assert r.transfer() == {cell(7, 16, 2): (0, 1), **won(7, 0, points(16))}, label
        assert r.notified == [(HUD, 7, points(16))], (label, r.notified)
        assert r.take_search(), label
        print('ok', label, ': event 16 counted, the hud told of its points; take_artefact takes the empty slot')

    for label, slots in [('every slot full', [True, True, True]), ('one slot, full', [True]), ('no slots', [])]:
        r.setup(slots)
        assert r.transfer() == {} and r.notified == [], label
        if slots:
            assert not r.take_search(), label
        print('ok', label, ': nothing counted' + ('; take_artefact replaces the first slot' if slots else ''))

    r.setup([False], listener=False)
    assert r.transfer() == {cell(7, 16, 2): (0, 1), **won(7, 0, points(16))} and r.notified == []
    print('ok no listener yet: counted, nobody told (as the game)')

    r.setup([False], statistics=False)
    assert r.transfer() == {} and r.notified == []
    print('ok no statistics handler: nothing (use_execute counts nothing either)')

    for place in (20, 255):
        r.setup([False], place=place, kit=0)
        assert r.transfer() == {} and r.notified == [], place
    print('ok a place that is no record\'s: nothing')

    for place, kit in [(0, 0), (19, 2), (3, 1)]:
        r.setup([False], place=place, kit=kit)
        first, both = points(16), points(16) + points(5)
        assert r.transfer() == {cell(place, 16, kit): (0, 1), **won(place, 0, first)}, (place, kit)
        assert r.count_artefact(place, kit) == {cell(place, 5, kit): (0, 1), **won(place, first, both)}, (place, kit)
        assert r.notified == [(HUD, place, both)], r.notified
    print('ok the game\'s own count of event 5 lands where our indexing puts event 5')

    r.setup([False])
    r.emu.mem_write(cell(7, 16, 2), struct.pack('<H', 0xFFFF))
    assert r.transfer() == {cell(7, 16, 2): (0xFFFF, 0), **won(7, 0, points(16))}
    print('ok the count wraps as the game\'s inc word')


if __name__ == '__main__':
    main()
