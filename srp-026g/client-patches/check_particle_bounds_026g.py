#!/usr/bin/env python3
"""Run patch 298 (particle_bounds_026g.asm) in the default build and the
original exe, on the same inputs, and require the same results.

    python check_particle_bounds_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are; the
block of particle_emitter_instance::tick that grows the instance's box by
a particle (0x36015A to 0x3606C5; EDI the particle, EBX the instance) runs
in both, 200000 times: positions and sizes of every kind (a box the point
is in, out of, on its faces; equal coordinates, -0 and +0, NaN in the point,
the size or the box, infinities, subnormals, any bits), the MXCSR at the
game's default and with FTZ and DAZ. Compared: the instance's box (+14Ch
.. +163h) bit for bit, XMM5 (the time delta, live after the block), EBX,
ESI, EDI, EBP and ESP.
"""
import os
import random
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, \
    UC_X86_REG_ESP, UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_MXCSR, \
    UC_X86_REG_XMM5

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

START, DONE = 0x36015A, 0x3606C5
DATA, STACK = 0x20000000, 0x21000000
PARTICLE, INSTANCE = DATA, DATA + 0x400
KEPT = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP)
F = struct.Struct("<f")


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at in (DATA, STACK):
            emu.mem_map(at, 0x100000, UC_PROT_ALL)

    def case(self, particle, box, mxcsr):
        emu = self.emu
        emu.mem_write(PARTICLE, particle)
        emu.mem_write(INSTANCE + 0x14C, box)
        regs = {UC_X86_REG_EAX: 0x1111, UC_X86_REG_ECX: 0x2222, UC_X86_REG_EDX: 0x3333, UC_X86_REG_EBX: INSTANCE,
                UC_X86_REG_ESI: PARTICLE + 0x2C, UC_X86_REG_EDI: PARTICLE, UC_X86_REG_EBP: STACK + 0x90000,
                UC_X86_REG_ESP: STACK + 0x80000}
        for reg, value in regs.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_XMM5, 0x3C888889_7F7F7F7F_12345678_3C888889)
        emu.reg_write(UC_X86_REG_MXCSR, mxcsr)
        try:
            emu.emu_start(START, DONE, count=10000)
        except UcError as error:
            return f"fault: {error} at {emu.reg_read(UC_X86_REG_EIP):#x}"
        if emu.reg_read(UC_X86_REG_EIP) != DONE:
            return f"stopped at {emu.reg_read(UC_X86_REG_EIP):#x}"
        return (bytes(emu.mem_read(INSTANCE + 0x14C, 24)), emu.reg_read(UC_X86_REG_XMM5),
                tuple(emu.reg_read(r) for r in KEPT))


def number(rng):
    r = rng.random()
    if r < 0.03:
        return F.unpack(struct.pack("<I", rng.getrandbits(32)))[0]
    if r < 0.06:
        return rng.choice((0.0, -0.0, float("nan"), float("inf"), -float("inf"), 1e-40, -1e-40, 3e38))
    return rng.choice((rng.uniform(-50, 50), round(rng.uniform(-50, 50)), rng.uniform(-1, 1)))


def make(rng):
    particle = bytearray(rng.getrandbits(8) for _ in range(0x180))
    point = [number(rng) for _ in range(3)]
    struct.pack_into("<3f", particle, 0x14, *point)
    struct.pack_into("<f", particle, 0x74, rng.choice((number(rng), rng.uniform(0, 4), 0.0)))
    lo = [number(rng) for _ in range(3)]
    hi = [number(rng) for _ in range(3)]
    if rng.random() < 0.3:                     # a box the point is in or on
        lo = [p - abs(rng.uniform(0, 3)) * (rng.random() < 0.8) for p in point]
        hi = [p + abs(rng.uniform(0, 3)) * (rng.random() < 0.8) for p in point]
    box = struct.pack("<6f", *lo, *hi)
    mxcsr = 0x9FC0 if rng.random() < 0.1 else 0x1F80
    return bytes(particle), box, mxcsr


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, patched = Run(original), Run(bytes(built))
    if stock.emu.mem_read(START, 5) == patched.emu.mem_read(START, 5):
        sys.exit("FAIL: the block is not patched")
    rng = random.Random(298)
    bad = []
    for _ in range(200000):
        case = make(rng)
        a, b = stock.case(*case), patched.case(*case)
        if a != b or not isinstance(a, tuple):
            bad.append((case, a, b))
    print(f"  {'ok' if not bad else 'FAIL'}  the instance's box by a particle: 200000 cases, {len(bad)} differ")
    for case, a, b in bad[:5]:
        print(f"        point {case[0][0x14:0x20].hex()} size {case[0][0x74:0x78].hex()} box {case[1].hex()} "
              f"mxcsr {case[2]:#x}: original {a}, patched {b}")
    if bad:
        sys.exit(1)
    print("all checks passed")


if __name__ == "__main__":
    main()
