#!/usr/bin/env python3
"""Exercise the clock sample deadline in the linked i686 game."""
import sys
from pathlib import Path

from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX,
                               UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as patch
from check_memory_defaults_026g import Machine, STACK, STATE


def deadline(machine, frequency, start):
    uc = machine.uc
    uc.mem_write(STATE + 8, frequency.to_bytes(8, 'little'))
    uc.mem_write(STACK + 0x18, start.to_bytes(8, 'little'))
    uc.reg_write(UC_X86_REG_EAX, STATE)
    uc.reg_write(UC_X86_REG_EDX, 0x1234)
    uc.reg_write(UC_X86_REG_ESI, 0x5678)
    machine.run(0xe5828, 0xe5836)
    assert uc.reg_read(UC_X86_REG_EDX) == 0x1234  # sampled TSC high and low
    assert uc.reg_read(UC_X86_REG_ESI) == 0x5678
    assert uc.reg_read(UC_X86_REG_ESP) == STACK
    assert int.from_bytes(uc.mem_read(STATE + 8, 8), 'little') == frequency
    return (uc.reg_read(UC_X86_REG_EAX) << 32) | uc.reg_read(UC_X86_REG_ECX)


def main():
    stock = Path(sys.argv[1]).read_bytes()
    built, _ = patch.build(stock, 'section', Path(patch.default_bin('section')).read_bytes(),
                           late_join=Path(patch.late_join_bin()).read_bytes())
    original, candidate = Machine(stock), Machine(built)
    for frequency, start in [(1, 0), (32, 0), (10_000_000, 0xfffffffe),
                             (0x123456789, 0x500000001)]:
        assert deadline(original, frequency, start) == start + frequency
        assert deadline(candidate, frequency, start) == start + frequency // 32 + 1
    print('PASS: 64-bit deadlines, low-word carry, short intervals and preserved clock inputs')


if __name__ == '__main__':
    main()
