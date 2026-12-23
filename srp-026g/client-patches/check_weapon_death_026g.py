#!/usr/bin/env python3
"""Patch 391 (weapon_death, rust/patches/src/weapon_death.rs; docs/notes/weapon-death.md): a
weapon's sounds and effects still waiting when its holder dies end there, with Unicorn.

    python check_weapon_death_026g.py <original survarium.exe>

The game's own code runs on a made-up client weapon, in the original and in the build:

1. Two shot sounds of one key through the weapon's delayed_callbacks_queue<64>::add
   (0x2454A0, as play_from_event 0x2981A0 calls it: the game clock's now, the fire clip's
   length as the spacing), the second 50 ms after the first on the clock (closer than the
   clip): the first plays at once, the second is chained a clip's length after it.
2. A draw before the death (process 0x245860 at the weapon's time, as weapon::draw 0x244E20
   calls it): nothing due yet.
3. The holder dies: weapon::on_player_death (0x2453E0, ECX the item weapon+10h, as
   inventory::on_holder_death calls it) to its return. Its own work is the original's in
   both: weapon_core::on_player_death, the looping particle effect stopped and released.
4. The weapon drawn again, by the corpse a moment later and in the next life (process at
   1150 ms, then 9000 ms).

The original plays the second shot there, after its holder died (the stray shot of the
corpse, or of the next life). The build plays nothing after the death: its queue is empty
from the death on (end = begin), and a sound of the next life plays at once.
"""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base

ADD, PROCESS, ON_PLAYER_DEATH = 0x2454A0, 0x245860, 0x2453E0
THREAD_SLOT = 0x870118                          # GetCurrentThreadId's import (the hooks' thread)
ENVIRONMENT_SLOT = 0x8701B4                     # GetEnvironmentVariableA's: the shot sound log's switch, not set
CHAIN = 4                                       # play_from_event's cap for a third-person user
KEY, SPACING = 0x0CE0, 99                       # (id << 4) + the sound's index; the clip's length, ms

DATA = 0x30000000
WEAPON = DATA                                   # the client weapon; its item at +10h
ITEM = WEAPON + 0x10
QUEUE = WEAPON + 0x9FC                          # begin, end, capacity end
CONFIG = DATA + 0x4000                          # weapon_core's config: +22Ah set, no wear at a death
EFFECT = DATA + 0x4800                          # the looping particle effect (weapon+80Ch)
EFFECT_VT = DATA + 0x4900
FUNCTORS = DATA + 0x5000                        # boost::function objects handed to add
CALLBACK_VT = DATA + 0x6000                     # their manager table: manager, invoker
ITEMS = DATA + 0x8000                           # the queue's storage, 64 items of 38h
STUBS = DATA + 0x10000
MANAGER, INVOKER, EFFECT_STOP, EFFECT_FREE, THREAD_ID, RETURN, ENVIRONMENT = (
    STUBS + 0x00, STUBS + 0x10, STUBS + 0x20, STUBS + 0x30, STUBS + 0x40, STUBS + 0x50, STUBS + 0x60)
