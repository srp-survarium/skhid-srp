#!/usr/bin/env python3
"""Unicorn: patch 319, the join of the engine's tasks (task_join.rs, vostok/tasks.rs), with the
original 0.26g executable. thread_pool::wait_for_task_list (0x10D530; EAX the pool, [esp+4] the list,
ret 4) runs on a made-up pool, a joining thread's tls and lists, with the game's own
execute_children (0x10D450), grab_next_child (0x10D020), task::execute (0x10CED0) and event wait
(0xED210) running. Kernel32 is stubbed: TlsGetValue gives the made-up tls (and the core 0 for the
affinity index), SetEvent is recorded, and each WaitForSingleObject is a moment in which the other
threads go on: the children the script says end elsewhere (the list's count one less each, as their
task::execute does) and the call answers "set" (by them or earlier). A child the joiner runs itself
is a real task: its function a stub (or a nested join), its parent the list.
- a list with its count at 0: no wait, the waiter 0, the current task kept, in both;
- two children running elsewhere and the thread's event already set (an earlier join's): the
  original waits once and returns with both still counted (#2899); the build waits until both ended;
- one child the joiner runs itself: both run it once, count 0; the original leaves the thread's
  current task (tls +10Ch) 0 (task::execute 0x10CF02), the build gives it back; the callee-saved
  registers kept in both;
- two children, the core oversubscribed (execute_children runs one and asks the thread to sleep):
  the original waits once and returns with the second never run; the build runs it after the wait;
- a child whose function joins a list of its own (one task running elsewhere): the inner join
  returns with the child as the current task, the outer with the thread's own (the original's 0);
- a join of no list (a null parent): the original reads through it (stopped at the fault), the build
  returns at once, the current task kept.
"""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE, UC_HOOK_MEM_INVALID, UcError
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI,
                               UC_X86_REG_EBP, UC_X86_REG_ESP)

import patch_026g as base

