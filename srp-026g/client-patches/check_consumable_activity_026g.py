#!/usr/bin/env python3
"""Execute the installed Rust hooks at the native quick-slot update.
Use native medkit timing fields; stub only GFx Invoke and the skill modifier.
Check delay, effect, last stack, death, slot reuse and missing movie, a drug a
bullet stopped (patch 84: phase 3 for 1000 ms of game time, never for a natural
end, a death, a stale drug or another one), an oxygen tank whose Oxygen Rush
runs (patch 180: phase 4, its countdown blue), a worn artefact's power (its
count, the Pilgrim set's bonus, a restoring copy's climb), and that all
simulation objects, caller registers and stack survive unchanged.

The site (quick_slots.activity, 0x23B7A0) is entered as update_local_player_state
enters it: EBX the local player's own inventory (+10Ch, 0x23B77C), cell n with
EAX the game's walk of the kit for n (quick_slot_to_inventory_slot 0x2FE7F0,
patch 254's back skipped), and the worn tank's cell 6 from the loop's end
(patch 254's hud.quick_loop_end, 0x23B7B3). Patch 256's cell hook runs first
and draws each cell from its key's place, so the kit is one the walk gives:
another quick item in the first pocket (cell 0), the medicine in the second
(slot 14, cell 1), artefact containers after them.
"""
import struct
import sys
from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import *
import patch_026g as base
import check_hide_ui_026g as hide
from check_artefacts_026g import config_bytes

DATA, PLAYER, INVENTORY, ITEM, PROFILE = 0x30000000, 0x30001000, 0x30003000, 0x30005000, 0x30008000
ITEM2, FIRST = 0x3000A000, 0x3000C000
OTHER, RET0 = 0x3000D000, 0x3000D800     # a made-up class's vtable (+58h: no artefact) and its code
POCKET, BACK = 14, 3                     # the second pocket (cell 1, FIRST's the first), the back (patch 254's tank)
TANK_CELL = 6                            # the worn tank's hud cell (patch 254)
WALK, CELL_SITE, CELL_PAST, NEXT, END, BACK_ON = 0x2FE7F0, 0x23B7A0, 0x23B7A7, 0x23B7AD, 0x23B7B3, 0x23B7B9

