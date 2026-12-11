#!/usr/bin/env python3
"""Run every code hook's instruction-set variant (a `variants` row of its
TOML, vostok::cpu, patch 293) against its baseline natively on this machine's
processor, on the same inputs at the same addresses, and require the same
results (the bytes written, the registers the game sees, how it left).

    python check_simd_variants_026g.py <original survarium.exe> [cases]

Links the default arena (patch_026g.arena()), builds the native half
(check_simd_variants_026g.rs) with rustc for i686 Linux and runs it on the
arena's bytes mapped at their own address. A variant this processor cannot
run fails the check (it proves nothing then). Each baseline needs a driver
there (its inputs and what is compared): a variant without one stops it.
"""
import os
import subprocess
import sys
import tempfile
from pathlib import Path

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import hooks_026g
import patch_026g as base

HERE = Path(__file__).resolve().parent
# The native half's driver for each baseline (check_simd_variants_026g.rs).
DRIVERS = {"frustum_test_inexact": "frustum", "constant_upload_set_memory": "set_memory",
           "constant_upload_update": "update"}
LEVELS = {"Sse41": 1, "Avx2": 2}


def main():
    cases = int(sys.argv[2]) if len(sys.argv) > 2 else 20000
    exe = hooks_026g.original_reader(Path(os.environ["SRP_026G_EXE"]).read_bytes())
    rows = [(h["entry"], level, symbol) for h in hooks_026g.hooks(exe=exe) for level, symbol in h.get("variants", ())]
    if not rows:
        print("no code hook has variants")
        return 0
    missing = sorted({entry for entry, _, _ in rows if entry not in DRIVERS})
    if missing:
        print(f"no driver for {', '.join(missing)} (check_simd_variants_026g.rs)")
        return 1
    linked = base.arena()
    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        image = work / "arena.bin"
        image.write_bytes(linked.image)
        driver = work / "driver"
        subprocess.run(["rustc", "--edition", "2024", "--target", "i686-unknown-linux-gnu", "-O",
                        "-C", "relocation-model=static", "-C", "linker=" + os.environ.get(
                            "CARGO_TARGET_I686_UNKNOWN_LINUX_GNU_LINKER", "cc"), "-o", str(driver),
                        str(HERE / "check_simd_variants_026g.rs")], check=True)
        args = [str(driver), str(image), hex(linked.va), str(cases)]
        for entry, level, symbol in rows:
            args += [DRIVERS[entry], str(LEVELS[level]), hex(linked.symbols[entry]), hex(linked.symbols[symbol])]
            print(f"{entry} -> {symbol} ({level})")
        return subprocess.run(args).returncode


if __name__ == "__main__":
    sys.exit(main())
