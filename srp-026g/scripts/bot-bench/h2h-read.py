#!/usr/bin/env python3
"""Score a Research head-to-head run of run-ab.sh: the tested side's wins and margin, paired by map and seed.

A head-to-head plays the change against the old way in the same match (SRP_BENCH_ONE_SIDE=on, team 1 by its own
SRP_BENCH_SIDE1_TUNING), and the two arms swap the sides, so a map's sides cancel in each pair: --tested A=0,B=1 says
which team has the change in each arm. Every Research cell's log ends with its score line,

    owner-test research: scores [a, b], the goal reached at N s    (or: the goal not reached)

the whole points of team 0 and team 1 when the match ended (at the goal, 100, or at its time limit). A match is the
tested side's win when its points are more, half a win at a tie; its margin is its points minus the other's.

With --team T instead, a plain A/B whose change is for one team alone (the stand-in human's team, SRP_BENCH_HUMAN: only
its bots have a human to play with): team T's wins and margin in each arm, and its margin's paired difference, A minus B.

Usage: h2h-read.py RUN_DIR (--tested A=0,B=1 | --team T) [--mode research]
"""

from __future__ import annotations

import argparse
import math
import pathlib
import re
import statistics
import sys
from dataclasses import dataclass

SCORES = re.compile(r"owner-test research: scores \[(\d+), (\d+)\], the goal (?:reached at (\d+) s|not reached)")
CELL = re.compile(r"^([AB])-(\w+)-m(\d+)-s(\d+)\.log$")


@dataclass(frozen=True)
class Match:
    """One match's end, from the tested side's view."""

    tested: int
    other: int
    goal_s: int | None

    @property
    def margin(self) -> int:
        return self.tested - self.other

    @property
    def win(self) -> float:
        return 1.0 if self.margin > 0 else 0.5 if self.margin == 0 else 0.0


def parse_tested(text: str) -> dict[str, int]:
    """`A=0,B=1`: the team with the change in each arm; both arms, teams 0 or 1, and not the same team twice."""
    sides: dict[str, int] = {}
    for part in text.split(","):
        arm, _, team = part.strip().partition("=")
        if arm not in ("A", "B") or team not in ("0", "1") or arm in sides:
            raise ValueError(f"--tested: `{text}` is not A=<0|1>,B=<0|1>")
        sides[arm] = int(team)
    if set(sides) != {"A", "B"}:
        raise ValueError(f"--tested: `{text}` names both arms, A and B")
    if sides["A"] == sides["B"]:
        raise ValueError(f"--tested: `{text}` puts the change on the same team in both arms: the map's sides would not cancel")
    return sides


def read_match(path: pathlib.Path, team: int) -> Match | None:
    """The match's end from its log, for the tested `team`; none when the log has no score line (a failed match)."""
    found = None
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        m = SCORES.search(line)
        if m:
            found = m
    if not found:
        return None
    scores = (int(found.group(1)), int(found.group(2)))
    goal = int(found.group(3)) if found.group(3) else None
    return Match(tested=scores[team], other=scores[1 - team], goal_s=goal)


def read_run(folder: pathlib.Path, tested: dict[str, int], mode: str) -> tuple[dict[tuple[int, int], dict[str, Match]], list[str]]:
    """Every cell of `mode`, by (map, seed), each arm's match; and the logs with no score line."""
    cells: dict[tuple[int, int], dict[str, Match]] = {}
    missing: list[str] = []
    for path in sorted(folder.iterdir()):
        m = CELL.match(path.name)
        if not m or m.group(2) != mode:
            continue
        arm, cell = m.group(1), (int(m.group(3)), int(m.group(4)))
        match = read_match(path, tested[arm])
        if match is None:
            missing.append(path.name)
            continue
        cells.setdefault(cell, {})[arm] = match
    return cells, missing