WAIT_FOR_TASK_LIST = 0x10D530
TLS_GET_VALUE, WAIT_FOR_SINGLE_OBJECT, SET_EVENT, GET_CURRENT_THREAD_ID = 0x8700E0, 0x8700A8, 0x8700E8, 0x870118
# the patches' log (its line goes to a file: the text recorded)
TICK, CREATE_FILE, WRITE_FILE, CLOSE_HANDLE = 0x870090, 0x870048, 0x870108, 0x870040
POOL_POINTER, POOL_READY, AFFINITY_INDEX = 0xA86730, 0xA86734, 0x1F1D638
POOL, TLS, LISTS, TASKS, COUNTS = 0x30000000, 0x30010000, 0x30020000, 0x30030000, 0x30040000
STACK, SENTINEL, STUBS = 0x31000000, 0x32000000, 0x33000000
EVENT_HANDLE, TLS_INDEX, ROOT = 0x1234, 7, 0x3005A000
CHILD_FUNCTION, NESTED, NESTED_BACK = STUBS + 0x200, STUBS + 0x300, STUBS + 0x30A
CALLEE_SAVED = {UC_X86_REG_EBX: 0x0B0B0B0B, UC_X86_REG_ESI: 0x05050505, UC_X86_REG_EDI: 0x0D0D0D0D,
                UC_X86_REG_EBP: 0x0E0E0E0E}


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at in (POOL, TLS, LISTS, TASKS, COUNTS, STUBS, SENTINEL):
            emu.mem_map(at, 0x10000, UC_PROT_ALL)
        emu.mem_map(STACK, 0x100000, UC_PROT_ALL)
        for i, (slot, pops) in enumerate(((TLS_GET_VALUE, 4), (WAIT_FOR_SINGLE_OBJECT, 8), (SET_EVENT, 4),
                                          (GET_CURRENT_THREAD_ID, 0), (TICK, 0), (CREATE_FILE, 28), (WRITE_FILE, 20),
                                          (CLOSE_HANDLE, 4))):
            stub = STUBS + 0x40 * i
            emu.mem_write(stub, b"\xC2" + struct.pack("<H", pops) if pops else b"\xC3")
            self.word(slot, stub)
            emu.hook_add(UC_HOOK_CODE, self.stub, begin=stub, end=stub, user_data=slot)
        # a child's function (boost::function's invoker, cdecl, the caller pops): recorded
        emu.mem_write(CHILD_FUNCTION, b"\xC3")
        emu.hook_add(UC_HOOK_CODE, self.child_ran, begin=CHILD_FUNCTION, end=CHILD_FUNCTION)
        # a child's function that joins a list of its own: push inner / mov eax,pool / call 0x10D530 / ret
        code = b"\x68" + struct.pack("<I", LISTS + 0x400) + b"\xB8" + struct.pack("<I", POOL)
        code += b"\xE8" + struct.pack("<i", WAIT_FOR_TASK_LIST - (NESTED + len(code) + 5)) + b"\xC3"
        emu.mem_write(NESTED, code)
        emu.hook_add(UC_HOOK_CODE, self.nested_back, begin=NESTED + len(code) - 1, end=NESTED + len(code) - 1)
        emu.hook_add(UC_HOOK_CODE, self.stop, begin=SENTINEL, end=SENTINEL)
        self.logged = b""

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def stub(self, emu, address, size, slot):
        sp = emu.reg_read(UC_X86_REG_ESP)
        if slot == TLS_GET_VALUE:
            index = self.read(sp + 4)
            emu.reg_write(UC_X86_REG_EAX, TLS if index == TLS_INDEX else 1 if index == 9 else 0)
        elif slot == WAIT_FOR_SINGLE_OBJECT:
            self.waits.append(self.read(sp + 4))
            for list_, n in (self.ends.pop(0) if self.ends else ()):
                self.word(list_ + 0x20, self.read(list_ + 0x20) - n)
            emu.reg_write(UC_X86_REG_EAX, 0)
        elif slot == WRITE_FILE:
            self.logged += bytes(emu.mem_read(self.read(sp + 8), self.read(sp + 12)))
            emu.reg_write(UC_X86_REG_EAX, 1)
        elif slot == CREATE_FILE:
            emu.reg_write(UC_X86_REG_EAX, 7)
        elif slot == SET_EVENT:
            self.sets.append(self.read(sp + 4))
            emu.reg_write(UC_X86_REG_EAX, 1)
        else:
            emu.reg_write(UC_X86_REG_EAX, 1)

    def child_ran(self, emu, *_):
        self.ran += 1

    def nested_back(self, emu, *_):
        self.inner_current = self.read(TLS + 0x10C)

    def stop(self, emu, *_):
        emu.emu_stop()
        self.stopped = True

    def child(self, n, function=CHILD_FUNCTION):
        """Task n: its function a boost::function {vtable: invoker at +4} calling `function`."""
        task, functor = TASKS + 0x200 * n, TASKS + 0x200 * n + 0x100
        self.emu.mem_write(task, bytes(0x100))
        self.word(functor + 4, function)
        self.word(task + 0x28, functor)
        self.word(task + 0x58, 1)                   # allocated: a joiner may grab it
        self.word(task + 0x5C, 10)                  # references: never freed here
        return task

    def join(self, list_, pending, children=(), ends=(), oversubscribed=False):
        """Joins `list_`: `pending` children running elsewhere plus `children` in its list for the
        joiner to run; `ends` the children ending elsewhere at each wait, as (list, n) per wait."""
        emu = self.emu
        for at in (POOL, TLS, COUNTS):
            emu.mem_write(at, bytes(0x10000))
        if list_:
            emu.mem_write(list_, bytes(0x100))
        self.word(POOL, 1)                          # execute_while_wait_for_children
        self.word(POOL + 0x6C, TLS_INDEX)
        self.word(POOL + 0x8C, COUNTS + 4)          # the per-core counts; the core is 0 ([+0])
        self.word(COUNTS + 4, 2 if oversubscribed else 1)
        self.word(POOL + 0x68, 5)                   # active task threads
        self.word(POOL + 0x98, 1)                   # the permanent minimum
        self.word(POOL_POINTER, POOL)
        self.word(POOL_READY, 0)                    # the event wait tells no pool it blocks
        self.word(AFFINITY_INDEX, 9)
        self.word(TLS + 0x100, EVENT_HANDLE)
        self.word(TLS + 0x10C, ROOT)
        tasks = [c if isinstance(c, int) else self.child(*c) for c in children]
        for task, next_ in zip(tasks, tasks[1:] + [0]):
            self.word(task, next_)
            self.word(task + 0x54, list_)
        if tasks:
            self.word(list_ + 0x18, tasks[0])
            self.word(list_ + 0x1C, tasks[-1])
            self.word(list_ + 0x10, len(tasks))
        if list_:
            self.word(list_ + 0x20, pending + len(tasks))
        self.waits, self.sets, self.ends, self.ran, self.stopped = [], [], list(ends), 0, False
        self.inner_current = None
        sp = STACK + 0x80000
        emu.mem_write(sp, struct.pack("<II", SENTINEL, list_))
        emu.reg_write(UC_X86_REG_EAX, POOL)
        for reg, value in CALLEE_SAVED.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESP, sp)
        try:
            emu.emu_start(WAIT_FOR_TASK_LIST, 0, count=5_000_000)
            faulted = False
        except UcError:
            faulted = True
        kept = all(emu.reg_read(r) == v for r, v in CALLEE_SAVED.items())
        returned = self.stopped and emu.reg_read(UC_X86_REG_ESP) == sp + 8
        return dict(returned=returned, faulted=faulted, count=self.read(list_ + 0x20) if list_ else None,
                    waits=len(self.waits), waiter=self.read(list_ + 0x24) if list_ else None,
                    current=self.read(TLS + 0x10C), kept=kept, ran=self.ran)


