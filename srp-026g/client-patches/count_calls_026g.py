#!/usr/bin/env python3
"""How many instructions each call of a check's rows takes, in the original exe and in a built one: where a ported part
stands before anybody makes it faster, and what a change of it bought.

    python count_calls_026g.py <check, as in check_<check>_026g.py> <original survarium.exe> --patched <built exe>
                               [--cases <n>] [--seed <n>]

Requires Python `unicorn`. The rows are the check's own (calls_026g.py), the same for both exes; each is run as
native_run_026g.c runs it, in an emulator that counts. A call's count is all between its first instruction and its
return: what it calls too, the game's and the check's stand-ins alike, and in a built exe the way into our code and back.
Said for each function that the rows call: how often, and the least, the middle and the most of a call in each exe. The
counts are the same on every machine and at every run; they are no times (a missed cache line costs more than a hundred
of them)."""
import argparse
import importlib
import statistics
import struct
from pathlib import Path

from unicorn import UC_ARCH_X86, UC_HOOK_CODE, UC_MODE_32, UC_PROT_ALL, Uc, UcError
from unicorn.x86_const import (UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_ESI,
                               UC_X86_REG_ESP, UC_X86_REG_FPCW, UC_X86_REG_MXCSR)

import calls_026g as calls
import native_run_026g as native
import patch_026g as patch

STACK, STACK_SIZE, BACK = 0x58000000, 0x100000, 0x5F000000


class Counted:
    """An exe with a check's memory, and the instructions of each call made in it."""

    def __init__(self, exe, job):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in patch.Headers(exe).sections(exe):
            emu.mem_map(patch.IMAGE_BASE + rva, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(patch.IMAGE_BASE + rva, bytes(exe[raw:raw + (min(vsize, rsize) if vsize else rsize)]))
        emu.mem_map(job.data, (len(job.memory) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
        emu.mem_write(job.data, job.memory)
        emu.mem_map(STACK, STACK_SIZE, UC_PROT_ALL)
        emu.mem_map(BACK, 0x1000, UC_PROT_ALL)
        self.job, self.counts, self.before, self.open, self.count = job, {}, 0, None, 0
        emu.hook_add(UC_HOOK_CODE, self.step)

    def word(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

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

    def run(self, program):
        """The row's calls, counted; False for a row that this exe does not come back from."""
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
        self.open, self.before = None, 0
        try:
            emu.emu_start(self.job.entry, BACK, count=200_000_000)
        except UcError:
            return False
        return emu.reg_read(UC_X86_REG_EIP) == BACK


def names(module):
    """What the check calls its functions: {address: name}, by the module's own constants."""
    return {value: name.lower() for name, value in vars(module).items() if name.isupper() and isinstance(value, int)}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("check")
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path, required=True)
    parser.add_argument("--cases", type=int, default=40)
    parser.add_argument("--seed", type=int, default=1)
    args = parser.parse_args()
    module = importlib.import_module(f"check_{args.check}_026g")
    check = module.CHECK
    exes = check.exes(args.original.read_bytes(), args.patched.read_bytes())
    programs, job = check.make(args.seed, "counted")
    programs = programs[:args.cases]
    counted = [Counted(exe, check.given(exe, programs, job)) for exe in exes]
    never = [sum(not one.run(program) for program in programs) for one in counted]
    called, total = names(module), [0, 0]
    print(f"{len(programs)} rows of check_{args.check}_026g.py, seed {args.seed}; instructions of a call, the original's and "
          f"the built exe's: least, middle, most")
    print(f"{'function':28} {'calls':>6}   {'original':>24}   {'built':>24}   built/original (middle)")
    rows = []
    for fn in sorted(set(counted[0].counts) | set(counted[1].counts)):
        both = [one.counts.get(fn, []) for one in counted]
        for n, counts in enumerate(both):
            total[n] += sum(counts)
        said = [f"{min(c):7} {int(statistics.median(c)):8} {max(c):7}" if c else f"{'-':>24}" for c in both]
        ratio = statistics.median(both[1]) / statistics.median(both[0]) if all(both) and statistics.median(both[0]) else 0
        rows.append((sum(both[1]), f"{called.get(fn, ''):18} {fn:#9x} {len(both[1]) or len(both[0]):6}   {said[0]}   {said[1]}   "
                                   f"{ratio:6.2f}"))
    print("\n".join(row for _, row in sorted(rows, reverse=True)))
    print(f"all calls: {total[0]} in the original, {total[1]} in the built exe ({total[1] / max(total[0], 1):.2f} times)"
          + "".join(f"; {count} rows the {which} never comes back from" for count, which in zip(never, ("original", "built exe"))
                    if count))


if __name__ == "__main__":
    main()
