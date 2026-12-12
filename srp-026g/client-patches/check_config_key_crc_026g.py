#!/usr/bin/env python3
"""Compare the native binary-config named lookups with the original 0.26g image."""
import argparse
import struct
from pathlib import Path

from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_EBP,
                               UC_X86_REG_EDI, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as patch
from check_room_acoustics_026g import Game, STACK, STUBS

CHILD, EXISTS = 0xF6B10, 0xF6C00
KEY_PAGE = 0x33000000


def check(image):
    game = Game(image)
    emu = game.emu
    emu.mem_map(KEY_PAGE, 4096)
    # plumless and buckeroo have the same reflected CRC, 4ddb0c25.
    values = {"": 4, "plumless": 5, "buckeroo": 6, "éclairage": 7, "x" * 255: 8}
    table = game.cfg(values)
    empty = game.cfg({})

    def lookup(function, parent, key):
        data = key.encode() + b"\0"
        # The NUL is the last readable byte. The following page is unmapped.
        address = KEY_PAGE + 4096 - len(data)
        emu.mem_write(address, data)
        stack = STACK - 0x8000
        emu.mem_write(stack, struct.pack("<I", STUBS))
        saved = {UC_X86_REG_EBX: 0x11223344, UC_X86_REG_EBP: 0x55667788,
                 UC_X86_REG_ESI: address if function == EXISTS else 0x1234,
                 UC_X86_REG_EDI: address if function == CHILD else 0x5678}
        for reg, value in saved.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_EAX, parent)
        emu.reg_write(UC_X86_REG_ESP, stack)
        emu.emu_start(function, STUBS, count=200000)
        assert emu.reg_read(UC_X86_REG_ESP) == stack + 4
        assert all(emu.reg_read(reg) == value for reg, value in saved.items())
        return emu.reg_read(UC_X86_REG_EAX)

    for name, value in values.items():
        # value_exists compares the first record with that CRC; operator[]
        # continues from it to the matching name. The fixture orders buckeroo first.
        assert (lookup(EXISTS, table, name) & 255) == (name != "plumless"), name
        child = lookup(CHILD, table, name)
        assert bytes(emu.mem_read(child, 4)) == struct.pack("<I", value)
    assert lookup(EXISTS, empty, "x") & 255 == 0
    assert lookup(EXISTS, table, "missing") & 255 == 0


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
    check(original)
    check(bytes(built))
    print("original and patched named config lookups passed")


if __name__ == "__main__":
    main()
