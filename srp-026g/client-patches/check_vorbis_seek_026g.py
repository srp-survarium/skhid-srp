#!/usr/bin/env python3
"""Exercise the actual sound refill and ov_pcm_tell with counted seeks and deterministic reads."""
import struct
import sys
from pathlib import Path

from unicorn import Uc, UC_ARCH_X86, UC_HOOK_CODE, UC_MODE_32
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX,
                               UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_ESI,
                               UC_X86_REG_ESP)

import patch_026g as base

VF = 0x30000000
OFFSET, OUT, END, SP = VF + 0x400, VF + 0x800, VF + 0x1000, VF + 0x3800
REFILL, SEEK, READ = 0x660C0, 0x402B60, 0x404000


class Run:
    def __init__(self, data, patched):
        self.cpu = cpu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, size, raw, count, _ in base.Headers(data).sections(data):
            at = base.IMAGE_BASE + rva
            cpu.mem_map(at, (max(size, count) + 4095) & ~4095)
            if count:
                cpu.mem_write(at, bytes(data[raw:raw + count]))
        assert cpu.mem_read(0x660D8, 1) == (b"\xe9" if patched else b"\x8b")
        cpu.mem_map(VF, 0x4000)
        for site in (SEEK, READ):
            cpu.hook_add(UC_HOOK_CODE, self.codec, begin=site, end=site)

    def codec(self, cpu, site, _size, _):
        sp = cpu.reg_read(UC_X86_REG_ESP)
        ret, vf, *args = struct.unpack("<8I", cpu.mem_read(sp, 32))
        assert vf == VF
        if site == SEEK:
            low, high = args[:2]
            assert high == 0
            self.seeks.append(low)
            cpu.mem_write(VF + 0x50, struct.pack("<Q", low))
            result = 0
        else:
            dest, size, endian, width, signed, stream = args
            assert (endian, width, signed) == (0, 2, 1)
            position, = struct.unpack("<Q", cpu.mem_read(VF + 0x50, 8))
            self.reads.append((position, dest, size))
            cpu.mem_write(stream, bytes(4))
            result = min(16, size) if len(self.reads) <= 3 else 0
            if result:
                cpu.mem_write(dest, bytes([position & 255]) * result)
                cpu.mem_write(VF + 0x50, struct.pack("<Q", position + result // 2))
        cpu.reg_write(UC_X86_REG_EAX, result)
        cpu.reg_write(UC_X86_REG_ESP, sp + 4)
        cpu.reg_write(UC_X86_REG_EIP, ret)

    def refill(self, wanted, cursor, state=4, links=1, seekable=1, capacity=64):
        cpu = self.cpu
        self.reads, self.seeks = [], []
        cpu.mem_write(VF + 4, struct.pack("<I", seekable))
        cpu.mem_write(VF + 0x34, struct.pack("<I", links))
        cpu.mem_write(VF + 0x50, struct.pack("<QI", cursor, state))
        cpu.mem_write(OFFSET, struct.pack("<I", wanted))
        cpu.mem_write(OUT, b"\xcd" * 80)
        cpu.mem_write(SP, struct.pack("<5I", END, VF, OUT, OFFSET, capacity))
        saved = {UC_X86_REG_EBX: 31, UC_X86_REG_EBP: 41, UC_X86_REG_ESI: 59, UC_X86_REG_EDI: 26}
        for reg, value in saved.items():
            cpu.reg_write(reg, value)
        cpu.reg_write(UC_X86_REG_ESP, SP)
        cpu.emu_start(REFILL, END, count=5000)
        assert cpu.reg_read(UC_X86_REG_EIP) == END and cpu.reg_read(UC_X86_REG_ESP) == SP + 4
        assert all(cpu.reg_read(reg) == value for reg, value in saved.items())
        return (self.reads, cpu.reg_read(UC_X86_REG_EAX), bytes(cpu.mem_read(OUT, 80)),
                bytes(cpu.mem_read(OFFSET, 4)), bytes(cpu.mem_read(VF + 0x50, 8)))


def main():
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    stock, linked = Run(original, False), Run(built, True)
    cases = 0

    def compare(skip, wanted, cursor, **options):
        nonlocal cases
        before = stock.refill(wanted, cursor, **options)
        after = linked.refill(wanted, cursor, **options)
        assert stock.seeks == [wanted] and linked.seeks == ([] if skip else [wanted]), (wanted, cursor, options)
        assert before == after, (wanted, cursor, options)
        cases += 1

    for wanted in (1, 71, 22050, 0x80000000, 0xFFFFFFFF):
        for capacity in (0, 4, 16, 40, 64):
            compare(True, wanted, wanted, capacity=capacity)
        compare(False, wanted, wanted - 1)
        compare(False, wanted, wanted + 1)
        compare(False, wanted, wanted + (1 << 32))
        for options in (dict(state=2), dict(state=3), dict(state=5), dict(links=2), dict(seekable=0)):
            compare(False, wanted, wanted, **options)
    compare(False, 0, 0)
    compare(False, 0, 22050)
    compare(False, 71, 0xFFFFFFFFFFFFFFFF)
    print(f"{cases} refills matched, including stale cursors, rewinds, initial state and short reads")


if __name__ == "__main__":
    main()
