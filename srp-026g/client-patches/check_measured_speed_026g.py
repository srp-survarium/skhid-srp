#!/usr/bin/env python3
"""Patch 168 (tick_parts): the store of a player's measured speed, base_player::assign_physics_transform's at 0x2D9541,
in the original and the built exe, with Unicorn (2.1.4):

    python check_measured_speed_026g.py <original survarium.exe>

The original stores the speed of every step; the build that of the step that ends a tick (the delegate's third
argument, its low byte), and leaves the value as it was in a part. The registers, the stack and the x87 stack are as the
original leaves them. The rule: ../docs/notes/fall_damage.md, "A part of a tick: its least walk and the speed read from
it"; the least walk is patch 473's (check_walk_step_026g.py)."""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_FPSW, UC_X86_REG_FPTAG)

import patch_026g as base

PLAYER, STACK, STUB = 0x41000000, 0x41018000, 0x41020000
THREAD_SLOT = 0x870118                        # GetCurrentThreadId's import slot (a Rust hook asks its thread)
SPEED_STORE, SPEED_STORED, SPEED = 0x2D9541, 0x2D954B, 0x334     # fld [esp+0Ch] / fstp [ebx+334h], and what follows


def f32(x):
    return struct.unpack("<f", struct.pack("<f", x))[0]


def speed_store(data, value, ends_tick, before):
    """The store with `value` in the function's local and `ends_tick` as its third argument: the player's speed after it,
    and the machine's state."""
    emu = Uc(UC_ARCH_X86, UC_MODE_32)
    headers = base.Headers(data)
    for _, rva, vsize, raw, rsize, _ in headers.sections(data):
        start = base.IMAGE_BASE + rva
        emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
        emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
    emu.mem_map(PLAYER, 0x30000, UC_PROT_ALL)
    emu.mem_write(STUB, bytes.fromhex("b801000000c3"))     # mov eax,1 / ret
    emu.mem_write(THREAD_SLOT, struct.pack("<I", STUB))
    esp, ebp = STACK - 0x200, STACK - 0x40
    emu.mem_write(esp + 0xC, struct.pack("<f", value))
    emu.mem_write(ebp + 0x10, struct.pack("<I", ends_tick))
    emu.mem_write(PLAYER + SPEED, struct.pack("<f", before))
    regs = {UC_X86_REG_EAX: 0x0A0A0A0A, UC_X86_REG_ECX: 0x0C0C0C0C, UC_X86_REG_EBX: PLAYER, UC_X86_REG_ESI: 0x05050505,
            UC_X86_REG_EDI: 0x0D1D1D1D, UC_X86_REG_EBP: ebp, UC_X86_REG_ESP: esp}
    for reg, v in regs.items():
        emu.reg_write(reg, v)
    emu.reg_write(UC_X86_REG_FPSW, 0)
    emu.reg_write(UC_X86_REG_FPTAG, 0xFFFF)
    emu.emu_start(SPEED_STORE, SPEED_STORED, count=200000)
    assert emu.reg_read(UC_X86_REG_EIP) == SPEED_STORED, f"stopped at {emu.reg_read(UC_X86_REG_EIP):#x}"
    state = tuple(emu.reg_read(reg) for reg in regs) + ((emu.reg_read(UC_X86_REG_FPSW) >> 11) & 7,
                                                        bytes(emu.mem_read(esp, 0x40)), bytes(emu.mem_read(ebp, 0x20)))
    return struct.unpack("<f", emu.mem_read(PLAYER + SPEED, 4))[0], state


def main():
    original = open(sys.argv[1], "rb").read()
    code, late_join = (open(p, "rb").read() for p in (base.default_bin("section"), base.late_join_bin()))
    built, _ = base.build(original, "section", code, None, late_join)
    cases = 0
    for value in (3.106, 0.0, 2.5887, 1.0e-4, 5.28):
        for before in (0.0, 3.106, 2.071):
            for ends_tick in (0x00000001, 0xABCDEF01, 0x00000000, 0xABCDEF00):
                stored, state = speed_store(original, value, ends_tick, before)
                ours, our_state = speed_store(built, value, ends_tick, before)
                assert stored == f32(value), "the original stores the step's speed"
                assert ours == (f32(value) if ends_tick & 0xFF else f32(before)), (value, before, hex(ends_tick), ours)
                assert state == our_state, "registers, x87 top or stack differ from the original's"
                cases += 1
    print(f"ok: the measured speed in {cases} cases: stored by the step that ends a tick, kept in a part; "
          f"the registers, the stack and the x87 stack as the original's")


if __name__ == "__main__":
    main()
