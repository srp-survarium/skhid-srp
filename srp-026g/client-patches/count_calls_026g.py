#!/usr/bin/env python3
"""How many instructions each call of a check's rows takes, in the original exe and in a built one: where a ported part
stands before anybody makes it faster, and what a change of it bought.

    python count_calls_026g.py <check, as in check_<check>_026g.py> <original survarium.exe> --patched <built exe>
                               [--also <exe>]... [--cases <n>] [--seed <n>]
                               [--within <function>[,<function>...] [--arena <arena.elf>] [--callers <name>[,<name>...]]
                                [--inside <name>] [--sites <sites_026g.tsv>]]

Requires Python `unicorn`. The rows are the check's own (calls_026g.py), the same for every exe; each is run as
native_run_026g.c runs it, in an emulator that counts. A call's count is all between its first instruction and its
return: what it calls too, the game's and the check's stand-ins alike, and in a built exe the way into our code and back.
Said for each function that the rows call: how often, and the least, the middle and the most of a call in each exe. The
counts are the same on every machine and at every run; they are no times (a missed cache line costs more than a hundred
of them).

`--also`: one more exe to count the same rows in, as a released one. Counted are the rows that every exe gets through: an exe
of another tree may not know what a row lays out. A row that one stops in is counted in none, and that exe goes on from
its memory as it was at first.

`--within <address>[,...]`: of these functions' calls, wherever they are called from (by the row, by the game's code, by
ours): how many, the instructions of a call (the check's own stand-ins apart), and by the function each instruction lies
in: the game's by the re-kit's names, ours by the symbols of the linked arena (`--arena`: the file a build leaves where
SRP_ARENA_ELF names one). With it:
  --callers  what lies in a function of such a name (memcpy) is told apart by who called it;
  --inside   of one function of ours, where in it the instructions are, by runs of addresses entered equally often: where a
             loop is, and how often it turns;
  --sites    instead of the functions, which hook led out of the game's code, with all that hook's code calls: by the
             table of sites of the exe's own tree (`git show <tag>:srp-026g/client-patches/sites_026g.tsv`): for an exe whose
             patches hang on the game's code, as the released ones do."""
import argparse
import bisect
import csv
import importlib
import statistics
import struct
import subprocess
from collections import Counter
from pathlib import Path

from unicorn import UC_ARCH_X86, UC_HOOK_CODE, UC_MODE_32, UC_PROT_ALL, Uc, UcError
from unicorn.x86_const import (UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_ESI,
                               UC_X86_REG_ESP, UC_X86_REG_FPCW, UC_X86_REG_MXCSR)

import calls_026g as calls
import native_run_026g as native
import patch_026g as patch

STACK, STACK_SIZE, BACK = 0x58000000, 0x100000, 0x5F000000
STAND_INS, GAME = "the check's stand-ins", "the game's own code"


