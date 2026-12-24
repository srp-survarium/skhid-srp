"""A match of Artifact Hunt as a cell of the bench leaves it: its story, and who was where (hunt_read.py reads its numbers).

The story is the log's line `hunt story: {json}` (`tests/bench/report_hunt.rs`): how the match ended and what became of its rounds, its
artefacts and its waves. Who was where comes from the cell's events folder (EVENTS=1), a world a second.
"""

from __future__ import annotations

import bisect
import enum
import functools
import json
import math
import pathlib
import re
from dataclasses import dataclass
from typing import Any, Iterable, Iterator, NamedTuple

CELL = re.compile(r"^([AB])-(hunt-m\d+-s\d+)\.log$")
STORY = re.compile(r"hunt story: (\{.*\})")

# Metres; the second is the height.
Point = tuple[float, float, float]

# A moment is read from the world nearest to it, if one is this near, ms.
WORLD_NEAR_MS = 1_500


# A carrier stays where he was within so many metres of one place for so long (`know/marked.rs`, STAY_M and STAY_MS).
STAY_M = 5
STAY_MS = 10_000


class Kind(enum.Enum):
    """What a match is for."""

    WHOLE = "bots alone, the whole mode"
    HEAD_TO_HEAD = "one side has the change"
    CARRIER = "a model player who carries it home"
    HOLDER = "a model player who keeps it"
    LATE = "bots alone, begun near the end"


class Body(NamedTuple):
    """A player as a world has him."""

    team: int
    alive: bool
    at: Point
    # The play he is on, by its name; None: none.
    play: str | None
    # He means to walk somewhere, and is not there.
    walks: bool


class World(NamedTuple):
    t: int
    bodies: dict[int, Body]

    def living(self, team: int | None = None) -> dict[int, Body]:
        return {place: body for place, body in self.bodies.items() if body.alive and team in (None, body.team)}


def across(a: Point, b: Point) -> float:
    """How far apart over the ground, metres."""
    return math.hypot(a[0] - b[0], a[2] - b[2])


def ground_angle(at: Point, to: Point, other: Point) -> float | None:
    """Between the ways from `at` to `to` and to `other` over the ground, degrees; None within half a metre of either."""
    ways = [(p[0] - at[0], p[2] - at[2]) for p in (to, other)]
    lengths = [math.hypot(*way) for way in ways]
    if min(lengths) < 0.5:
        return None
    cos = sum(a * b for a, b in zip(*ways)) / math.prod(lengths)
    return math.degrees(math.acos(max(-1.0, min(1.0, cos))))


@dataclass(frozen=True)
class Carry:
    """A time somebody had the artefact; `until` and `how` are None if he had it still at the match's end."""

    by: int
    team: int
    # Its place among the match's artefacts.
    artefact: int
    since: int
    lay: Point
    until: int | None
    how: str | None

    @property
    def seconds(self) -> float | None:
        return None if self.until is None else (self.until - self.since) / 1000

    @property
    def delivered(self) -> bool:
        return self.how == "delivered"


