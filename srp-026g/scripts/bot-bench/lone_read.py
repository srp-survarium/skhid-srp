"""The lone cells of a bench run (Free for All, its twists, Catch the Battery, Arms Race) against their limits.

run-ab.sh names a lone cell `<version><places>[end]-m<map>-s<seed>` (`ffa10-m3-s7`, `catch8end-m6-s1`), and its log has one line
more than a team cell's: `lone sums: {json}`. ab-read.py reads a run folder of such cells with `read_run` and
prints each version's gates with `print_verdict`.

Two kinds of run, by the bench's SRP_BENCH_ARMS:
  rooms     every room is one arm's, as a live room is: arm A's rooms are OFF, arm B's ON. Every limit is read here but the mixed
            room's own two.
  by-place  both arms are in every room and change places between logs A and B of a seed: crew 0 is OFF, crew 1 is ON.

The limits are GATES. `baseline.md` ("Lone play") says why each is what it is; test_lone_read.py holds the two tables together.
A number that a log does not have is never a pass: its gate is NOT-MEASURED and the run INCOMPLETE.
"""

from __future__ import annotations

import enum
import json
import math
import pathlib
import re
import statistics
import sys
from collections import defaultdict
from dataclasses import dataclass
from typing import Any, Callable, Iterable

import holder_read
from holder_read import Room

TWISTS = ("racket", "cowboy", "roulette", "pistols")
VERSIONS = ("ffa", *TWISTS, "catch", "race")
CELL = re.compile(rf"^({'|'.join(VERSIONS)})(\d+)(end)?-m(\d+)-s(\d+)$")
LONE_SUMS = re.compile(r"lone sums: (\{.*\})")
SUMS = re.compile(r"(?<!lone )sums: (\{.*\})")
# `bench models:` names every model setting and its value; one that is unset has its default in brackets.
ZONES_HURT = re.compile(r"^bench models: .*\bZONE_DAMAGE=1\b", re.M)

# What a run's ON arm changes (run-ab.sh CHANGE), where a limit depends on it.
CHANGES = {
    "aa": "nothing: both arms are the same, on other seeds, and every limit that compares no arms is read over both",
    "pace": "the pace of the game is the change's aim: the room-against-room limits of pace are not read",
    "piling": "the solo loop's two rules against piling on one fight",
    "evade": "the carrier's play in Catch the Battery",
    "hold": "a bot that has the artefact holds a place too: how long such a one lives is read",
    "mark": "nothing but a word: arm B's stand-in who holds the artefact is no person to the plays (HOLDER_AS_BOT=B)",
}
# A share of fewer events than this, or with an even part of fewer, says nothing (it is TOO-FEW, not a pass).
MIN_EXPECTED = 10
DIAL_IN_BAND_S = 300
MB = 1_000_000
HUMANS = (
    "humans: rooms of 5-9 reach 30 kills in 10.0-12.6 min on Training Camp (4 of 5 that got there); elsewhere 1 room of 4 did; "
    "1.04 kills a player-minute"
)


class NotMeasured(Exception):
    """The logs do not have the number a gate reads; the text says which."""


class TooFew(Exception):
    """The number stands on too few events to be read; the text says how many."""


class Kind(enum.Enum):
    ROOMS = "rooms"
    BY_PLACE = "by-place"


ROOMS, BY_PLACE, BOTH_KINDS = (Kind.ROOMS,), (Kind.BY_PLACE,), (Kind.ROOMS, Kind.BY_PLACE)
# `arms` of `lone sums`.
ARMS = {"one": Kind.ROOMS, "by-place": Kind.BY_PLACE, "by-place-swapped": Kind.BY_PLACE}


class Unit(enum.Enum):
    SHARE = "share"
    RATIO = "ratio"
    COUNT = "count"
    SECONDS = "s"
    MS_A_SECOND = "ms/s"
    US = "us"
    MEGABYTES = "MB"
    SPREADS = "spreads"

    def show(self, value: float) -> str:
        if self is Unit.SHARE:
            return f"{100 * value:.1f} %".replace(".0 %", " %")
        if self is Unit.RATIO:
            return f"{value:.2f}" if value == round(value, 2) else f"{value:.3f}"
        if self is Unit.COUNT:
            return f"{value:g}"
        return f"{value:.1f} {self.value}".replace(".0 ", " ")


@dataclass(frozen=True)
class Limit:
    low: float | None
    high: float | None
    unit: Unit

    def met(self, value: float) -> bool:
        return (self.low is None or value >= self.low) and (self.high is None or value <= self.high)

    def __str__(self) -> str:
        if self.low is not None and self.high is not None:
            return f"{self.unit.show(self.low)} to {self.unit.show(self.high)}"
        if self.low is not None:
            return f"at least {self.unit.show(self.low)}"
        return "0" if self == NONE else f"at most {self.unit.show(self.high)}"


def at_most(high: float, unit: Unit) -> Limit:
    return Limit(None, high, unit)


def at_least(low: float, unit: Unit) -> Limit:
    return Limit(low, None, unit)


NONE = at_most(0, Unit.COUNT)


@dataclass(frozen=True)
class Cell:
    """What run-ab.sh played, from the log's name: the log itself does not tell a version's mode or an end cell."""

    version: str
    places: int
    end: bool
    level: int
    seed: int

    @staticmethod
    def parse(name: str) -> Cell | None:
        m = CELL.match(name)
        return Cell(m[1], int(m[2]), m[3] is not None, int(m[4]), int(m[5])) if m else None

    @property
    def room(self) -> str:
        """The cell without its seed: a map and a size."""
        return f"m{self.level} of {self.places}"


