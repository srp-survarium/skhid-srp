#!/usr/bin/env python3
"""Patch 411 (dispatch_pace) against the original: resources_manager::dispatch_callbacks (0x102370)
called by resources::dispatch_callbacks (0xE5AB0) as engine_world::tick calls it once a frame (its
return 0x13CE5) or as query_resources_and_wait's loop does (0xE5D06). The game's own code runs: the
pops of the thread's lists, create_resources (0x103460, resources.create_next), the finished queries'
walk (resources.query_ready, resources.queries_ended), the lists' mutex (0xE0A60). Made up: a thread
whose to_create_resource and finished_queries hold queries of different costs; do_create_resource
(0x1096C0) and end_and_delete_self (0xE7710) are stubs that record the query and move the clock
(QueryPerformanceCounter, in us) by its cost; the other calls before the walks, get_thread_local_data
and the imports are stubs; the game world shown or not (engine world +2D0h, its game world +18h,
active +0D4h).

- not shown (a match's load), a wait loop's dispatch in a shown match, SKHID_DISPATCH_LOG=unpaced:
  every query made and ended in one call, in the original's order, the lists empty after it, the
  callee-saved registers and the stack as the original leaves them;
- a shown match, the per-frame dispatch: each call makes and ends one query of each list at least,
  none after 2 ms of its items, and leaves the rest at the front of its list in their order (the
  list's first, last and count as push_front makes them; its lock entered and left as often), with
  queries pushed meanwhile (one by another thread during a call) behind them; over the calls each
  query is made or ended once, in the original's order;
- the hold: a backlog that never ends is paced until the frame thread was kept 1.5 s behind; that
  call makes everything at once ("held");
- SKHID_DISPATCH_LOG=on: a line for each per-frame dispatch with items.
"""
import argparse
import struct
from pathlib import Path

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_EDI,
                               UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as patch

DISPATCH = 0xE5AB0                   # resources::dispatch_callbacks
FRAME_RETURN, WAIT_RETURN = 0x13CE5, 0xE5D06   # engine_world::tick's call, query_resources_and_wait's
INITIALIZED, SINGLE_THREAD = 0x1F1D688, 0xA8161C
SPIN, TASKS = 0xA7A978, 0xA86734     # the mutex's spins, the task pool (none)
ENGINE_WORLD = 0x1F1D310             # +2D0h its game, whose game world (+18h) is active (+0D4h)
CREATE, END = 0x1096C0, 0xE7710      # do_create_resource, end_and_delete_self: EAX the query, ret 4
STUBS_AT = {0x407B0: 4, 0xFBD40: 0, 0xFBDA0: 4, 0xFB4C0: 8, 0x1026B0: 0}   # the calls before and after the walks
THREAD_DATA = 0xF8710                # get_thread_local_data(manager, thread, create), ret 0Ch
IMPORTS = {0x870118: ("GetCurrentThreadId", 0), 0x870158: ("QueryPerformanceCounter", 1),
           0x870150: ("QueryPerformanceFrequency", 1), 0x8701B4: ("GetEnvironmentVariableA", 3),
           0x8700D0: ("EnterCriticalSection", 1), 0x8700CC: ("LeaveCriticalSection", 1),
           0x870114: ("TryEnterCriticalSection", 1), 0x870048: ("CreateFileA", 7), 0x870108: ("WriteFile", 5),
           0x870040: ("CloseHandle", 1)}
# thread_local_data's lists (an intrusive_list: +0 count, +8 the mutex, +24h first, +28h last) and links
FINISHED, TO_CREATE = 0x0, 0x60
NEXT = {FINISHED: 0x24, TO_CREATE: 0x270}

HEAP, STUBS, STACK = 0x30000000, 0x31000000, 0x32000000
DATA, ENGINE, GAME = HEAP + 0x1000, HEAP + 0x2000, HEAP + 0x3000
CREATES, ENDS = HEAP + 0x100000, HEAP + 0x400000
THREAD = 0x1D0C
FRAME_US = 16_667
BUDGET_US, HOLD_US = 2000, 1_500_000
SAVED = {UC_X86_REG_EBX: 0x2121, UC_X86_REG_EBP: 0x5151, UC_X86_REG_ESI: 0xABC, UC_X86_REG_EDI: 0xBA0}


