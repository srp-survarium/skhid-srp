#!/usr/bin/env python3
"""Run player_profile::deserialize_dynamic in the original and patch 372's exe.

    python check_profile_dynamic_026g.py <original survarium.exe>

Requires Python `unicorn`. deserialize_dynamic (0x2F7D40; stack: the profile,
the items dictionary; EDI the reader, +4 its cursor; ret 8) reads one dword
for each item of the profile (the count byte +1564h; 0B4h an item, its
dictionary id +156Ch, the dword +1570h). The original looks each id up first
(items_dictionary::item_by_id 0x1F0090) and compares the entry's is_stack
(+22Ah) with no jump after it; patch 372 jumps over the lookup.

Profiles of 0, 1, 7 and 69 items (its capacity) whose ids the dictionary has: both exes
leave the same memory (the profile, the dictionary, the reader and its
buffer), the same registers but EDX and the same flags; the original makes one
lookup an item, the build none. An id the dictionary lacks: the original's
lookup returns null and its compare reads 22Ah (a fault); the build reads the
item's dword.
"""
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX,
                               UC_X86_REG_EDI, UC_X86_REG_EDX, UC_X86_REG_EFLAGS, UC_X86_REG_EIP,
                               UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base

DESERIALIZE_DYNAMIC, ITEM_BY_ID, LOG_MESSAGE, DEAD_COMPARE = 0x2F7D40, 0x1F0090, 0x111ED0, 0x2F7D65
STACK, HEAP, RETURN = 0x20000000, 0x20100000, 0x20400000   # above the image
HEAP_SIZE = 0x80000
PROFILE, DICTIONARY, READER, BUFFER, ENTRIES = HEAP + 0x1000, HEAP + 0x10000, HEAP + 0x11000, HEAP + 0x12000, HEAP + 0x20000
COUNT, ITEMS, ITEM, ITEM_ID, ITEM_DWORD = 0x1564, 0x156C, 0xB4, 0, 4
DICT_ENTRIES, DICT_COUNT, ENTRY, IS_STACK = 0x130, 0x134, 0x3A0, 0x22A
KNOWN = [3 * n + 1 for n in range(300)]                    # the dictionary's ids, sorted
FLAGS = 0x8D5                                               # CF PF AF ZF SF OF
KEPT = (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EBX, UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_ESP)


def image(data):
    emu = Uc(UC_ARCH_X86, UC_MODE_32)
    for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
        emu.mem_map(base.IMAGE_BASE + rva, (max(vsize, rsize) + 0xFFF) & ~0xFFF)
        emu.mem_write(base.IMAGE_BASE + rva, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
    emu.mem_map(STACK, 0x10000)
    emu.mem_map(HEAP, HEAP_SIZE)
    emu.mem_map(RETURN, 0x1000)
    emu.mem_write(LOG_MESSAGE, b"\xC3")                     # cdecl: the miss's log line is not written
    return emu


def load(data, ids):
    """deserialize_dynamic over a profile of the items `ids`: (what it left, the
    lookups it made), or the fault's (EIP, the address read)."""
    emu = image(data)
    emu.mem_write(HEAP, bytes((7 * n + 3) & 0xFF for n in range(HEAP_SIZE)))
    emu.mem_write(PROFILE + COUNT, bytes([len(ids)]))
    for n, item in enumerate(ids):
        emu.mem_write(PROFILE + ITEMS + ITEM * n + ITEM_ID, struct.pack("<H", item))
    emu.mem_write(DICTIONARY + DICT_ENTRIES, struct.pack("<II", ENTRIES, len(KNOWN)))
    for n, known in enumerate(KNOWN):
        emu.mem_write(ENTRIES + ENTRY * n, struct.pack("<H", known))
        emu.mem_write(ENTRIES + ENTRY * n + IS_STACK, bytes([n & 1]))
    emu.mem_write(READER + 4, struct.pack("<I", BUFFER))
    esp = STACK + 0x8000
    emu.mem_write(esp, struct.pack("<III", RETURN, PROFILE, DICTIONARY))
    for register, value in ((UC_X86_REG_ESP, esp), (UC_X86_REG_EDI, READER), (UC_X86_REG_EAX, 0xA1A1A1A1),
                            (UC_X86_REG_ECX, 0xC1C1C1C1), (UC_X86_REG_EDX, 0xD1D1D1D1), (UC_X86_REG_EBX, 0xB1B1B1B1),
                            (UC_X86_REG_EBP, 0xB2B2B2B2), (UC_X86_REG_ESI, 0x51515151)):
        emu.reg_write(register, value)
    before = bytes(emu.mem_read(HEAP, HEAP_SIZE))
    lookups, reads = [], []
    emu.hook_add(UC_HOOK_CODE, lambda *_: lookups.append(1), None, ITEM_BY_ID, ITEM_BY_ID)
    try:
        emu.emu_start(DESERIALIZE_DYNAMIC, RETURN, count=1000000)
    except UcError:
        return ("fault", emu.reg_read(UC_X86_REG_EIP))
    assert emu.reg_read(UC_X86_REG_EIP) == RETURN and emu.reg_read(UC_X86_REG_ESP) == esp + 12, "no ret 8"
    after = bytes(emu.mem_read(HEAP, HEAP_SIZE))
    # What the function is: the reader's dwords into the items, the cursor past them, nothing else.
    want = bytearray(before)
    for n in range(len(ids)):
        at = PROFILE + ITEMS + ITEM * n + ITEM_DWORD - HEAP
        want[at:at + 4] = before[BUFFER - HEAP + 4 * n:BUFFER - HEAP + 4 * n + 4]
    want[READER + 4 - HEAP:READER + 8 - HEAP] = struct.pack("<I", BUFFER + 4 * len(ids))
    assert after == bytes(want), f"{len(ids)} items: not the reader's dwords in the items alone"
    registers = tuple(emu.reg_read(r) for r in KEPT) + (emu.reg_read(UC_X86_REG_EFLAGS) & FLAGS,)
    return (after, registers, emu.reg_read(UC_X86_REG_EDX)), len(lookups)


def main():
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    patched, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    va, old, new = base.PROFILE_DYNAMIC_LOOKUP
    at = base.file_offset(va)
    assert original[at:at + len(old)] == old and patched[at:at + len(new)] == new
    for count in (0, 1, 7, 69):
        ids = [KNOWN[(37 * n + 11) % len(KNOWN)] for n in range(count)]
        (was, was_registers, _), was_lookups = load(original, ids)
        (now, now_registers, now_edx), now_lookups = load(patched, ids)
        assert was == now, f"{count} items: the two exes leave different memory"
        assert was_registers == now_registers, f"{count} items: registers or flags differ"
        assert now_edx == 0xD1D1D1D1, "the build changes EDX"
        assert (was_lookups, now_lookups) == (count, 0), f"{count} items: {was_lookups} and {now_lookups} lookups"
    unknown = [KNOWN[5], KNOWN[9] + 1, KNOWN[20]]
    assert load(original, unknown) == ("fault", DEAD_COMPARE), "the original with an unknown id"
    assert load(patched, unknown)[1] == 0
    print("patch 372: deserialize_dynamic over 0, 1, 7 and 69 items: the same memory, registers (but EDX) and flags "
          "from both exes, a lookup an item in the original and none in the build; an id the dictionary lacks: "
          "the original faults at its compare (0x2F7D65, null + 22Ah), the build reads the item's dword")


if __name__ == "__main__":
    main()
