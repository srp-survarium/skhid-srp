#!/usr/bin/env python3
"""Patch 382: vostok::fs_new::path_crc32 (0x41FB0) in the original exe and in
the built one (Unicorn): every result, the CRC table the game's initializer
makes on the first call, the saved registers and the stack, on paths that end
at an unmapped page (separators, every byte value, all lengths to 256, seeds,
zero and negative lengths)."""
import argparse
import struct
from pathlib import Path

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_EBP,
                               UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_ESP, UC_X86_REG_EIP)

import patch_026g as patch

ENTRY = 0x41FB0
TABLE = 0x225FD68           # the game's 256 reflected CRC-32 words, made by 0x1C210
PAGE = 0x20000000           # the path's page; the next one is unmapped
STACK = 0x30000000
RETURN = STACK + 0x800


def load(data, patched):
    pe, = struct.unpack_from("<I", data, 60)
    count, = struct.unpack_from("<H", data, pe + 6)
    optional, = struct.unpack_from("<H", data, pe + 20)
    base, = struct.unpack_from("<I", data, pe + 52)
    emu = Uc(UC_ARCH_X86, UC_MODE_32)
    arena = None
    for i in range(count):
        off = pe + 24 + optional + i * 40
        name = data[off:off + 8].rstrip(b"\0")
        size, rva, disk, raw = struct.unpack_from("<IIII", data, off + 8)
        emu.mem_map(base + rva, (max(size, disk) + 4095) & ~4095)
        if disk:
            emu.mem_write(base + rva, data[raw:raw + disk])
        if name == b".srpx":
            arena = range(base + rva, base + rva + size)
    code = emu.mem_read(ENTRY, 8)
    if patched:
        assert code[0] == 0xE9 and ENTRY + 5 + struct.unpack_from("<i", code, 1)[0] in arena, code.hex()
    else:
        assert code.hex() == "535650e868a3fdff", code.hex()
    for page in (PAGE, STACK):
        emu.mem_map(page, 4096)
    return emu


def call(emu, data, length, seed):
    path = PAGE + 4096 - len(data)
    if data:
        emu.mem_write(path, data)
    saved = {UC_X86_REG_EBX: 0xBB, UC_X86_REG_ESI: 0x5151, UC_X86_REG_EBP: 0xF00D, UC_X86_REG_EDI: path}
    for reg, value in saved.items():
        emu.reg_write(reg, value)
    sp = STACK + 1024
    emu.reg_write(UC_X86_REG_ESP, sp)
    emu.reg_write(UC_X86_REG_EAX, seed)
    emu.mem_write(sp, struct.pack("<Ii", RETURN, length))
    emu.emu_start(ENTRY, RETURN, count=100000)
    assert emu.reg_read(UC_X86_REG_EIP) == RETURN
    assert emu.reg_read(UC_X86_REG_ESP) == sp + 4          # the caller pops the length
    assert all(emu.reg_read(reg) == value for reg, value in saved.items())
    return emu.reg_read(UC_X86_REG_EAX)


def check(original, built):
    stock, linked = load(original, False), load(built, True)
    assert not any(linked.mem_read(TABLE, 1024))
    cases = [(b"", -1), (b"", 0), (b"", -0x80000000), (b"/\\/\\", 4), (bytes(range(256)), 256)]
    for n in range(1, 257):
        cases.append((bytes(47 if i % 5 == 0 else 92 if i % 7 == 0 else (i * 37 + n) % 256
                            for i in range(n)), n))
    for data, length in cases:
        for seed in (0, 1, 0xDEADBEEF, 0xFFFFFFFF):
            expected = call(stock, data, length, seed)
            assert call(linked, data, length, seed) == expected, (length, seed)
            if length <= 0:
                assert expected == seed
            assert stock.mem_read(TABLE, 1024) == linked.mem_read(TABLE, 1024)
            assert any(linked.mem_read(TABLE, 1024))
    return 4 * len(cases)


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
        late_join = Path(patch.late_join_bin()).read_bytes()
        built, _ = patch.build(original, "section", section, None, late_join)
    print(f"{check(original, bytes(built))} cases: the original's and the built path_crc32 agree")


if __name__ == "__main__":
    main()
