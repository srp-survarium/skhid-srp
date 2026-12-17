#!/usr/bin/env python3
"""Patch 402 against the original: resources_manager::add_resource_to_create (0x1030C0) puts a
query on the same list in both, and the patched one also wakes the creation thread when it is the
resources thread (its event set once), nothing more for another thread, and the cooker's branch
is the game's. The game's own code runs: find_cook_by_class, the list's push_back (0xF8A40),
wakeup_thread_by_id_if_needed (0xF84D0) through the engine library; get_thread_local_data
(0xF8710) and the imports are stubs."""
import argparse
import struct
from pathlib import Path

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_EDI,
                               UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as patch

ADD = 0x1030C0                       # add_resource_to_create: EAX the query
THREAD_DATA = 0xF8710                # get_thread_local_data(manager, thread, create), ret 0Ch
MANAGER = 0x1B3A2A0
RESOURCES_ID, RESOURCES_EVENT = 0x1B5A674, 0x1B5A678
COOKER_ID, COOKER_EVENT = 0x1B5A680, 0x1B5A688
COOKER_LIST = 0x1B5A690              # m_resources_to_create: +24h first, +28h last
COOKS, COOKS_END = 0xA86E00, 0xA86E04
SPIN, TASKS = 0xA7A978, 0xA86734     # the critical section's spins, the task pool (none)
IMPORTS = {0x8700D0: 4, 0x8700CC: 4, 0x870114: 4, 0x8700E8: 4}   # Enter, Leave, TryEnter, SetEvent
SET_EVENT = 0x8700E8
NEXT = 0x270                         # a query's next on a list
TO_CREATE, THREAD_ID = 0x60, 0x260   # thread_local_data's to_create_resource, its thread's id

HEAP, STUBS, STACK = 0x30000000, 0x31000000, 0x32000000
COOK_ARRAY, COOK, QUERIES, LOCALS = HEAP, HEAP + 0x1000, HEAP + 0x2000, HEAP + 0x10000
RESOURCES, COOKER, MAIN = 0x111, 0x222, 0x333
HANDLES = {RESOURCES: 0xE1, COOKER: 0xE2}
CLASS = 5
DONE = STUBS + 0xF00


class Game:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, disk, _ in patch.Headers(data).sections(data):
            at = patch.IMAGE_BASE + rva
            emu.mem_map(at, (max(disk, vsize) + 4095) & ~4095)
            if disk:
                emu.mem_write(at, bytes(data[raw:raw + min(disk, vsize or disk)]))
        for at in (HEAP, STUBS, STACK - 0x100000):
            emu.mem_map(at, 0x100000)
        self.events = []
        for n, (slot, pops) in enumerate(IMPORTS.items()):
            stub = STUBS + 0x10 * n
            self.word(slot, stub)
            emu.mem_write(stub, b"\xB8\x01\x00\x00\x00\xC2" + struct.pack("<H", pops))   # mov eax,1 / ret n
            if slot == SET_EVENT:
                emu.hook_add(UC_HOOK_CODE, self.set_event, begin=stub, end=stub)
        emu.hook_add(UC_HOOK_CODE, self.thread_data, begin=THREAD_DATA, end=THREAD_DATA)
        for at, value in ((SPIN, 0), (TASKS, 0), (COOKS, COOK_ARRAY), (COOKS_END, COOK_ARRAY + 4 * 0x206),
                          (COOK_ARRAY + 4 * CLASS, COOK), (RESOURCES_ID, RESOURCES), (COOKER_ID, COOKER),
                          (RESOURCES_EVENT, HANDLES[RESOURCES]), (COOKER_EVENT, HANDLES[COOKER])):
            self.word(at, value)
        self.locals = {}

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def set_event(self, emu, *_):
        self.events.append(self.read(emu.reg_read(UC_X86_REG_ESP) + 4))

    def thread_data(self, emu, *_):
        """The thread's thread_local_data (made at its first ask, its id at +260h), ret 0Ch."""
        esp = emu.reg_read(UC_X86_REG_ESP)
        back, manager, thread, create = (self.read(esp + 4 * i) for i in range(4))
        assert manager == MANAGER and create == 1
        if thread not in self.locals:
            self.locals[thread] = LOCALS + 0x1000 * len(self.locals)
            self.word(self.locals[thread] + THREAD_ID, thread)
        emu.reg_write(UC_X86_REG_EAX, self.locals[thread])
        emu.reg_write(UC_X86_REG_ESP, esp + 16)
        emu.reg_write(UC_X86_REG_EIP, back)

    def add(self, query):
        emu = self.emu
        saved = {UC_X86_REG_EBX: 0x2121, UC_X86_REG_EBP: 0x5151, UC_X86_REG_ESI: 0xABC, UC_X86_REG_EDI: 0xBA0}
        for reg, value in saved.items():
            emu.reg_write(reg, value)
        sp = STACK - 0x100
        self.word(sp, DONE)
        emu.reg_write(UC_X86_REG_ESP, sp)
        emu.reg_write(UC_X86_REG_EAX, query)
        emu.emu_start(ADD, DONE, count=100000)
        assert emu.reg_read(UC_X86_REG_ESP) == sp + 4
        assert all(emu.reg_read(reg) == value for reg, value in saved.items())

    def listed(self, head):
        out, at = [], self.read(head + 0x24)
        while at:
            out.append(at)
            at = self.read(at + NEXT)
        assert (out[-1] if out else 0) == self.read(head + 0x28) and len(out) == self.read(head)
        return out


def run(data, creation):
    """Two queries of a cook whose creation thread is `creation` (its own id, or the cook's -2 or
    -4): the lists they went on and the events set."""
    game = Game(data)
    game.word(COOK + 0x10, creation)
    queries = [QUERIES + 0x400 * i for i in range(2)]
    for query in queries:
        game.word(query + 0x84, CLASS)
        game.word(query + NEXT, 0xDEAD)
        game.add(query)
    lists = {"cooker": game.listed(COOKER_LIST)}
    lists.update({thread: game.listed(at + TO_CREATE) for thread, at in game.locals.items()})
    return {name: got for name, got in lists.items() if got}, game.events, queries


def check(original, built):
    # (the cook's creation thread, the list its queries go on, the events set: original, patched)
    cases = ((0xFFFFFFFC, RESOURCES, [], [HANDLES[RESOURCES]] * 2),
             (MAIN, MAIN, [], []),
             (0xFFFFFFFE, "cooker", [HANDLES[COOKER]] * 2, [HANDLES[COOKER]] * 2))
    for creation, thread, stock_woken, woken in cases:
        stock, stock_events, queries = run(original, creation)
        lists, events, _ = run(built, creation)
        assert stock == lists == {thread: queries}, (creation, stock, lists)
        assert (stock_events, events) == (stock_woken, woken), (thread, stock_events, events)
        name = {RESOURCES: "the resources thread", MAIN: "another thread", "cooker": "the cooker"}[thread]
        print(f"creation thread {name}: both put the queries on its list; events set: original "
              f"{[hex(e) for e in stock_events]}, patched {[hex(e) for e in events]}")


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
    check(original, bytes(built))
    print("patch 402: the same lists as the original, and the resources thread woken for its own")


if __name__ == "__main__":
    main()