@dataclass(frozen=True)
class Match:
    cell: Cell
    kind: Kind
    sums: dict[str, Any]
    lone: dict[str, Any]
    zones_hurt: bool
    stuck_untold: bool

    @staticmethod
    def parse(cell: Cell, text: str) -> Match | None:
        """The match of a log; None when the log is no whole lone match of its cell (it failed, or another version ran)."""
        sums, lone = SUMS.search(text), LONE_SUMS.search(text)
        if "test result: ok" not in text or not sums or not lone:
            return None
        sums, lone = json.loads(sums[1]), json.loads(lone[1])
        if lone.get("places") != cell.places:
            return None
        # A build that does not know the version plays plain Free for All under its name.
        if cell.version in TWISTS and lone.get("twist") != cell.version:
            return None
        if cell.version in ("catch", "race") and not isinstance(lone.get(cell.version), dict):
            return None
        kind = ARMS.get(lone.get("arms"))
        # What every reading stands on: whose kills, of how many places, in how long.
        crews = lone.get("by_crew")
        if kind is None or not crews or "played_s" not in lone or not all({"places", "kills"} <= crew.keys() for crew in crews):
            return None
        stuck = (sums.get("owner") or {}).get("stuck") or 0
        untold = bool(stuck) and "STUCKEP place=" not in text
        return Match(cell, kind, sums, lone, ZONES_HURT.search(text) is not None, untold)

    def value(self, *path: str) -> Any:
        """A number of the lone sums (`human`, `bot_shots`)."""
        at: Any = self.lone
        for key in path:
            at = at.get(key) if isinstance(at, dict) else None
        if at is None:
            raise NotMeasured(f"no `{'.'.join(path)}` in `lone sums`")
        return at

    @property
    def minutes(self) -> float:
        return self.value("played_s") / 60

    @property
    def at_goal(self) -> bool:
        return self.value("ended_by") == "goal"


@dataclass(frozen=True)
class Part:
    """An arm's part of a match: all its crews, or the one crew that plays the arm in a mixed room."""

    match: Match
    crews: tuple[int, ...]

    def total(self, field: str) -> float:
        crews = self.match.value("by_crew")
        if any(field not in crews[c] for c in self.crews):
            raise NotMeasured(f"no `by_crew[].{field}` in `lone sums`")
        return sum(crews[c][field] for c in self.crews)

    @property
    def place_minutes(self) -> float:
        return self.total("places") * self.match.minutes

    def by_crew(self, *path: str) -> list[Any]:
        """The crews' entries of a list with one a crew (`catch.holds_s`)."""
        entries = self.match.value(*path)
        return [entries[c] for c in self.crews if c < len(entries)]


@dataclass(frozen=True)
class Reading:
    value: float
    over: str
    where: str = ""


@dataclass(frozen=True)
class CleanMatch:
    """What a match of the clean CPU run cost its thread."""

    ms_per_s: float
    max_us: int


@dataclass(frozen=True)
class StuckSpot:
    """Where bots of a map were stuck, over all its matches: `bots` counts a bot once a match."""

    level: int
    at: str
    seconds: float
    matches: int
    bots: int

    def __str__(self) -> str:
        return f"m{self.level} {self.at} {self.seconds:.0f} s (matches {self.matches}, bots {self.bots})"


@dataclass(frozen=True)
class Evidence:
    """What ab-read.py read of a version's logs beside the lone sums."""

    stuck_verdict: str = "SPREAD"
    no_way_verdict: str = "NO_EVENTS"
    # The arms' own stuck spots, worst first: the two verdicts tell only what a match of arm B has over arm A's.
    stuck_spots: tuple[StuckSpot, ...] = ()
    # Every log of the clean CPU run, None where it has no cost to tell; None: there was no such run.
    clean_cpu: dict[Cell, CleanMatch | None] | None = None
    offline_peak_mb: float | None = None


@dataclass(frozen=True)
class Run:
    """One version's matches of a run folder."""

    version: str
    kind: Kind
    a: dict[Cell, Match]
    b: dict[Cell, Match]
    changes: frozenset[str]
    evidence: Evidence

    def parts(self, end: bool | None = False) -> list[tuple[Part, Part]]:
        """(OFF, ON) of each pair of rooms, or of each mixed room; short cells, end cells, or (None) both."""
        cells = [cell for cell in sorted(self.a.keys() & self.b.keys(), key=str) if end is None or cell.end == end]
        if self.kind is Kind.BY_PLACE:
            return [(Part(m, (0,)), Part(m, (1,))) for cell in cells for m in (self.a[cell], self.b[cell])]
        return [(self._room(self.a[cell]), self._room(self.b[cell])) for cell in cells]

    @staticmethod
    def _room(match: Match) -> Part:
        return Part(match, tuple(range(len(match.value("by_crew")))))

    def on(self, end: bool | None = False) -> list[Part]:
        """What the limits that compare no arms are read over: the ON arm, or both when they are the same build."""
        pairs = self.parts(end)
        return [part for pair in pairs for part in pair] if "aa" in self.changes else [on for _, on in pairs]

    def on_matches(self, end: bool | None = False) -> list[Match]:
        """The matches of `on`, each once."""
        return list({id(part.match): part.match for part in self.on(end)}.values())

    @property
    def held(self) -> bool:
        """Whether a stand-in takes the artefact to a corner and stays there."""
        return any(match.lone.get("holder") is not None for match in self.on_matches(end=None))

    def holder_rooms(self) -> tuple[list[Room], list[Room]]:
        """The arms' rooms with such a holder, OFF and ON."""
        arms = ([match for match in arm.values()] for arm in (self.a, self.b))
        return tuple([room for match in arm if (room := Room.of_bench(match.lone))] for arm in arms)

    def on_rooms(self) -> list[Room]:
        return [room for match in self.on_matches(end=None) if (room := Room.of_bench(match.lone))]


