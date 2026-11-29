#!/usr/bin/env python3
"""Run patch 254 (the Rust patch `tank_place`, tank_place_026g.asm) beside the original.

    python check_tank_place_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are, the original's and the default
build's, and each runs inventory::setup_from_profile's end (0x2FD293..0x2FD2AB: the containers' count
stored, then their range's pointer) on a made-up inventory, for every first quick slot with no item
(0Dh..12h), every count min(artefact slots, 13h - first) and the back slot empty, a backpack
(armor's vtable 0xA1C944) or an oxygen tank (0xA1C874):

- the count stored (+16Ch): the original's; with the tank, at most 12h - first (the six quick places
  are the pockets that hold an item, the tank and the containers; docs/notes/quick-slots.md);
- the range's pointer (+168h) the original's, and every register but EAX and the stack as the
  original leaves them.
"""
import os
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI,
                               UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP)

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

START, END = 0x2FD293, 0x2FD2AB             # movzx ecx,[esp+1Ch] .. xorps after the stores
SITES = {0x2FD29F: "tank_place_containers"}
TANK, ARMOR = 0xA1C874, 0xA1C944             # oxygen_tank's vtable (ctor 0x33E029), armor's (0x33EAC9)
INVENTORY, ITEM, STACK = 0x30000000, 0x30010000, 0x37000000
REGS = (UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP,
        UC_X86_REG_ESP)


class Machine:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at in (INVENTORY, ITEM, STACK):
            emu.mem_map(at, 0x10000, UC_PROT_ALL)

    def run(self, back, first, count):
        """The end of setup_from_profile with the back slot holding an item of vtable `back` (None:
        empty), `first` at [esp+1Ch] and AL `count`: (count stored, pointer stored, registers)."""
        emu = self.emu
        emu.mem_write(INVENTORY, bytes(0x400))
        emu.mem_write(ITEM, struct.pack("<I", back or 0))
        emu.mem_write(INVENTORY + 0x118, struct.pack("<I", ITEM if back else 0))
        sp = STACK + 0x8000
        emu.mem_write(sp, bytes(0x40))
        emu.mem_write(sp + 0x1C, bytes([first]))
        for reg, value in zip(REGS, (0x0B0B0B0B, 0x0C0C0C0C, 0x0D0D0D0D, 0x05050505, INVENTORY, 0x0E0E0E0E, sp)):
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_EAX, 0xAAAAAA00 | count)
        emu.emu_start(START, END, count=200)
        stored = emu.mem_read(INVENTORY + 0x16C, 1)[0]
        pointer = struct.unpack("<I", emu.mem_read(INVENTORY + 0x168, 4))[0]
        return stored, pointer, [emu.reg_read(reg) for reg in REGS]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    late = open(base.late_join_bin(), "rb").read()
    built, _ = base.build(original, "section", code, None, late)
    hooks = {h[0]: h[2] for h in base.RUST_HOOKS if h[2].startswith("tank_place_")}
    if hooks != SITES:
        sys.exit(f"the build hooks {[(hex(v), s) for v, s in hooks.items()]}, not the site")
    stock, patched = Machine(original), Machine(bytes(built))
    failed = cases = 0
    for back, name in ((None, "nothing"), (ARMOR, "a backpack"), (TANK, "an oxygen tank")):
        for first in range(0x0D, 0x13):
            for count in range(0, 0x13 - first + 1):
                cases += 1
                s_count, s_pointer, s_regs = stock.run(back, first, count)
                b_count, b_pointer, b_regs = patched.run(back, first, count)
                want = min(count, 0x12 - first) if back == TANK else count
                if s_count != count or b_count != want or b_pointer != s_pointer or b_regs != s_regs:
                    failed += 1
                    print(f"  FAIL  {name}, first {first:#x}, count {count}: the original {s_count}, the build "
                          f"{b_count} ({want} wanted), pointer {b_pointer:#x}/{s_pointer:#x}, registers "
                          f"{'the same' if b_regs == s_regs else 'differ'}")
    print(f"  {'ok' if not failed else 'FAIL'}  {cases} cases: the count the original's without a tank, at most "
          f"12h - first with one; the pointer and the registers the original's")
    if failed:
        sys.exit(f"{failed} case(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
