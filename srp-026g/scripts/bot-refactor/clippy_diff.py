#!/usr/bin/env python3
"""Clippy's findings in a log, and the ones a change adds over its base's.

  clippy_diff.py <log> [--base <base log>] [--failed --crate <name>]
prints each finding as `<message> | <file>` (line numbers left out: a move shifts them), then a verdict line:
  NEW <n>        findings not in the base log (counted: two of a kind where the base had one is one new); a finding in
                 `<dir>/<stem>/<name>.rs` that the base had in `<dir>/<stem>.rs` (and the change no longer has there)
                 is the base's, moved with its module into its own file (`move_tests.py`),
  ERROR <n>      compiler errors (error[E...]) and errors with no source location (a cargo or toolchain failure,
                 a crate that did not build): never excused by the base,
and exits 1 when either is above 0 (without --base every finding is new). Exit 0 otherwise.
--failed --crate <name>: clippy exited non-zero, and only lint findings of <name> may explain it: the log must say
`could not compile `<name>``, and no other crate may have failed.

Why: the gate's dev shell may run another clippy than the one a tree was last kept clean with, so a tree can
carry findings of its own; a refactor must add none.
"""

import collections
import re
import sys

HEAD = re.compile(r"^(error|warning)(\[E\d+\])?: (.*)$")
WHERE = re.compile(r"^\s*--> (\S+?):\d+:\d+$")
FAILED_CRATE = re.compile(r"could not compile `([^`]+)`")
# Summary lines that are no finding of their own.
SUMMARY = re.compile(r"^(could not compile|aborting due to|build failed|\d+ (warnings?|errors?) emitted|`[^`]+` \(.*\) generated)")


def findings(text: str) -> tuple[collections.Counter, int, list[str]]:
    """(Counter of 'message | file', compiler errors, error headers with no location)."""
    found: collections.Counter = collections.Counter()
    errors = 0
    unlocated: list[str] = []
    pending = None  # (message, is error)

    def close() -> None:
        if pending is not None and pending[1]:
            unlocated.append(pending[0])

    for line in text.splitlines():
        m = HEAD.match(line)
        if m:
            close()
            message = m.group(3)
            if SUMMARY.match(message):
                pending = None
                continue
            if m.group(2):
                errors += 1
            pending = (message, m.group(1) == "error")
            continue
        w = WHERE.match(line)
        if w and pending is not None:
            found[f"{pending[0]} | {w.group(1)}"] += 1
            pending = None
    close()
    return found, errors, unlocated


def moved_from_parent(new: collections.Counter, left: collections.Counter) -> collections.Counter:
    """The new findings in `<dir>/<stem>/<name>.rs` that `left` (the base's findings the change no longer has) had in
    `<dir>/<stem>.rs`: a module moved out of its parent file into its own carries its findings along."""
    moved: collections.Counter = collections.Counter()
    for item, n in sorted(new.items()):
        message, _, file = item.rpartition(" | ")
        parent = file.rpartition("/")[0] + ".rs"
        if "/" not in file or not left[f"{message} | {parent}"]:
            continue
        k = min(n, left[f"{message} | {parent}"])
        moved[item] += k
        left[f"{message} | {parent}"] -= k
    return moved


def main(argv: list[str]) -> int:
    if not argv:
        print(__doc__, file=sys.stderr)
        return 2
    with open(argv[0], encoding="utf-8", errors="replace") as f:
        text = f.read()
    now, errors, unlocated = findings(text)
    base: collections.Counter = collections.Counter()
    if "--base" in argv:
        with open(argv[argv.index("--base") + 1], encoding="utf-8", errors="replace") as f:
            base, _, _ = findings(f.read())
    for message in unlocated:
        print(f"ERROR (no location) {message}")
    errors += len(unlocated)
    if "--failed" in argv:
        crate = argv[argv.index("--crate") + 1]
        failed = set(FAILED_CRATE.findall(text))
        if crate not in failed:
            print(f"ERROR the run failed, but not on `{crate}`'s lints: it may not have been checked")
            errors += 1
        if not now or "Caused by:" in text:
            print("ERROR the run failed with no lint finding to explain it (killed, or a tool error)")
            errors += 1
        for other in sorted(failed - {crate}):
            print(f"ERROR `{other}` did not build")
            errors += 1
    new = now - base
    moved = moved_from_parent(new, base - now)
    new = new - moved
    for item in sorted(now.elements()):
        print(("NEW  " if new[item] else "moved " if moved[item] else "base ") + item)
    print(f"NEW {sum(new.values())} ERROR {errors} (findings {sum(now.values())}, in the base {sum((now & base).values())}, moved with their module {sum(moved.values())})")
    return 1 if new or errors else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
