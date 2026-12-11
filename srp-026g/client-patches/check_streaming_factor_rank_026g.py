#!/usr/bin/env python3
"""Compare the native texture-factor rank, return state and exceptional sort path."""
import argparse
import random
import struct
from pathlib import Path

from unicorn.x86_const import (UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX,
                               UC_X86_REG_EDI, UC_X86_REG_EDX, UC_X86_REG_EIP,
                               UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_FPCW,
                               UC_X86_REG_MXCSR, UC_X86_REG_XMM0)

import patch_026g as patch
from check_fov_026g import RETURN, STACK, THIS, image

# Enter after all ratio appends. The begin and end pointers are in ECX, EDX
# and also in two frame locals reloaded by the original sorting tail.
TAIL, HOOK, STOCK_DEPTH = 0x1C859A, 0x1C85AD, 0x1C85B4


def result(emu, words, mxcsr):
    n = len(words)
    frame, base = STACK + 0x8000, THIS + 0x1000 - 4*n
    saved = (0x12345678, 0x23456789, 0x3456789a, 0x456789ab)
    emu.mem_write(frame - 0x44, struct.pack("<III", *saved[:3]))
    emu.mem_write(frame, struct.pack("<II", saved[3], RETURN))
    emu.mem_write(frame - 0x38, struct.pack("<II", base, base + 4*n))
    emu.mem_write(frame - 0x28, bytes(4))
    if words:
        emu.mem_write(base, struct.pack(f"<{n}I", *words))
    emu.mem_write(base - 4, b"prev")
    for register, value in ((UC_X86_REG_EBP, frame), (UC_X86_REG_ESP, frame - 0x44),
                            (UC_X86_REG_ECX, base), (UC_X86_REG_EDX, base + 4*n),
                            (UC_X86_REG_FPCW, 0x37f), (UC_X86_REG_MXCSR, mxcsr)):
        emu.reg_write(register, value)
    emu.emu_start(TAIL, RETURN, count=200000)
    assert emu.reg_read(UC_X86_REG_EIP) == RETURN
    assert emu.reg_read(UC_X86_REG_ESP) == frame + 8
    assert tuple(emu.reg_read(reg) for reg in (UC_X86_REG_EDI, UC_X86_REG_ESI, UC_X86_REG_EBX,
                                               UC_X86_REG_EBP)) == saved
    assert bytes(emu.mem_read(base - 4, 4)) == b"prev"
    assert emu.reg_read(UC_X86_REG_FPCW) == 0x37f
    return emu.reg_read(UC_X86_REG_XMM0) & 0xffffffff, emu.reg_read(UC_X86_REG_MXCSR)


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
    stock, candidate = image(original), image(built)
    # A range too large to guarantee the native x87 rank under PC=24 must
    # take the original path before reading or moving a single ratio.
    candidate.reg_write(UC_X86_REG_ESI, (1 << 22) + 1)
    candidate.reg_write(UC_X86_REG_ECX, 0)
    candidate.reg_write(UC_X86_REG_ESP, STACK + 0x8000)
    candidate.emu_start(HOOK, STOCK_DEPTH, count=100)
    assert candidate.reg_read(UC_X86_REG_EIP) == STOCK_DEPTH
    rng = random.Random(26)
    cases = 0
    for n in (0, 1, 2, 15, 16, 17, 23, 24, 25, 30, 31, 32, 63, 64, 227):
        ordered = [0x3f800000+i for i in range(n)]
        inputs = [ordered, ordered[::-1], [0]*n, [rng.randrange(0x800000,0x7f800000) for _ in range(n)],
                  [0x40400000+i%3 for i in range(n)]]
        for word in (0x80000000, 1, 0x80000001, 0x7f800000, 0x7fc015e1, 0x7f800123, 0xbf800000):
            if n:
                special = ordered.copy()
                special[n//2] = word
                inputs.append(special)
        for words in inputs:
            for mxcsr in (0x1f80, 0x9fc0):
                expected = result(stock, words, mxcsr)
                assert result(candidate, words, mxcsr) == expected, (words, mxcsr, expected)
                if words is ordered and n:
                    assert expected[0] == ordered[3*n//4]
                cases += 1
    print(f"{cases} stock and linked rank/return comparisons passed")


if __name__ == "__main__":
    main()