def share(parts: Iterable[Part], field: str, whole: str) -> tuple[float, float]:
    """(share, how many) of a count of the crews over another."""
    parts = list(parts)
    of = sum(part.total(whole) for part in parts)
    if not of:
        raise TooFew(f"0 {whole}")
    return sum(part.total(field) for part in parts) / of, of


def highest_share(parts: Iterable[Part], key: Callable[[Cell], str], field: str, whole: str) -> tuple[str, float, float]:
    """(group, share, how many) of the group `key` makes with the highest share."""
    groups = defaultdict(list)
    for part in parts:
        groups[key(part.match.cell)].append(part)
    shares = ((name, *share(group, field, whole)) for name, group in groups.items())
    return max(shares, key=lambda row: row[1])


def worst_share(parts: list[Part], key: Callable[[Cell], str], field: str, whole: str, unit: str) -> Reading:
    """The highest share over the groups `key` makes; the share of all beside it."""
    where, value, of = highest_share(parts, key, field, whole)
    return Reading(value, f"{of:.0f} {unit}; all together {Unit.SHARE.show(share(parts, field, whole)[0])}", where)


def by_map(cell: Cell) -> str:
    return f"m{cell.level}"


def by_room(cell: Cell) -> str:
    return cell.room


@dataclass(frozen=True)
class Pace:
    """ON's kills a place-minute over OFF's, and its spread: the standard error of that ratio, from match to match."""

    ratio: float
    spread: float
    kills: float

    @staticmethod
    def of(pairs: list[tuple[Part, Part]]) -> Pace:
        rows = [(off.total("kills"), off.place_minutes, on.total("kills"), on.place_minutes) for off, on in pairs]
        off_k, off_m, on_k, on_m = (sum(column) for column in zip(*rows))
        if not off_k or not on_k:
            raise TooFew("an arm has no kills")
        off_rate, on_rate, n = off_k / off_m, on_k / on_m, len(rows)
        # Each pair's part of the ratio's error: the map's own pace is in both of its halves and falls out.
        errors = [(k1 - on_rate * m1) / on_k - (k0 - off_rate * m0) / off_k for k0, m0, k1, m1 in rows]
        ratio = on_rate / off_rate
        spread = ratio * math.sqrt(n / (n - 1) * sum(e * e for e in errors)) if n > 1 else math.inf
        return Pace(ratio, spread, off_k + on_k)

    @property
    def over(self) -> str:
        spread = f"spread {Unit.SHARE.show(self.spread)}" if math.isfinite(self.spread) else "one pair, so no spread"
        return f"{self.kills:.0f} kills, {spread}"


def pace(run: Run) -> Pace:
    pairs = run.parts()
    if not pairs:
        raise NotMeasured("no short cells")
    return Pace.of(pairs)


def pace_by_map(run: Run) -> dict[str, Pace]:
    groups = defaultdict(list)
    for pair in run.parts():
        groups[by_map(pair[1].match.cell)].append(pair)
    return {name: Pace.of(pairs) for name, pairs in groups.items()}


def read_pace(run: Run) -> Reading:
    p = pace(run)
    return Reading(p.ratio, p.over)


def read_worst_map_pace(run: Run) -> Reading:
    where, p = min(pace_by_map(run).items(), key=lambda row: row[1].ratio)
    return Reading(p.ratio, p.over, where)


def read_level(run: Run) -> Reading:
    p = pace(run)
    if not 0 < p.spread < math.inf:
        raise NotMeasured("the arms have one pair of matches, or the same matches (SEED_OFFSET_B)")
    return Reading(abs(p.ratio - 1) / p.spread, f"ratio {p.ratio:.3f}, spread {Unit.SHARE.show(p.spread)}")


def read_spread(run: Run) -> Reading:
    where, p = max(pace_by_map(run).items(), key=lambda row: row[1].spread)
    if math.isinf(p.spread):
        raise NotMeasured(f"one pair of matches on {where}")
    return Reading(p.spread, f"{p.kills:.0f} kills; {seeds_for_a_spread(run, p.spread)} seeds a cell for 5 %", where)


def seeds_for_a_spread(run: Run, spread: float, wanted: float = 0.05) -> int:
    """The seeds a cell that bring a map's `spread` under `wanted`: it falls with the root of the matches."""
    seeds = len({match.cell.seed for match in run.on_matches()})
    return math.ceil(seeds * (spread / wanted) ** 2)


def read_goal_time(run: Run) -> Reading:
    """The mean length of an end cell; a match the clock ends counts with its whole length."""
    pairs = run.parts(end=True)
    off, on = (statistics.fmean(pair[k].match.value("played_s") for pair in pairs) for k in (0, 1))
    goals = [sum(pair[k].match.at_goal for pair in pairs) for k in (0, 1)]
    return Reading(on / off, f"{off:.0f} s -> {on:.0f} s, at the goal {goals[0]} -> {goals[1]} of {len(pairs)}")


def read_zone_deaths(run: Run) -> Reading:
    matches = run.on_matches(end=None)
    if not all(match.zones_hurt for match in matches):
        raise NotMeasured("zones hurt nobody in this run (SRP_BENCH_ZONE_DAMAGE)")
    return Reading(sum(match.sums["zone_deaths"] for match in matches), f"{len(matches)} matches")


def read_stuck(run: Run) -> Reading:
    """How many of ab-read.py's two verdicts are bad, against arm A as in the team gate."""
    evidence = run.evidence
    if any(match.stuck_untold for match in run.on_matches(end=None)):
        raise NotMeasured("stuck bots without their episodes (SRP_BENCH_STUCK_EPISODES)")
    if evidence.no_way_verdict == "NO_EVENTS":
        raise NotMeasured("no events folders (EVENTS=1)")
    bad = [v for v in (evidence.stuck_verdict, evidence.no_way_verdict) if v in ("LOCKOUT", "LOOP")]
    return Reading(len(bad), " and ".join(bad) or f"stuck {evidence.stuck_verdict}, no way {evidence.no_way_verdict}")


