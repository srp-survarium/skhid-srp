#!/usr/bin/env python3
"""Patch 379 (the archives' file tables in the multithreaded arena) in Unicorn, the original exe beside the build.

Usage: python check_file_tables_026g.py <original survarium.exe>

Runs the game's own code at four stack alignments:

- mount_archive_to_parent from the table's bytes to the block kept (0x4318D..0x431BA), with a mount
  allocator of ours: the original asks it for the table's bytes + 1; the build asks the
  multithreaded allocator (0xA8001C, its call_malloc 0xEB530) for the table's bytes and its
  signature's, what the read at 0x432C2 writes. The same return address (0x431B4, the memory
  profile's site), description, function, file and line, the same registers and stack after.
- free_node_impl's free of a mount root's table (0x4B2F7..0x4B345), with an allocator of ours: the
  original frees with it; the build frees a table inside the multithreaded region with that
  arena's allocator (call_free 0xEB5B0) and any other with the one given; no table, no call.

The allocators' functions are stubs (their arguments read, a block handed back); the signature's
size is the game's own function (0x12A00) behind the mounter's callback.
"""
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as patch
from check_memory_defaults_026g import Machine, STACK, STATE, STOP

ASK_FROM, ASK_RETURN, ASK_KEPT = 0x4318D, 0x431B4, 0x431BA
FREE_FROM, FREE_RETURN = 0x4B2F7, 0x4B345
MT_ALLOCATOR, MT_MALLOC, MT_FREE = 0xA8001C, 0xEB530, 0xEB5B0
MT_START, MT_BYTES = 0xA2B5248, 0xA2B5254
SIGN_SIZE_FUNCTION, SIGN_SIZE, SIGNATURE = 0x21E5138, 0x12A00, 0x100
GIVEN, GIVEN_VTABLE, GIVEN_MALLOC, GIVEN_FREE = STATE + 0x100, STATE + 0x200, STOP + 0x100, STOP + 0x200
MOUNTER, ROOT, FUNCTION, BLOCK = STATE + 0x1000, STATE + 0x2000, STATE + 0x300, 0x0C000040
ARCHIVE_NODES, MOUNT_FUNCTION, MOUNT_FILE = 0x9DEDF4, 0x9DEDBC, 0x9DED78
FREE_FUNCTION, FREE_FILE = 0x9DF648, 0x9DF638
REGION = (0x0B900000, 1 << 30)
KEPT = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP)


class Game(Machine):
    def __init__(self, data):
        super().__init__(data)
        self.calls = []
        self.word(GIVEN, GIVEN_VTABLE)
        self.word(GIVEN_VTABLE + 0x10, GIVEN_MALLOC)
        self.word(GIVEN_VTABLE + 0x18, GIVEN_FREE)
        self.word(SIGN_SIZE_FUNCTION, FUNCTION)        # the mounter's get_sign_size: boost::function's invoker at +4
        self.word(FUNCTION + 4, SIGN_SIZE)
        self.uc.hook_add(UC_HOOK_CODE, self.visit)

    def visit(self, uc, address, _size, _context):
        popped = {GIVEN_MALLOC: 0x14, MT_MALLOC: 0x14, GIVEN_FREE: 0x10, MT_FREE: 0x10}.get(address)
        if popped is not None:
            sp = uc.reg_read(UC_X86_REG_ESP)
            words = [self.read(sp + at) for at in range(0, popped + 4, 4)]
            self.calls.append((address, uc.reg_read(UC_X86_REG_ECX), *words))
            self.returned(BLOCK, popped)

    def region(self, start, size):
        self.word(MT_START, start)
        self.word(MT_BYTES, size)

    def start(self, sp, registers):
        self.calls = []
        for register, value in zip(KEPT, (0x1111, 0x2222, 0x3333, 0x4444, sp)):
            self.uc.reg_write(register, value)
        for register, value in registers.items():
            self.uc.reg_write(register, value)
        return tuple(self.uc.reg_read(register) for register in KEPT)

    def asked(self, skew, table):
        """The mounter's question for a table of `table` bytes: (the call, the block it kept)."""
        sp = STACK - 0x100 - skew
        self.word(sp + 0x24, table)
        self.word(MOUNTER + 0x4C0, GIVEN)
        self.word(MOUNTER + 0x534, 0)
        before = self.start(sp, {UC_X86_REG_EDI: MOUNTER})
        self.run(ASK_FROM, ASK_KEPT)
        assert tuple(self.uc.reg_read(register) for register in KEPT) == before
        assert self.uc.reg_read(UC_X86_REG_EAX) == BLOCK
        assert len(self.calls) == 1, self.calls
        return self.calls[0], self.read(MOUNTER + 0x534)

    def freed(self, skew, table):
        """The free of a mount root whose table is `table`: the calls made."""
        sp = STACK - 0x400 - skew
        self.word(ROOT + 0x398, table)
        self.start(sp, {UC_X86_REG_EAX: ROOT, UC_X86_REG_EBX: GIVEN})
        self.run(FREE_FROM, FREE_RETURN)
        assert self.uc.reg_read(UC_X86_REG_ESP) == sp
        return self.calls


def main():
    stock = Path(sys.argv[1]).read_bytes()
    built, _ = patch.build(stock, 'section', Path(patch.default_bin('section')).read_bytes(),
                           late_join=Path(patch.late_join_bin()).read_bytes())
    original, build = Game(stock), Game(built)
    assert original.read(MT_ALLOCATOR + 0) == build.read(MT_ALLOCATOR + 0) == 0x9E6000
    assert original.read(0x9E6000 + 0x10) == MT_MALLOC and original.read(0x9E6000 + 0x18) == MT_FREE
    checks = 0
    for skew in range(4):
        for table in (10_344_280, 1_705_216, 4096, 0):
            rest = (ASK_RETURN, ARCHIVE_NODES, MOUNT_FUNCTION, MOUNT_FILE, 0x97)
            was, kept = original.asked(skew, table)
            assert was == (GIVEN_MALLOC, GIVEN, ASK_RETURN, table + 1, *rest[1:]) and kept == BLOCK, was
            now, kept = build.asked(skew, table)
            assert now == (MT_MALLOC, MT_ALLOCATOR, ASK_RETURN, table + SIGNATURE, *rest[1:]) and kept == BLOCK, now
            checks += 2

        start, size = REGION
        inside = (start, start + 0x40, start + size - 8)
        outside = (start - 8, start + size, 0x7FFF0040, 0x03A70040)
        rest = (FREE_RETURN, None, FREE_FUNCTION, FREE_FILE, 0x9C)
        given = lambda table: [(GIVEN_FREE, GIVEN, FREE_RETURN, table, *rest[2:])]
        for game in (original, build):
            game.region(start, size)
            assert game.freed(skew, 0) == []
        for table in inside + outside:
            assert original.freed(skew, table) == given(table)
            mine = [(MT_FREE, MT_ALLOCATOR, FREE_RETURN, table, *rest[2:])] if table in inside else given(table)
            assert build.freed(skew, table) == mine, (hex(table), build.calls)
            checks += 2
        build.region(0, 0)                              # before the arena is made: the allocator given
        assert build.freed(skew, start) == given(start)
        checks += 1
    print(f'PASS: {checks} cases: the table asked of the multithreaded allocator with room for its signature, '
          'kept and returned as the original; freed to the arena it lies in')


if __name__ == '__main__':
    main()