def report(cells: dict[tuple[int, int], dict[str, Match]], tested: dict[str, int], missing: list[str], mode: str) -> list[str]:
    pairs = {cell: arms for cell, arms in cells.items() if set(arms) == {"A", "B"}}
    unpaired = len(cells) - len(pairs)
    lines = [
        f"h2h {mode}: the tested side is team {tested['A']} in arm A, team {tested['B']} in arm B; "
        f"{len(pairs)} pairs ({2 * len(pairs)} matches), {unpaired} unpaired, {len(missing)} logs with no score line"
    ]
    if not pairs:
        return lines + ["verdict: NO-DATA"]
    matches = [match for arms in pairs.values() for match in arms.values()]
    wins = sum(match.win for match in matches)
    ties = sum(1 for match in matches if match.margin == 0)
    by_arm = {arm: sum(arms[arm].win for arms in pairs.values()) for arm in ("A", "B")}
    lines.append(
        f"  wins: {wins:g} of {len(matches)} ({100 * wins / len(matches):.1f} %), ties {ties} (half a win each); "
        f"arm A {by_arm['A']:g}/{len(pairs)}, arm B {by_arm['B']:g}/{len(pairs)}"
    )
    means = [(arms["A"].margin + arms["B"].margin) / 2 for arms in pairs.values()]
    mean = statistics.fmean(means)
    sd = statistics.stdev(means) if len(means) > 1 else 0.0
    z = mean / (sd / math.sqrt(len(means))) if sd > 0 else (math.inf if mean > 0 else -math.inf if mean < 0 else 0.0)
    lines.append(f"  margin (its points minus the other's, at the end): mean {mean:+.2f} a match, sd of the pair means {sd:.2f}, z {z:+.2f}")
    goals = [match for match in matches if match.goal_s is not None]
    first = sum(1 for match in goals if match.margin > 0)
    goal_line = f"  the goal: reached in {len(goals)} of {len(matches)} matches, the tested side first in {first}"
    if goals:
        goal_line += f", median at {statistics.median(match.goal_s for match in goals):.0f} s"
    lines.append(goal_line)
    by_map: dict[int, list[tuple[float, int]]] = {}
    for (level, _), arms in sorted(pairs.items()):
        for match in arms.values():
            by_map.setdefault(level, []).append((match.win, match.margin))
    lines.append(
        "  by map (wins/matches, mean margin): "
        + " | ".join(
            f"m{level} {sum(w for w, _ in rows):g}/{len(rows)} {statistics.fmean(m for _, m in rows):+.1f}"
            for level, rows in by_map.items()
        )
    )
    verdict = "TESTED-BETTER" if z >= 2 else "TESTED-WORSE" if z <= -2 else "LEVEL"
    lines.append(f"verdict: {verdict} (|z| >= 2 on the paired margin)")
    return lines


def report_team(cells: dict[tuple[int, int], dict[str, Match]], team: int, missing: list[str], mode: str) -> list[str]:
    """A plain A/B read for team `team` alone: its wins and margin by arm, and the paired difference of its margin."""
    pairs = {cell: arms for cell, arms in cells.items() if set(arms) == {"A", "B"}}
    unpaired = len(cells) - len(pairs)
    lines = [
        f"ab {mode}: team {team} in both arms; {len(pairs)} pairs ({2 * len(pairs)} matches), {unpaired} unpaired, "
        f"{len(missing)} logs with no score line"
    ]
    if not pairs:
        return lines + ["verdict: NO-DATA"]
    for arm in ("A", "B"):
        matches = [arms[arm] for arms in pairs.values()]
        wins = sum(match.win for match in matches)
        margin = statistics.fmean(match.margin for match in matches)
        lines.append(f"  arm {arm}: wins {wins:g} of {len(matches)} ({100 * wins / len(matches):.1f} %), mean margin {margin:+.2f}")
    diffs = [arms["A"].margin - arms["B"].margin for arms in pairs.values()]
    mean = statistics.fmean(diffs)
    sd = statistics.stdev(diffs) if len(diffs) > 1 else 0.0
    z = mean / (sd / math.sqrt(len(diffs))) if sd > 0 else (math.inf if mean > 0 else -math.inf if mean < 0 else 0.0)
    lines.append(f"  margin A minus B, paired by map and seed: mean {mean:+.2f} a match, sd {sd:.2f}, z {z:+.2f}")
    verdict = "A-BETTER" if z >= 2 else "B-BETTER" if z <= -2 else "LEVEL"
    lines.append(f"verdict: {verdict} (|z| >= 2 on the paired difference)")
    return lines


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("run_dir", type=pathlib.Path)
    which = parser.add_mutually_exclusive_group(required=True)
    which.add_argument("--tested", help="the team with the change in each arm, e.g. A=0,B=1")
    which.add_argument("--team", type=int, choices=(0, 1), help="a plain A/B read for this team alone")
    parser.add_argument("--mode", default="research", help="the cells' mode (default: research)")
    args = parser.parse_args(argv)
    if args.team is not None:
        cells, missing = read_run(args.run_dir, {"A": args.team, "B": args.team}, args.mode)
        print("\n".join(report_team(cells, args.team, missing, args.mode)))
        return 0
    try:
        tested = parse_tested(args.tested)
    except ValueError as error:
        parser.error(str(error))
    cells, missing = read_run(args.run_dir, tested, args.mode)
    print("\n".join(report(cells, tested, missing, args.mode)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