class Run(hide.Run):
    def __init__(self, data):
        super().__init__(data)
        self.emu.mem_map(DATA, 0x10000, UC_PROT_ALL)
        self.movies(hide.HUD, True, False)
        self.word(PLAYER + 0x6b8, PROFILE)
        self.emu.mem_write(PLAYER + 0x115, b'\x02')
        self.word(PLAYER + 0x10c, INVENTORY)
        self.word(INVENTORY + 0x10c + 4*POCKET, ITEM)
        self.word(ITEM, 0xA1C79C)
        self.word(INVENTORY + 0x10c + 4*(POCKET - 1), FIRST)
        self.word(FIRST, OTHER)
        for item in (ITEM, ITEM2, FIRST):
            self.word(item + 0x24c, 1)          # a quick kind (inventory_item's, 0x2FFBCD): the walk counts it
        self.emu.mem_write(RET0, b'\x31\xc0\xc3')
        self.word(OTHER + 0x58, RET0)
        self.word(ITEM + 0x29c, 5000)
        self.word(ITEM + 0x2a4, 1000)
        self.emu.mem_write(ITEM + 0x2a0, struct.pack('<f', 0.5))
        self.modifiers = []
        self.emu.hook_add(UC_HOOK_CODE, self.modifier, begin=0x2d5ae0, end=0x2d5ae0)

    def modifier(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        assert emu.reg_read(UC_X86_REG_EAX) == PROFILE + 2*0x704 + 0xf4
        modifier = emu.reg_read(UC_X86_REG_ESI)
        assert modifier in (33, 34)
        assert struct.unpack('<ff', self.read(sp+4, 8)) == ((1000.0, 1.0) if modifier == 33 else (5000.0, 0.5))
        self.modifiers.append(modifier)
        emu.reg_write(UC_X86_REG_XMM0, struct.unpack('<I', struct.pack('<f', 1500.0 if modifier == 33 else 7500.0))[0])
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))
        emu.reg_write(UC_X86_REG_ESP, sp + 12)

    def walk(self, cell):
        """The game's walk of the kit (quick_slot_to_inventory_slot, stdcall (inventory, ordinal), ret 8): the
        slot the loop draws cell `cell` from (0x23B796; 17h none), with patch 254's hook in it."""
        sp = hide.STACK + 0x8000
        for i, value in enumerate((hide.SENTINEL, INVENTORY, cell)):
            self.word(sp + 4*i, value)
        _, esp = self.run(WALK, (hide.SENTINEL,), sp, dict(hide.GAME))
        assert self.stopped == hide.SENTINEL and esp == sp + 12
        return self.emu.reg_read(UC_X86_REG_EAX)

    def containers(self, at, items):
        """The artefact containers, their own allocation at `at` (none: no containers)."""
        self.word(INVENTORY + 0x168, at or 0)
        self.emu.mem_write(INVENTORY + 0x16c, bytes([len(items)]))
        for i, item in enumerate(items):
            self.word(at + 4*i, item)

    def update(self, active, delay, remaining, alive=True, count=1, cell=1, slot=POCKET, time=0):
        """Cell `cell` drawn, its place the inventory's `slot` (the walk's; a container's relative to the fixed
        slots): the loop's body for cells 0..5 with the walk's EAX, the tank's cell 6 from the loop's end."""
        self.emu.mem_write(PLAYER + 0x33c, bytes([alive]))
        self.word(PLAYER + 0x324, time)
        self.emu.mem_write(ITEM + 0x2b0, bytes([active]))
        self.emu.mem_write(ITEM + 0x260, struct.pack('<H', count))
        self.word(ITEM + 0x2ac, delay)
        self.word(ITEM + 0x2a8, remaining)
        regs = {**hide.GAME, UC_X86_REG_ESI: hide.HUD, UC_X86_REG_EBP: PLAYER, UC_X86_REG_EBX: INVENTORY}
        if cell == TANK_CELL:
            # the loop ends at the walk's end; the worn tank's pass draws cell 6 from the back
            end = next(n for n in range(6) if self.walk(n) == 0x17)
            start, regs = END, {**regs, UC_X86_REG_EDI: end}
        else:
            assert self.walk(cell) == slot & 0xffffffff, (cell, hex(self.walk(cell)))
            start, regs = CELL_SITE, {**regs, UC_X86_REG_EDI: cell, UC_X86_REG_EAX: slot & 0xffffffff}
        before = self.read(DATA, 0x10000)
        after, sp = self.run(start, (CELL_PAST, NEXT, END, BACK_ON), hide.STACK + 0x9000, regs)
        assert self.stopped == CELL_PAST, hex(self.stopped or 0)
        assert sp == hide.STACK + 0x9000
        assert after == {**regs, UC_X86_REG_EDI: cell, UC_X86_REG_EAX: (INVENTORY + 0x10c + 4*slot) & 0xffffffff}, after
        assert self.read(DATA, 0x10000) == before, 'presentation modified simulation'
        if self.calls:
            assert self.calls[0][2] == b'root.set_quick_slot_activity'
            assert self.calls[0][1] == hide.HUD_MOVIE
        return self.invoked