def check(ok, text):
    print(("ok  " if ok else "FAIL ") + text)
    if not ok:
        sys.exit(1)


def main():
    original = open(sys.argv[1], "rb").read()
    built, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                          open(base.late_join_bin(), "rb").read())
    runs = (("original", Run(original)), ("build", Run(bytes(built))))
    L = LISTS
    for name, run in runs:
        r = run.join(L, 0)
        check(r["returned"] and r["count"] == 0 and r["waits"] == 0 and r["waiter"] == 0 and r["current"] == ROOT
              and r["kept"], f"{name}: nothing pending: returned at once, no wait, its waiter 0, the current task kept")

    for name, run in runs:
        r = run.join(L, 2, ends=[[], [(L, 1)], [], [(L, 1)]])
        if name == "original":
            check(r["returned"] and r["count"] == 2 and r["waits"] == 1,
                  "original: two children elsewhere, the event left set: woken once, returned with the count at 2 (#2899)")
        else:
            check(r["returned"] and r["count"] == 0 and r["waits"] == 4 and r["waiter"] == 0 and r["kept"],
                  f"build: the same: {r['waits']} wakes, returned with the count at 0, its waiter 0")

    for name, run in runs:
        r = run.join(L, 0, children=[(1,)])
        expect = ROOT if name == "build" else 0
        check(r["returned"] and r["ran"] == 1 and r["count"] == 0 and r["waits"] == 0 and r["kept"]
              and r["current"] == expect,
              f"{name}: one child run by the joiner: run once, count 0, the current task {r['current']:#x} after"
              + (" (task::execute's 0)" if name == "original" else " (the thread's own, given back)"))

    for name, run in runs:
        r = run.join(L, 0, children=[(1,), (2,)], oversubscribed=True, ends=[[]] * 4)
        if name == "original":
            check(r["returned"] and r["ran"] == 1 and r["count"] == 1,
                  "original: two children, the core oversubscribed: one run, woken once, returned with the other "
                  "never run (count 1)")
        else:
            check(r["returned"] and r["ran"] == 2 and r["count"] == 0 and r["current"] == ROOT and r["kept"],
                  f"build: the same: both run (after {r['waits']} wake), count 0, the current task given back")

    for name, run in runs:
        inner = L + 0x400
        run.emu.mem_write(inner, bytes(0x100))
        run.word(inner + 0x20, 1)                   # one task of its own, running elsewhere
        r = run.join(L, 0, children=[(1, NESTED)], ends=[[(inner, 1)]] * 3)
        if name == "build":
            check(r["returned"] and r["count"] == 0 and run.read(inner + 0x20) == 0 and r["current"] == ROOT
                  and run.inner_current == TASKS + 0x200 and r["kept"],
                  "build: a child that joins a list of its own: the inner join returned at 0 with the child the "
                  "current task, the outer at 0 with the thread's own")
        else:
            check(r["returned"] and run.inner_current == TASKS + 0x200 and r["current"] == 0,
                  "original: the same: the outer join left the current task 0")

    for name, run in runs:
        r = run.join(0, 0)
        if name == "original":
            check(r["faulted"], "original: a join of no list reads through it (a fault)")
        else:
            check(r["returned"] and r["current"] == ROOT and r["kept"] and r["waits"] == 0
                  and b"task_join: a join of no task list" in run.logged,
                  "build: a join of no list returns at once, the current task kept, one line logged")
    print("all checks passed")


if __name__ == "__main__":
    main()
