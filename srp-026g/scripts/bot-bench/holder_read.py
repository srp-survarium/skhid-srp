"""Catch the Artifact with a holder who stays: what the match log's holds of the artefact come to.

`bots/holds.rs` counts every hold and what came to pass round its holder, from the worlds, the deaths and the bots' grenades. The bench
prints it in `lone sums` (`holds`), the live server at a match's end (`the artefact's holds: {json}`), so both are read here alike:

  lone_read.py                      the limits of a bench run with the stand-in who holds (baseline.md, "A holder who stays")
  python3 holder_read.py LOG ...    the same counters of live matches, from the server's log

A counter is a sum over another, match by match, so that its spread is known too.
"""

from __future__ import annotations

import json
import math
import pathlib
import re
import statistics
import sys
from dataclasses import dataclass
from typing import Any, Callable, Iterable

HOLDS_LINE = re.compile(r"the artefact's holds: (\{.*\})")
# A hold so long is a long one, s.
LONG_S = 30
# Offered to nobody for less than this it is a bot between two asks, or one the artefact's last seconds are too short for, s.
UNOFFERED_S = 10


@dataclass(frozen=True)
class Room:
    """One match's holds, and the place of the one who stays with the artefact."""

    holder: int
    holds: list[dict[str, Any]]
    lying: list[dict[str, Any]]
    round: list[dict[str, Any]]
    # How long the match was if he won it by the hold, s; None: he did not.
    won_at_s: float | None

    @staticmethod
    def of_bench(lone: dict[str, Any]) -> Room | None:
        """Of a cell's lone sums; None in a cell without such a holder."""
        holder, holds = lone.get("holder"), lone.get("holds")
        if holder is None or not holds:
            return None
        held = (lone.get("catch") or {}).get("held_by_place_s") or []
        won = lone.get("ended_by") == "goal" and holder < len(held) and held[holder] == max(held)
        return Room(holder, holds["holds"], holds["lying"], holds["round"], lone["played_s"] if won else None)

    @staticmethod
    def of_live(holds: dict[str, Any]) -> list[Room]:
        """Of a live match: one for each person in it. Who won is not in the line."""
        return [Room(person, holds["holds"], holds["lying"], holds["round"], None) for person in holds["people"]]

    def his(self) -> list[dict[str, Any]]:
        return [hold for hold in self.holds if hold["by"] == self.holder]

    def bots(self) -> list[dict[str, Any]]:
        return [hold for hold in self.holds if hold["by"] != self.holder]

    def round_him(self, field: str) -> float:
        return sum(row[field] for row in self.round if row["by"] == self.holder)

    def after_him(self) -> list[float]:
        """How long it lay each time he had let go of it; not what the match's end cut off."""
        return [spell["s"] for spell in self.lying if spell["left_by"] == self.holder and not (spell is self.lying[-1] and spell["taken_by"] is None)]


@dataclass(frozen=True)
class Ratio:
    """A sum over another, a row a match."""

    rows: tuple[tuple[float, float], ...]

    @property
    def over(self) -> float:
        return sum(den for _, den in self.rows)

    @property
    def value(self) -> float | None:
        """None: nothing over nothing. Something over nothing is without end: a holder who never died."""
        num, den = sum(num for num, _ in self.rows), self.over
        return num / den if den else (math.inf if num else None)

    @property
    def spread(self) -> float:
        """The standard error of the value, from match to match."""
        n, value = len(self.rows), self.value
        if n < 2 or value is None or math.isinf(value):
            return math.inf
        return math.sqrt(n / (n - 1) * sum((num - value * den) ** 2 for num, den in self.rows)) / self.over


def seconds(holds: Iterable[dict[str, Any]]) -> float:
    return sum(hold["s"] for hold in holds)


def deaths(holds: Iterable[dict[str, Any]]) -> int:
    return sum(hold["end"] == "death" for hold in holds)


def total(holds: Iterable[dict[str, Any]], field: str) -> float:
    return sum(hold[field] for hold in holds)


def unoffered_s(lying: Iterable[dict[str, Any]]) -> float:
    """How long it lay with a bot near and nobody sent, of the times that is told of."""
    return long_ones(spell["unoffered_s"] for spell in lying)


def long_ones(times: Iterable[float]) -> float:
    return sum(seconds for seconds in times if seconds >= UNOFFERED_S)


