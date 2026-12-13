#!/usr/bin/env python3
"""Compare ov_read on guard-ended PCM planes, including the original cursor accounting."""
import random
import struct
import sys
from pathlib import Path

from unicorn import Uc, UC_ARCH_X86, UC_HOOK_CODE, UC_MODE_32
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX,
                               UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_ESI,
                               UC_X86_REG_ESP, UC_X86_REG_FPCW, UC_X86_REG_MXCSR)

import patch_026g as base

VF, INFO, PLANES, LINK = 0x30000000, 0x30000400, 0x30000500, 0x30000600
SP, END, OUT = VF + 0x1F00, VF + 0x200, VF + 0x5000
READ, DSP, SETUP = 0x404000, VF + 0x1E0, VF + 0x700
CONVERT = 0x403BD2
START = 0x1FFFFFFFA


def words(*values):
    return struct.pack(f"<{len(values)}I", *values)


class Run:
    def __init__(self, data, patched):
        self.cpu = cpu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, size, raw, count, _ in base.Headers(data).sections(data):
            at = base.IMAGE_BASE + rva
            cpu.mem_map(at, (max(size, count) + 4095) & ~4095)
            if count:
                cpu.mem_write(at, bytes(data[raw:raw + count]))
        assert cpu.mem_read(CONVERT, 1) == (b"\xe9" if patched else b"\xc7")
        cpu.mem_map(VF, 0x2000)
        cpu.mem_map(OUT - 0x2000, 0x2000)
        self.ends = [VF + 0x8000 + i * 0x3000 for i in range(3)]
        for end in self.ends:
            cpu.mem_map(end - 0x2000, 0x2000)
        cpu.hook_add(UC_HOOK_CODE, self.scalar, begin=0x403F90, end=0x403F90)

    def scalar(self, *_):
        self.scalar_calls += 1

    def read(self, planes, capacity, *, control=0x007F, mxcsr=0x9FC0, half=0, signed=1, endian=0, width=2):
        cpu = self.cpu
        available = len(planes[0]) // 4
        self.scalar_calls = 0
        count = len(planes)
        cpu.mem_write(VF + 4, words(1))
        cpu.mem_write(VF + 0x48, words(INFO, 0, START & 0xFFFFFFFF, START >> 32, 4, 0, 0))
        # A decoder with one block already synthesized. Run the entire
        # ov_read, including pcmout, the format dispatch and synthesis_read.
        cpu.mem_write(INFO + 4, words(count))
        cpu.mem_write(INFO + 0x1C, words(SETUP))
        cpu.mem_write(SETUP + 0xE48, words(half))
        cpu.mem_write(DSP + 4, words(INFO, PLANES, PLANES + 0x40))
        cpu.mem_write(DSP + 0x14, words(available, 0))
        cpu.mem_write(LINK, words(0xFFFFFFFF))
        for i, plane in enumerate(planes):
            address = self.ends[i] - len(plane)
            cpu.mem_write(PLANES + i * 4, words(address))
            cpu.mem_write(address, plane)
        dest = OUT - capacity
        cpu.mem_write(dest - 1, bytes([0xA5]) * (capacity + 1))
        cpu.mem_write(SP, words(END, VF, dest, capacity, endian, width, signed, LINK))
        saved = {UC_X86_REG_EBX: 31, UC_X86_REG_EBP: 41, UC_X86_REG_ESI: 59, UC_X86_REG_EDI: 26}
        for reg, value in saved.items():
            cpu.reg_write(reg, value)
        cpu.reg_write(UC_X86_REG_ESP, SP)
        cpu.reg_write(UC_X86_REG_FPCW, control)
        cpu.reg_write(UC_X86_REG_MXCSR, mxcsr)
        cpu.emu_start(READ, END, count=500000)
        assert cpu.reg_read(UC_X86_REG_EIP) == END and cpu.reg_read(UC_X86_REG_ESP) == SP + 4
        assert all(cpu.reg_read(reg) == value for reg, value in saved.items())
        assert cpu.reg_read(UC_X86_REG_FPCW) == control and cpu.reg_read(UC_X86_REG_MXCSR) == mxcsr
        assert all(cpu.mem_read(self.ends[i] - len(p), len(p)) == p for i, p in enumerate(planes))
        take = min(available, capacity // (count * width))
        assert cpu.mem_read(DSP + 0x18, 4) == words(take)
        assert cpu.mem_read(VF + 0x50, 8) == struct.pack("<Q", START + (take << half))
        assert cpu.mem_read(LINK, 4) == words(0 if take else 0xFFFFFFFF)
        assert cpu.mem_read(dest - 1, 1) == b"\xa5"
        return cpu.reg_read(UC_X86_REG_EAX), bytes(cpu.mem_read(dest, capacity))


def main():
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    stock, linked = Run(original, False), Run(built, True)
    rng = random.Random(387)
    edge = [0, 0x80000000, 1, 0x80000001, 0x007FFFFF, 0x7F7FFFFF, 0x7F800000, 0xFF800000, 0x7FC00001, 0x7FA00000]
    ties = [x / 32768 for x in (-65536, -32769, -32768.5, -32767.5, -1.5, -0.5, 0.5, 1.5, 32766.5, 32767.5, 65536)]
    corpus = words(*edge) + struct.pack(f"<{len(ties)}f", *ties) + rng.randbytes(4096)
    cases = 0

    def compare(channels, frames, space, fast=True, **options):
        nonlocal cases
        planes = [corpus[i * 12:i * 12 + 4 * frames] for i in range(channels)]
        before = stock.read(planes, space, **options)
        after = linked.read(planes, space, **options)
        assert before == after, (channels, frames, space, options)
        assert linked.scalar_calls == (0 if fast else stock.scalar_calls)
        cases += 1

    for channels in (1, 2):
        for frames in (*range(1, 34), 127, 512, 1024):
            compare(channels, frames, frames * channels * 2)
            compare(channels, frames, (frames - 1) * channels * 2 + 1, half=1, control=0x037F, mxcsr=0x1F80)
        for options in (dict(control=0x047F), dict(mxcsr=0x3F80), dict(endian=1), dict(signed=0), dict(width=1)):
            compare(channels, 24, 48 * channels, fast=False, **options)
    compare(3, 17, 102, fast=False)
    print(f"ov_read matched on {cases} cases including ties, clipping, tails, modes and cursor carry")


if __name__ == "__main__":
    main()