class Counted:
    """An exe with a check's memory, and the instructions of each call that the rows make in it."""

    def __init__(self, exe, job):
        self.exe, self.job = exe, job
        self.begin()

    def begin(self):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in patch.Headers(self.exe).sections(self.exe):
            emu.mem_map(patch.IMAGE_BASE + rva, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(patch.IMAGE_BASE + rva, bytes(self.exe[raw:raw + (min(vsize, rsize) if vsize else rsize)]))
        emu.mem_map(self.job.data, (len(self.job.memory) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
        emu.mem_write(self.job.data, self.job.memory)
        emu.mem_map(STACK, STACK_SIZE, UC_PROT_ALL)
        emu.mem_map(BACK, 0x1000, UC_PROT_ALL)
        emu.hook_add(UC_HOOK_CODE, self.step)

    def word(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def starts(self):
        """A row begins: nothing of it is counted yet."""
        self.counts, self.before, self.open, self.count = {}, 0, None, 0

    def step(self, emu, address, size, _):
        if self.open:
            # back where it was called from, with its arguments taken off or not
            if address == self.open[1] and emu.reg_read(UC_X86_REG_ESP) >= self.open[2]:
                self.counts.setdefault(self.open[0], []).append(self.count)
                self.open = None
            else:
                self.count += 1
        elif address in self.called and calls.DATA <= self.before < calls.EXTRA:
            # the program's own call of an op's function, not a call of the same by the game
            op, sp = emu.reg_read(UC_X86_REG_EBP), emu.reg_read(UC_X86_REG_ESP)
            if calls.FRAME <= op < calls.FRAME + calls.LEFT and self.word(op + 4) == address:
                self.open, self.count = (address, self.word(sp), sp + 4), 1
        self.before = address

    def found(self):
        return self.counts

    def run(self, program):
        """What was counted of the row's calls; None for a row that this exe does not come back from."""
        frame, emu = program.frame(), self.emu
        ops = [struct.unpack_from("<2I", frame, at) for at in range(0, calls.LEFT, calls.OP_SIZE)]
        self.called = {fn for kind, fn in ops if kind in (calls.CALL, calls.ASK)}
        emu.mem_write(self.job.frame, frame)
        sp = STACK + STACK_SIZE - 0x104
        emu.mem_write(sp, struct.pack("<I", BACK))
        for register, value in ((UC_X86_REG_ESP, sp), (UC_X86_REG_EBX, native.KEPT[0]), (UC_X86_REG_ESI, native.KEPT[1]),
                                (UC_X86_REG_EDI, native.KEPT[2]), (UC_X86_REG_EBP, native.KEPT[3]), (UC_X86_REG_ECX, 0),
                                (UC_X86_REG_FPCW, native.FPCW), (UC_X86_REG_MXCSR, native.MXCSR)):
            emu.reg_write(register, value)
        self.starts()
        try:
            emu.emu_start(self.job.entry, BACK, count=200_000_000)
            ends = emu.reg_read(UC_X86_REG_EIP) == BACK
        except UcError:
            ends = False
        if ends:
            return self.found()
        self.begin()                         # what such a row left in the exe's memory is nobody's
        return None


CALLS, RETURNS = 1, 2


class Followed(Counted):
    """The same rows, with every call of `watched` followed, whoever calls it: how many instructions each took, and in which
    function each lies, or by which hook the game's code was left for it."""

    def __init__(self, exe, job, watched, names, callers=(), inside=None, sites=None):
        self.watched, self.names, self.callers, self.inside, self.sites = watched, names, callers, inside, sites
        self.kinds, self.entered = {}, Counter()
        (_, rva, vsize, *_), = [s for s in patch.Headers(exe).sections(exe) if bytes(s[0]).rstrip(b"\0") == b".text"]
        self.text = range(patch.IMAGE_BASE + rva, patch.IMAGE_BASE + rva + vsize)
        super().__init__(exe, job)

    def starts(self):
        self.frames, self.opened, self.last, self.hooked = [], [], (0, 0), None
        self.calls = {at: [] for at in self.watched}                 # the instructions of each call, stand-ins apart
        self.lies = {at: Counter() for at in self.watched}           # by where they lie

    def found(self):
        return self.calls, self.lies

    def kind(self, address, size):
        kind = self.kinds.get(address)
        if kind is None:
            code = bytes(self.emu.mem_read(address, min(size, 2)))
            is_call = code[0] == 0xE8 or (code[0] == 0xFF and len(code) > 1 and code[1] >> 3 & 7 == 2)
            kind = self.kinds[address] = CALLS if is_call else RETURNS if code[0] in (0xC2, 0xC3) else 0
        return kind

    def step(self, emu, address, size, _):
        was, before = self.last
        self.last = self.kind(address, size), address
        if not self.opened and address not in self.watched:
            return
        sp = emu.reg_read(UC_X86_REG_ESP)
        if was == RETURNS:
            while self.frames and self.frames[-1][1] < sp:
                self.frames.pop()
            while self.opened and self.opened[-1][1] < sp:
                at, _, count = self.opened.pop()
                self.calls[at].append(count[0])
        elif was == CALLS or (not self.opened and address in self.watched):
            self.frames.append((address, sp))
            if address in self.watched:
                self.opened.append((address, sp, [0]))
        if not self.opened:
            return
        own = not calls.DATA <= address < calls.BEYOND
        if self.inside and self.inside[0] <= address < self.inside[1]:
            self.entered[address] += 1
        if self.sites is not None:
            where = self.hook(address, before, sp, own)
        elif not own:
            where = STAND_INS
        else:
            where = self.names.of(address)
            if len(self.frames) > 1 and any(name in where for name in self.callers):
                where += " < " + self.names.of(self.frames[-2][0])
        for _, _, count in self.opened:
            count[0] += own
        for at in {at for at, _, _ in self.opened}:
            self.lies[at][where] += 1

    def hook(self, address, before, sp, own):
        """The hook that the game's code left by, while what it led to goes on; else the game's own, or a stand-in."""
        if not own:
            return STAND_INS if self.hooked is None else self.hooked[0]
        native_code = address in self.text
        if self.hooked is not None:
            # back in the game's code by a jump or a return, not by a call of it; a hook's code may have done the pushes it
            # lies on before it goes back, so the stack is about where it was, and far above what our code keeps meanwhile
            if native_code and before not in self.text and self.kinds.get(before) != CALLS and sp >= self.hooked[1] - 64:
                self.hooked = None
        elif not native_code and before in self.text:
            self.hooked = self.sites.of(before), sp
        return GAME if self.hooked is None else self.hooked[0]

    def runs(self, name):
        """Where in a function its instructions are: runs of addresses entered equally often. Of all rows."""
        out, total = [], sum(self.entered.values())
        for at in sorted(self.entered):
            if out and out[-1][2] == self.entered[at] and at - out[-1][1] < 16:
                out[-1][1], out[-1][3] = at, out[-1][3] + 1
            else:
                out.append([at, at, self.entered[at], 1])
        yield f"inside {name} ({self.inside[0]:X} to {self.inside[1]:X}), {total} instructions in all rows:"
        for first, last, times, count in sorted(out, key=lambda run: -run[2] * run[3])[:40]:
            yield f"  {100 * times * count / total:5.1f} %  {first:X}..{last:X}: {count} instructions, entered {times} times"


class Named:
    """What lies at an address: the game's functions by the re-kit's names, ours by the arena's symbols."""

    def __init__(self, arena=None):
        kit = Path(__file__).resolve().parents[2] / "tools" / "re-kit" / "v026g"
        known, self.known_to = {}, {}
        for table in ("inferred.tsv", "functions.tsv"):
            with open(kit / table, newline="") as rows:
                for row in csv.reader(rows, delimiter="\t"):
                    if row and row[0].startswith("0x") and len(row) > 3:
                        known[int(row[0], 16)] = row[3].split(" [")[0]
        if arena:
            listed = subprocess.run(["nm", "-n", "-C", "--defined-only", arena], capture_output=True, text=True, check=True).stdout
            for line in listed.splitlines():
                at, kind, name = line.split(None, 2)
                if kind in "tTwW":
                    known[int(at, 16)] = name
        self.ours = bool(arena)
        self.starts, self.names = zip(*sorted(known.items()))

    def of(self, address):
        name = self.known_to.get(address)
        if name is None:
            at = bisect.bisect_right(self.starts, address) - 1
            ours = patch.ARENA_VA <= address < patch.ARENA_VA + patch.ARENA_LIMIT
            name = f"{address & ~0xF:X}" if at < 0 or (ours and not self.ours) else self.names[at]
            self.known_to[address] = name
        return name

    def range(self, name):
        """Where the first function whose name has this in it lies."""
        at = next((n for n, one in enumerate(self.names) if name in one), None)
        return None if at is None else (self.starts[at], self.starts[at + 1])


class Sites:
    """The hooks of an exe's tree, by where they stand."""

    def __init__(self, table):
        self.sites = []
        for line in table.read_text().splitlines()[1:]:
            name, va, _, _, span, *_ = line.split("\t")
            if va.startswith("0x"):
                self.sites.append((int(va, 16), int(span) if span.isdigit() else 8, name))
        self.sites.sort()

    def of(self, address):
        at = bisect.bisect_right(self.sites, (address, float("inf"))) - 1
        known = at >= 0 and address < self.sites[at][0] + max(self.sites[at][1], 8)
        return f"the hook at {address:X} ({self.sites[at][2] if known else 'of no site in the table'})"


def names(module):
    """What the check calls its functions: {address: name}, by the module's own constants."""
    return {value: name.lower() for name, value in vars(module).items() if name.isupper() and isinstance(value, int)}


def told(whiches, rows, called):
    """The table: each function the rows call, and its calls in each exe."""
    print(f"{'function':28} {'calls':>6}   " + "   ".join(f"{which:>24}" for which in whiches) + "   last/first (middle)")
    sums, lines = [Counter() for _ in whiches], []
    every = [{} for _ in whiches]
    for row in rows:
        for counts, one, total in zip(row, every, sums):
            for fn, some in counts.items():
                one.setdefault(fn, []).extend(some)
                total["all"] += sum(some)
    for fn in sorted(set().union(*every)):
        each = [one.get(fn, []) for one in every]
        said = [f"{min(c):7} {int(statistics.median(c)):8} {max(c):7}" if c else f"{'-':>24}" for c in each]
        first, last = each[0], each[-1]
        ratio = statistics.median(last) / statistics.median(first) if first and last and statistics.median(first) else 0
        lines.append((sum(last), f"{called.get(fn, ''):18} {fn:#9x} {len(last) or len(first):6}   " + "   ".join(said) + f"   {ratio:6.2f}"))
    print("\n".join(line for _, line in sorted(lines, reverse=True)))
    print("all calls: " + ", ".join(f"{total['all']} in {which} ({total['all'] / max(sums[0]['all'], 1):.2f})" for which, total in zip(whiches, sums)))


def followed(whiches, rows, watched, most=60):
    """Each watched function in each exe: its calls, and where their instructions lie."""
    for n, which in enumerate(whiches):
        for at in watched:
            every = [count for row in rows for count in row[n][0][at]]
            if not every:
                print(f"{at:#x} in {which}: never called")
                continue
            lies = sum((row[n][1][at] for row in rows), Counter())
            print(f"{at:#x} in {which}: {len(every)} calls, {statistics.mean(every):.0f} instructions a call, the middle "
                  f"{statistics.median(every):.0f}, the most {max(every)}; of a call, by where they lie:")
            for where, count in lies.most_common(most):
                print(f"  {count / len(every):9.1f}  {100 * count / sum(lies.values()):5.1f} %  {where[:150]}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("check")
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path, required=True)
    parser.add_argument("--also", type=Path, action="append", default=[])
    parser.add_argument("--cases", type=int, default=40)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--within", type=lambda text: [int(at, 16) for at in text.split(",")])
    parser.add_argument("--arena", type=Path)
    parser.add_argument("--callers", type=lambda text: text.split(","), default=())
    parser.add_argument("--inside")
    parser.add_argument("--sites", type=Path)
    args = parser.parse_args()
    module = importlib.import_module(f"check_{args.check}_026g")
    check, original = module.CHECK, args.original.read_bytes()
    exes = [check.exes(original, path.read_bytes()) for path in (*args.also, args.patched)]
    exes, whiches = [exes[0][0], *(built for _, built in exes)], ["the original", *(path.name for path in args.also), args.patched.name]
    programs, job = check.make(args.seed, "counted")
    programs = programs[:args.cases]
    if args.within:
        # the arena's symbols are the built exe's alone
        known = [Named() for _ in exes[:-1]] + [Named(args.arena)]
        inside = args.inside and (known[-1].range(args.inside) or parser.error(f"no function of ours is called {args.inside}"))
        sites = Sites(args.sites) if args.sites else None
        counted = [Followed(exe, check.given(exe, programs, job), args.within, one, args.callers, inside if one is known[-1] else None, sites)
                   for exe, one in zip(exes, known)]
    else:
        counted = [Counted(exe, check.given(exe, programs, job)) for exe in exes]
    rows = [[one.run(program) for one in counted] for program in programs]
    through = [row for row in rows if None not in row]
    never = [f"{sum(row[n] is None for row in rows)} that {which} never comes back from" for n, which in enumerate(whiches)
             if any(row[n] is None for row in rows)]
    print(f"{len(programs)} rows of check_{args.check}_026g.py, seed {args.seed}" + (f", but for {', '.join(never)}" if never else "")
          + f": {len(through)} counted. Instructions of a call: least, middle, most")
    if args.within:
        followed(whiches, through, args.within)
        if inside:
            print("\n".join(counted[-1].runs(args.inside)))
    else:
        told(whiches, through, names(module))


if __name__ == "__main__":
    main()
