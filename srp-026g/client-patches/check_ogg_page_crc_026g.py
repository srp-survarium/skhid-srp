#!/usr/bin/env python3
"""Compare patch 383 with ogg_page_checksum_set on separate, guard-ended spans."""
import argparse
import random
import struct
from pathlib import Path

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX,
                               UC_X86_REG_EDI, UC_X86_REG_EDX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as patch

ENTRY = 0x3453F0
PAGE, HEADER_END, BODY_END = 0x20000000, 0x20003000, 0x20020000
SP, RETURN = PAGE + 0x800, PAGE + 0x900


def load(data, patched):
    emu = Uc(UC_ARCH_X86, UC_MODE_32)
    for _, rva, vsize, raw, disk, _ in patch.Headers(data).sections(data):
        at = patch.IMAGE_BASE + rva
        emu.mem_map(at, (max(disk, vsize) + 4095) & ~4095)
        if disk:
            emu.mem_write(at, bytes(data[raw:raw + disk]))
    assert emu.mem_read(ENTRY, 1)[0] == (0xE9 if patched else 0x57)
    emu.mem_map(PAGE, 4096)
    emu.mem_map(HEADER_END - 4096, 4096)
    emu.mem_map(BODY_END - 65536, 65536)
    return emu


def call(emu, header, body, lengths=None):
    if header:
        h, b = HEADER_END - len(header), BODY_END - len(body)
        hlen, blen = lengths or (len(header), len(body))
        page = struct.pack("<IiIi", h, hlen, b, blen)
        emu.mem_write(PAGE, page)
        emu.mem_write(h, header)
        if body:
            emu.mem_write(b, body)
    saved = {UC_X86_REG_EBP: 0x51, UC_X86_REG_EBX: 0x2121, UC_X86_REG_ESI: 0xABC, UC_X86_REG_EDI: 0xBA0}
    for reg, value in saved.items():
        emu.reg_write(reg, value)
    emu.reg_write(UC_X86_REG_ESP, SP)
    emu.reg_write(UC_X86_REG_EAX, PAGE if header else 0)
    emu.mem_write(SP, struct.pack("<I", RETURN))
    emu.emu_start(ENTRY, RETURN, count=1000000)
    assert emu.reg_read(UC_X86_REG_EIP) == RETURN and emu.reg_read(UC_X86_REG_ESP) == SP + 4
    assert all(emu.reg_read(reg) == value for reg, value in saved.items())
    if not header:
        return None
    assert emu.mem_read(PAGE, 16) == page
    assert not body or emu.mem_read(b, len(body)) == body
    got = emu.mem_read(h, len(header))
    assert got[:22] == header[:22] and got[26:] == header[26:]
    return got[22:26], tuple(emu.reg_read(reg) for reg in (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX))


def pages(data):
    while data:
        assert data[:4] == b"OggS" and len(data) >= 27
        head = 27 + data[26]
        end = head + sum(data[27:head])
        assert end <= len(data)
        yield data[:head], data[head:end]
        data = data[end:]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    parser.add_argument("--ogg", type=Path, nargs="+", help="optional local Ogg files")
    args = parser.parse_args()
    original = args.original.read_bytes()
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section = Path(patch.default_bin("section")).read_bytes()
        late_join = Path(patch.late_join_bin()).read_bytes()
        built, _ = patch.build(original, "section", section, None, late_join)
    stock, linked = load(original, False), load(built, True)
    rng = random.Random(383)
    cases = [(None, b"", None), (rng.randbytes(27), b"", (-1, -1)),
             (rng.randbytes(27), b"", (0, 0)), (rng.randbytes(27), b"abc", (-1, 3)),
             (rng.randbytes(27), b"", (27, -2147483648))]
    # All lacing table sizes, unaligned spans and all length remainders.
    for n in range(256):
        cases.append((rng.randbytes(27 + n), rng.randbytes((n * 37) % 512), None))
    for n in (1023, 1024, 1025, 4095, 4096, 4097, 65025):
        cases.append((rng.randbytes(282), rng.randbytes(n), None))
    for i, args_ in enumerate(cases):
        assert call(stock, *args_) == call(linked, *args_), i
    real = 0
    for path in args.ogg or ():
        for header, body in pages(path.read_bytes()):
            expected = call(stock, header, body)
            assert expected[0] == header[22:26] and call(linked, header, body) == expected, (path, real)
            real += 1
    print(f"patch 383: {len(cases)} synthetic cases and {real} file pages match the original")


if __name__ == "__main__":
    main()