def clean_matches(run: Run) -> dict[Cell, CleanMatch]:
    """The clean CPU run, if it tells the cost of every map and size of the run: a match that stopped may be the dearest one."""
    logs = run.evidence.clean_cpu or {}
    told = {cell: match for cell, match in logs.items() if match}
    wanted = {cell.room for cell in logs} | {match.cell.room for match in run.on_matches()}
    if untold := sorted(wanted - {cell.room for cell in told}):
        raise NotMeasured(f"the clean CPU run does not tell {', '.join(untold)}")
    return told


def read_cpu_mean(run: Run) -> Reading:
    sizes = defaultdict(list)
    for cell, match in clean_matches(run).items():
        sizes[cell.places].append(match.ms_per_s)
    places, costs = max(sizes.items(), key=lambda size: statistics.fmean(size[1]))
    return Reading(statistics.fmean(costs), f"{len(costs)} maps", f"rooms of {places}")


def read_cpu_poll(run: Run) -> Reading:
    matches = clean_matches(run)
    where, worst = max(matches.items(), key=lambda row: row[1].max_us)
    return Reading(worst.max_us, f"{len(matches)} matches", where.room)


def largest(matches: list[Match], field: str, scale: float = 1.0) -> Reading:
    worst = max(matches, key=lambda match: match.value(field))
    return Reading(worst.value(field) / scale, f"{len(matches)} matches", worst.cell.room)


def rooms_of_10(run: Run) -> list[Match]:
    return [match for match in run.on_matches(end=None) if match.cell.places == 10]


def counted(run: Run, field: str) -> Reading:
    parts = run.on(end=None)
    total = sum(part.total(field) for part in parts)
    worst = max(parts, key=lambda part: part.total(field))
    return Reading(total, f"{sum(part.total('lives') for part in parts):.0f} lives", worst.match.cell.room if total else "")


def read_stranded(run: Run) -> Reading:
    """A log without `closed_spawns` counts by how far a life went from its spawn, which says nothing."""
    counted(run, "closed_spawns")
    return counted(run, "stranded")


def read_given_up(run: Run) -> Reading:
    """The most lives the bots of one match gave up, stuck beyond doubt."""
    total = counted(run, "gave_up")
    parts = run.on(end=None)
    worst = max(parts, key=lambda part: part.total("gave_up"))
    return Reading(worst.total("gave_up"), f"{len(parts)} matches, {total.value:.0f} in all", total.where)


def read_giving_up(run: Run) -> Reading:
    """In how many matches a life was given up; fewer than 20 matches count as 20, so that one alone is no miss."""
    counted(run, "gave_up")
    parts = run.on(end=None)
    where = [part.match.cell for part in parts if part.total("gave_up")]
    return Reading(len(where) / max(len(parts), 20), f"{len(parts)} matches", ", ".join(sorted({cell.room for cell in where})))


def read_traps(run: Run) -> Reading:
    near = counted(run, "traps_near_spawn")
    laid = sum(part.total("traps_laid") for part in run.on(end=None))
    if not laid:
        raise TooFew("no trap laid")
    return Reading(near.value, f"{laid:.0f} traps laid", near.where)


def read_offline(run: Run) -> Reading:
    assert run.evidence.offline_peak_mb is not None
    return Reading(run.evidence.offline_peak_mb, "one offline match")


def read_short_lives(run: Run) -> Reading:
    value, of = share(run.on(), "short_lives", "lives_ended")
    where, worst, _ = highest_share(run.on(), by_map, "short_lives", "lives_ended")
    return Reading(value, f"{of:.0f} deaths; highest {Unit.SHARE.show(worst)} on {where}")


def read_piling(run: Run) -> Reading:
    return worst_share(run.on(), by_room, "piled_deaths", "kills", "kills")


def read_piling_change(run: Run) -> Reading:
    pairs = run.parts()
    off, on = (share([pair[k] for pair in pairs], "piled_deaths", "kills")[0] for k in (0, 1))
    return Reading(on - off, f"{Unit.SHARE.show(off)} -> {Unit.SHARE.show(on)}")


def read_human(run: Run, hit: str, whole: str) -> Reading:
    """The stand-in human's part of `whole` over an even part, which is one of a bot's `places - 1` others."""
    matches = run.on_matches()
    even = sum(match.value("human", whole) / (match.cell.places - 1) for match in matches)
    if even < MIN_EXPECTED:
        raise TooFew(f"an even share is {even:.1f} of {sum(match.value('human', whole) for match in matches):.0f}")
    got = sum(match.value("human", hit) for match in matches)
    return Reading(got / even, f"{got:.0f} at him, even {even:.0f}")


def read_dial_band(run: Run) -> Reading:
    matches = run.on_matches(end=None)
    times = [match.value("dial").get("kd_in_band_at_s") for match in matches]
    return Reading(sum(t is not None and t <= DIAL_IN_BAND_S for t in times) / len(times), f"{len(times)} runs, in {DIAL_IN_BAND_S} s")


def read_dial_bracket(run: Run) -> Reading:
    matches = run.on_matches(end=None)
    return Reading(sum(match.value("dial", "outside_bracket_polls") for match in matches), f"{len(matches)} runs")


def read_untaken(run: Run) -> Reading:
    matches = run.on_matches()
    played = sum(match.value("played_s") for match in matches)
    return Reading(sum(match.value("catch", "lying_s") for match in matches) / played, f"{played / 60:.0f} minutes")


def median_of(values: list[float], what: str) -> Reading:
    if not values:
        raise TooFew(f"no {what}")
    return Reading(statistics.median(values), f"{len(values)} {what}")


def read_time_to_take(run: Run) -> Reading:
    return median_of([t for match in run.on_matches() for t in match.value("catch", "lying_to_taken_s")], "takes")


