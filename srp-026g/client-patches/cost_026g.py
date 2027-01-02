#!/usr/bin/env python3
"""What a ported function costs, in instructions, in the original exe and in a built one: the rows of a part's check
(calls_026g.py), each run under Unicorn in both, and every instruction between a call of one of the functions named and its
return counted by the function it is in.

    python cost_026g.py <check> <original exe> --patched <built exe> --of <address>[,<address>...] [--also <exe>]... [--rows n]

`check` is the x of check_x_026g.py; the addresses are entries the check calls or that are called on the way (a player's
tick: 0x2DAA60). For each of them: how often it was called, the instructions of a call (mean, median, the most), and the
share of each function they were in: the exe's own by the re-kit's name, ours by the arena's symbol (this tree's link: for an
exe of another tree say --another), what the check answers itself (its stand-ins for what is not the part's) apart. A function entered by a jump counts with the one that jumped.
Counted are the rows that every exe gets through: an exe of another tree may not know what a row lays out.

Unicorn is not a processor: what a sum of tiny numbers gives may differ from the check's, but not how many instructions a
row takes but where such a number turns a branch."""
import argparse
import bisect
import importlib
import os
import statistics
import struct
import sys
from collections import Counter
from pathlib import Path

from unicorn import UC_ARCH_X86, UC_HOOK_CODE, UC_MODE_32, Uc, UcError
from unicorn.x86_const import UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_EDI, UC_X86_REG_ESI, UC_X86_REG_ESP, \
    UC_X86_REG_FPCW, UC_X86_REG_MXCSR

import calls_026g as calls
import native_run_026g as native
import patch_026g as patch

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/re-kit/v026g"))

#: as native_run_026g.c has them
STACK, STACK_SIZE = 0x58000000, 0x100000
#: where a row comes back to: nothing is run there
BACK = STACK
STAND_INS = "the check's stand-ins"
CALL, RET = 1, 2


def page(size):
    return (size + 0xFFF) & ~0xFFF


def machine(exe, job):
    """An exe and a job's memory as native_run maps them."""
    emu = Uc(UC_ARCH_X86, UC_MODE_32)
    pe, = struct.unpack_from("<I", exe, 60)
    count, optional = struct.unpack_from("<H12xH", exe, pe + 6)
    for n in range(count):
        size, rva, disk, raw = struct.unpack_from("<4I", exe, pe + 24 + optional + 40 * n + 8)
        emu.mem_map(patch.IMAGE_BASE + rva, page(max(size, disk)))
        emu.mem_write(patch.IMAGE_BASE + rva, exe[raw:raw + (size if size and size < disk else disk)])
    emu.mem_map(job.data, page(len(job.memory)))
    emu.mem_write(job.data, job.memory)
    emu.mem_map(STACK, STACK_SIZE)
    return emu


class Counted:
    """The instructions of the calls of `watched` in one exe, row by row: by call, and by the function each was in. A row that
    stops (a fault: the exe does not get through it) is None, and the rows after it begin with the exe's memory as it is
    at first: what such a row left there is nobody's."""

    def __init__(self, exe, job, watched):
        self.exe, self.job, self.watched = exe, job, watched
        self.kinds, self.rows = {}, []
        self.begin()

    def begin(self):
        self.emu = machine(self.exe, self.job)
        self.emu.hook_add(UC_HOOK_CODE, self.step)

    def kind(self, address, size):
        kind = self.kinds.get(address)
        if kind is None:
            code = bytes(self.emu.mem_read(address, min(size, 2)))
            call = code[0] == 0xE8 or (code[0] == 0xFF and len(code) > 1 and code[1] >> 3 & 7 == 2)
            kind = self.kinds[address] = CALL if call else RET if code[0] in (0xC2, 0xC3) else 0
        return kind

    def step(self, emu, address, size, _):
        was, before = self.before
        self.before = self.kind(address, size), address
        if not self.open and address not in self.watched:
            return
        esp = emu.reg_read(UC_X86_REG_ESP)
        if was == RET:
            while self.frames and self.frames[-1][1] < esp:
                self.frames.pop()
            while self.open and self.open[-1][1] < esp:
                at, _, count = self.open.pop()
                self.calls[at].append(count[0])
        elif was == CALL or (not self.open and address in self.watched):
            self.frames.append((address, esp))
            if address in self.watched:
                self.open.append((address, esp, [0]))
        if not self.open:
            return
        own = not calls.DATA <= address < calls.BEYOND
        where = self.frames[-1][0] if own else STAND_INS
        for at, _, count in self.open:
            count[0] += own
        for at in {at for at, _, _ in self.open}:
            self.within[at][where] += 1

    def run(self, frame):
        emu = self.emu
        emu.mem_write(self.job.frame, frame)
        top = STACK + STACK_SIZE - 0x100
        emu.mem_write(top, struct.pack("<I", BACK))
        for register, value in zip((UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP), native.KEPT):
            emu.reg_write(register, value)
        emu.reg_write(UC_X86_REG_ESP, top)
        emu.reg_write(UC_X86_REG_FPCW, native.FPCW)
        emu.reg_write(UC_X86_REG_MXCSR, native.MXCSR)
        self.frames, self.open, self.before = [], [], (0, 0)
        self.calls = {at: [] for at in self.watched}                       # the instructions of each call, stand-ins apart
        self.within = {at: Counter() for at in self.watched}               # by the function they were in
        try:
            emu.emu_start(self.job.entry, BACK)
        except UcError:
            self.rows.append(None)
            self.begin()
        else:
            self.rows.append((self.calls, self.within))


