#!/usr/bin/env python3
"""What a ported function costs, in instructions, in the original exe and in a built one: the rows of a part's check
(calls_026g.py), each run under Unicorn in both, and every instruction between a call of one of the functions named and its
return counted by the function it is in.

    python cost_026g.py <check> <original exe> --patched <built exe> --of <address>[,<address>...] [--also <exe>]... [--rows n]
                        [--symbols <file>] [--callers <name>[,<name>...]] [--sites <sites_026g.tsv>]

`check` is the x of check_x_026g.py; the addresses are entries the check calls or that are called on the way (a player's
tick: 0x2DAA60). For each of them: how often it was called, the instructions of a call (mean, median, the most), and the
share of each function they were in: the exe's own by the re-kit's name, ours by the arena's symbol (this tree's link: for an
exe of another tree say --another), what the check answers itself (its stand-ins for what is not the part's) apart. A function entered by a jump counts with the one that jumped.
Counted are the rows that every exe gets through: an exe of another tree may not know what a row lays out.

--inside says of one function of ours where in it the instructions of the first entry's calls are, by runs of
addresses that were entered equally often: where a loop is, and how often it turns. --symbols names what is ours by a file of `<address> <name>` lines, as `--write-symbols` wrote it from the tree the exe was
built of, where this tree has gone on since. --callers counts what is in a function of such a name (memcpy) with who called
it. --sites says instead, for an exe whose patches hang on the game's code by hooks, how much of a call each hook's code
takes with all it calls: by the site of the table given (an older tree's: `git show <tag>:srp-026g/client-patches/sites_026g.tsv`).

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
STAND_INS, GAME = "the check's stand-ins", "the game's own code"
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


def text_of(exe):
    """Where the game's own code is: its first section."""
    pe, = struct.unpack_from("<I", exe, 60)
    optional, = struct.unpack_from("<H", exe, pe + 20)
    size, rva = struct.unpack_from("<2I", exe, pe + 24 + optional + 8)
    return patch.IMAGE_BASE + rva, patch.IMAGE_BASE + rva + size


class Counted:
    """The instructions of the calls of `watched` in one exe, row by row: by call, and by the function each was in. A row that
    stops (a fault: the exe does not get through it) is None, and the rows after it begin with the exe's memory as it is
    at first: what such a row left there is nobody's."""

    def __init__(self, exe, job, watched, leaves=frozenset(), by_site=False, inside=None):
        self.exe, self.job, self.watched, self.leaves, self.by_site = exe, job, watched, leaves, by_site
        self.inside, self.entered = inside, Counter()
        self.kinds, self.rows = {}, []
        self.text = text_of(exe)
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
        if self.inside and self.inside[0] <= address < self.inside[1]:
            self.entered[address] += 1
        if own and where in self.leaves and len(self.frames) > 1:
            where = (where, self.frames[-2][0])
        if self.by_site:
            where = self.site(address, before, esp, own)
        for at, _, count in self.open:
            count[0] += own
        for at in {at for at, _, _ in self.open}:
            self.within[at][where] += 1

    def site(self, address, before, esp, own):
        """The hook that the game's code left by, while what it led to goes on; else the game's own, or a stand-in."""
        if not own:
            return STAND_INS if self.hooked is None else self.hooked[0]
        native = self.text[0] <= address < self.text[1]
        if self.hooked is not None:
            # back in the game's code by a jump or a return, not by a call of it; a hook's code may have done the pushes it
            # lies on before it goes back, so the stack is about where it was, and far above what our code keeps meanwhile
            back = native and not self.text[0] <= before < self.text[1] and self.kinds.get(before) != CALL
            if back and esp >= self.hooked[1] - 64:
                self.hooked = None
        elif not native and self.text[0] <= before < self.text[1]:
            self.hooked = (("site", before), esp)
        return GAME if self.hooked is None else self.hooked[0]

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
        self.frames, self.open, self.before, self.hooked = [], [], (0, 0), None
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

    def __init__(self, arena=(), sites=None):
        import read
        self.kit = read.Kit()
        self.arena = sorted(arena)
        self.starts = [va for va, _ in self.arena]
        self.sites = sorted(sites or ())
        self.site_starts = [va for va, _, _ in self.sites]

    @staticmethod
    def linked():
        """(address, name) of all that this tree's arena has."""
        return [(va, name) for names in patch.arena_symbols(patch.arena()).values() for name, va in names.items()]

    @staticmethod
    def read(path):
        return [(int(va, 16), name) for va, name in (line.split(None, 1) for line in path.read_text().splitlines())]

    @staticmethod
    def sites_of(path):
        """(address, span, name) of a table of sites."""
        out = []
        for line in path.read_text().splitlines()[1:]:
            name, va, _, _, span, *_ = line.split("\t")
            if va.startswith("0x"):
                out.append((int(va, 16), int(span) if span.isdigit() else 8, name))
        return out

    def of(self, at):
        if isinstance(at, str):
            return at
        if isinstance(at, tuple) and at[0] == "site":
            n = bisect.bisect_right(self.site_starts, at[1]) - 1
            inside = n >= 0 and at[1] < self.sites[n][0] + max(self.sites[n][1], 8)
            return f"hook at {at[1]:X} {self.sites[n][2] if inside else '(' + self.kit.of(at[1]) + ')'}"
        if isinstance(at, tuple):
            return f"{self.of(at[0])} < {self.of(at[1])}"
        if patch.ARENA_VA <= at < patch.ARENA_VA + patch.ARENA_LIMIT:
            n = bisect.bisect_right(self.starts, at) - 1
            return "ours: " + (self.arena[n][1] if n >= 0 else f"at {at:X}")
        return f"{at:X} {self.kit.names.get(at, '')}".strip()

    def named(self, names):
        """The addresses of what is ours whose name has one of these in it."""
        return frozenset(va for va, name in self.arena if any(one in name for one in names))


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
        for where, count in sorted(within.items(), key=lambda one: -one[1])[:most]:
            print(f"    {count / len(every):8.1f}  {100 * count / total:5.1f} %  {names.of(where)}")