class Game:
    def __init__(self, data, log=None, shown=False):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, disk, _ in patch.Headers(data).sections(data):
            at = patch.IMAGE_BASE + rva
            emu.mem_map(at, (max(disk, vsize) + 4095) & ~4095)
            if disk:
                emu.mem_write(at, bytes(data[raw:raw + min(disk, vsize or disk)]))
        emu.mem_map(HEAP, 0x800000)
        emu.mem_map(STUBS, 0x10000)
        emu.mem_map(STACK - 0x100000, 0x100000)
        self.log, self.clock, self.lines, self.calls, self.locks = log, 1_000_000_000, [], [], 0
        self.cost, self.during = {}, {}
        self.stubs = {}
        for n, (slot, (name, count)) in enumerate(IMPORTS.items()):
            stub = STUBS + 0x10 * n
            self.word(slot, stub)
            self.stubs[stub] = (name, 4 * count)
        for at, pops in STUBS_AT.items():
            self.stubs[at] = (hex(at), pops)
        self.stubs[THREAD_DATA] = ("thread data", 12)
        self.stubs[CREATE] = ("create", 4)
        self.stubs[END] = ("end", 4)
        for at in self.stubs:
            emu.hook_add(UC_HOOK_CODE, self.stub, begin=at, end=at)
        emu.mem_write(INITIALIZED, b"\1")
        for at, value in ((SINGLE_THREAD, 1), (SPIN, 0), (TASKS, 0), (ENGINE_WORLD, ENGINE),
                          (ENGINE + 0x2D0, GAME)):
            self.word(at, value)
        self.show(shown)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def show(self, shown):
        self.emu.mem_write(GAME + 0x18 + 0xD4, b"\1" if shown else b"\0")

    def text(self, at):
        out = bytearray()
        while (b := self.emu.mem_read(at + len(out), 1)[0]) != 0:
            out.append(b)
        return out.decode()

    def stub(self, emu, address, *_):
        name, pops = self.stubs[address]
        sp = emu.reg_read(UC_X86_REG_ESP)
        args = [self.read(sp + 4 + 4 * i) for i in range(8)]
        result = 0
        if name == "GetCurrentThreadId":
            result = THREAD
        elif name == "QueryPerformanceCounter":
            self.emu.mem_write(args[0], struct.pack("<Q", self.clock))
            result = 1
        elif name == "QueryPerformanceFrequency":
            self.emu.mem_write(args[0], struct.pack("<Q", 1_000_000))
            result = 1
        elif name == "GetEnvironmentVariableA":
            if self.text(args[0]) == "SKHID_DISPATCH_LOG" and self.log is not None and len(self.log) < args[2]:
                emu.mem_write(args[1], self.log.encode() + b"\0")
                result = len(self.log)
        elif name in ("EnterCriticalSection", "TryEnterCriticalSection"):
            self.locks += 1
            result = 1
        elif name == "LeaveCriticalSection":
            self.locks -= 1
        elif name == "CreateFileA":
            result = 0x44
        elif name == "WriteFile":
            self.lines.append(bytes(emu.mem_read(args[1], args[2])).decode().strip())
            if args[3]:
                self.word(args[3], args[2])
            result = 1
        elif name == "CloseHandle":
            result = 1
        elif name == "thread data":
            assert args[1] == THREAD and args[2] == 1, args
            result = DATA
        elif name in ("create", "end"):
            query = emu.reg_read(UC_X86_REG_EAX)
            self.calls.append((name, query))
            self.clock += self.cost[query]
            if query in self.during:
                self.during.pop(query)()
        emu.reg_write(UC_X86_REG_EAX, result)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def push(self, list_at, query, cost):
        """The list's push_back (another thread's, or the resources thread's on_query_finished)."""
        head, link = DATA + list_at, NEXT[list_at]
        self.cost[query] = cost
        self.word(query + link, 0)
        last = self.read(head + 0x28)
        if self.read(head + 0x24) == 0:
            self.word(head + 0x24, query)
        else:
            self.word(last + link, query)
        self.word(head + 0x28, query)
        self.word(head, self.read(head) + 1)

    def listed(self, list_at):
        head, link = DATA + list_at, NEXT[list_at]
        out, at = [], self.read(head + 0x24)
        while at:
            out.append(at)
            at = self.read(at + link)
        assert (out[-1] if out else 0) == self.read(head + 0x28), "the list's last"
        assert len(out) == self.read(head), "the list's count"
        return out

    def dispatch(self, caller):
        """One call of resources::dispatch_callbacks returning to `caller`: what it made and ended,
        with the clock when each began."""
        emu = self.emu
        for reg, value in SAVED.items():
            emu.reg_write(reg, value)
        sp = STACK - 0x1000
        self.word(sp, caller)
        emu.reg_write(UC_X86_REG_ESP, sp)
        before = len(self.calls)
        emu.emu_start(DISPATCH, caller, count=2_000_000)
        assert emu.reg_read(UC_X86_REG_ESP) == sp + 4
        assert all(emu.reg_read(reg) == value for reg, value in SAVED.items()), "callee-saved registers"
        assert self.locks == 0, "every lock entered is left"
        return self.calls[before:]


