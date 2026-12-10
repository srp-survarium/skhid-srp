#!/usr/bin/env python3
"""Passed and failed test counts of a libtest log, summed over its `test result:` lines.

  test_counts.py <log> [--min N]   prints "<passed> <failed>"; with --min exits 1 when passed < N
                                    or anything failed, or no `test result:` line is found

A filter that matches no test name runs 0 tests and libtest exits 0 ("0 passed; ... 1234 filtered out"):
the gates read this count instead of the exit code alone.
"""

import re
import sys

RESULT = re.compile(r"test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed")


def counts(text: str) -> tuple[int, int, int]:
    """(passed, failed, number of result lines)."""
    passed = failed = lines = 0
    for m in RESULT.finditer(text):
        passed += int(m.group(1))
        failed += int(m.group(2))
        lines += 1
    return passed, failed, lines


def main(argv: list[str]) -> int:
    if not argv:
        print(__doc__, file=sys.stderr)
        return 2
    with open(argv[0], encoding="utf-8", errors="replace") as f:
        passed, failed, lines = counts(f.read())
    print(passed, failed)
    if "--min" in argv:
        need = int(argv[argv.index("--min") + 1])
        if lines == 0 or failed or passed < need:
            print(f"test_counts: {passed} passed, {failed} failed, {lines} result lines (need >= {need} passed)", file=sys.stderr)
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