@dataclass(frozen=True)
class Counter:
    """A counter: its row of a match, what its divisor counts, and what it was in the four live matches of 23 December 2026 against the
    person the stand-in is made after, and between people in full rooms (`-`: not known)."""

    row: Callable[[Room], tuple[float, float]]
    over: str
    live: str
    people: str

    def of(self, rooms: Iterable[Room]) -> Ratio:
        return Ratio(tuple(self.row(room) for room in rooms))


COUNTERS: dict[str, Counter] = {
    "he dies once in, s": Counter(lambda r: (seconds(r.his()), deaths(r.his())), "deaths", "51", "20"),
    "his hold, mean, s": Counter(lambda r: (seconds(r.his()), len(r.his())), "holds", "40", "18"),
    "of it in holds of 30 s and more": Counter(
        lambda r: (seconds(h for h in r.his() if h["s"] >= LONG_S), seconds(r.his())), "s held", "91 %", "47 %"),
    "his share of the holding": Counter(lambda r: (seconds(r.his()), seconds(r.holds)), "s held by all", "74 %", "30 to 46 %"),
    "others' deaths at his door for each of his": Counter(
        lambda r: (r.round_him("door_deaths"), r.round_him("his_deaths")), "deaths of his", "2.6", "0.8"),
    "who came to him, ended by him": Counter(lambda r: (total(r.his(), "came_ended"), total(r.his(), "came")), "lives", "60 %", "-"),
    "his kills he hit first": Counter(lambda r: (total(r.his(), "hit_first"), total(r.his(), "kills")), "kills", "86 %", "-"),
    "grenades at his place, a minute": Counter(lambda r: (total(r.his(), "grenades"), seconds(r.his()) / 60), "min held", "0.25", "-"),
    "in the ring round him, on his floor": Counter(lambda r: (r.round_him("ring_on_floor"), r.round_him("ring")), "seen", "30 %", "43 %"),
    "lies and is offered to nobody, s a match": Counter(lambda r: (unoffered_s(r.lying), 1), "matches", "39", "-"),
    "a bot holder dies once in, s": Counter(lambda r: (seconds(r.bots()), deaths(r.bots())), "deaths", "13", "20"),
    "the others' deaths a minute each": Counter(
        lambda r: (total(r.round, "others_deaths"), total(r.round, "others_s") / 60), "min lived", "2.0", "2.1"),
}


def lying_after_him(rooms: Iterable[Room]) -> list[float]:
    """How long it lay after his holds: 15.6 s at the median in the live matches, 10 s between people."""
    return [spell for room in rooms for spell in room.after_him()]


def live_rooms(text: str) -> list[Room]:
    return [room for line in HOLDS_LINE.finditer(text) for room in Room.of_live(json.loads(line[1]))]


def table(columns: dict[str, list[Room]]) -> list[str]:
    """Every counter, a column for each list of rooms, beside the live matches and the people's."""
    names = list(columns)
    lines = [f"  {'':44} {' '.join(f'{name:>9}' for name in names)} {'23 Dec':>9} {'people':>11}"]

    def show(value: float | None, live: str) -> str:
        if value is None:
            return "-"
        return f"{100 * value:.0f} %" if "%" in live else f"{value:.2f}" if value < 10 else f"{value:.0f}"

    for name, counter in COUNTERS.items():
        shown = " ".join(f"{show(counter.of(rooms).value, counter.live):>9}" for rooms in columns.values())
        lines.append(f"  {name:44} {shown} {counter.live:>9} {counter.people:>11}")
    medians = [statistics.median(spells) if (spells := lying_after_him(rooms)) else None for rooms in columns.values()]
    lines.append(f"  {'it lies after his hold, median, s':44} {' '.join(f'{show(m, chr(48)):>9}' for m in medians)} {'15.6':>9} {'10':>11}")
    return lines


def main(paths: list[str]) -> None:
    if not paths:
        raise SystemExit(__doc__)
    rooms = [room for path in paths for room in live_rooms(pathlib.Path(path).read_text(encoding="utf-8", errors="replace"))]
    print(f"{len(rooms)} people in matches of Catch the Artifact")
    print("\n".join(table({"these": rooms})))


if __name__ == "__main__":
    main(sys.argv[1:])