def holds(parts: Iterable[Part]) -> list[float]:
    return [hold for part in parts for crew in part.by_crew("catch", "holds_s") for hold in crew]


def read_hold(run: Run) -> Reading:
    return median_of(holds(run.on()), "holds")


def read_hold_change(run: Run) -> Reading:
    pairs = run.parts()
    off, on = (median_of(holds([pair[k] for pair in pairs]), "holds") for k in (0, 1))
    return Reading(on.value / off.value, f"{off.value:.1f} s ({off.over}) -> {on.value:.1f} s ({on.over})")


def read_goal_share(run: Run) -> Reading:
    matches = run.on_matches(end=True)
    return Reading(sum(match.at_goal for match in matches) / len(matches), f"{len(matches)} end cells")


def holder(counter: str) -> Callable[[Run], Reading]:
    """The reading of one of holder_read.py's counters, all the ON rooms together."""
    def read(run: Run) -> Reading:
        ratio = holder_read.COUNTERS[counter].of(run.on_rooms())
        if ratio.value is None:
            raise TooFew(f"0 {holder_read.COUNTERS[counter].over}")
        spread = f", spread {ratio.spread:.2g}" if math.isfinite(ratio.spread) else ""
        return Reading(ratio.value, f"{ratio.over:.0f} {holder_read.COUNTERS[counter].over}{spread}")
    return read


def read_lying_after_him(run: Run) -> Reading:
    return median_of(holder_read.lying_after_him(run.on_rooms()), "times")


def wins(run: Run) -> tuple[list[float], int]:
    """When he won by the hold, s, and of how many matches played to their end."""
    if not (rooms := [room for match in run.on_matches(end=True) if (room := Room.of_bench(match.lone))]):
        raise NotMeasured("no end cells")
    return [room.won_at_s for room in rooms if room.won_at_s is not None], len(rooms)


def read_his_wins(run: Run) -> Reading:
    won, of = wins(run)
    return Reading(len(won) / of, f"{of} end cells")


def read_his_first_win(run: Run) -> Reading:
    won, of = wins(run)
    return Reading(min(won, default=math.inf), f"{len(won)} wins in {of} end cells")


# What must not hang on the word that the holder is a person.
MARKED = ("he dies once in, s", "others' deaths at his door for each of his", "who came to him, ended by him")


def read_mark(run: Run) -> Reading:
    """How far apart the arms' counters are, in spreads of their difference: the farthest of three."""
    apart = {}
    for name in MARKED:
        off, on = (holder_read.COUNTERS[name].of(rooms) for rooms in run.holder_rooms())
        spread = math.hypot(off.spread, on.spread)
        if off.value is None or on.value is None or not math.isfinite(spread) or not spread:
            raise TooFew(f"{name}: {off.over:.0f} and {on.over:.0f} {holder_read.COUNTERS[name].over}")
        apart[name] = abs(on.value - off.value) / spread
    worst = max(apart, key=apart.get)
    return Reading(apart[worst], worst)


def at_the_rung(run: Run) -> list[Match]:
    """The end cells in which a body reached the battery rung (null: none did)."""
    for match in run.on_matches(end=True):
        if "battery_rung_at_s" not in match.value("race"):
            raise NotMeasured("no `race.battery_rung_at_s` in `lone sums`")
    return [match for match in run.on_matches(end=True) if match.lone["race"]["battery_rung_at_s"] is not None]


def read_rung(run: Run) -> Reading:
    matches = run.on_matches(end=True)
    return Reading(len(at_the_rung(run)) / len(matches), f"{len(matches)} end cells")


def read_strike_ends(run: Run) -> Reading:
    reached = at_the_rung(run)
    if len(reached) < MIN_EXPECTED:
        raise TooFew(f"{len(reached)} end cells reached the battery rung")
    return Reading(sum(match.at_goal for match in reached) / len(reached), f"{len(reached)} end cells at the rung")


def read_strikes_landed(run: Run) -> Reading:
    pressed, landed = (sum(sum(match.value("race", key)) for match in run.on_matches(end=True))
                       for key in ("strikes_pressed", "strikes_landed"))
    if pressed < MIN_EXPECTED:
        raise TooFew(f"{landed} landed of {pressed} strikes pressed")
    return Reading(landed / pressed, f"{pressed} pressed")


class Needs(enum.Enum):
    """What a run must hold for a gate to be read in it; the value is said of a run without it."""

    SHORT = "no short cells"
    END = "no end cells"
    ANY = "no cells"
    ROOMS_OF_10 = "no rooms of 10"
    HUMAN = "no stand-in human"
    DIAL = "the dial is not on"
    CLEAN_CPU = "no CPU_CHECK"
    OFFLINE = "no --offline-peak-mb"

    def held(self, run: Run) -> bool:
        if self is Needs.CLEAN_CPU:
            return run.evidence.clean_cpu is not None
        if self is Needs.ROOMS_OF_10:
            return bool(rooms_of_10(run))
        if self is Needs.OFFLINE:
            return run.evidence.offline_peak_mb is not None
        if self is Needs.HUMAN:
            return any(match.lone.get("human") for match in run.on_matches())
        if self is Needs.DIAL:
            return any(match.lone.get("dial") for match in run.on_matches(end=None))
        return bool(run.parts({Needs.SHORT: False, Needs.END: True, Needs.ANY: None}[self]))