def main():
    original = open(sys.argv[1], 'rb').read()
    patched, _ = base.build(original, 'section', open(base.default_bin('section'), 'rb').read(), None,
                            open(base.late_join_bin(), 'rb').read())
    r = Run(patched)
    for label, args, expected in [
        ('idle', (False, 0, 0), (1, 0, 0, 0)),
        ('use delay', (True, 1000, 7500), (1, 1, 1000, 1500)),
        ('last delay millisecond', (True, 1, 7500), (1, 1, 1, 1500)),
        ('death during delay', (True, 500, 7500, False), (1, 0, 0, 0)),
        ('cancel during delay', (False, 500, 7500), (1, 0, 0, 0)),
        ('effect starts', (True, 0, 7500), (1, 2, 7500, 7500)),
        ('last item remains active', (True, 0, 4501, True, 0), (1, 2, 4501, 7500)),
        ('last active millisecond', (True, 0, 1), (1, 2, 1, 7500)),
        ('finished', (True, 0, 0), (1, 0, 0, 0)),
        ('death', (True, 0, 4000, False), (1, 0, 0, 0)),
        ('cancelled', (False, 0, 4000), (1, 0, 0, 0)),
    ]:
        assert r.update(*args) == [expected], label
        print('ok', label)
    # another class's item in the medicine's pocket
    r.word(ITEM, OTHER)
    assert r.update(True, 0, 7500) == [(1, 0, 0, 0)]
    # the pocket emptied: the walk's only place with no item, an empty artefact container
    r.word(INVENTORY + 0x10c + 4*POCKET, 0)
    container = DATA + 0xe000
    r.containers(container, [0])
    empty = (container - INVENTORY - 0x10c) // 4
    assert r.update(True, 0, 7500, slot=empty) == [(1, 0, 0, 0)]
    r.word(hide.HUD + 8, 0)
    assert r.update(True, 0, 7500, slot=empty) == []
    r.containers(None, [])
    assert r.modifiers == [33, 33, 34, 34, 34]
    print('ok slot reuse, no item (an empty container), missing movie; registers/stack and simulation unchanged')

    # Patch 84: a drug a bullet stopped (set_active(0) leaves its timers) shows
    # phase 3, red, for 1000 ms of the local player's simulation clock (+324h).
    r.word(hide.HUD + 8, hide.HUD_HOLDER)
    r.word(INVENTORY + 0x10c + 4*POCKET, ITEM)
    r.word(ITEM, 0xA1C79C)
    red, off = (1, 3, 0, 0), (1, 0, 0, 0)
    for label, using, stopped in [('in the use time', (True, 1000, 7500), (False, 600, 7500)),
                                  ('in the active time', (True, 0, 4000), (False, 0, 3500)),
                                  ('before the first active tick', (True, 0, 7500), (False, 0, 7500))]:
        assert r.update(*using, time=10000)[0][1] in (1, 2), label
        assert r.update(*stopped, time=10050) == [red], label
        assert r.update(*stopped, time=11049) == [red], label
        assert r.update(*stopped, time=11050) == [off], label
        assert r.update(*stopped, time=20000) == [off], label
        assert r.update(False, 0, 0, time=20050) == [off], label
        print('ok stopped', label, ': red for 1000 ms of game time, then off for good')
    assert r.update(True, 0, 4000, count=0, time=30000)[0][1] == 2
    assert r.update(False, 0, 3500, count=0, time=30050) == [red]
    assert r.update(False, 0, 3500, count=0, time=31050) == [off]
    print('ok the last unit: red, then off as the native end')
    assert r.update(True, 0, 50, time=40000)[0][1] == 2
    assert r.update(False, 0, 0, time=40050) == [off]
    print('ok a natural end (timers spent): no red')
    assert r.update(True, 0, 4000, time=50000)[0][1] == 2
    assert r.update(True, 0, 4000, alive=False, time=50050) == [off]
    assert r.update(False, 0, 4000, alive=False, time=50100) == [off]
    assert r.update(False, 0, 4000, time=58000) == [off]
    print('ok a death, and the dead life\'s drug after the respawn: no red')
    assert r.update(True, 0, 4000, time=60000)[0][1] == 2
    assert r.update(False, 0, 3500, time=60050) == [red]
    assert r.update(True, 0, 3450, time=60100)[0][:2] == (1, 2)
    print('ok a rollback that takes the hit back: in use again, no red')
    assert r.update(True, 0, 4000, time=70000)[0][1] == 2
    r.word(ITEM2 + 0x0, 0xA1C79C)
    r.word(INVENTORY + 0x10c + 4*POCKET, ITEM2)
    r.emu.mem_write(ITEM2 + 0x2b0, b'\x00')
    r.word(ITEM2 + 0x2ac, 0)
    r.word(ITEM2 + 0x2a8, 900)
    r.emu.mem_write(PLAYER + 0x33c, b'\x01')
    r.word(PLAYER + 0x324, 70050)
    assert r.walk(1) == POCKET
    regs = {**hide.GAME, UC_X86_REG_ESI: hide.HUD, UC_X86_REG_EBP: PLAYER,
            UC_X86_REG_EBX: INVENTORY, UC_X86_REG_EDI: 1, UC_X86_REG_EAX: POCKET}
    r.run(CELL_SITE, (CELL_PAST, NEXT, END), hide.STACK + 0x9000, regs)
    assert r.stopped == CELL_PAST and r.invoked == [off], r.invoked
    print('ok another drug in the slot, ended with time left: no red')

    # Patch 180: an oxygen tank whose Oxygen Rush runs (its word +294h, the end
    # on the holder's stamina clock +6C0h+70h) shows phase 4, the countdown blue:
    # the tank worn on the back, drawn in its own cell 6 (patch 254).
    r.word(INVENTORY + 0x10c + 4*POCKET, 0)
    r.word(INVENTORY + 0x10c + 4*BACK, ITEM)
    r.word(ITEM, 0xA1C874)
    clock = PLAYER + 0x6c0 + 0x70
    blue = (1, 4, 0, 0)
    for label, until, now, alive, expected in [('running', 60000, 50000, True, blue),
                                               ('its last millisecond', 60000, 59999, True, blue),
                                               ('its end reached before the tick clears it', 60000, 60000, True, off),
                                               ('none', 0, 50000, True, off),
                                               ('a dead holder', 60000, 50000, False, off)]:
        r.word(ITEM + 0x294, until)
        r.word(clock, now)
        assert r.update(False, 0, 0, alive=alive, cell=TANK_CELL, slot=BACK) == [(TANK_CELL,) + expected[1:]], label
        assert r.read(ITEM + 0x294) == until, label
        print('ok oxygen tank:', label)
    # another class's item with that word set, in a pocket: no blue
    r.word(INVENTORY + 0x10c + 4*BACK, 0)
    r.word(INVENTORY + 0x10c + 4*POCKET, ITEM)
    r.word(ITEM + 0x294, 60000)
    r.word(ITEM, OTHER)
    assert r.update(False, 0, 0) == [off]
    print('ok another item with the same word: no blue')

    # The native lookup returns the container address relative to the fixed slots: the containers are
    # their own allocation, after the inventory or before it (a wrapped negative offset); the medical
    # reader does not take such an offset for a slot. The pockets emptied, the container is cell 0.
    r.word(INVENTORY + 0x10c + 4*(POCKET - 1), 0)
    r.word(INVENTORY + 0x10c + 4*POCKET, 0)
    r.word(ITEM2, 0xA06084)                            # the image's Onyx vtable: a kind that wears
    r.word(ITEM2 + 0x250, INVENTORY)
    r.word(INVENTORY + 0x174, PLAYER + 0x108)
    r.emu.mem_write(ITEM2 + 0x27e, bytes([17]))
    for where, container in (('after', DATA + 0xe000), ('before', DATA + 0x100)):
        r.containers(container, [ITEM2])
        index = (container - INVENTORY - 0x10c) // 4
        for uses in (0, 1, 4, 5, 6, 21, 32, 256, 65535):
            r.emu.mem_write(ITEM2 + 0x286, uses.to_bytes(2, "little"))
            power = round(1e6 * 0.8 ** uses)             # the copy's share of full power, in millionths
            assert r.update(False, 0, 0, cell=0, slot=index) == [(0, 5, uses, 17, power)], where
        # The whole Pilgrim set adds 30 half-percent steps of kind 10.
        modifier = PROFILE + 2 * 0x704 + 0xf4 + 37 * 4
        r.emu.mem_write(modifier, struct.pack("<f", (10 << 8) | 30))
        for uses, power in [(0, 1150000), (1, 920000)]:
            r.emu.mem_write(ITEM2 + 0x286, uses.to_bytes(2, "little"))
            assert r.update(False, 0, 0, cell=0, slot=index) == [(0, 5, uses, 17, power)], where
        r.word(modifier, 0)
        assert r.update(False, 0, 0, cell=0, slot=index) == [(0, 5, 1, 17, 800000)], where
        r.word(container, 0)
        assert r.update(False, 0, 0, cell=0, slot=index) == [(0, 0, 0, 0)], where
        print(f'ok native artefact container {where} the inventory: use count through and beyond the inline '
              'snapshot range, then cleared on replacement')

    # An Onyx of a holder with the whole Pilgrim set, the Pilgrim container's restoration and the
    # Artifact-master: the armour and booster hooks run on their real modifier keys. One use spent,
    # back at 125 s: the number climbs from 103.5% to 115% as it comes back. Pressed again, it fires
    # with 115% (the count before the press); its cooldown starts at the power after the use.
    r.containers(container, [ITEM2])
    r.emu.mem_write(modifier, struct.pack("<f", (10 << 8) | 30))
    bag, master, config = DATA + 0x6000, DATA + 0x7000, DATA + 0xf000
    sp = hide.STACK + 0x8000
    r.emu.mem_write(config, config_bytes({'parameters': {'srp_artefact_restore_modifier': 0.0008}}, config))
    r.word(sp + 4, bag)
    r.word(sp + 8, config)
    r.run(0x33EAA0, (0x33EAAA,), sp, dict(hide.GAME))
    r.word(bag + 0x250, INVENTORY)
    r.run(0x33F3A0, (0x33F439,), sp, {UC_X86_REG_EDI: bag})
    r.emu.mem_write(config, config_bytes({'parameters': {'srp_artefact_wear_modifier': 1.0}}, config))
    r.run(0x33F690, (0x33F696,), sp, {UC_X86_REG_EDI: master, UC_X86_REG_EAX: config})
    r.run(0x33F9A4, (0x33F9AC,), sp, {UC_X86_REG_EDI: master, UC_X86_REG_EAX: PLAYER})
    for state, uses, now, shown in [(3, 1, 0, (1, 1035000)), (3, 1, 27_500, (1, 1060300)), (3, 1, 62_500, (1, 1092500)),
                                    (3, 1, 124_999, (1, 1149999)), (3, 0, 125_000, (0, 1150000)),
                                    (4, 1, 126_000, (0, 1150000)), (3, 1, 130_000, (1, 1035000))]:
        r.word(ITEM2 + 0x280, state)
        r.emu.mem_write(ITEM2 + 0x286, uses.to_bytes(2, "little"))
        got = r.update(False, 0, 0, cell=0, slot=index, time=now)
        assert got == [(0, 6, shown[0], 17, shown[1])], (state, uses, now, got)
    print('ok Pilgrim set and Artifact-master: one number, climbing from the power after a use to the next use\'s')

    # An enemy's recovered Sponge, the same backpack, set and Artifact-master.
    # Its quick slot follows the 70% clock, even without the Sponge II skill.
    r.word(ITEM2, base.arena().symbols["sponge_artefact_vtable"] + 4)
    for state, uses, now, shown in [(3, 2, 0, 490000), (3, 2, 62500, 595000), (3, 1, 125000, 700000),
                                    (3, 1, 312500, 850000), (7, 1, 312550, 700000), (3, 0, 500000, 1000000)]:
        r.word(ITEM2 + 0x280, state)
        r.emu.mem_write(ITEM2 + 0x286, uses.to_bytes(2, "little"))
        got = r.update(False, 0, 0, cell=0, slot=index, time=now)
        assert got == [(0, 5, uses, 17, shown)], (state, uses, now, got)
    print("ok Sponge II charge and Pilgrim restoration, including the armed state")

if __name__ == '__main__': main()
