#!/usr/bin/env python3
"""Unicorn: patch 319, the join of the engine's tasks (task_join.rs), with the original 0.26g
executable. thread_pool::wait_for_task_list (0x10D530; EAX the pool, [esp+4] the list, ret 4) is
run on a made-up pool, a joining thread's tls (TlsGetValue stubbed) and a list whose children all
run on other threads ([list+18h] none left to take, [list+20h] the count not yet ended). Each
WaitForSingleObject the join makes is a moment in which the other threads go on: the stub ends
the children the script says (as task::execute does: the count one less) and answers 0 (the event
was set, by them or earlier):
- a list with its count at 0: no wait, the waiter left 0, in both;
- a list of two running children and the thread's event already set (left by an earlier join):
  the original waits once, is woken by the old set and returns with both children still counted
  (the #2899 race); the build reads the count after each wake and returns only after both ended,
  waking as often as the children make it, and leaves the list's waiter 0 as the game does;
- the event set by every child that ends: the build returns at the second end.
"""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ESP

import patch_026g as base

WAIT_FOR_TASK_LIST = 0x10D530
TLS_GET_VALUE, WAIT_FOR_SINGLE_OBJECT, GET_CURRENT_THREAD_ID = 0x8700E0, 0x8700A8, 0x870118
POOL, TLS, LIST = 0x30000000, 0x30010000, 0x30020000
EVENT_HANDLE = 0x1234
STACK, SENTINEL, STUBS = 0x31000000, 0x32000000, 0x33000000
TLS_INDEX = 7


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at in (POOL, TLS, LIST, STUBS, SENTINEL):
            emu.mem_map(at, 0x10000, UC_PROT_ALL)
        emu.mem_map(STACK, 0x100000, UC_PROT_ALL)
        # each import a `ret n` of its own, its effect in Python
        for i, (slot, pops) in enumerate(((TLS_GET_VALUE, 4), (WAIT_FOR_SINGLE_OBJECT, 8),
                                          (GET_CURRENT_THREAD_ID, 0))):
            stub = STUBS + 0x40 * i
            emu.mem_write(stub, b"\xC2" + struct.pack("<H", pops) if pops else b"\xC3")
            self.word(slot, stub)
            emu.hook_add(UC_HOOK_CODE, self.stub, begin=stub, end=stub, user_data=slot)
        emu.hook_add(UC_HOOK_CODE, self.stop, begin=SENTINEL, end=SENTINEL)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def stub(self, emu, address, size, slot):
        sp = emu.reg_read(UC_X86_REG_ESP)
        if slot == TLS_GET_VALUE:
            emu.reg_write(UC_X86_REG_EAX, TLS if self.read(sp + 4) == TLS_INDEX else 0)
        elif slot == WAIT_FOR_SINGLE_OBJECT:
            self.waits.append((self.read(sp + 4), self.read(sp + 8), self.read(LIST + 0x24)))
            ends = self.ends.pop(0) if self.ends else 0
            self.word(LIST + 0x20, self.read(LIST + 0x20) - ends)
            emu.reg_write(UC_X86_REG_EAX, 0)
        else:
            emu.reg_write(UC_X86_REG_EAX, 1)

    def stop(self, emu, *_):
        emu.emu_stop()
        self.stopped = True

    def join(self, pending, ends):
        """The list with `pending` children running elsewhere; `ends` the children that end at each
        wait, in turn. Returns (returned, count at return, waits, waiter at return)."""
        emu = self.emu
        for at in (POOL, TLS, LIST):
            emu.mem_write(at, bytes(0x10000))
        self.word(POOL, 1)                          # execute_while_wait_for_children
        self.word(POOL + 0x6C, TLS_INDEX)
        self.word(TLS + 0x100, EVENT_HANDLE)        # the thread's event: its handle
        self.word(LIST + 0x20, pending)
        self.waits, self.ends, self.stopped = [], list(ends), False
        sp = STACK + 0x80000
        emu.mem_write(sp, struct.pack("<II", SENTINEL, LIST))
        emu.reg_write(UC_X86_REG_EAX, POOL)
        emu.reg_write(UC_X86_REG_ESP, sp)
        emu.emu_start(WAIT_FOR_TASK_LIST, 0, count=2_000_000)
        returned = self.stopped and emu.reg_read(UC_X86_REG_ESP) == sp + 8
        return returned, self.read(LIST + 0x20), self.waits, self.read(LIST + 0x24)


def check(ok, text):
    print(("ok  " if ok else "FAIL ") + text)
    if not ok:
        sys.exit(1)


def main():
    original = open(sys.argv[1], "rb").read()
    built, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                          open(base.late_join_bin(), "rb").read())
    event = TLS + 0x100
    for name, run in (("original", Run(original)), ("build", Run(bytes(built)))):
        returned, count, waits, waiter = run.join(0, [])
        check(returned and count == 0 and waits == [] and waiter == 0,
              f"{name}: a list with nothing pending returns at once, no wait, its waiter 0")

    run = Run(original)
    returned, count, waits, waiter = run.join(2, [0, 1, 1])
    check(returned and count == 2 and len(waits) == 1 and waits[0][0] == EVENT_HANDLE and waits[0][2] == event,
          "original: two children running, the thread's event set by an earlier join: one wait (the "
          f"list's waiter its event), returned with the count at {count} (#2899)")

    run = Run(bytes(built))
    returned, count, waits, waiter = run.join(2, [0, 1, 0, 0, 1])
    check(returned and count == 0 and len(waits) == 5 and waiter == 0
          and all(handle == EVENT_HANDLE and named == event and ms >= 1 for handle, ms, named in waits),
          f"build: the same list: {len(waits)} waits on the thread's event (named the list's waiter, "
          f"{waits[0][1]} ms each), returned with the count at 0, its waiter 0 after")

    run = Run(bytes(built))
    returned, count, waits, waiter = run.join(2, [1, 1])
    check(returned and count == 0 and len(waits) == 2 and waiter == 0,
          "build: each child's end sets the event: returned at the second end")
    print("all checks passed")


if __name__ == "__main__":
    main()