class Names:
    """What an address is called: the exe's functions by the re-kit, the arena's by its link."""

    def __init__(self, linked):
        import read
        self.kit = read.Kit()
        self.arena = sorted((va, name) for names in patch.arena_symbols(linked).values() for name, va in names.items()) \
            if linked else []
        self.starts = [va for va, _ in self.arena]

    def of(self, at):
        if isinstance(at, str):
            return at
        if patch.ARENA_VA <= at < patch.ARENA_VA + patch.ARENA_LIMIT:
            n = bisect.bisect_right(self.starts, at) - 1
            return "ours: " + (self.arena[n][1] if n >= 0 else f"at {at:X}")
        return f"{at:X} {self.kit.names.get(at, '')}".strip()


def report(what, counted, rows, names, most):
    """Of the rows that every exe got through."""
    for at in sorted(counted.watched):
        every = [count for n in rows for count in counted.rows[n][0][at]]
        if not every:
            print(f"  {at:X}: never called")
            continue
        within = sum((counted.rows[n][1][at] for n in rows), Counter())
        total = sum(within.values())
        print(f"  {at:X} in {what}: {len(every)} calls, {statistics.mean(every):.0f} instructions a call, median "
              f"{statistics.median(every):.0f}, the most {max(every)}")
        for where, count in within.most_common(most):
            print(f"    {count / len(every):8.1f}  {100 * count / total:5.1f} %  {names.of(where)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("check")
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path, required=True)
    parser.add_argument("--of", required=True, help="the entries, by address")
    parser.add_argument("--rows", type=int, default=200)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--most", type=int, default=24, help="how many functions of each are named")
    parser.add_argument("--another", action="store_true",
                        help="the built exe is not this tree's: what is ours in it is named by its address")
    parser.add_argument("--also", type=Path, action="append", default=[],
                        help="one more exe to count the same rows in, as a released one; ours in it is named by its address")
    args = parser.parse_args()
    check = importlib.import_module(f"check_{args.check}_026g").CHECK
    watched = frozenset(int(at, 16) for at in args.of.split(","))
    programs, job = check.make(args.seed, "cost")
    os.environ.setdefault("SRP_026G_EXE", str(args.original))       # the arena's link reads its hooks' bytes there
    ours = Names(None if args.another else patch.arena())
    theirs = Names(None)
    exes = []
    for path in (args.patched, *args.also):
        original, built = check.exes(args.original.read_bytes(), path.read_bytes())
        exes.append((path.name, built, ours if path == args.patched else theirs))
    exes.insert(0, ("the original", original, theirs))
    frames = job.frames[:args.rows]
    counts = []
    for what, exe, _ in exes:
        counted = Counted(exe, check.given(exe, programs, job), watched)
        for frame in check.given(exe, programs, job).frames[:args.rows]:
            counted.run(frame)
        counts.append(counted)
    rows = [n for n in range(len(frames)) if all(counted.rows[n] for counted in counts)]
    print(f"{len(frames)} rows, {len(rows)} of them that every exe gets through: the counts are of those"
          + "".join(f"; {what} stops in {sum(row is None for row in counted.rows)}" for (what, _, _), counted in zip(exes, counts)
                    if None in counted.rows))
    for (what, _, names), counted in zip(exes, counts):
        print(f"{what}:")
        report(what, counted, rows, names, args.most)


if __name__ == "__main__":
    main()