@dataclass(frozen=True)
class Gate:
    name: str
    limit: Limit
    read: Callable[[Run], Reading]
    guess: bool = False
    kinds: tuple[Kind, ...] = ROOMS
    versions: tuple[str, ...] = VERSIONS
    needs: Needs = Needs.SHORT
    # Read only in a run whose ON arm changes this, or never in one that changes one of those.
    only: str | None = None
    never: tuple[str, ...] = ()
    # The versions in which the number is shown beside the limit and decides nothing.
    sign: tuple[str, ...] = ()
    # Read only in a run whose stand-in holds the artefact, or only in one without: of the bots among themselves. None: in both.
    held: bool | None = None

    def absent(self, run: Run) -> str | None:
        """Why the gate is not one of this run's, or None."""
        if run.kind not in self.kinds:
            return f"read in a run of {' or '.join(kind.value for kind in self.kinds)}"
        if self.only and self.only not in run.changes:
            return f"read with CHANGE={self.only}"
        if stopped := [change for change in self.never if change in run.changes]:
            return f"not read with CHANGE={stopped[0]}"
        if self.held is not None and self.held != run.held:
            return "no stand-in holds the artefact" if self.held else "read of the bots alone, without a holder"
        return None if self.needs.held(run) else self.needs.value


def all_but(version: str) -> tuple[str, ...]:
    return tuple(v for v in VERSIONS if v != version)


def of_a_holder(name: str, limit: Limit, read: Callable[[Run], Reading], **more: Any) -> Gate:
    """A limit of the cells whose stand-in takes the artefact to a corner and stays there."""
    return Gate(name, limit, read, versions=("catch",), needs=Needs.ANY, held=True, **more)


SAME_PACE = Limit(0.90, 1.10, Unit.RATIO)
EVEN_HAND = Limit(0.70, 1.50, Unit.RATIO)

# The limits of lone play, in the order of `baseline.md`'s table. A twist is read against all of the plain game's; its pace is a sign only.
GATES: tuple[Gate, ...] = (
    Gate("mixed room, pace", at_least(0.98, Unit.RATIO), read_pace, kinds=BY_PLACE, never=("aa",), sign=TWISTS),
    Gate("mixed room, worst map's pace", at_least(0.90, Unit.RATIO), read_worst_map_pace, kinds=BY_PLACE, never=("aa",),
         sign=TWISTS),
    Gate("room against room, pace", SAME_PACE, read_pace, never=("aa", "pace"), sign=TWISTS),
    Gate("room against room, time to the goal", SAME_PACE, read_goal_time, needs=Needs.END, never=("aa", "pace"), sign=TWISTS, held=False),
    Gate("zone deaths", NONE, read_zone_deaths, kinds=BOTH_KINDS, needs=Needs.ANY),
    Gate("lockouts and loops", NONE, read_stuck, needs=Needs.ANY),
    Gate("CPU, clean mean of a size", at_most(50, Unit.MS_A_SECOND), read_cpu_mean, needs=Needs.CLEAN_CPU),
    Gate("CPU, worst clean poll", at_most(30_000, Unit.US), read_cpu_poll, needs=Needs.CLEAN_CPU),
    Gate("commander passes a poll", at_most(2, Unit.COUNT), lambda run: largest(run.on_matches(end=None), "commander_passes_max"),
         needs=Needs.ANY),
    Gate("memory of the side states", at_most(8, Unit.MEGABYTES), lambda run: largest(rooms_of_10(run), "side_state_bytes", MB),
         guess=True, needs=Needs.ROOMS_OF_10),
    Gate("searches under way", at_most(2, Unit.COUNT), lambda run: largest(run.on_matches(end=None), "searches_under_way_max"),
         needs=Needs.ANY),
    Gate("memory of the offline program", at_most(1500, Unit.MEGABYTES), read_offline, needs=Needs.OFFLINE),
    Gate("bots without a play", NONE, lambda run: counted(run, "no_play_runs"), kinds=BOTH_KINDS, needs=Needs.ANY),
    Gate("traps near a spawn", NONE, read_traps, kinds=BOTH_KINDS, versions=all_but("race"), needs=Needs.ANY),
    Gate("stranded lives", NONE, read_stranded, kinds=BOTH_KINDS, needs=Needs.ANY),
    Gate("spawns with no way off", NONE, lambda run: counted(run, "closed_spawns"), kinds=BOTH_KINDS, needs=Needs.ANY),
    Gate("lives given up in a match", at_most(1, Unit.COUNT), read_given_up, guess=True, needs=Needs.ANY),
    Gate("matches with a life given up", at_most(0.05, Unit.SHARE), read_giving_up, guess=True, needs=Needs.ANY),
    Gate("lives ended in 10 s", at_most(0.19, Unit.SHARE), read_short_lives),
    Gate("deaths out of rounds", at_most(0.02, Unit.SHARE),
         lambda run: worst_share(run.on(), by_room, "dry_deaths", "lives_ended", "deaths"), guess=True),
    Gate("knows of no enemy", at_most(0.25, Unit.SHARE),
         lambda run: worst_share(run.on(), by_map, "no_enemy_s", "living_s", "living s"), guess=True, versions=all_but("catch")),
    Gate("three on one", at_most(0.10, Unit.SHARE), read_piling, guess=True),
    Gate("three on one, ON less OFF", at_most(0, Unit.SHARE), read_piling_change, only="piling"),
    Gate("the human's share of shots", EVEN_HAND, lambda run: read_human(run, "bot_shots_at_him", "bot_shots"), guess=True,
         needs=Needs.HUMAN, held=False),
    Gate("the human's share of traps", EVEN_HAND, lambda run: read_human(run, "trap_catches_of_him", "trap_catches"), guess=True,
         needs=Needs.HUMAN, held=False),
    Gate("the dial in its band", at_least(0.80, Unit.SHARE), read_dial_band, guess=True, needs=Needs.DIAL),
    Gate("the dial out of its bracket", NONE, read_dial_bracket, guess=True, needs=Needs.DIAL),
    Gate("the artefact lies", at_most(0.30, Unit.SHARE), read_untaken, guess=True, versions=("catch",), held=False),
    Gate("from lying to taken", at_most(20, Unit.SECONDS), read_time_to_take, guess=True, versions=("catch",), held=False),
    Gate("a carrier's hold", at_least(10, Unit.SECONDS), read_hold, guess=True, versions=("catch",), held=False),
    Gate("a carrier's hold, ON over OFF", at_least(1.15, Unit.RATIO), read_hold_change, guess=True, kinds=BOTH_KINDS,
         versions=("catch",), only="evade", held=False),
    Gate("matches the hold ends", at_least(0.25, Unit.SHARE), read_goal_share, guess=True, versions=("catch",), needs=Needs.END,
         held=False),
    of_a_holder("he dies once in", at_most(25, Unit.SECONDS), holder("he dies once in, s")),
    of_a_holder("his hold, mean", at_most(22, Unit.SECONDS), holder("his hold, mean, s")),
    of_a_holder("of it in holds of 30 s and more", at_most(0.60, Unit.SHARE), holder("of it in holds of 30 s and more")),
    of_a_holder("his share of the holding", at_most(0.40, Unit.SHARE), holder("his share of the holding")),
    of_a_holder("matches he wins by the hold", at_most(0.34, Unit.SHARE), read_his_wins),
    of_a_holder("the first of them", at_least(400, Unit.SECONDS), read_his_first_win),
    of_a_holder("others' deaths at his door for each of his", at_most(1.2, Unit.RATIO),
                holder("others' deaths at his door for each of his")),
    of_a_holder("who came to him, ended by him", at_most(0.40, Unit.SHARE), holder("who came to him, ended by him"), guess=True),
    of_a_holder("his kills he hit first", at_most(0.60, Unit.SHARE), holder("his kills he hit first"), guess=True),
    of_a_holder("grenades at his place, a minute", at_least(1, Unit.RATIO), holder("grenades at his place, a minute"), guess=True),
    of_a_holder("in the ring round him, on his floor", at_least(0.40, Unit.SHARE), holder("in the ring round him, on his floor")),
    of_a_holder("lies and is offered to nobody, a match", at_most(0, Unit.SECONDS), holder("lies and is offered to nobody, s a match")),
    of_a_holder("lies after his hold", at_most(10, Unit.SECONDS), read_lying_after_him),
    of_a_holder("a bot holder dies once in", at_least(20, Unit.SECONDS), holder("a bot holder dies once in, s"), only="hold"),
    of_a_holder("the others' deaths a minute each", Limit(1.7, 2.4, Unit.RATIO), holder("the others' deaths a minute each")),
    of_a_holder("the holder no person, off level", at_most(2, Unit.SPREADS), read_mark, only="mark"),
    Gate("matches at the battery rung", at_least(0.25, Unit.SHARE), read_rung, guess=True, versions=("race",), needs=Needs.END),
    Gate("of those, ended by a strike", at_least(0.50, Unit.SHARE), read_strike_ends, guess=True, versions=("race",), needs=Needs.END),
    Gate("strikes landed", at_least(0.20, Unit.SHARE), read_strikes_landed, guess=True, versions=("race",), needs=Needs.END),
    Gate("A/A, off level", at_most(2, Unit.SPREADS), read_level, kinds=BOTH_KINDS, only="aa"),
    Gate("A/A, worst map's spread", at_most(0.05, Unit.SHARE), read_spread, kinds=BOTH_KINDS, only="aa"),
)


