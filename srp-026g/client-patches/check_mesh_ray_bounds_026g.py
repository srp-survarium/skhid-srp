#!/usr/bin/env python3
"""Compare the quantized mesh ray walk's accepted-node bounds in stock and patched 0.26g."""
import os
import random
import struct
import sys
from pathlib import Path

from unicorn import UC_ARCH_X86, UC_MODE_32, Uc
from unicorn import x86_const as x86

if len(sys.argv) == 2:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as patch

EXPAND, SLABS = 0xC3510, 0xC3676
STACK, BVH, NODE_PAGE, MIN_PAGE, MAX_PAGE = (0x20000000 + i * 0x2000 for i in range(5))
# End each input immediately before an unmapped page to catch wide loads.
NODE, CAST_MIN, CAST_MAX = NODE_PAGE + 4096 - 16, MIN_PAGE + 4096 - 12, MAX_PAGE + 4096 - 12
SP, BP = STACK + 0x100, STACK + 0x300
REGS = (x86.UC_X86_REG_EAX, x86.UC_X86_REG_ECX, x86.UC_X86_REG_EDX,
        x86.UC_X86_REG_EBX, x86.UC_X86_REG_ESI, x86.UC_X86_REG_EDI,
        x86.UC_X86_REG_EBP, x86.UC_X86_REG_ESP)
SPECIAL = (0, 0x80000000, 1, 0x80000001, 0x7fffff, 0x800000, 0x7f7fffff,
           0x7f800000, 0xff800000, 0x7fc00004, 0xffc00005, 0x7f800008)


class Walk:
    def __init__(self, image):
        self.cpu = cpu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, virtual_size, offset, size, _ in patch.Headers(image).sections(image):
            start = patch.IMAGE_BASE + rva
            cpu.mem_map(start, (max(virtual_size, size) + 4095) & ~4095)
            cpu.mem_write(start, bytes(image[offset:offset + min(size, virtual_size or size)]))
        for page in (STACK, BVH, NODE_PAGE, MIN_PAGE, MAX_PAGE):
            cpu.mem_map(page, 4096)
        cpu.mem_write(BP + 0x0c, struct.pack("<4I", STACK, 0, CAST_MIN, CAST_MAX))

    def expand(self, node, vectors, sign, mxcsr):
        cpu = self.cpu
        cpu.mem_write(NODE, struct.pack("<8H", *node))
        for address, vector in zip((BVH + 0x10, BVH + 0x30, CAST_MIN, CAST_MAX), vectors):
            cpu.mem_write(address, struct.pack("<3I", *vector))
        cpu.mem_write(SP + 0xa0, struct.pack("<I", sign))
        cpu.mem_write(SP + 0x30, struct.pack("<I", 0xbf800000))
        for reg, val in zip(REGS, (1, node[2], node[0], 0xffffffff, NODE, BVH, BP, SP)):
            cpu.reg_write(reg, val)
        cpu.reg_write(x86.UC_X86_REG_XMM7, 0x3f800000)
        cpu.reg_write(x86.UC_X86_REG_XMM0, 0)
        cpu.reg_write(x86.UC_X86_REG_MXCSR, mxcsr)
        cpu.emu_start(EXPAND, SLABS, count=256)
        assert cpu.reg_read(x86.UC_X86_REG_EIP) == SLABS
        # Only XYZ is read from each out vector. XMM3.low, XMM6.low and XMM7.low
        # are used by the stock slab / next iteration and callback return.
        return (bytes(cpu.mem_read(SP + 0x60, 12)), bytes(cpu.mem_read(SP + 0x70, 12)),
                tuple(cpu.reg_read(r) for r in REGS),
                tuple(cpu.reg_read(r) & 0xffffffff for r in
                      (x86.UC_X86_REG_XMM3, x86.UC_X86_REG_XMM6, x86.UC_X86_REG_XMM7)),
                cpu.reg_read(x86.UC_X86_REG_MXCSR))


def main():
    original = Path(sys.argv[1]).read_bytes()
    image, _ = patch.build(original, "section", Path(patch.default_bin("section")).read_bytes(), None,
                           Path(patch.late_join_bin()).read_bytes())
    stock, packed = Walk(original), Walk(image)
    assert stock.cpu.mem_read(EXPAND, 5) != packed.cpu.mem_read(EXPAND, 5)
    rng = random.Random(262)
    cases = 0
    for i in range(768):
        node = [rng.choice((0, 1, 65534, 65535)) if i % 2 else rng.getrandbits(16) for _ in range(8)]
        if i % 3:
            vectors = [tuple(rng.choice(SPECIAL) if rng.randrange(2) else rng.getrandbits(32)
                             for _ in range(3)) for _ in range(4)]
        else:
            vectors = [struct.unpack("<3I", struct.pack("<3f", *(rng.uniform(-4096, 4096) for _ in range(3))))
                       for _ in range(4)]
        for rounding in range(4):
            for flush_and_daz in (0, 0x40, 0x8000, 0x8040):
                mxcsr = 0x1f80 | (rounding << 13) | flush_and_daz
                args = node, vectors, i % 2, mxcsr
                assert stock.expand(*args) == packed.expand(*args), f"case {i} MXCSR {mxcsr:#x}: {args}"
                cases += 1
    print(f"{cases} accepted-node expansions agree at the stock slab entry")


if __name__ == "__main__":
    main()