def runs(counted, name):
    """Where in a function its instructions are: runs of addresses entered equally often, the most entered first. Of all rows."""
    out, total = [], sum(counted.entered.values())
    for at in sorted(counted.entered):
        if out and out[-1][2] == counted.entered[at] and at - out[-1][1] < 16:
            out[-1][1], out[-1][3] = at, out[-1][3] + 1
        else:
            out.append([at, at, counted.entered[at], 1])
    print(f"  inside {name} ({counted.inside[0]:X} to {counted.inside[1]:X}), {total} instructions in all rows:")
    for first, last, times, count in sorted(out, key=lambda run: -run[2] * run[3])[:40]:
        print(f"    {100 * times * count / total:5.1f} %  {first:X}..{last:X}: {count} instructions, entered {times} times")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("check")
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    parser.add_argument("--of", help="the entries, by address")
    parser.add_argument("--rows", type=int, default=200)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--most", type=int, default=24, help="how many functions of each are named")
    parser.add_argument("--another", action="store_true",
                        help="the built exe is not this tree's: what is ours in it is named by its address")
    parser.add_argument("--also", type=Path, action="append", default=[],
                        help="one more exe to count the same rows in, as a released one; ours in it is named by its address")
    parser.add_argument("--symbols", type=Path, help="what is ours in the built exe, by a file of --write-symbols")
    parser.add_argument("--write-symbols", type=Path, help="only writes what is ours in this tree's arena, and where")
    parser.add_argument("--callers", default="", help="names of ours that are counted with who called them")
    parser.add_argument("--inside", help="a name of ours: where in that function the instructions are")
    parser.add_argument("--sites", type=Path, help="counts by the hook that led out of the game's code: the sites' table")
    args = parser.parse_args()
    os.environ.setdefault("SRP_026G_EXE", str(args.original))       # the arena's link reads its hooks' bytes there
    if args.write_symbols:
        args.write_symbols.write_text("".join(f"{va:X} {name}\n" for va, name in sorted(Names.linked())))
        return
    if not args.patched or not args.of:
        parser.error("--patched and --of say what is counted")
    check = importlib.import_module(f"check_{args.check}_026g").CHECK
    watched = frozenset(int(at, 16) for at in args.of.split(","))
    programs, job = check.make(args.seed, "cost")
    sites = Names.sites_of(args.sites) if args.sites else None
    ours = Names(Names.read(args.symbols) if args.symbols else () if args.another else Names.linked(), sites)
    theirs = Names(sites=sites)
    leaves = ours.named(args.callers.split(",")) if args.callers else frozenset()
    inside = None
    if args.inside:
        start = min(ours.named([args.inside]), default=None) or parser.error(f"nothing of ours is called {args.inside}")
        inside = start, ours.starts[bisect.bisect_right(ours.starts, start)]
    exes = []
    for path in (args.patched, *args.also):
        original, built = check.exes(args.original.read_bytes(), path.read_bytes())
        exes.append((path.name, built, ours if path == args.patched else theirs))
    exes.insert(0, ("the original", original, theirs))
    frames = job.frames[:args.rows]
    counts = []
    for what, exe, _ in exes:
        counted = Counted(exe, check.given(exe, programs, job), watched, leaves, bool(sites), inside if exe is exes[1][1] else None)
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
        if counted.inside:
            runs(counted, args.inside)


if __name__ == "__main__":
    main()