@dataclass(frozen=True)
class Result:
    gate: Gate
    status: str
    reading: Reading | None = None
    note: str = ""


def judge(gate: Gate, run: Run) -> Result:
    if (why := gate.absent(run)) is not None:
        return Result(gate, "not here", note=why)
    try:
        reading = gate.read(run)
    except NotMeasured as cause:
        return Result(gate, "NOT-MEASURED", note=str(cause))
    except TooFew as cause:
        return Result(gate, "TOO-FEW", note=str(cause))
    if run.version in gate.sign:
        return Result(gate, "SIGN", reading)
    return Result(gate, "PASS" if gate.limit.met(reading.value) else "FAIL", reading)


@dataclass(frozen=True)
class Verdict:
    """A version's gates, and the logs that could not be read."""

    run: Run
    results: tuple[Result, ...]
    broken: tuple[str, ...]

    @property
    def word(self) -> str:
        read = [result.status for result in self.results if result.status not in ("not here", "SIGN")]
        if self.broken or "FAIL" in read:
            return "FAIL"
        return "PASS" if read and all(status == "PASS" for status in read) else "INCOMPLETE"


def is_lone(names: Iterable[str]) -> bool:
    """Whether a folder's cells are lone ones; a folder of both kinds is refused, for one reader's verdict would hide the other's."""
    lone = {Cell.parse(name) is not None for name in names}
    if len(lone) == 2:
        raise SystemExit("ab-read.py: the folder has team cells and lone cells; read them in runs of their own")
    return lone == {True}


def read_run(
    a_files: dict[str, pathlib.Path],
    b_files: dict[str, pathlib.Path],
    changes: Iterable[str],
    evidence: Callable[[str, dict[str, pathlib.Path], dict[str, pathlib.Path]], Evidence],
) -> list[Verdict]:
    """Every version of the folder, each against its gates. `evidence` reads what a version's logs say beside the lone sums."""
    verdicts = []
    for version in VERSIONS:
        files = [{n: p for n, p in arm.items() if (c := Cell.parse(n)) and c.version == version} for arm in (a_files, b_files)]
        if not any(files):
            continue
        arms: list[dict[Cell, Match]] = [{}, {}]
        broken = sorted({f"{'AB'[k]}-{name}" for k in (0, 1) for name in files[1 - k].keys() - files[k].keys()})
        for k, arm in enumerate(files):
            for name, path in arm.items():
                cell = Cell.parse(name)
                match = Match.parse(cell, path.read_text(encoding="utf-8", errors="replace"))
                if match is None:
                    broken.append(path.name)
                else:
                    arms[k][cell] = match
        kinds = {match.kind for arm in arms for match in arm.values()}
        if len(kinds) > 1:
            raise SystemExit(f"ab-read.py: the {version} cells are of rooms and of mixed rooms; read them in runs of their own")
        run = Run(version, kinds.pop() if kinds else Kind.ROOMS, *arms, frozenset(changes), evidence(version, *files))
        results = tuple(judge(gate, run) for gate in GATES if version in gate.versions)
        verdicts.append(Verdict(run, results, tuple(broken)))
    return verdicts


