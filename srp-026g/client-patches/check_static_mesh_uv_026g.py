#!/usr/bin/env python3
"""Compare the static surface loader's temporary XYZ/UV records against stock."""
import argparse
import struct
from pathlib import Path

from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX,
                               UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_ESI,
                               UC_X86_REG_ESP, UC_X86_REG_MXCSR)

import patch_026g as patch
from check_fov_026g import STACK, THIS, image

SOURCE, OUTPUT, PAGE = 0x21000000, 0x22000000, 4096
PREPARE, CONSUME = 0x16EBED, 0x16EC5F
# Keep normals, signed zero, subnormals, infinities and both NaN classes
# adjacent: consecutive exceptional records and resuming in the middle.
HALVES = (0, 0x8000, 1, 0x83ff, 0x0400, 0xbbff, 0x3c00, 0x7bff,
          0x7c00, 0xfc00, 0x7c01, 0xfc01, 0x7fff, 0xffff, 0x3555)


def machine(data):
    emu = image(data)
    emu.mem_map(SOURCE, PAGE)
    emu.mem_map(OUTPUT, PAGE)
    return emu


def expand(emu, count, stride, pad, mxcsr):
    source = SOURCE + PAGE - count * stride - pad
    output = OUTPUT + PAGE - count * 20 - pad
    frame, stack = STACK + 0x9000, STACK + 0x8000
    before = bytes([0xcd]) * PAGE
    buf = bytearray([0xea]) * (count * stride)
    for i in range(count):
        at = i * stride
        struct.pack_into("<III", buf, at, i | 0x7f800001, 0xffc01234, 0x80000000)
        struct.pack_into("<HH", buf, at + 24, HALVES[i % len(HALVES)], HALVES[-1 - i % len(HALVES)])
    if buf:
        emu.mem_write(source, bytes(buf))
    emu.mem_write(OUTPUT, before)
    emu.mem_write(THIS + 16, struct.pack("<I", count))
    emu.mem_write(frame - 8, struct.pack("<I", stride))
    for reg, value in ((UC_X86_REG_ESP, stack), (UC_X86_REG_EBP, frame), (UC_X86_REG_EBX, THIS),
                       (UC_X86_REG_EAX, output), (UC_X86_REG_EDI, source),
                       (UC_X86_REG_ESI, output + 20 * count), (UC_X86_REG_MXCSR, mxcsr)):
        emu.reg_write(reg, value)
    emu.emu_start(PREPARE, CONSUME, count=100000)
    assert emu.reg_read(UC_X86_REG_EIP) == CONSUME
    assert emu.reg_read(UC_X86_REG_EAX) == output
    assert emu.reg_read(UC_X86_REG_EBX) == THIS
    assert emu.reg_read(UC_X86_REG_EBP) == frame and emu.reg_read(UC_X86_REG_ESP) == stack
    assert emu.reg_read(UC_X86_REG_MXCSR) == mxcsr
    out = bytes(emu.mem_read(OUTPUT, PAGE))
    offset = output - OUTPUT
    assert out[:offset] == before[:offset] and out[offset + count * 20:] == before[offset + count * 20:]
    if buf:
        assert bytes(emu.mem_read(source, len(buf))) == bytes(buf)
    return out[offset:offset + count * 20]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    args = parser.parse_args()
    original = args.original.read_bytes()
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section = Path(patch.default_bin("section")).read_bytes()
        late = Path(patch.late_join_bin()).read_bytes()
        built, _ = patch.build(original, "section", section, None, late)
    stock, candidate = machine(original), machine(built)
    # If native count * 20 wrapped, resume at the stock checked append path
    # before the hook writes anything or interprets the wrapped size.
    for emu in (stock, candidate):
        emu.mem_write(THIS + 16, struct.pack("<I", 0xffffffff // 20 + 1))
        emu.reg_write(UC_X86_REG_EBX, THIS)
        emu.reg_write(UC_X86_REG_EDI, SOURCE)
        emu.reg_write(UC_X86_REG_ESP, STACK + 0x8000)
        emu.emu_start(0x16EC08, 0x16EC0F, count=10)
        assert emu.reg_read(UC_X86_REG_EIP) == 0x16EC0F
        assert emu.reg_read(UC_X86_REG_ESP) == STACK + 0x8000
    for count in (0, 1, len(HALVES), len(HALVES) + 1):
        for stride in (28, 32):
            for pad in (0, 1, 3):
                for rounding in range(4):
                    for denormals in (0, 0x40, 0x8000, 0x8040):
                        mxcsr = 0x1f80 | rounding << 13 | denormals
                        assert expand(stock, count, stride, pad, mxcsr) == expand(candidate, count, stride, pad, mxcsr)
    print("static surface records match for both strides, guarded and unaligned buffers, and 16 MXCSR modes")


if __name__ == "__main__":
    main()
