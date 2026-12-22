#!/usr/bin/env python3
"""Decision digests of an A/B run folder, cell by cell: the proof that a refactor decided the same.

  digest-compare.py <run folder>

For each cell with both arms' logs (`A-<cell>.log`, `B-<cell>.log`, as run-ab.sh writes them) it compares the
bench's `decisions` lines and, when both arms printed them (FINGERPRINT=1, a build that has it), its `fingerprint` lines; for a cell that differs it
names the first tick whose fingerprint differs (`fingerprint-<arm>-<cell>/`, one line a tick). A cell whose log has
no decisions line (a run that failed, or ran 0 tests) counts as differing.
Prints one line a cell and a verdict; exits 0 only when every cell of both arms is identical.
"""

import pathlib
import re
import sys

DECISIONS = re.compile(r"^\s*(\S+ \d+(?:v\d+|ffa)): decisions ([0-9a-f]+) \((\d+) inputs, (\d+) notes\)", re.M)
FINGERPRINT = re.compile(r"^\s*(\S+ \d+(?:v\d+|ffa)): fingerprint ([0-9a-f]+) \((\d+) ticks\)", re.M)


def lines(log: pathlib.Path, pattern: re.Pattern) -> list[tuple]:
    return pattern.findall(log.read_text(encoding="utf-8", errors="replace"))


def first_tick(a_dir: pathlib.Path, b_dir: pathlib.Path) -> str | None:
    """The first tick (clock, ms) whose per-tick fingerprint differs, over the cell's files."""
    for a_file in sorted(a_dir.glob("*.tsv")):
        b_file = b_dir / a_file.name
        if not b_file.exists():
            return f"{a_file.name}: no B file"
        a_rows = a_file.read_text().splitlines()
        b_rows = b_file.read_text().splitlines()
        for n, (ra, rb) in enumerate(zip(a_rows, b_rows)):
            if ra.split("\t")[:2] != rb.split("\t")[:2]:
                return f"{a_file.name}: tick {n} at clock {ra.split(chr(9))[0]} ms"
        if len(a_rows) != len(b_rows):
            return f"{a_file.name}: {len(a_rows)} ticks against {len(b_rows)}"
    return None


def compare(folder: pathlib.Path) -> tuple[int, int, list[str]]:
    """(cells, identical cells, report lines)."""
    report = []
    cells = sorted(p.name[2:-4] for p in folder.glob("A-*.log") if (folder / f"B-{p.name[2:]}").exists())
    same = 0
    for cell in cells:
        a, b = folder / f"A-{cell}.log", folder / f"B-{cell}.log"
        da, db = lines(a, DECISIONS), lines(b, DECISIONS)
        fa, fb = lines(a, FINGERPRINT), lines(b, FINGERPRINT)
        if not da or not db:
            report.append(f"DIFFERS {cell}: no decisions line in {'A' if not da else 'B'}")
            continue
        # An arm built before the fingerprint (or run without it) prints none: then only the decisions are compared.
        both = bool(fa) and bool(fb)
        if da == db and (fa == fb or not both):
            same += 1
            fp = f" fingerprint {' '.join(f[1] for f in fa)}" if both else (" (fingerprint in one arm only)" if fa or fb else "")
            report.append(f"same    {cell}: {' '.join(d[1] for d in da)}{fp}")
            continue
        where = first_tick(folder / f"fingerprint-A-{cell}", folder / f"fingerprint-B-{cell}")
        what = "decisions" if da != db else "fingerprint only"
        report.append(f"DIFFERS {cell}: {what}; A {da} B {db}" + (f"; first {where}" if where else ""))
    return len(cells), same, report


def main(argv: list[str]) -> int:
    if len(argv) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    folder = pathlib.Path(argv[0])
    cells, same, report = compare(folder)
    print("\n".join(report))
    ok = cells > 0 and same == cells
    print(f"digest verdict: {'IDENTICAL' if ok else 'DIFFERENT'} ({same} of {cells} cells identical)")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
