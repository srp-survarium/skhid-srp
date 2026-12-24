#!/usr/bin/env python3
"""Patch 604 (battery_box): the box by which bullets find a battery follows it before they fly
(docs/notes/client_patch.md 3.161).

    python check_battery_box_026g.py <original survarium.exe>

Requires Python `unicorn`. The start of bullet_manager::tick (0x321D10), as the world's step calls it, over a
made-up physics world with the moving bodies of a match, in the original and in the build. The update of a box
(bullet_physics_world::update_single_aabb 0x750F0) is told and not run.

- A step in which bullets move: the box of every battery is brought up to date, and of nothing else that moves (a
  grenade, a player's hit body, a body that is in no world). In the original, of nothing.
- A step off the 50 ms grid, one with no bullet in the air and one with no body: nothing.
- The game's own code goes on with the registers and the stack it had.
- The made-up list of moving bodies is the one the game walks: its clearForces (0x9B080) finds the same bodies.
"""
import struct
import sys
from pathlib import Path

from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base
from check_kit_change_026g import HEAP, STACK, STOP, Emu

TICK, GOES_ON = 0x321D10, 0x321D16               # thiscall (dt, time, on the grid), ret 0Ch: past its first three
UPDATE_BOX = 0x750F0                             # thiscall (body), ret 4
CLEAR_FORCES, FORCES = 0x9B080, 0x1B0            # btDiscreteDynamicsWorld::clearForces, thiscall (); a body's force and torque
MANAGER, PHYSICS, WORLD, BODIES, BULLETS = (HEAP + 0x1000 * i for i in range(5))
BODY, PROXY = HEAP + 0x8000, HEAP + 0x18000      # 200h and 40h apart
BATTERY, GRENADE, HIT_BODY = 0xA18, 0x818, 0x40
REGISTERS = {UC_X86_REG_EAX: 0x11111111, UC_X86_REG_EBX: 0x22222222, UC_X86_REG_EDX: 0x33333333,
             UC_X86_REG_ESI: 0x44444444, UC_X86_REG_EDI: 0x55555555, UC_X86_REG_EBP: 0x66666666, UC_X86_REG_ECX: MANAGER}


def body(at):
    return BODY + 0x200 * at


class Step(Emu):
    """A step's bullets and bodies: `groups` of the bodies, None of one that is in no world."""

    def __init__(self, exe, groups, bullets=3):
        super().__init__(exe)
        for at, value in ((MANAGER + 8, BULLETS), (MANAGER + 0xC, BULLETS + 4 * bullets), (MANAGER + 0x98, PHYSICS),
                          (PHYSICS + 0x3C, WORLD), (WORLD + 0xD0, len(groups)), (WORLD + 0xD8, BODIES)):
            self.word(at, value)
        for at, group in enumerate(groups):
            self.word(BODIES + 4 * at, body(at))
            if group is not None:
                self.word(body(at) + 0xC8, PROXY + 0x40 * at)
                self.emu.mem_write(PROXY + 0x40 * at + 4, struct.pack("<2H", group, 0x418))

    def stub(self, emu, address, size, _):
        if address == UPDATE_BOX:
            assert emu.reg_read(UC_X86_REG_ECX) == PHYSICS
            self.calls.append(self.read(emu.reg_read(UC_X86_REG_ESP) + 4))
            self.returns(0, 4)

    def game_walks(self):
        """The bodies the game's own loop over the moving ones comes to."""
        for at in range(8):
            self.word(body(at) + FORCES, 1)
        self.word(STACK, STOP)
        self.emu.reg_write(UC_X86_REG_ECX, WORLD)
        self.emu.reg_write(UC_X86_REG_ESP, STACK)
        self.emu.emu_start(CLEAR_FORCES, STOP, count=10_000)
        return [body(at) for at in range(8) if self.read(body(at) + FORCES) == 0]

    def run(self, on_grid=1):
        """The bodies whose boxes were brought up to date."""
        for at, value in enumerate((STOP, 50, 1000, on_grid)):
            self.word(STACK + 4 * at, value)
        for register, value in REGISTERS.items():
            self.emu.reg_write(register, value)
        self.emu.reg_write(UC_X86_REG_ESP, STACK)
        self.emu.emu_start(TICK, GOES_ON, count=1_000_000)
        now = self.emu.reg_read
        assert now(UC_X86_REG_EIP) == GOES_ON
        assert now(UC_X86_REG_ESP) == STACK - 4 & ~7 and now(UC_X86_REG_EBP) == STACK - 4
        assert self.read(STACK - 4) == REGISTERS[UC_X86_REG_EBP]
        assert all(now(register) == value for register, value in REGISTERS.items() if register != UC_X86_REG_EBP)
        return self.calls


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    match = [HIT_BODY, BATTERY, GRENADE, None, HIT_BODY, BATTERY]
    batteries = [body(at) for at, group in enumerate(match) if group == BATTERY]
    assert Step(original, match).game_walks() == [body(at) for at in range(len(match))]
    assert Step(bytes(built), match).run() == batteries
    assert Step(original, match).run() == []
    print("ok: before the bullets of a step fly, the boxes of both batteries follow them, and no other body's")
    for name, bodies, bullets, on_grid in (("a step off the grid", match, 3, 0), ("no bullet in the air", match, 0, 1),
                                           ("no body that moves", [], 3, 1), ("no battery", [HIT_BODY, GRENADE], 3, 1)):
        for exe in (bytes(built), original):
            assert Step(exe, bodies, bullets).run(on_grid) == [], name
    print("ok: nothing is done in a step off the 50 ms grid, with no bullet in the air, or with no battery")


if __name__ == "__main__":
    main()