def queries(base, count, stride):
    return [base + stride * i for i in range(count)]


def setup(game, creates, ends):
    for q, cost in creates:
        game.push(TO_CREATE, q, cost)
    for q, cost in ends:
        game.push(FINISHED, q, cost)


def check_as_original(original, built):
    """Not shown, a wait loop's call while shown, and unpaced: one call does all, as the original."""
    creates = [(q, 3000) for q in queries(CREATES, 12, 0x400)]
    ends = [(q, 1500) for q in queries(ENDS, 20, 0x100)]
    want = [("create", q) for q, _ in creates] + [("end", q) for q, _ in ends]
    cases = (("not shown, per-frame", None, False, FRAME_RETURN), ("shown, a wait loop", "on", True, WAIT_RETURN),
             ("shown, unpaced", "unpaced", True, FRAME_RETURN))
    for name, log, shown, caller in cases:
        runs = []
        for data in (original, built):
            game = Game(data, log, shown)
            setup(game, creates, ends)
            runs.append((game.dispatch(caller), game.listed(TO_CREATE), game.listed(FINISHED), game))
        (stock, *_), (calls, left_c, left_e, game) = runs
        assert stock == calls == want, (name, stock[:4], calls[:4])
        assert left_c == left_e == [], name
        if log == "unpaced":
            assert len(game.lines) == 2 and game.lines[1].endswith("left 0, ended 20 us 30000 left 0, largest us "
                                                                   "3000, held ms 0, unpaced"), game.lines
        else:
            assert not any("dispatch frame" in line for line in game.lines), (name, game.lines)
        print(f"{name}: all {len(want)} made and ended in one call, as the original")


