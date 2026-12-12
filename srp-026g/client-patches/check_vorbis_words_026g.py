#!/usr/bin/env python3
"""Compare the game's full decode-book constructor before and after the patch.

Exercise its original sort, lookup-table and error paths with a maptype-0
book. Only the allocator and memset are stand-ins. The PCM corpus comparison
using real mapped and unmapped books is described in performance-026g.md.
"""
import struct
import sys
from pathlib import Path

from unicorn import Uc, UC_ARCH_X86, UC_HOOK_CODE, UC_MODE_32
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX,
                               UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_ESI,
                               UC_X86_REG_ESP)

import patch_026g as base

DATA, STACK, END = 0x30000000, 0x33000000, 0x33008000
MALLOC, CALLOC, FREE, MEMSET = 0x65EA0, 0x65EC0, 0x65F20, 0x424500


class Run:
    def __init__(self, data):
        self.cpu = cpu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, size, raw, count, _ in base.Headers(data).sections(data):
            at = base.IMAGE_BASE + rva
            cpu.mem_map(at, (max(size, count) + 4095) & ~4095)
            cpu.mem_write(at, bytes(data[raw:raw + min(count, size or count)]))
        for at in (DATA, STACK):
            cpu.mem_map(at, 0x10000)
        for site in (MALLOC, CALLOC, FREE, MEMSET):
            cpu.hook_add(UC_HOOK_CODE, self.stub, begin=site, end=site)

    def stub(self, cpu, site, _size, _):
        esp = cpu.reg_read(UC_X86_REG_ESP)
        ret, first, second, third = struct.unpack('<4I', cpu.mem_read(esp, 16))
        if site == FREE:
            if first:
                self.live.pop(first)
        elif site == MEMSET:
            cpu.mem_write(first, bytes([second & 255]) * third)
            cpu.reg_write(UC_X86_REG_EAX, first)
        else:
            size = first if site == MALLOC else first * second
            at = self.next
            self.next += max(16, (size + 15) & ~15)
            assert self.next <= DATA + 0x10000
            self.live[at] = size
            cpu.mem_write(at, bytes([0xA5 if site == MALLOC else 0]) * size)
            cpu.reg_write(UC_X86_REG_EAX, at)
        cpu.reg_write(UC_X86_REG_ESP, esp + 4)
        cpu.reg_write(UC_X86_REG_EIP, ret)

    def build(self, lengths):
        cpu = self.cpu
        self.live, self.next = {}, DATA + 0x1000
        cpu.mem_write(DATA, struct.pack('<3I', 1, len(lengths), DATA + 0x500) + bytes(28))
        cpu.mem_write(DATA + 0x500, struct.pack('<' + 'I' * len(lengths), *lengths))
        cpu.mem_write(DATA + 0x400, b'\xCC' * 56)
        sp = STACK + 0xF000
        cpu.mem_write(sp, struct.pack('<I', END))
        for reg, value in ((UC_X86_REG_ESP, sp), (UC_X86_REG_EAX, DATA), (UC_X86_REG_EDI, DATA + 0x400),
                           (UC_X86_REG_ESI, 0x11111111), (UC_X86_REG_EBX, 0x22222222), (UC_X86_REG_EBP, 0x33333333)):
            cpu.reg_write(reg, value)
        cpu.emu_start(0x681AF, END, count=2_000_000)
        assert cpu.reg_read(UC_X86_REG_EIP) == END and cpu.reg_read(UC_X86_REG_ESP) == sp + 4
        assert cpu.reg_read(UC_X86_REG_ESI) == 0x11111111 and cpu.reg_read(UC_X86_REG_EBX) == 0x22222222
        assert cpu.reg_read(UC_X86_REG_EBP) == 0x33333333
        return (cpu.reg_read(UC_X86_REG_EAX), bytes(cpu.mem_read(DATA + 0x400, 56)),
                {at: bytes(cpu.mem_read(at, size)) for at, size in self.live.items()})


def main():
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    before, after = Run(original), Run(built)
    full_depth = list(range(1, 32)) + [32, 32]
    for lengths, succeeds in (([], True), ([0, 0], True), ([1], True), ([0, 1, 0], True),
                              ([1, 1], True), ([2, 0, 1, 2], True), (full_depth[::-1], True),
                              ([8] * 256, True), ([1, 1, 1], False), ([2, 2], False)):
        was, now = before.build(lengths), after.build(lengths)
        assert was == now and (now[0] == 0) == succeeds, lengths
        if not succeeds:
            assert not now[2], "rejected codebook retained an allocation"
    print("Both executables produced identical codebook structs, live arrays, and rejection results.")


if __name__ == '__main__':
    main()
