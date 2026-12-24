#!/usr/bin/env python3
"""Compare patch 115's actual native entries with stock, including absent ids.

    python check_deserialize_guards_026g.py ORIGINAL_EXE

The generated hooks run at four stack alignments. Valid reads must preserve all
registers, flags, XMM state and stack results. Invalid ids never dereference past
an anomaly/artefact vector or call a null FSM state.
"""
import argparse
import re
import struct
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import *
import gun_user_026g as gun_user
import patch_026g as base
from check_world_check_026g import Run, WORLD, STACK, STUBS, FRAME

REGS = (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX,
        UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP,
        UC_X86_REG_EFLAGS, UC_X86_REG_XMM0, UC_X86_REG_XMM7)
FSM, ANOMALY, ARTEFACT = 0x38CCF0, 0x31B0FF, 0x2FE65E
FSM_END, ANOMALY_END, ARTEFACT_END = 0x38CD37, 0x31B108, 0x2FE663
# get_death_animations(set, out, index): both death lists indexed by index.
DEATH, DEATH_RETURN = 0x338280, STUBS + 0x200
# A slot past a list: a pointer to nothing, which the stock takes a reference
# through (lock xadd [slot+0DCh]) and faults on.
PAST = 0x7F000000
# Each in-list slot names a resource of its own, its reference count at +0DCh.
REFS = 100
# A double-barrel's or pistol's fire state, entered through its vtable's
# deserialize (+14h): the sound wrappers the game builds (0x252B20, its
# store at 0x252B48) and the bare classes (0x310200, never called: 0x310224);
# where each stops, past its store of m_weapon_animation_index.
FIRE_VTABLES = {0xA05150: 0x252B4E, 0xA05248: 0x252B4E, 0xA15160: 0x31022A, 0xA152A0: 0x31022A}
FIRE_END = 0x31022A
# is_ready_for_transition (ECX the throw state) and the throw state's throw
# (ESI); grenade_set_core::throw_grenade, where the throw hands the index on;
# the two calls before it, stubbed (each ret 4: the fixture has no player).
READY, THROW, SET_THROW = 0x33A650, 0x33A770, 0x30A250
# throw_grenade past its first reference: the slot's grenade taken
# (0x2E9040: *esi = *edi, lock xadd [grenade+0F0h]).
SET_THROW_TAKEN = 0x30A27C
# Calls stubbed, with the bytes each pops after its return address: the two
# before the throw's hand-on, the fire base's deserialize (0x30EB10), the
# pull substate's base initialize and its sound helper (0x30DA60, 0x254930),
# the throw state's serialize's bool writer and FSM serialize (0x80FA0,
# 0x38CC90): the fixture has no player, stream or animation.
STUBBED = {0x309F00: 4, 0x727B0: 4, 0x30EB10: 12, 0x30DA60: 0, 0x254930: 0, 0x80FA0: 0, 0x38CC90: 4}
# The throw state's vtable (+4 initialize, +10h serialize), the pull and idle
# substates' sound wrappers (+4 initialize, +18h is_ready_for_transition).
THROW_VTABLE, PULL_VTABLE, IDLE_VTABLE = 0xA1C1B0, 0xA052C4, 0xA05340
GRENADE_RETURN = STUBS + 0x210
# The two grenade set vtables (grenade_set, grenade_set_core) and another
# item's (a weapon's), which a world can name in the grenade slot.
GRENADE_SETS, NOT_A_GRENADE_SET = (0xA0B56C, 0xA14824), 0xA04174
# The animation-end callbacks that compare [[state+130h]+index*4]: every
# animation-end-aware state's, the throw substate's, the melee state's.
WAIT_END, WAIT_THROW, WAIT_MELEE = 0x30DB60, 0x310680, 0x310CF0
# Where each goes on a match: the state's on_animation_end_impl (vtable
# +24h, a stub in the fixture's copy of the vtable), the throw 0x33A770,
# the melee's 0x3921A0.
MATCHED = {WAIT_END: STUBS + 0x220, WAIT_THROW: 0x33A770, WAIT_MELEE: 0x3921A0}
WAIT_RETURN = STUBS + 0x230
# Each register_animations (vtable +1Ch): the state's handles, from
# [state+130h], contiguous (read off the registrators 0x24B700..0x24B958).
LAYOUTS = {0x24B700: (0x13C, 5), 0x24B760: (0x144, 5), 0x24B7C0: (0x144, 9), 0x24B820: (0x144, 10),
           0x24B880: (0x140, 4), 0x24B8C0: (0x138, 5), 0x24B920: (0x144, 4)}
# A page of its own: the state's table ends at its end, so a read past the
# handles faults.
EDGE = 0x46000000
# Every other reader of the throw state's set: the pull substate's load of
# it for pull_pin (stopping at pull_pin's entry, or at the store of its
# result), pull_pin itself to its first reference (0x30A1DA, after
# 0x2E9040), the idle substate's check 0x310450, the throw state's check
# 0x33A730, its serialize from the set's load to the byte's write (0x33A541).
PULL_STORED, PULL_PIN, PULL_TAKEN = 0x3103E3, 0x30A120, 0x30A1DA
IDLE_CHECK, CHOICE_CHECK = 0x310450, 0x33A730
SERIALIZE_WRITE = 0x33A541
NO_GRENADE_SLOT = 0x17
# Where the selected grenade slot's item is taken: the original's can-throw
# (0x2E40BF, on to the item's vtable +64h at 0x2E40C6; a gun's update since
# patch 483) and the throw's attach_grenade
# (0x33A7F5, its set stored and the old released by 0x33A851).
CAN_THROW, CAN_ITEM = 0x2E4090, 0x2E40C6
ATTACH_DONE = 0x33A851
INVENTORY, WEAPON_ITEM = WORLD + 0xE000, WORLD + 0x12000
# weapon_core::deserialize 0x2E3490: from its read of m_current_ammo_id to the
# reference it takes on that ammo slot's stack (0x2E3557), and from the ammo
# switch's time to the store of m_next_ammo_id (0x2E35F3). The ammo slots
# (+5ACh) hold +5B0h inventory slot indices; the inventory's slots are at
# +10Ch, each stack's reference count at +0D0h.
AMMO_CURRENT, AMMO_CURRENT_END = 0x2E350A, 0x2E3557
AMMO_NEXT, AMMO_NEXT_END = 0x2E35C4, 0x2E35F3
# The magazine and fire-queue stores (mov [weapon+5E5h/5E6h],cl): the byte CL as
# read from the world, clamped by the guard, then stored. Run the store alone.
MAGAZINE, MAGAZINE_END = 0x2E34F5, 0x2E34FB
FIRE_QUEUE, FIRE_QUEUE_END = 0x2E3504, 0x2E350A

