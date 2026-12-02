#!/usr/bin/env python3
"""Exercise the actual startup region filler and its generated Rust hook."""
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EBP, UC_X86_REG_EBX,
                               UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_ESI,
                               UC_X86_REG_ESP, UC_X86_REG_XMM3)
import patch_026g as patch
from check_memory_defaults_026g import Machine, STACK, STATE, STOP

BLOCK = 65536
TOP = 0xfffe0000


def region(image, base, size, minimum, *, probes, expected, available=False,
           granularity=BLOCK):
    machine = Machine(image)
    uc = machine.uc
    reserve, release = STOP + 0x100, STOP + 0x200
    machine.word(0x87015c, reserve)
    machine.word(0x870160, release)
    machine.word(STACK + 0x2c, base)
    machine.word(STACK + 0x54, minimum)
    machine.word(STACK + 0x5c, STATE)
    machine.word(STATE, STATE + 16)
    cursor = (base + size) & 0xffffffff
    uc.reg_write(UC_X86_REG_EBX, cursor)
    uc.reg_write(UC_X86_REG_ECX, size)
    uc.reg_write(UC_X86_REG_EBP, granularity)
    uc.reg_write(UC_X86_REG_XMM3, 0x123456789abcdef)
    calls, inserted = [], []

    def step(uc, address, _length, _context):
        sp = uc.reg_read(UC_X86_REG_ESP)
        if address == reserve:
            assert [machine.read(sp + offset) for offset in (4, 8, 12, 16)] == [TOP, BLOCK, 0x2000, 1]
            calls.append('reserve')
            uc.reg_write(UC_X86_REG_XMM3, 0)
            machine.returned(TOP if available else 0, pop=16)
        elif address == release:
            assert [machine.read(sp + offset) for offset in (4, 8, 12)] == [TOP, 0, 0x8000]
            calls.append('release')
            machine.returned(1, pop=12)
        elif address == 0xe2280:
            assert uc.reg_read(UC_X86_REG_ESI) == STATE + 16
            desc = uc.reg_read(UC_X86_REG_EDI)
            inserted.append(tuple(machine.read(desc + offset) for offset in (0, 4, 8, 12)))
            machine.returned(0)

    uc.hook_add(UC_HOOK_CODE, step)
    machine.run(0xe9fe8, 0xea013)
    assert calls == probes, calls
    assert inserted == ([] if expected is None else [(expected, 0, base, 0)]), inserted
    assert uc.reg_read(UC_X86_REG_EBX) == cursor
    assert uc.reg_read(UC_X86_REG_EBP) == granularity
    assert uc.reg_read(UC_X86_REG_ESP) == STACK
    assert uc.reg_read(UC_X86_REG_XMM3) == 0x123456789abcdef


def main():
    stock = Path(sys.argv[1]).read_bytes()
    built, _ = patch.build(stock, 'section', Path(patch.default_bin('section')).read_bytes(),
                           late_join=Path(patch.late_join_bin()).read_bytes())
    base, size = 0x7fff0000, 0x80000000  # actual 11.23 trace
    region(stock, base, size, BLOCK, probes=[], expected=size)
    region(built, base, size, BLOCK, probes=['reserve', 'release'], expected=size, available=True)
    region(built, base, size, BLOCK, probes=['reserve'], expected=size - BLOCK)
    region(built, base, size, size - BLOCK, probes=['reserve'], expected=size - BLOCK)
    region(built, base, size, size, probes=['reserve'], expected=None)
    region(built, TOP, BLOCK, 0, probes=['reserve'], expected=None)
    region(built, base, size - BLOCK, BLOCK, probes=[], expected=size - BLOCK)
    region(built, TOP, 2 * BLOCK, BLOCK, probes=[], expected=2 * BLOCK)
    region(built, base, size, BLOCK, probes=[], expected=size, granularity=2 * BLOCK)
    print('PASS: startup region insertion, reservation/release, minimum size, iterator and stack')


if __name__ == '__main__':
    main()
