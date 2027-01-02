#!/usr/bin/env python3
"""How long a check's rows take on this machine's CPU, in the original exe and in a built one: what the instruction
counts of count_calls_026g.py cannot say (a missed cache line, a mispredicted branch, a word of the floating-point
machine loaded back).

    python time_calls_026g.py <check, as in check_<check>_026g.py> <original survarium.exe> --patched <built exe>
                              [--cases <n>] [--seed <n>] [--passes <n>]

The rows are the check's own (calls_026g.py), the same for both exes; native_run_026g.c runs them all `passes` times in
each exe and gives the cycles of the fastest pass, so a busy machine's worst moments fall out. Said: the cycles of a row
on average, in each exe, and how many times the original's the built exe's are. A row is all its calls together, with
the check's own stand-ins and copies among them, which are the same in both: the difference is the ported code's, the
ratio is not. Only on a quiet machine, and never as a result from a busy one."""
import argparse
import importlib
from dataclasses import replace
from pathlib import Path

import native_run_026g as native


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("check")
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path, required=True)
    parser.add_argument("--cases", type=int, default=200)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--passes", type=int, default=9)
    args = parser.parse_args()
    check = importlib.import_module(f"check_{args.check}_026g").CHECK
    exes = check.exes(args.original.read_bytes(), args.patched.read_bytes())
    programs, job = check.make(args.seed, "timed")
    programs, job = programs[:args.cases], replace(job, frames=job.frames[:args.cases])
    runner = native.Runner()
    cycles = [runner.cycles(exe, check.given(exe, programs, job), args.passes) for exe in exes]
    print(f"{len(programs)} rows of check_{args.check}_026g.py, seed {args.seed}, the fastest of {args.passes} passes: "
          f"{cycles[0]:.0f} cycles a row in the original, {cycles[1]:.0f} in the built exe "
          f"({cycles[1] / cycles[0]:.2f} times; {cycles[1] - cycles[0]:+.0f})")


if __name__ == "__main__":
    main()
