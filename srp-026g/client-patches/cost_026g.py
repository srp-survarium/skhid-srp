#!/usr/bin/env python3
"""What a call of a ported function costs, in instructions, in the original exe and in a built one:

    python cost_026g.py <original survarium.exe> --patched <built exe> <check> <function>[,<function>...] [--rows n] [--seed n]
    tools/port cost <check> <built exe> <function>[,<function>...]

Needs Python `unicorn`. `<check>` is a check of rows of calls (calls_026g.py), as `gun` for check_gun_026g.py, and a
function is the address the check calls it at. Each of the first rows of the check that call the function runs under
Unicorn up to its first call of it, and the instructions of that call are counted to its return, with all it calls: in the
original the game's own code, in the built exe the hook's entry, the Rust behind it and its exit.

A count does not hang on how busy the machine is, nor on its processor. It does not see what a cache or a branch
predictor makes of the code, so it says which of two ways does less, not how long either takes."""
import argparse
import importlib
import struct
import sys
from pathlib import Path

from unicorn import UC_ARCH_X86, UC_HOOK_CODE, UC_HOOK_MEM_UNMAPPED, UC_MODE_32, UC_PROT_ALL, Uc, UcError
from unicorn.x86_const import UC_X86_REG_EBP, UC_X86_REG_EIP, UC_X86_REG_ESP, UC_X86_REG_FPCW, UC_X86_REG_MXCSR

import calls_026g as calls
import native_run_026g as native
import patch_026g as patch

#: the machine's own: its stack, and where a row returns to
STACK, STACK_SIZE, BACK = 0x5F000000, 0x100000, 0x5F200000
#: the most instructions a row may take before its call, and a call
MOST = 50_000_000


class Machine:
    """An exe with a check's program in it."""

    def __init__(self, exe, job):
        self.job = job
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in patch.Headers(exe).sections(exe):
            emu.mem_map(patch.IMAGE_BASE + rva, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(patch.IMAGE_BASE + rva, bytes(exe[raw:raw + min(rsize, vsize or rsize)]))
        emu.mem_map(job.data, (len(job.memory) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
        emu.mem_map(STACK, STACK_SIZE, UC_PROT_ALL)
        emu.mem_map(BACK, 0x1000, UC_PROT_ALL)
        emu.hook_add(UC_HOOK_MEM_UNMAPPED, self.strays)
        self.count = 0

    def strays(self, emu, access, address, size, value, _):
        self.strayed = f"at {emu.reg_read(UC_X86_REG_EIP):X} the exe reaches for {address:X}, where nothing is"
        return False

    def run(self, begin, until, count=MOST):
        self.strayed = None
        try:
            self.emu.emu_start(begin, until, count=count)
        except UcError as error:
            sys.exit(self.strayed or f"at {self.emu.reg_read(UC_X86_REG_EIP):X}: {error}")

    def arrives(self, emu, *_):
        if emu.reg_read(UC_X86_REG_EBP) == self.wanted:
            self.arrived = True
            emu.emu_stop()

    def counts(self, *_):
        self.count += 1

    def call(self, frame, op, function):
        """The instructions of the call that the row's op `op` makes of `function`."""
        emu, job = self.emu, self.job
        emu.mem_write(job.data, job.memory)
        emu.mem_write(job.frame, frame)
        top = STACK + STACK_SIZE - 0x100
        emu.mem_write(top, struct.pack("<I", BACK))
        emu.reg_write(UC_X86_REG_ESP, top)
        emu.reg_write(UC_X86_REG_FPCW, native.FPCW)
        emu.reg_write(UC_X86_REG_MXCSR, native.MXCSR)
        # to the function, as that op calls it: another may have called it before. Unicorn does not watch code it has made
        # already, so what it made is forgotten whenever a hook comes or goes
        self.wanted, self.arrived = job.frame + op * calls.OP_SIZE, False
        hook = emu.hook_add(UC_HOOK_CODE, self.arrives, begin=function, end=function)
        emu.ctl_flush_tb()
        self.run(job.entry, BACK)
        emu.hook_del(hook)
        assert self.arrived and emu.reg_read(UC_X86_REG_EIP) == function, "the row does not come to its call"
        back, = struct.unpack("<I", emu.mem_read(emu.reg_read(UC_X86_REG_ESP), 4))
        emu.ctl_flush_tb()
        self.count = 0
        hook = emu.hook_add(UC_HOOK_CODE, self.counts)
        self.run(function, back)
        emu.hook_del(hook)
        emu.ctl_flush_tb()
        assert emu.reg_read(UC_X86_REG_EIP) == back, "the call does not come back"
        return self.count


def rows(programs, function, most):
    """(the frame of a row cut after its first call of the function, which op that is) of the first rows that call it."""
    out = []
    for program in programs:
        first = next((n for n, op in enumerate(program.ops) if struct.unpack_from("<2I", op) == (calls.CALL, function)), None)
        if first is not None:
            ops, program.ops = program.ops, program.ops[:first + 1]
            out.append((program.frame(), first))
            program.ops = ops
        if len(out) == most:
            break
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path, required=True)
    parser.add_argument("check")
    parser.add_argument("functions", help="addresses, hexadecimal, with commas between them")
    parser.add_argument("--rows", type=int, default=40)
    parser.add_argument("--seed", type=int, default=1)
    args = parser.parse_args()
    check = importlib.import_module(f"check_{args.check}_026g").CHECK
    original, built = check.exes(args.original.read_bytes(), args.patched.read_bytes())
    programs, job = check.make(args.seed, 0)
    machines = {name: Machine(exe, check.given(exe, programs, job)) for name, exe in (("original", original), ("built", built))}
    print("instructions a call: the mean over the rows, and the most")
    for function in (int(one, 16) for one in args.functions.split(",")):
        called = rows(programs, function, args.rows)
        if not called:
            print(f"{function:X}: no row of {args.check} calls it")
            continue
        cost = {name: [machine.call(frame, op, function) for frame, op in called] for name, machine in machines.items()}
        mean = {name: sum(counts) / len(counts) for name, counts in cost.items()}
        print(f"{function:X}: {len(called)} rows of {args.check}: original {mean['original']:.0f} (most {max(cost['original'])}), "
              f"built {mean['built']:.0f} (most {max(cost['built'])}), {mean['built'] / mean['original']:.2f} times", flush=True)


if __name__ == "__main__":
    sys.exit(main())