def _rate(parts: list[Part], field: str) -> float:
    minutes = sum(part.place_minutes for part in parts)
    return sum(part.total(field) for part in parts) / minutes if minutes else 0.0


def stuck_lines(run: Run, worst: int = 5) -> list[str]:
    """Where the bots were stuck, whatever arm A had there: the first builds of lone play have no older one to be held to."""
    spots = run.evidence.stuck_spots
    if any(match.stuck_untold for match in run.on_matches(end=None)):
        return ["  own stuck spots: not told (SRP_BENCH_STUCK_EPISODES)"]
    stuck, living = sum(spot.seconds for spot in spots), sum(part.total("living_s") for part in run.on(end=None))
    whole = f"{stuck:.0f} s, {Unit.SHARE.show(stuck / living)} of the living time"
    return [f"  own stuck spots, a map's matches together (no limit): {whole}", *(f"    {spot}" for spot in spots[:worst])]


def rooms_table(run: Run) -> list[str]:
    """By map and size, the ON arm: how fast it kills, how long a match is, who kills. No limits: the default size is chosen from it."""
    lines = [f"  {'room':10} {'kills/pl.min':>12} {'length':>8} {'at goal':>8}  kills a place-minute by role"]
    groups: dict[tuple[int, int], list[Part]] = defaultdict(list)
    for part in run.on(end=None):
        groups[part.match.cell.level, part.match.cell.places].append(part)
    for _, parts in sorted(groups.items()):
        ends = [part.match for part in parts if part.match.cell.end]
        roles: dict[str, list[float]] = defaultdict(lambda: [0.0, 0.0])
        for part in parts:
            for place in part.match.lone.get("by_place") or []:
                if place["crew"] in part.crews:
                    roles[place["role"]][0] += place["kills"]
                    roles[place["role"]][1] += part.match.minutes
        length = f"{statistics.fmean(match.minutes for match in ends):.1f} min" if ends else "-"
        goals = f"{sum(match.at_goal for match in ends)}/{len(ends)}" if ends else "-"
        by_role = " ".join(f"{role} {kills / minutes:.2f}" for role, (kills, minutes) in sorted(roles.items()) if minutes)
        lines.append(f"  {parts[0].match.cell.room:10} {_rate(parts, 'kills'):>12.2f} {length:>8} {goals:>8}  {by_role}")
    return [*lines, f"  {HUMANS}"]


def holder_lines(run: Run) -> list[str]:
    """Every counter of the holder who stays, both arms', beside the matches he is made after."""
    off, on = run.holder_rooms()
    return [f"  a holder who stays ({len(off)} and {len(on)} matches):", *holder_read.table({"OFF": off, "ON": on})]


def print_verdict(verdict: Verdict, out: Any = sys.stdout) -> None:
    run = verdict.run
    matches = sum(len(arm) for arm in (run.a, run.b))
    change = f", CHANGE={' '.join(sorted(run.changes))}" if run.changes else ""
    on = "arm B's rooms are ON" if run.kind is Kind.ROOMS else "crew 1 is ON in every room"
    if "aa" in run.changes:
        on = "both arms are read"
    print(f"== lone play, {run.version}: {matches} matches, {run.kind.value} ({on}{change})", file=out)
    if verdict.broken:
        print(f"FAIL: logs missing or no whole match of their cell (rerun them): {', '.join(verdict.broken)}", file=out)
    print(f"  {'gate':36} {'measured':>10}  {'limit':16} {'':6} {'':12} over", file=out)
    for result in verdict.results:
        if result.status == "not here":
            continue
        gate, reading = result.gate, result.reading
        measured = gate.limit.unit.show(reading.value) if reading else "-"
        over = f"{reading.over}{f' ({reading.where})' if reading.where else ''}" if reading else result.note
        guess = "GUESS" if gate.guess else ""
        print(f"  {gate.name:36} {measured:>10}  {str(gate.limit):16} {guess:6} {result.status:12} {over}", file=out)
    if absent := [f"{result.gate.name} ({result.note})" for result in verdict.results if result.status == "not here"]:
        print(f"  not in this run: {'; '.join(absent)}", file=out)
    if run.parts(end=None):
        for line in (*(holder_lines(run) if run.held else ()), *stuck_lines(run), *rooms_table(run)):
            print(line, file=out)
    missed = [result.gate.name for result in verdict.results if result.status in ("FAIL", "NOT-MEASURED", "TOO-FEW")]
    print(f"verdict lone {run.version}: {verdict.word}{f' ({chr(59).join(missed)})' if missed else ''}", file=out)


def summary(verdicts: list[Verdict]) -> dict[str, Any]:
    """The verdicts as plain data (ab-read.py --json)."""
    return {
        v.run.version: {
            "verdict": v.word,
            "kind": v.run.kind.value,
            "broken": list(v.broken),
            "gates": {
                r.gate.name: {
                    "status": r.status,
                    "value": r.reading.value if r.reading else None,
                    "limit": str(r.gate.limit),
                    "over": r.reading.over if r.reading else r.note,
                    "where": r.reading.where if r.reading else "",
                }
                for r in v.results
            },
        }
        for v in verdicts
    }
