#!/usr/bin/env python3
"""How bots open fire at men that leaves hide, by the share hidden, beside what people do in live matches.

  open_fire_read.py <run folder> [--crew 0|1]

Each log of a run whose map has a file of leaves says `opened fire by hidden share: {json}` (the bench's `opened_fire.rs`): once a
second, each man in a bot's view with a clear line to him and no shot of the bot's in the last second is a case, and it is fired at
or not within the next second. Far men are fired at less anyway, so each band of the hidden share is read AT LIKE DISTANCE: the
shots there were against those there would be if men in the open, as far away, stood in their place. 1.00 is as in the open.

`just opened` are the cases whose line has just opened to a man silent for 5 s: the bot has to find him by eye. The rest know more
than they see. The arms are the logs' first letters; `--crew` reads one crew's bots alone (a run whose arms are the crews).
The error is one sigma over whole matches drawn anew.
"""

from __future__ import annotations

import argparse
import collections
import json
import pathlib
import random
import re
import sys

ROWS = re.compile(r"opened fire by hidden share: (\{.*\})")
# People of 480 live matches of December 2026 at bots, hidden by the same measure: from 10, 25, 50, 70 and 85 % on.
PEOPLE = {
    "just opened": {10: 0.82, 25: 0.63, 50: 0.41, 70: 0.23, 85: 0.11},
    "all": {10: 0.93, 25: 0.72, 50: 0.47, 70: 0.30, 85: 0.12},
}
# A distance with fewer open cases than this says nothing about the hidden ones there.
MIN_OPEN = 15
DRAWS = 200

# (kind, band from %, distance step) -> [cases, fired at]
Counts = dict[tuple[str, int, int], list[int]]


def read_log(text: str, crew: int | None = None) -> Counts:
    counts: Counts = collections.defaultdict(lambda: [0, 0])
    for found in ROWS.findall(text):
        told = json.loads(found)
        for of_crew, fresh, band, steps, cases, opened in told["rows"]:
            if crew is not None and of_crew != crew:
                continue
            for kind in ("all", "just opened") if fresh else ("all",):
                cell = counts[kind, told["bands"][band], steps]
                cell[0] += cases
                cell[1] += opened
    return counts


def at_like_distance(matches: list[Counts], kind: str) -> dict[int, tuple[float, int, int]]:
    """By band, the shots against those at open men as far away; the cases and the shots."""
    whole: Counts = collections.defaultdict(lambda: [0, 0])
    for match in matches:
        for key, (cases, opened) in match.items():
            whole[key][0] += cases
            whole[key][1] += opened
    sums: dict[int, list[float]] = {}
    for (of_kind, band, steps), (cases, opened) in whole.items():
        open_cases, open_opened = whole.get((kind, 0, steps), (0, 0))
        if of_kind != kind or band == 0 or open_cases < MIN_OPEN:
            continue
        row = sums.setdefault(band, [0.0, 0, 0])
        row[0] += cases * open_opened / open_cases
        row[1] += cases
        row[2] += opened
    return {band: (opened / like, cases, opened) for band, (like, cases, opened) in sums.items() if like > 0}


def spread(matches: list[Counts], kind: str) -> dict[int, float]:
    rng = random.Random(7)
    draws: dict[int, list[float]] = collections.defaultdict(list)
    for _ in range(DRAWS):
        for band, (ratio, _, _) in at_like_distance(rng.choices(matches, k=len(matches)), kind).items():
            draws[band].append(ratio)
    out = {}
    for band, ratios in draws.items():
        mean = sum(ratios) / len(ratios)
        out[band] = (sum((r - mean) ** 2 for r in ratios) / len(ratios)) ** 0.5
    return out


def report(arms: dict[str, list[Counts]]) -> str:
    lines = []
    for kind, people in PEOPLE.items():
        lines.append(f"{kind}: fired at within a second, at like distance (1.00 as in the open)")
        lines.append("  people   " + "   ".join(f"{band} %+ {ratio:.2f}" for band, ratio in people.items()))
        for arm, matches in sorted(arms.items()):
            errors = spread(matches, kind)
            read = at_like_distance(matches, kind)
            cells = [
                f"{band} %+ {ratio:.2f} ± {errors.get(band, 0.0):.2f} ({opened} of {cases})"
                for band, (ratio, cases, opened) in sorted(read.items())
            ]
            lines.append(f"  arm {arm}    " + ("   ".join(cells) or "nothing to read") + f"   [{len(matches)} matches]")
    return "\n".join(lines)


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("folder", type=pathlib.Path)
    parser.add_argument("--crew", type=int, choices=(0, 1))
    args = parser.parse_args(argv)
    arms: dict[str, list[Counts]] = {}
    for log in sorted(args.folder.glob("?-*.log")):
        if counts := read_log(log.read_text(encoding="utf-8", errors="replace"), args.crew):
            arms.setdefault(log.name[0], []).append(counts)
    if not arms:
        print("no log says how bots fired at hidden men: no file of leaves, or a build before the count", file=sys.stderr)
        return 1
    print(report(arms))
    return 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv[1:]))