@dataclass(frozen=True)
class Match:
    """A cell's match: its story, and its events by their kind."""

    arm: str
    cell: str
    story: dict[str, Any]
    worlds: list[World]
    # When each player died: (ms, place).
    deaths: list[tuple[int, int]]
    # Every trap laid: by whom, and where; its height is not told.
    traps: list[tuple[int, Point]]
    # The shots the artefact's carrier had fired in the match, at each world he had it: (ms, place, shots).
    shots: list[tuple[int, int, int]]

    @staticmethod
    def read(log: pathlib.Path) -> Match | None:
        """The match of a cell's log; None if it says no story: the match did not end."""
        name = CELL.match(log.name)
        told = STORY.search(log.read_text(encoding="utf-8", errors="replace"))
        if name is None or told is None:
            return None
        arm, cell = name.groups()
        files = sorted((log.parent / f"events-{arm}-{cell}").glob("*.jsonl"))
        rows = [json.loads(line) for file in files for line in file.read_text(encoding="utf-8").splitlines()]
        return Match.of(arm, cell, json.loads(told[1]), rows)

    @staticmethod
    def of(arm: str, cell: str, story: dict[str, Any], rows: Iterable[dict[str, Any]]) -> Match:
        match = Match(arm, cell, story, [], [], [], [])
        for row in rows:
            match._take(row)
        return match

    def _take(self, row: dict[str, Any]) -> None:
        match row:
            case {"t": t, "w": bodies}:
                # Columns: tests/bench.rs, `BenchEvents::world`.
                self.worlds.append(World(t, {b[0]: Body(b[1], b[2], (b[3], b[11], b[4]), b[6], b[8]) for b in bodies}))
            case {"t": t, "kill": [_, killed]}:
                self.deaths.append((t, killed))
            case {"trap_placed": {"placer": placer, "at": [x, z]}}:
                self.traps.append((placer, (x, math.nan, z)))
            case {"t": t, "artefact": {"by": by, "shots": shots}}:
                self.shots.append((t, by, shots))

    @property
    def person(self) -> int | None:
        """The place of the model player, if one plays."""
        holder = self.story["holder"]
        return self.story["human"] if holder is None else holder

    @property
    def kind(self) -> Kind:
        if self.story["holder"] is not None:
            return Kind.HOLDER
        if self.story["human"] is not None:
            return Kind.CARRIER
        return Kind.LATE if self.story["story"]["rounds"][0]["from"] < 0 else Kind.WHOLE

    @property
    def minutes(self) -> float:
        return self.story["played_s"] / 60

    @property
    def artefacts(self) -> list[dict[str, Any]]:
        return self.story["story"]["appearances"]

    @property
    def seen_to_appear(self) -> list[dict[str, Any]]:
        """Not the one that lay already as a match begun late began."""
        return [artefact for artefact in self.artefacts if artefact["from"] >= 0]

    @functools.cached_property
    def carries(self) -> list[Carry]:
        teams = self.story["teams"]
        return [
            Carry(c["by"], teams[c["by"]], c["artefact"], c["from"], tuple(c["lay"]), end and end["at"], end and end["how"])
            for c in self.story["story"]["carries"]
            for end in [c["end"]]
        ]

    @property
    def bots_carries(self) -> list[Carry]:
        return [carry for carry in self.carries if carry.by != self.person]

    @property
    def persons_carries(self) -> list[Carry]:
        return [carry for carry in self.carries if carry.by == self.person]

    def base(self, team: int) -> Point:
        return tuple(self.story["bases"][team])

    @functools.cached_property
    def waits(self) -> list[tuple[int, int]]:
        """Every wait for an artefact that came: from the round's start, or from when the one before was gone."""
        begins = [r["from"] for r in self.story["story"]["rounds"]] + [a["gone"]["at"] for a in self.artefacts if a["gone"]]
        return [(max(b for b in begins if b <= a["from"]), a["from"]) for a in self.seen_to_appear]

    @functools.cached_property
    def _times(self) -> list[int]:
        return [world.t for world in self.worlds]

    def between(self, since: int, until: int) -> list[World]:
        """The worlds from `since` on and before `until`."""
        return self.worlds[bisect.bisect_left(self._times, since) : bisect.bisect_left(self._times, until)]

    def world_at(self, t: int) -> World | None:
        near = self.between(t - WORLD_NEAR_MS, t + WORLD_NEAR_MS + 1)
        return min(near, key=lambda world: abs(world.t - t), default=None)

    def bots(self, bodies: dict[int, Body]) -> dict[int, Body]:
        return {place: body for place, body in bodies.items() if place != self.person}

    def stays(self, carry: Carry, t: int) -> bool:
        """Whether the carrier stays where he is at `t`."""
        if t < carry.since + STAY_MS:
            return False
        seen = [world.bodies[carry.by].at for world in self.between(t - STAY_MS, t + 1) if carry.by in world.bodies]
        return all(across(at, seen[-1]) < STAY_M for at in seen)

    def carried(self, carry: Carry) -> Iterator[tuple[World, Body]]:
        """The worlds of a carry, with its carrier."""
        for world in self.between(carry.since, carry.until if carry.until is not None else self._times[-1] + 1):
            body = world.bodies.get(carry.by)
            if body is not None and body.alive:
                yield world, body