def check_paced(original, built):
    """A shown match's per-frame dispatches: in turn, in order, once each."""
    creates = list(zip(queries(CREATES, 8, 0x400), (3000, 500, 500, 500, 2500, 100, 100, 4000)))
    ends = list(zip(queries(ENDS, 14, 0x100), (400,) * 10 + (2500, 300, 300, 300)))
    late_c = list(zip(queries(CREATES + 0x8000, 2, 0x400), (700, 700)))
    late_e = list(zip(queries(ENDS + 0x8000, 3, 0x100), (600, 600, 600)))
    pushed = (queries(CREATES + 0xC000, 1, 0x400)[0], 200)      # pushed by another thread during the first call
    stock = Game(original, None, True)
    setup(stock, creates, ends)
    stock.during[creates[0][0]] = lambda: stock.push(TO_CREATE, *pushed)
    first = stock.dispatch(FRAME_RETURN)
    setup(stock, late_c, late_e)
    stock_all = first + stock.dispatch(FRAME_RETURN)

    game = Game(built, "on", True)
    setup(game, creates, ends)
    game.during[creates[0][0]] = lambda: game.push(TO_CREATE, *pushed)
    order, frames = [], 0
    while True:
        had_c, had_e = game.listed(TO_CREATE), game.listed(FINISHED)
        if not had_c and not had_e:
            break
        began = game.clock
        calls = game.dispatch(FRAME_RETURN)
        frames += 1
        made = [q for kind, q in calls if kind == "create"]
        ended = [q for kind, q in calls if kind == "end"]
        assert (not had_c or made) and (not had_e or ended), "one of each list at least"
        # none after 2 ms of the call's items, the first of each walk apart
        t = began
        for i, (kind, q) in enumerate(calls):
            first_of_walk = all(k != kind for k, _ in calls[:i])
            assert first_of_walk or t - began < BUDGET_US, (frames, i, t - began)
            t += game.cost[q]
        # a walk that left items stopped only past 2 ms
        stop_c = began + sum(game.cost[q] for q in made)
        stop_e = began + sum(game.cost[q] for _, q in calls)
        left_c, left_e = game.listed(TO_CREATE), game.listed(FINISHED)
        assert not (set(had_c) - set(made)) or stop_c - began >= BUDGET_US, (frames, stop_c - began)
        assert not (set(had_e) - set(ended)) or stop_e - began >= BUDGET_US, (frames, stop_e - began)
        assert left_c == [q for q in had_c if q not in made] + ([pushed[0]] if frames == 1 else []), frames
        assert left_e == [q for q in had_e if q not in ended], frames
        order += calls
        if frames == 1:
            setup(game, late_c, late_e)
        game.clock += FRAME_US
        assert frames < 100
    key = lambda kind: [q for k, q in stock_all if k == kind]
    for kind in ("create", "end"):
        got = [q for k, q in order if k == kind]
        assert got == key(kind), (kind, got, key(kind))
        assert len(set(got)) == len(got)
    lines = [line for line in game.lines if "dispatch frame" in line]
    assert len(lines) == frames and all(line.endswith("paced") for line in lines), lines
    print(f"shown, per-frame: {len(creates) + 3} made and {len(ends) + 3} ended over {frames} frames, one of each "
          "list a frame at least, none past 2 ms, the rest left at the front of their lists, each once, in the "
          "original's order")
    print("  " + "\n  ".join(lines[:3]))


def check_hold(built):
    """A backlog that never ends: paced until the frame thread was kept HOLD behind, then all at once."""
    game = Game(built, "on", True)
    setup(game, [(q, 3000) for q in queries(CREATES, 600, 0x400)], [])
    frames, frame_us = 0, 33_333
    while True:
        frames += 1
        made = [q for kind, q in game.dispatch(FRAME_RETURN) if kind == "create"]
        if not game.listed(TO_CREATE):
            break
        assert len(made) == 1, (frames, len(made))
        game.clock += frame_us
    # dispatch_pace's held_after from one end to the next: grown by the time between them (a frame and
    # its 3 ms item), less a twentieth; the first end counts nothing; the call after it reaches HOLD drains
    between = frame_us + 3000
    want = 2 + -(-HOLD_US // (between - between // 20))
    assert frames == want, (frames, want)
    assert game.lines[-1].endswith("held") and all(line.endswith("paced") for line in game.lines[1:-1])
    print(f"the hold: one a frame for {frames - 1} frames ({(frames - 1) * between / 1e6:.2f} s), then the "
          f"{len(made)} left at once")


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
    built = bytes(built)
    check_as_original(original, built)
    check_paced(original, built)
    check_hold(built)
    print("patch 411: the per-frame dispatch of a shown match paced, every other the original's")


if __name__ == "__main__":
    main()