class GuardRun(Run):
    def __init__(self, data):
        super().__init__(data)
        for at in (FSM_END, ANOMALY_END, ARTEFACT_END, DEATH_RETURN, GRENADE_RETURN, SET_THROW_TAKEN,
                   *set(FIRE_VTABLES.values()),
                   PULL_STORED, PULL_TAKEN, SERIALIZE_WRITE, CAN_ITEM, ATTACH_DONE,
                   AMMO_CURRENT_END, AMMO_NEXT_END):
            self.emu.hook_add(UC_HOOK_CODE, self.stop, begin=at, end=at)
        for at in STUBBED:
            self.emu.hook_add(UC_HOOK_CODE, self.stubbed, begin=at, end=at)
        self.emu.hook_add(UC_HOOK_CODE, self.state_reader, begin=STUBS + 0x90, end=STUBS + 0x90)
        self.at_set_throw = False
        self.emu.hook_add(UC_HOOK_CODE, self.set_throw, begin=SET_THROW, end=SET_THROW)
        self.at_pull_pin = False
        self.emu.hook_add(UC_HOOK_CODE, self.pull_pin_entry, begin=PULL_PIN, end=PULL_PIN)
        self.matched = None
        for at in set(MATCHED.values()) | {WAIT_RETURN}:
            self.emu.hook_add(UC_HOOK_CODE, self.wait_stop, begin=at, end=at)
        self.map(EDGE, 0x1000, "check_deserialize_guards' EDGE")

    def wait_stop(self, emu, address, size, _):
        """A callback's match (when that is the one awaited) or its return."""
        if address in (self.matched, WAIT_RETURN):
            self.stop(emu, address, size, _)

    def pull_pin_entry(self, emu, address, size, _):
        """pull_pin's entry: the pull stops there, a run of pull_pin goes on."""
        if self.at_pull_pin:
            self.stop(emu, address, size, _)

    def stubbed(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + STUBBED[address])
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def set_throw(self, emu, address, size, _):
        """grenade_set_core::throw_grenade's entry: the throw stops there,
        a run of throw_grenade itself goes on."""
        if self.at_set_throw:
            self.stop(emu, address, size, _)

    def state_reader(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        self.fsm_calls.append((emu.reg_read(UC_X86_REG_ECX),
                               tuple(self.read(sp + 4*i) for i in (1,2,3))))
        emu.reg_write(UC_X86_REG_EAX, 0x1234)
        emu.reg_write(UC_X86_REG_ESP, sp + 16)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def guard(self, kind, index, align, count=3):
        self.emu.mem_write(WORLD, bytes(0x20000))
        self.emu.mem_write(STACK, bytes(0x10000))
        self.fsm_calls = []
        obj, table, reader = WORLD, WORLD + 0x1a000, WORLD + 0x1b000
        regs = {r: 0x11111111*(i+1) for i,r in enumerate(REGS[:7])}
        sp = FRAME - 0x100 + align
        self.emu.reg_write(UC_X86_REG_EFLAGS, 0x202)
        self.emu.reg_write(UC_X86_REG_XMM0, 0x123456789abcdef)
        self.emu.reg_write(UC_X86_REG_XMM7, 0xfedcba987654321)
        for n in range(count):
            node = table + 0x100 + n*0x20
            self.word(table + n*4, node)
            self.word(node, table + 0x500)
            self.word(node+4, node+0x20 if n+1<count else 0)
        self.word(table+0x500+0x14, STUBS+0x90)
        if kind == FSM:
            self.word(obj+8, table+0x100 if count else 0)
            self.word(reader+4, reader+0x20)
            self.emu.mem_write(reader+0x20, bytes([index]))
            self.word(sp+4, 0x11)
            self.word(sp+8, 0x22)
            regs.update({UC_X86_REG_ESI: obj, UC_X86_REG_EDI: reader})
        elif kind == ANOMALY:
            self.word(obj+0x68, table)
            self.word(obj+0x6c, table+count*4)
            regs.update({UC_X86_REG_EDI: obj, UC_X86_REG_ECX: index})
        else:
            self.word(obj+0x18940, table)
            self.word(obj+0x18944, table+count*4)
            regs.update({UC_X86_REG_ECX: obj, UC_X86_REG_EAX: index, UC_X86_REG_EDX: table})
        self.start(kind, regs, sp)
        return self.stopped, tuple(self.emu.reg_read(r) for r in REGS), self.fsm_calls

    def death(self, index, align, count=2):
        """get_death_animations from a call with `index`, the set's two lists
        `count` long, each slot a resource of its own and every slot past them
        PAST: the result is the out pair and every resource's count, so which
        slot was read shows."""
        self.emu.mem_write(WORLD, bytes(0x20000))
        self.emu.mem_write(STACK, bytes(0x10000))
        self.fsm_calls = []
        sets, death, hud, out = WORLD, WORLD + 0x1a000, WORLD + 0x1b000, WORLD + 0x1c000
        resources = [WORLD + 0x1d000 + 0x100*(t*4 + n) for t in range(2) for n in range(count)]
        for t, table in enumerate((death, hud)):
            for n in range(count):
                self.word(resources[t*count + n] + 0xDC, REFS)
                self.word(table + n*4, resources[t*count + n])
            for n in range(count, 256):
                self.word(table + n*4, PAST)
        self.word(sets + 0x590, death)
        self.word(sets + 0x594, count)
        self.word(sets + 0xA20, hud)
        self.word(sets + 0xA24, count)
        regs = {r: 0x11111111*(i+1) for i,r in enumerate(REGS[:7])}
        sp = FRAME - 0x100 + align
        for n, value in enumerate((DEATH_RETURN, sets, out, index)):
            self.word(sp + 4*n, value)
        self.emu.reg_write(UC_X86_REG_EFLAGS, 0x202)
        self.emu.reg_write(UC_X86_REG_XMM0, 0x123456789abcdef)
        self.emu.reg_write(UC_X86_REG_XMM7, 0xfedcba987654321)
        try:
            self.start(DEATH, regs, sp)
        except RuntimeError:
            return None
        counts = tuple(self.read(r + 0xDC) for r in resources)
        return self.stopped, tuple(self.emu.reg_read(r) for r in REGS), self.read(out), self.read(out+4), counts

    def fresh(self, align):
        self.emu.mem_write(WORLD, bytes(0x20000))
        self.emu.mem_write(STACK, bytes(0x10000))
        self.fsm_calls = []
        self.emu.reg_write(UC_X86_REG_EFLAGS, 0x202)
        self.emu.reg_write(UC_X86_REG_XMM0, 0x123456789abcdef)
        self.emu.reg_write(UC_X86_REG_XMM7, 0xfedcba987654321)
        return {r: 0x11111111*(i+1) for i,r in enumerate(REGS[:7])}, FRAME - 0x100 + align

    def fire(self, index, align, vtable):
        """A fire state of `vtable` deserialized through its vtable (+14h),
        the stream's byte `index`: where it stops, the registers and the byte
        stored at +16Ch."""
        regs, sp = self.fresh(align)
        state, reader = WORLD, WORLD + 0x13000
        self.emu.mem_write(state + 0x16C, b'\xEE')
        self.word(reader + 4, reader + 0x20)
        self.emu.mem_write(reader + 0x20, bytes([index]))
        for n, value in enumerate((GRENADE_RETURN, reader, 0, 0)):
            self.word(sp + 4*n, value)
        regs[UC_X86_REG_ECX] = state
        self.start(self.read(vtable + 0x14), regs, sp)
        return self.stopped, tuple(self.emu.reg_read(r) for r in REGS), self.emu.mem_read(state + 0x16C, 1)[0]

    def clamp_store(self, start, end, field, bound_at, byte, align, bound):
        """The magazine or fire-queue store (CL -> [weapon+field]): a weapon
        with its bound (capacity or fire-queue count) at +bound_at, CL the
        world's byte. Returns the byte stored."""
        regs, sp = self.fresh(align)
        weapon, reader = WORLD, WORLD + 0x13000
        self.emu.mem_write(weapon + bound_at, bytes([bound]))
        self.emu.mem_write(weapon + field, b'\xAA')
        self.word(reader + 4, reader + 0x20)      # a mapped cursor: [ebx+4] at END is safe
        regs[UC_X86_REG_EBX] = reader
        regs[UC_X86_REG_EDI] = weapon
        regs[UC_X86_REG_ECX] = (regs[UC_X86_REG_ECX] & ~0xff) | byte
        self.calls, self.lines, self.stopped, self.receipts = [], [], None, []
        for reg, value in regs.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        h = self.emu.hook_add(UC_HOOK_CODE, lambda u, a, s, _: u.emu_stop(), begin=end, end=end)
        try:
            self.emu.emu_start(start, 0, count=20_000)
        finally:
            self.emu.hook_del(h)
        return self.emu.mem_read(weapon + field, 1)[0]

    def ammo(self, start, index, align, count):
        """A weapon of `count` ammo slots read from `start` with the stream's
        byte `index` (after a switch time of 0 for the next ammo id): where it
        stops, the registers, the bytes stored at +5B1h and +5B2h, and every
        listed stack's reference count. Each listed slot holds a stack of its
        own; the list ends at the page's end, so a read past it faults."""
        regs, sp = self.fresh(align)
        weapon, reader, stacks = WORLD, WORLD + 0x13000, WORLD + 0x14000
        listed = EDGE + 0x1000 - 4*count
        self.emu.mem_write(EDGE, bytes(0x1000))
        for n in range(count):
            self.word(listed + 4*n, 8 + n)
            self.word(INVENTORY + 0x10C + 4*(8 + n), stacks + 0x100*n)
            self.word(stacks + 0x100*n + 0xD0, REFS)
        self.word(weapon + 0x5AC, listed if count else 0)
        self.emu.mem_write(weapon + 0x5B0, bytes([count, 0xEE, 0xEE]))
        self.word(weapon + 0x260, INVENTORY)
        self.word(reader + 4, reader + 0x20)
        self.emu.mem_write(reader + 0x20, (bytes([index]) if start == AMMO_CURRENT else
                                           struct.pack("<I", 0) + bytes([index])))
        regs.update({UC_X86_REG_EBX: reader, UC_X86_REG_EDI: weapon})
        try:
            self.start(start, regs, sp)
        except RuntimeError:
            return None
        # After the next id's store CL still holds the byte as read; the
        # native's next instruction but one overwrites ECX (0x2E35F9).
        kept = [r for r in REGS if start == AMMO_CURRENT or r != UC_X86_REG_ECX]
        return (self.stopped, tuple(self.emu.reg_read(r) for r in kept),
                bytes(self.emu.mem_read(weapon + 0x5B1, 2)),
                tuple(self.read(stacks + 0x100*n + 0xD0) for n in range(count)))

    def throw_state(self, index, grenades, vtable=GRENADE_SETS[1]):
        """A throw grenade state at WORLD: its set (of `vtable`) holds
        `grenades` grenades (None: no set), each its own object, every slot
        past them PAST."""
        state, sub, set_, table = WORLD, WORLD + 0x1000, WORLD + 0x2000, WORLD + 0x3000
        self.word(state + 0x150, sub)            # the substate: +13Ch clear
        self.emu.mem_write(state + 0x180, bytes([index]))
        if grenades is not None:
            self.word(state + 0x17C, set_)
            self.word(set_, vtable)
            self.word(set_ + 0x268, table)
            self.word(set_ + 0x26C, table + grenades*4)
            for n in range(256):
                grenade = WORLD + 0x4000 + n*0x200
                self.word(table + n*4, grenade if n < grenades else PAST)
                if n < grenades:
                    self.emu.mem_write(grenade + 0x154, bytes([n & 1]))  # ready or not, by slot
        # Its weapon (the throw reads [[state+120h]+8] for the player), the
        # player's inventory (+10Ch) and its grenade slot (+17Ch).
        self.word(state + 0x120, WORLD + 0x7000)
        self.word(WORLD + 0x7008, WORLD + 0x8000)
        self.word(WORLD + 0x810C, WORLD + 0xE000)
        self.word(WORLD + 0xE17C, 14)
        # The set's own: its slot 14, its config (+25Ch; stacked +22Ah) and
        # amount (+260h), what pull_pin reads before (+248h's +18FBCh, +2BCh).
        self.word(set_ + 0x254, 14)
        self.word(set_ + 0x25C, WORLD + 0xF000)
        self.emu.mem_write(WORLD + 0xF22A, b'\x01')
        self.emu.mem_write(set_ + 0x260, struct.pack('<H', 1))
        self.word(set_ + 0x248, WORLD + 0x10000 - 0x18FBC + 0x100)
        return state

    def ready(self, index, align, grenades, vtable=GRENADE_SETS[1]):
        """is_ready_for_transition of a throw state with `index`: its result."""
        regs, sp = self.fresh(align)
        regs[UC_X86_REG_ECX] = self.throw_state(index, grenades, vtable)
        self.word(sp, GRENADE_RETURN)
        try:
            self.start(READY, regs, sp)
        except RuntimeError:
            return None
        return self.stopped, tuple(self.emu.reg_read(r) for r in REGS)

    def throw(self, index, align, grenades, vtable=GRENADE_SETS[1]):
        """The throw state's throw with `index`: where it stops (the set's
        throw_grenade, or its return), the registers and, at the set's
        throw, the index and the arguments it hands on."""
        regs, sp = self.fresh(align)
        regs[UC_X86_REG_ESI] = self.throw_state(index, grenades, vtable)
        self.word(sp, GRENADE_RETURN)
        self.at_set_throw = True
        self.start(THROW, regs, sp)
        at = self.stopped
        handed = None
        if at == SET_THROW:
            esp = self.emu.reg_read(UC_X86_REG_ESP)
            handed = (self.emu.reg_read(UC_X86_REG_EAX) & 0xff, tuple(self.read(esp + 4*n) for n in range(1, 4)))
        return at, tuple(self.emu.reg_read(r) for r in REGS), handed

    def set_throw_runs(self, index, align, grenades):
        """grenade_set_core::throw_grenade itself with `index`, to its first
        reference: False when it faults (the live write through a slot past
        the set)."""
        regs, sp = self.fresh(align)
        self.throw_state(index, grenades)
        for n, value in enumerate((GRENADE_RETURN, WORLD + 0x2000, WORLD + 0x5000, WORLD + 0x6000)):
            self.word(sp + 4*n, value)
        regs[UC_X86_REG_EAX] = index
        self.at_set_throw = False
        try:
            self.start(SET_THROW, regs, sp)
        except RuntimeError:
            return False
        return self.stopped == SET_THROW_TAKEN

    def wait(self, callback, vtable, index, align, match):
        """`callback` (an animation-end callback) on a state of `vtable`
        whose handles end at the end of the EDGE page, waiting for `index`,
        the ending clip that slot's handle (`match`) or another: where it
        stops (the match's continuation or the return) and the registers,
        None when it faults; and the state's +12Dh."""
        regs, sp = self.fresh(align)
        self.emu.mem_write(EDGE, bytes(0x1000))
        offset, count = LAYOUTS[self.read(vtable + 0x1C)]
        state = EDGE + 0x1000 - (offset + count*4)
        methods, weapon, owner, params = WORLD + 0x9000, WORLD + 0xA000, WORLD + 0xB000, WORLD + 0xD000
        for n in range(16):
            self.word(methods + 4*n, self.read(vtable + 4*n))
        self.word(methods + 0x24, MATCHED[WAIT_END])   # on_animation_end_impl
        self.word(state, methods)
        self.word(state + 0x120, weapon)
        self.word(weapon + 8, owner)
        self.word(state + 0x130, state + offset)
        self.emu.mem_write(state + 0x134, bytes([index]))
        if callback == WAIT_THROW:
            self.word(state + 0x138, WORLD + 0xC000)  # the throw state
        for n in range(count):
            self.word(state + offset + 4*n, 0x50000000 + 0x10*n)
        self.word(params, owner if callback == WAIT_THROW else weapon)
        self.word(params + 4, 0x50000000 + 0x10*index if match else 0x12345678)
        self.word(sp, WAIT_RETURN)
        self.word(sp + 4, params)
        regs[UC_X86_REG_ECX] = state
        self.matched = MATCHED[callback]
        try:
            self.start(callback, regs, sp)
        except RuntimeError:
            return None
        finally:
            self.matched = None
        return self.stopped, tuple(self.emu.reg_read(r) for r in REGS), self.emu.mem_read(state + 0x12D, 1)[0]

    def weapon_states(self, data):
        """Every weapon state class's vtable (RTTI, offset 0) whose
        register_animations walks a table of handles."""
        found = []
        for name, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            if not name.startswith(b'.rdata'):
                continue
            lo, hi = base.IMAGE_BASE + rva, base.IMAGE_BASE + rva + rsize
            for p in range(lo, hi - 8, 4):
                col = self.read(p)
                if not (lo <= col < hi - 16) or self.read(col) or self.read(col + 4):
                    continue
                td = self.read(col + 12)
                if not (base.IMAGE_BASE < td < hi + 0x2000000):
                    continue
                label = bytes(self.emu.mem_read(td + 8, 160)).split(b'\0')[0]
                if re.search(rb'weapon_core_\w*(state|substate)', label) and self.read(p + 4 + 0x1C) in range(0x24B700, 0x24B960):
                    found.append((label.decode(), p + 4))
        return found

    def pull(self, amount, align, grenades, vtable=GRENADE_SETS[1]):
        """The pull substate's load of its throw state's set with the set's
        `amount`: where it stops (pull_pin's entry, with its set argument;
        or the store of the pull's result, with the stored index)."""
        regs, sp = self.fresh(align)
        state = self.throw_state(0xFF, grenades, vtable)
        if grenades is not None:
            self.emu.mem_write(WORLD + 0x2000 + 0x260, struct.pack('<H', amount))
        # The pull substate (the sound wrapper's initialize, through its
        # vtable +4, into 0x3103A0): its weapon's user's +324h is pull_pin's
        # second argument, +138h its throw state.
        sub = WORLD + 0x11000
        self.word(sub + 0x120, WORLD + 0x7000)
        self.word(sub + 0x138, state)
        self.word(WORLD + 0x8324, 0x1234)
        self.word(sp, GRENADE_RETURN)
        regs[UC_X86_REG_ECX] = sub
        self.at_pull_pin = True
        try:
            self.start(self.read(PULL_VTABLE + 4), regs, sp)
        finally:
            self.at_pull_pin = False
        if self.stopped == PULL_PIN:
            esp = self.emu.reg_read(UC_X86_REG_ESP)
            return PULL_PIN, (self.read(esp + 4), self.read(esp + 8))
        return self.stopped, self.emu.mem_read(state + 0x180, 1)[0]

    def pull_pin_runs(self, amount, align, grenades):
        """pull_pin itself on a stacked set of `grenades` with `amount`, to
        its first reference: False when it faults (the reference taken
        through the slot past the set)."""
        regs, sp = self.fresh(align)
        self.throw_state(0xFF, grenades)
        self.emu.mem_write(WORLD + 0x2000 + 0x260, struct.pack('<H', amount))
        for n, value in enumerate((GRENADE_RETURN, WORLD + 0x2000, 0)):
            self.word(sp + 4*n, value)
        try:
            self.start(PULL_PIN, regs, sp)
        except RuntimeError:
            return False
        return self.stopped == PULL_TAKEN

    def check(self, at, align, grenades, vtable=GRENADE_SETS[1], selected=14, wanted=1):
        """The idle substate's (IDLE_CHECK) or the throw state's
        (CHOICE_CHECK) compare of the inventory's grenade slot (`selected`)
        with the set's: where it returns, EAX and ESP; None when it faults."""
        regs, sp = self.fresh(align)
        state = self.throw_state(0xFF, grenades, vtable)
        self.word(WORLD + 0xE17C, selected)
        sub = WORLD + 0x11000
        self.word(sub + 0x138, state)
        regs[UC_X86_REG_ECX] = sub if at == IDLE_CHECK else state
        self.word(sp, GRENADE_RETURN)
        self.word(sp + 4, wanted)
        # The idle substate's check through its sound wrapper's vtable
        # (+18h); the throw state's is called directly (0x33A11D..).
        entry = self.read(IDLE_VTABLE + 0x18) if at == IDLE_CHECK else at
        try:
            self.start(entry, regs, sp)
        except RuntimeError:
            return None
        return self.stopped, self.emu.reg_read(UC_X86_REG_EAX) & 0xff, self.emu.reg_read(UC_X86_REG_ESP)

    def serialized(self, align, grenades, vtable=GRENADE_SETS[1]):
        """The throw state's serialize from its set's load to the slot
        byte's write: DL, ECX and the other registers; None on a fault."""
        regs, sp = self.fresh(align)
        regs[UC_X86_REG_ECX] = self.throw_state(0xFF, grenades, vtable)
        for n, value in enumerate((GRENADE_RETURN, WORLD + 0x13000, 0)):
            self.word(sp + 4*n, value)
        try:
            self.start(self.read(THROW_VTABLE + 0x10), regs, sp)
        except RuntimeError:
            return None
        values = tuple(self.emu.reg_read(r) for r in REGS)
        return self.stopped, values[REGS.index(UC_X86_REG_EDX)] & 0xff, values[REGS.index(UC_X86_REG_ECX)], \
            tuple(v for r, v in zip(REGS, values) if r not in (UC_X86_REG_ECX, UC_X86_REG_EDX))

    def selected_slots(self):
        """The inventory's slots: a grenade set in 14, a weapon in 7, slot 13
        empty; past them (+168h) the artefact slots' pointer into them."""
        self.throw_state(0xFF, 4, GRENADE_SETS[1])
        self.word(WEAPON_ITEM, NOT_A_GRENADE_SET)
        self.word(INVENTORY + 0x10C + 14*4, WORLD + 0x2000)
        self.word(INVENTORY + 0x10C + 7*4, WEAPON_ITEM)
        self.word(INVENTORY + 0x168, INVENTORY + 0x10C + 19*4)

    def can_throw(self, slot, align):
        """can-throw's take of the selected slot's item: where it goes (on
        to the item's call, or its return), ECX, EAX, ESI and ESP."""
        regs, sp = self.fresh(align)
        self.selected_slots()
        self.word(INVENTORY + 0x17C, slot)
        # Its weapon: a state that may throw ([[+278h]+20h]+24h not 4, +5ECh
        # 6), its user the throw state's (inventory +10Ch).
        weapon = WORLD + 0x14000
        self.word(weapon + 0x278, weapon + 0x400)
        self.word(weapon + 0x420, weapon + 0x500)
        self.word(weapon + 0x5EC, 6)
        self.word(weapon + 8, WORLD + 0x8000)
        self.word(sp, GRENADE_RETURN)
        regs[UC_X86_REG_ECX] = weapon
        self.start(CAN_THROW, regs, sp)
        return self.stopped, tuple(self.emu.reg_read(r) for r in
                                   (UC_X86_REG_ECX, UC_X86_REG_EAX, UC_X86_REG_ESI, UC_X86_REG_ESP))

    def goes_to_a_throw(self, slot):
        """Whether an idle gun of the same user goes on to a throw at its update."""
        regs, sp = self.fresh(0)
        self.selected_slots()
        self.word(INVENTORY + 0x17C, slot)
        for n in range(4):
            self.word(WORLD + 0x4000 + n*0x200 + 0xF0, 1)       # each grenade kept by its set
            self.word(WORLD + 0x4000 + n*0x200 + 0x14C, gun_user.NEVER)     # and not thrown
        user = gun_user.User(self.emu, WORLD + 0x14000, WORLD + 0x8000, WORLD + 0x18000)
        user.gun_does(gun_user.IDLE, gun_user.THROW)
        self.word(sp, GRENADE_RETURN)
        self.start(gun_user.UPDATE, {**regs, UC_X86_REG_ECX: user.weapon}, sp)
        assert self.stopped == GRENADE_RETURN
        return user.doing() == gun_user.THROW

    def attach(self, slot, align):
        """attach_grenade's take of the selected slot's item: the throw
        state's set after it, and the reference words (+0D0h) of every
        object it could touch."""
        regs, sp = self.fresh(align)
        self.selected_slots()
        self.word(INVENTORY + 0x17C, slot)
        state = WORLD
        self.word(state + 0x17C, 0)
        self.word(sp, GRENADE_RETURN)
        regs[UC_X86_REG_ECX] = state
        # The throw state's initialize, through its vtable (+4): attach first.
        self.start(self.read(THROW_VTABLE + 4), regs, sp)
        touched = tuple(self.read(at + 0xD0) for at in (WORLD + 0x2000, WEAPON_ITEM, INVENTORY + 0x10C + 19*4))
        return self.stopped, self.read(state + 0x17C), touched


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('exe')
    args = parser.parse_args()
    original = open(args.exe,'rb').read()
    built, _ = base.build(original, 'section', open(base.default_bin('section'),'rb').read(),
                          None, open(base.late_join_bin(),'rb').read())
    stock, ours = GuardRun(original), GuardRun(bytes(built))
    states = stock.weapon_states(original)
    layouts = {stock.read(vtable + 0x1C) for _, vtable in states}
    assert layouts == set(LAYOUTS), [hex(l) for l in layouts]
    print(f'{len(states)} weapon state classes with a table of handles (RTTI): {len(layouts)} layouts')
    checks = 0
    for align in (0,4,8,12):
        for kind, end in ((FSM,FSM_END),(ANOMALY,ANOMALY_END),(ARTEFACT,ARTEFACT_END)):
            for index in (0,1,2):
                expected = stock.guard(kind,index,align)
                actual = ours.guard(kind,index,align)
                assert actual == expected, (hex(kind), index, align, actual, expected)
                checks += 1
            for count,index in ((3,3),(3,254),(3,255),(0,0)):
                at, regs, calls = ours.guard(kind,index,align,count)
                assert at == end, (hex(kind),index,hex(at))
                if kind == FSM: assert not calls
                elif kind == ANOMALY: assert regs[REGS.index(UC_X86_REG_EBP)] == 0
                else: assert regs[REGS.index(UC_X86_REG_EAX)] == 0
                assert regs[REGS.index(UC_X86_REG_ESP)] == FRAME-0x100+align
                assert regs[REGS.index(UC_X86_REG_XMM0)] == 0x123456789abcdef
                assert regs[REGS.index(UC_X86_REG_XMM7)] == 0xfedcba987654321
                checks += 1
        for count in (1, 2):
            for index in range(count):
                expected = stock.death(index, align, count)
                assert expected is not None and expected[0] == DEATH_RETURN, (index, count, expected)
                assert expected[-1] != (REFS,)*(2*count), expected  # a reference was taken
                assert ours.death(index, align, count) == expected, (index, count, align)
                checks += 1
            for index in (count, count + 1, 255):
                assert stock.death(index, align, count) is None, (index, count)  # the live fault
                # Past the lists: what the game does with the first death animation.
                assert ours.death(index, align, count) == stock.death(0, align, count), (index, count, align)
                checks += 1
        # A fire state's two fire animations: 0 and 1 are stored as read,
        # any other byte as 0 (the stock stores it, and the presentation then
        # takes a reference through [state+164h+index*4]).
        for vtable, end in FIRE_VTABLES.items():
            for index in (0, 1):
                expected = stock.fire(index, align, vtable)
                assert expected[0] == end and expected[2] == index, expected
                assert ours.fire(index, align, vtable) == expected, (hex(vtable), index, align)
                checks += 1
            for index in (2, 100, 254, 255):
                assert stock.fire(index, align, vtable)[2] == index  # the live store
                assert ours.fire(index, align, vtable) == stock.fire(0, align, vtable), (hex(vtable), index, align)
                checks += 1
        # A weapon's current and next ammo ids: in its ammo slots they run as
        # the stock (the current one takes a reference on its slot's stack);
        # past them the stock reads past the list (the current one at once,
        # 0x2E3528; the next one is stored as read and indexes the list at
        # the switch's end, 0x2E0A91), ours stores 0, the first.
        for count in (0, 1, 3):
            for start, end, at in ((AMMO_CURRENT, AMMO_CURRENT_END, 0), (AMMO_NEXT, AMMO_NEXT_END, 1)):
                for index in sorted({0, *range(count)}):
                    expected = stock.ammo(start, index, align, count)
                    if count or start == AMMO_NEXT:
                        assert expected is not None and expected[0] == end and expected[2][at] == index, expected
                    assert ours.ammo(start, index, align, count) == expected, (hex(start), index, count, align)
                    checks += 1
                for index in (count, count + 1, 7, 255):
                    if index == 0:
                        continue
                    if start == AMMO_CURRENT and count:
                        assert stock.ammo(start, index, align, count) is None, (index, count)  # the live read
                    elif start == AMMO_NEXT:
                        assert stock.ammo(start, index, align, count)[2][at] == index  # the live store
                    assert ours.ammo(start, index, align, count) == stock.ammo(start, 0, align, count), \
                        (hex(start), index, count, align)
                    checks += 1
        # The magazine: at most the capacity (+5E4h) stored as read, more as
        # the capacity (the double-barrel's idle lexeme indexes its three
        # handles by it); the fire-queue type: under the count (+5E7h) as
        # read, more as 0 (the draw and fire states index the array).
        for bound in (0, 2, 8):
            for byte in sorted({0, 1, bound, bound + 1 if bound < 255 else 255, 7, 255}):
                mag = ours.clamp_store(MAGAZINE, MAGAZINE_END, 0x5E5, 0x5E4, byte, align, bound)
                assert mag == min(byte, bound), (byte, bound, mag)
                assert stock.clamp_store(MAGAZINE, MAGAZINE_END, 0x5E5, 0x5E4, byte, align, bound) == byte
                fq = ours.clamp_store(FIRE_QUEUE, FIRE_QUEUE_END, 0x5E6, 0x5E7, byte, align, bound)
                assert fq == (byte if byte == 0 or byte < bound else 0), (byte, bound, fq)
                assert stock.clamp_store(FIRE_QUEUE, FIRE_QUEUE_END, 0x5E6, 0x5E7, byte, align, bound) == byte
                checks += 2
        # A throw's grenade: one of the set's runs as the stock; none (0FFh)
        # is not ready and, at the throw, throws nothing; past the set (or
        # with no set) the stock reads (is_ready) or writes (throw_grenade's
        # reference) through the slot past it, ours is not ready and throws
        # nothing.
        for grenades in (1, 4):
            for index in range(grenades):
                expected = stock.ready(index, align, grenades)
                assert expected is not None and expected[0] == GRENADE_RETURN, (index, grenades)
                assert ours.ready(index, align, grenades) == expected, (index, grenades, align)
                expected = stock.throw(index, align, grenades)
                assert expected[0] == SET_THROW and expected[2][0] == index, expected
                assert ours.throw(index, align, grenades) == expected, (index, grenades, align)
                assert stock.set_throw_runs(index, align, grenades)
                checks += 1
            not_ready = stock.ready(0xFF, align, grenades)
            assert not_ready is not None and not_ready[1][0] == 0, not_ready
            assert ours.ready(0xFF, align, grenades) == not_ready
            for index in (grenades, grenades + 1, 254):
                assert stock.ready(index, align, grenades) is None, (index, grenades)  # the live read
                assert not stock.set_throw_runs(index, align, grenades), (index, grenades)  # the live write
                assert stock.throw(index, align, grenades)[0] == SET_THROW  # handed on unbounded
                assert ours.ready(index, align, grenades) == not_ready, (index, grenades, align)
                checks += 1
            for index in (grenades, 254, 0xFF):
                at, regs, handed = ours.throw(index, align, grenades)
                assert at == GRENADE_RETURN and handed is None, (index, grenades, hex(at))
                assert regs[REGS.index(UC_X86_REG_ESP)] == FRAME - 0x100 + align + 4
                for r, value in zip(REGS[1:7], (0x22222222, 0x33333333, 0x44444444, WORLD, 0x66666666, 0x77777777)):
                    assert regs[REGS.index(r)] == value, (index, r, hex(regs[REGS.index(r)]))
                checks += 1
        assert stock.ready(0, align, None) is None  # no set: the stock reads [0+268h]
        assert ours.ready(0, align, None) == stock.ready(0xFF, align, None)
        assert ours.throw(0, align, None)[0] == GRENADE_RETURN
        checks += 1
        # Either grenade set's vtable runs as the stock; another item's in
        # the grenade slot (a weapon's) is not a grenade set: the stock reads
        # its +268h as a vector, ours is not ready and throws nothing.
        for vtable in GRENADE_SETS:
            assert ours.ready(1, align, 4, vtable) == stock.ready(1, align, 4, vtable)
            assert ours.throw(1, align, 4, vtable) == stock.throw(1, align, 4, vtable)
        assert stock.throw(1, align, 4, NOT_A_GRENADE_SET)[0] == SET_THROW
        assert ours.ready(1, align, 4, NOT_A_GRENADE_SET) == stock.ready(0xFF, align, 4)
        assert ours.throw(1, align, 4, NOT_A_GRENADE_SET)[0] == GRENADE_RETURN
        checks += 1
        # Every other reader of the set. A grenade set of either vtable runs
        # as the stock; a weapon in the grenade slot or no set: the stock
        # takes it as a set (or faults on [0+...]), ours as no grenade set.
        set_ = WORLD + 0x2000
        for vtable in GRENADE_SETS:
            for amount in (1, 4):  # the pull takes grenade amount-1: 0, 3
                expected = stock.pull(amount, align, 4, vtable)
                assert expected == (PULL_PIN, (set_, 0x1234)), expected
                assert ours.pull(amount, align, 4, vtable) == expected
                assert stock.pull_pin_runs(amount, align, 4)
            for at in (IDLE_CHECK, CHOICE_CHECK):
                for selected in (14, 15, NO_GRENADE_SLOT):
                    expected = stock.check(at, align, 4, vtable, selected)
                    assert expected is not None and expected[0] == GRENADE_RETURN
                    assert ours.check(at, align, 4, vtable, selected) == expected
            expected = stock.serialized(align, 4, vtable)
            assert expected[:3] == (SERIALIZE_WRITE, 14, set_), expected
            assert ours.serialized(align, 4, vtable) == expected
            checks += 1
        # The pull past the set's grenades (amount 5 of 4: grenade 4; an
        # empty stack: grenade 0FFh): the stock takes a reference through the
        # slot past them; ours pulls nothing and stores 0FFh.
        for amount in (5, 0, 200):
            assert not stock.pull_pin_runs(amount, align, 4), amount
            assert stock.pull(amount, align, 4)[0] == PULL_PIN
            assert ours.pull(amount, align, 4) == (PULL_STORED, 0xFF), amount
            checks += 1
        for vtable, grenades in ((NOT_A_GRENADE_SET, 4), (None, None)):
            if vtable is None:
                assert stock.pull(1, align, None)[0] == PULL_PIN  # pull_pin of no set: [0+2BCh]
                assert stock.serialized(align, None) is None      # [0+254h]
            else:
                assert stock.pull(1, align, 4, vtable)[0] == PULL_PIN
                assert stock.serialized(align, 4, vtable)[1] == 14  # the item's +254h as a slot
            assert ours.pull(1, align, grenades, vtable or 0) == (PULL_STORED, 0xFF)
            ser = ours.serialized(align, grenades, vtable or 0)
            assert ser[:3] == (SERIALIZE_WRITE, NO_GRENADE_SLOT, set_ if vtable else 0), ser
            assert ser[3] == stock.serialized(align, 4)[3]
            for at in (IDLE_CHECK, CHOICE_CHECK):
                for selected in (14, NO_GRENADE_SLOT):
                    if vtable is None:
                        assert stock.check(at, align, None, 0, selected) is None
                    for wanted in (0, 1):
                        actual = ours.check(at, align, grenades, vtable or 0, selected, wanted)
                        none = selected == NO_GRENADE_SLOT
                        result = (not none) if at == IDLE_CHECK else (wanted == none)
                        pops = 4 if at == IDLE_CHECK else 8
                        assert actual == (GRENADE_RETURN, int(result), FRAME - 0x100 + align + pops), \
                            (hex(at), selected, wanted, actual)
            checks += 1
        # The selected grenade slot's item: a grenade set is taken as the
        # stock does; a weapon, an empty slot or 17h (none: the stock reads
        # the artefact slots' pointer at +168h as an item and counts a
        # reference into the inventory) cannot throw, and the throw holds
        # no set.
        expected = stock.can_throw(14, align)
        assert expected[0] == CAN_ITEM and expected[1][0] == WORLD + 0x2000, expected
        assert ours.goes_to_a_throw(14)
        expected = stock.attach(14, align)
        assert expected[:2] == (ATTACH_DONE, WORLD + 0x2000), expected
        assert ours.attach(14, align) == expected
        for slot, item in ((7, WEAPON_ITEM), (13, 0)):
            assert stock.can_throw(slot, align)[:2][0] == CAN_ITEM
            assert stock.can_throw(slot, align)[1][0] == item  # its vtable +64h called next
            assert not ours.goes_to_a_throw(slot)
            assert stock.attach(slot, align)[1] == item
            assert ours.attach(slot, align)[:2] == (ATTACH_DONE, 0)
            checks += 1
        stocked = stock.attach(NO_GRENADE_SLOT, align)
        assert stocked[1] == INVENTORY + 0x10C + 19*4 and stocked[2][2] == 2, stocked  # the live writes
        assert ours.attach(NO_GRENADE_SLOT, align) == (ATTACH_DONE, 0, (0, 0, 0))
        checks += 1
        # An animation to wait for: every weapon state class (by its
        # register_animations, the layout of its handles), at each callback
        # that serves it. In its handles: the stock's match or no match;
        # past them (one past, the show state's 63, 0FFh) the stock reads
        # past the object (the page ends there: a fault), ours is no match.
        for label, vtable in states:
            layout = stock.read(vtable + 0x1C)
            offset, count = LAYOUTS[layout]
            callbacks = [WAIT_END] + ([WAIT_THROW] if layout == 0x24B880 else []) \
                + ([WAIT_MELEE] if layout == 0x24B920 else [])
            for callback in callbacks:
                for index in sorted({0, count - 1}):
                    for match in (True, False):
                        expected = stock.wait(callback, vtable, index, align, match)
                        assert expected is not None, (label, hex(callback), index)
                        assert expected[0] == (MATCHED[callback] if match else WAIT_RETURN), (label, index, match)
                        assert ours.wait(callback, vtable, index, align, match) == expected, (label, hex(callback), index, match, align)
                        checks += 1
                for index in sorted({count, 63, 0xFF} - set(range(count))):
                    assert stock.wait(callback, vtable, index, align, True) is None, (label, index)
                    at, regs, ended = ours.wait(callback, vtable, index, align, True)
                    assert at == WAIT_RETURN and ended == 0, (label, hex(callback), index)
                    assert regs[REGS.index(UC_X86_REG_EAX)] == 0
                    assert regs[REGS.index(UC_X86_REG_ESP)] == FRAME - 0x100 + align + 8
                    for r in (UC_X86_REG_EBX, UC_X86_REG_EDI, UC_X86_REG_EBP):
                        assert regs[REGS.index(r)] == {UC_X86_REG_EBX: 0x22222222, UC_X86_REG_EDI: 0x66666666,
                                                       UC_X86_REG_EBP: 0x77777777}[r], (label, r)
                    checks += 1
    print(f'{checks} native guard cases passed (stock equivalence and invalid indices)')

if __name__ == '__main__':
    main()