STACK = 0x21000000
SP = STACK + 0xF000
GAME = {UC_X86_REG_EBX: 0x0B0B0B0B, UC_X86_REG_EDI: 0x0E0E0E0E, UC_X86_REG_EBP: 0x0019FF00,
        UC_X86_REG_EDX: 0x0D0D0D0D}


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        emu.mem_map(DATA, 0x20000, UC_PROT_ALL)
        emu.mem_map(STACK, 0x10000, UC_PROT_ALL)
        emu.hook_add(UC_HOOK_CODE, self.seen)
        self.calls = []

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def weapon(self):
        self.emu.mem_write(DATA, bytes(0x20000))
        for stub, code in ((MANAGER, "c3"), (INVOKER, "c3"), (EFFECT_STOP, "c3"), (EFFECT_FREE, "c3"),
                           (THREAD_ID, "b801000000c3"), (ENVIRONMENT, "31c0c20c00"), (RETURN, "f4")):
            self.emu.mem_write(stub, bytes.fromhex(code))
        self.word(THREAD_SLOT, THREAD_ID)
        self.word(ENVIRONMENT_SLOT, ENVIRONMENT)
        self.word(ITEM + 0x25C, CONFIG)
        self.emu.mem_write(CONFIG + 0x22A, b"\x01")
        self.word(WEAPON + 0x80C, EFFECT)       # stopped (+0Ch) and released (+28h, 2: kept) at the death
        self.word(EFFECT, EFFECT_VT)
        self.word(EFFECT_VT + 0x0C, EFFECT_STOP)
        self.word(EFFECT_VT + 0x20, EFFECT_FREE)
        self.word(EFFECT + 0x28, 2)
        self.word(CALLBACK_VT, MANAGER)
        self.word(CALLBACK_VT + 4, INVOKER)
        self.word(QUEUE, ITEMS)
        self.word(QUEUE + 4, ITEMS)
        self.word(QUEUE + 8, ITEMS + 64 * 0x38)
        self.calls = []

    def seen(self, emu, address, size, _):
        if address in (INVOKER, MANAGER, EFFECT_STOP, EFFECT_FREE):
            esp = emu.reg_read(UC_X86_REG_ESP)
            if address == INVOKER:
                # invoker(storage, now, run): the storage's first word is the sound's tag
                storage, now, run = (self.read(esp + 4 * i) for i in (1, 2, 3))
                self.calls.append(("played", self.read(storage), now, run & 0xFF))
            else:
                self.calls.append({MANAGER: "managed", EFFECT_STOP: "effect stopped",
                                   EFFECT_FREE: "effect freed"}[address])

    def call(self, start, args, regs):
        """`start` called with stack arguments `args` and registers `regs`, to its return."""
        self.word(SP, RETURN)
        for i, value in enumerate(args):
            self.word(SP + 4 + 4 * i, value)
        for reg, value in {**GAME, **regs}.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, SP)
        self.emu.emu_start(start, RETURN, count=200000)
        assert self.emu.reg_read(UC_X86_REG_ESP) == SP + 4 + 4 * len(args), \
            hex(self.emu.reg_read(UC_X86_REG_ESP))
        return {reg: self.emu.reg_read(reg) for reg in (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI,
                                                         UC_X86_REG_EBP)}

    def shot(self, tag, now, time):
        """A shot's sound at the game clock's `now`, its animation event at `time`."""
        functor = FUNCTORS + 0x40 * tag
        self.word(functor, CALLBACK_VT | 1)     # copied bytewise (as play_from_event's binding)
        self.word(functor + 8, tag)
        self.call(ADD, (QUEUE, CHAIN, now, functor, time, KEY), {UC_X86_REG_EAX: SPACING})

    def draw(self, now):
        self.call(PROCESS, (QUEUE, now), {})

    def pending(self):
        return [self.read(item + 8) for item in range(self.read(QUEUE), self.read(QUEUE + 4), 0x38)
                if self.read(item)]

    def story(self):
        """Steps 1 to 4; what each step did, and the queue's waiting sounds after the death."""
        self.weapon()
        steps = []
        self.shot(1, 1000, 1000)
        self.shot(2, 1050, 1050)
        steps.append(self.calls)
        waiting = self.pending()
        self.calls = []
        self.draw(1050)
        steps.append(self.calls)
        self.calls = []
        regs = self.call(ON_PLAYER_DEATH, (), {UC_X86_REG_ECX: ITEM, UC_X86_REG_ESI: 0x05050505})
        steps.append(self.calls)
        after_death = (self.pending(), self.read(QUEUE + 4) - self.read(QUEUE))
        self.calls = []
        self.draw(1150)
        self.draw(9000)
        steps.append(self.calls)
        self.calls = []
        self.shot(3, 9100, 9100)
        steps.append(self.calls)
        return steps, waiting, after_death, regs


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    (o_steps, o_waiting, o_after, o_regs), (b_steps, b_waiting, b_after, b_regs) = \
        Run(original).story(), Run(bytes(built)).story()

    print("two shots 50 ms apart on the clock, a 99 ms fire clip (add 0x2454A0)")
    for steps, waiting in ((o_steps, o_waiting), (b_steps, b_waiting)):
        assert steps[0] == [("played", 1, 1000, 1)], steps[0]
        assert waiting == [2], waiting
        assert steps[1] == [], steps[1]
    print("  ok the first plays at once, the second waits (chained, due at 1099 ms); a draw at 1050 plays nothing")

    print("the holder dies (weapon::on_player_death 0x2453E0)")
    assert o_steps[2] == b_steps[2] == ["effect stopped"], (o_steps[2], b_steps[2])
    assert o_regs == b_regs, (o_regs, b_regs)
    print("  ok its own work as the original's: the looping effect stopped, its reference kept; registers kept")
    assert o_after[0] == [2], o_after
    assert b_after == ([], 0), b_after
    print("  ok the original keeps the second shot waiting; the build's queue is empty")

    print("the weapon drawn again: by the corpse (1150 ms) and in the next life (9000 ms)")
    assert o_steps[3] == [("played", 2, 1150, 1)], o_steps[3]
    assert b_steps[3] == [], b_steps[3]
    print("  ok the original plays the dead holder's shot; the build plays nothing")
    assert o_steps[4] == b_steps[4] == [("played", 3, 9100, 1)], (o_steps[4], b_steps[4])
    print("  ok a shot of the next life plays at once in both")


if __name__ == "__main__":
    main()
