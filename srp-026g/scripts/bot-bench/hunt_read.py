#!/usr/bin/env python3
"""The Artifact Hunt cells of a bench run against the mode's limits.

  hunt_read.py RUN_DIR [RUN_DIR ...] [--tested A=0,B=1]

The cells are run-ab.sh's of the mode word `hunt`, with EVENTS=1. Several folders are read as one run: one that missed a limit and the same
cells played again on fresh seeds. What is read goes by the kind of the match (hunt_match.py, `Kind`): by who plays in it, and by how far on
it began.

The limits are the tables of `Line` below. `baseline.md` ("Artifact Hunt") says why each is what it is; test_hunt_read.py holds the two
together. A line that must hold and has no case to be read from is no pass: the run is INCOMPLETE.
"""

from __future__ import annotations

import argparse
import enum
import itertools
import math
import pathlib
import re
import statistics
import sys
from dataclasses import dataclass
from typing import Any, Callable, Iterable, Iterator, NamedTuple, Sequence

from holder_read import long_ones
from hunt_match import CELL, Body, Carry, Kind, Match, Point, across, ground_angle

# No trap of the bots' lies nearer than this to where the artefact appears, metres (`traps/spot.rs`, ARTEFACT_KEEP_OUT_M) ...
ARTEFACT_KEEP_OUT_M = 5
# ... from the place chosen for it. It lands up to this far from there (`traps/guard.rs`, PROMISE_MARGIN_M).
LANDS_OFF_M = 0.71

# Who carries it is looked at once in so many ms, as the recorded matches' worlds showed people: a step.
STEP_MS = 5_000
STEP_MOST_MS = 7_000

# A bot that has had the artefact for longer, s, does not bring it home any more: people's longest carry took 67 s.
ENDLESS_S = 120

# Half of the match's clock (`match_time`, 900 s), ms.
HALF_TIME_MS = 450_000


class Part(NamedTuple):
    """A sum over what it is shared among: a match's part of a line."""

    num: float
    den: float

    @property
    def value(self) -> float | None:
        """None: nothing over nothing. Something over nothing is without end: a holder who never died."""
        if self.den:
            return self.num / self.den
        return math.inf if self.num else None


def share(cases: Iterable[bool]) -> Part:
    cases = list(cases)
    return Part(sum(cases), len(cases))


def mean(values: Iterable[float]) -> Part:
    values = list(values)
    return Part(sum(values), len(values))


def median(values: Iterable[float]) -> Part:
    values = list(values)
    return Part(statistics.median(values), 1) if values else Part(0, 0)


# --- the match


def held_keys(m: Match) -> Part:
    return Part(m.story["held_inputs"], 1)


def by_deliveries(m: Match) -> Part:
    return share([max(m.story["score"]) >= m.story["goal"]])


def behind_at_half_time_wins(m: Match) -> Part:
    """Whether the side with fewer deliveries at half time wins, sudden death included; no case: they were level then."""
    by_then = [r["won"]["team"] for r in m.story["story"]["rounds"] if r["won"] and r["won"]["at"] <= HALF_TIME_MS]
    ahead = by_then.count(0) - by_then.count(1)
    if ahead == 0:
        return share([])
    behind = 1 if ahead > 0 else 0
    result = m.story["result"]
    return share([result is not None and result["won"] == behind])


def sudden_death(m: Match) -> Part:
    return share([m.story["story"]["sudden_death"] is not None])


def draw(m: Match) -> Part:
    return share([m.story["result"] is not None and m.story["result"]["won"] is None])


def round_s(m: Match) -> Part:
    return median((r["won"]["at"] - r["from"]) / 1000 for r in m.story["story"]["rounds"] if r["won"] and r["from"] >= 0)


def undecided_round_s(m: Match) -> Part:
    """The round that the match's end cut."""
    played_ms = 1000 * m.story["played_s"]
    return mean((played_ms - r["from"]) / 1000 for r in m.story["story"]["rounds"] if r["won"] is None)


def deliveries(m: Match) -> Part:
    return Part(sum(carry.delivered for carry in m.carries), m.minutes / 10)


# --- the wait


def at_the_appearance(m: Match, holds: Callable[[Body], bool]) -> Part:
    """The share of the living bots for whom it `holds`, over every appearance."""
    worlds = [m.world_at(artefact["from"]) for artefact in m.seen_to_appear]
    return share(holds(body) for world in worlds if world for body in m.bots(world.living()).values())


def past_the_middle(m: Match) -> Part:
    return at_the_appearance(m, lambda body: math.dist(body.at, m.base(1 - body.team)) < math.dist(body.at, m.base(body.team)))


def near_their_base(m: Match) -> Part:
    return at_the_appearance(m, lambda body: math.dist(body.at, m.base(body.team)) <= 20)


def on_the_ground(m: Match) -> Part:
    return at_the_appearance(m, lambda body: min(across(body.at, point) for point in m.story["points"]) <= m.story["ground_m"])


def lives(m: Match, since: int, until: int) -> list[list[tuple[int, Point]]]:
    """Where each bot was in each life of its between the two times, a world at a time."""
    over: list[list[tuple[int, Point]]] = []
    going_on: dict[int, list[tuple[int, Point]]] = {}
    for world in m.between(since, until):
        for place, body in m.bots(world.bodies).items():
            if body.alive:
                going_on.setdefault(place, []).append((world.t, body.at))
            elif place in going_on:
                over.append(going_on.pop(place))
    return over + list(going_on.values())


def stays_s(life: Sequence[tuple[int, Point]]) -> float:
    """The seconds of it spent within 6 m of one place for 15 s or more."""
    total, first = 0.0, 0
    while first < len(life):
        last = first
        while last + 1 < len(life) and math.dist(life[last + 1][1], life[first][1]) <= 6:
            last += 1
        stay = (life[last][0] - life[first][0]) / 1000
        total += stay if stay >= 15 else 0
        first = last + 1
    return total


def in_stays(m: Match) -> Part:
    stays = living = 0.0
    for since, until in m.waits:
        for life in lives(m, since + 20_000, until + 1):
            stays += stays_s(life)
            living += (life[-1][0] - life[0][0]) / 1000
    return Part(stays, living)


def deaths_in_the_wait(m: Match) -> Part:
    """A minute that a bot lived: of people not everybody was in his match to its end."""
    died = sum(place != m.person and any(since <= t < until for since, until in m.waits) for t, place in m.deaths)
    lived_ms = 0
    for since, until in m.waits:
        for world, after in itertools.pairwise(m.between(since, until)):
            lived_ms += len(m.bots(world.living())) * (after.t - world.t)
    return Part(died, lived_ms / 60_000)


# --- the take


def first_take_s(m: Match) -> Part:
    first = {carry.artefact: carry for carry in reversed(m.carries)}
    taken = [(artefact["from"], first[k].since) for k, artefact in enumerate(m.artefacts) if k in first and artefact["from"] >= 0]
    return median((take - appeared) / 1000 for appeared, take in taken)


def untaken(m: Match) -> Part:
    """Of those that somebody could have had."""
    gone = (artefact for artefact in m.artefacts if artefact["gone"])
    return share(artefact["gone"]["how"] == "untaken" for artefact in gone if not m.out_of_reach_for_zones(artefact))


def out_of_reach_for_zones(m: Match) -> Part:
    """No case in a build that does not count it."""
    return share(m.out_of_reach_for_zones(artefact) for artefact in m.artefacts if m.story["lying"] is not None)


def seconds_a_match(m: Match, of: Callable[[dict[str, Any]], float]) -> Part:
    """The long ones of a time told for each spell in which it lay; no case in a build that does not count them."""
    return Part(long_ones(map(of, m.story["lying"])), 1) if m.story["lying"] is not None else Part(0, 0)


def offered_to_nobody_s(m: Match) -> Part:
    return seconds_a_match(m, lambda spell: spell["unoffered_s"] - spell["for_zones_s"])


def left_for_zones_s(m: Match) -> Part:
    return seconds_a_match(m, lambda spell: spell["for_zones_s"])


def taker_dies(m: Match) -> Part:
    return share(carry.how == "died" and carry.seconds <= 10 for carry in m.bots_carries if carry.how)


def taken_again_s(m: Match) -> Part:
    pairs = itertools.pairwise(m.carries)
    return median((after.since - before.until) / 1000 for before, after in pairs if after.artefact == before.artefact)


# --- the carrier and who hunts him


def delivered(m: Match) -> Part:
    return share(carry.delivered for carry in m.bots_carries if carry.how)


def endless_carries(m: Match) -> Part:
    """One still under way at the match's end too: such a one is in no other line."""
    played_ms = 1000 * m.story["played_s"]
    lasted = ((played_ms if carry.until is None else carry.until) - carry.since for carry in m.bots_carries)
    return Part(sum(ms > 1000 * ENDLESS_S for ms in lasted), 1)


def home_through_a_zone(m: Match) -> Part:
    return Part(sum(carry.delivered and carry.zones is not None for carry in m.bots_carries), 1)


def killed_by_a_zone(m: Match) -> Part:
    return Part(sum(carry.zones is not None and carry.zones.killed for carry in m.bots_carries), 1)


def hunter_ahead(m: Match) -> Part:
    """5 s after a take more than 45 m from the taker's base: whether an enemy is nearer to that base than he is."""

    def cases() -> Iterator[bool]:
        for carry in m.carries:
            home = m.base(carry.team)
            then = next((seen for seen in m.carried(carry) if seen[0].t >= carry.since + 5_000), None)
            if then is None or math.dist(carry.lay, home) <= 45:
                continue
            world, his = then
            enemies = m.bots(world.living(1 - carry.team)).values()
            yield any(math.dist(enemy.at, home) < math.dist(his.at, home) for enemy in enemies)

    return share(cases())


def carrier_stuck(m: Match) -> Part:
    """Whether he means to walk and stays within a metre for more than 5 s."""

    def stuck(carry: Carry) -> bool:
        stands: tuple[int, Point] | None = None
        for world, body in m.carried(carry):
            if not body.walks:
                stands = None
            elif stands is None or math.dist(body.at, stands[1]) > 1:
                stands = (world.t, body.at)
            elif world.t - stands[0] > 5_000:
                return True
        return False

    return share(stuck(carry) for carry in m.bots_carries)


def base_camped(m: Match) -> Part:
    """Whether an enemy is within 20 m of the carrier's base while he is more than 40 m from it."""

    def camped(carry: Carry) -> bool:
        home = m.base(carry.team)
        return any(
            math.dist(enemy.at, home) <= 20
            for world, his in m.carried(carry)
            if math.dist(his.at, home) > 40
            for enemy in m.bots(world.living(1 - carry.team)).values()
        )

    return share(camped(carry) for carry in m.carries)


def escorts_ahead(m: Match) -> Part:
    """Mates within 30 m of a bot that carries it and ahead of him, his side having four or more alive."""

    def ahead(carry: Carry) -> Iterator[int]:
        for world, his in m.carried(carry):
            side = world.living(carry.team)
            if len(side) < 4:
                continue
            angles = (
                ground_angle(his.at, m.base(carry.team), mate.at)
                for place, mate in side.items()
                if place != carry.by and math.dist(mate.at, his.at) <= 30
            )
            yield sum(angle is not None and angle < 60 for angle in angles)

    return mean(count for carry in m.bots_carries for count in ahead(carry))


def hunters_together(m: Match) -> Part:
    """Whether two of the bots sent to cut him off are within 6 m of each other for 5 s. While he stays or is late they are sent to him, and not
    to posts apart."""

    def together(carry: Carry) -> bool:
        since: dict[tuple[int, int], int] = {}
        gone_for = m.gone_for(carry)
        for world, _ in m.carried(carry):
            others = {} if world.t in gone_for else m.bots(world.living(1 - carry.team))
            sent = {place: body for place, body in others.items() if body.play == "Intercept"}
            near = [pair for pair in itertools.combinations(sorted(sent), 2) if math.dist(*(sent[place].at for place in pair)) <= 6]
            since = {pair: since.get(pair, world.t) for pair in near}
            if any(world.t - first >= 5_000 for first in since.values()):
                return True
        return False

    return share(together(carry) for carry in m.carries)


def trail(m: Match, carry: Carry) -> list[tuple[int, Point]]:
    """Where he took it, and where the worlds had him with it."""
    return [(carry.since, carry.lay), *((world.t, body.at) for world, body in m.carried(carry))]


def way_m(walked: Sequence[tuple[int, Point]]) -> float:
    return sum(math.dist(before[1], after[1]) for before, after in itertools.pairwise(walked))


def over_the_straight_line(m: Match, carries: Iterable[Carry]) -> Part:
    """The way over the straight line between a carry's ends, of those 20 m apart and more."""
    walks = (trail(m, carry) for carry in carries)
    straight = ((walked, math.dist(walked[0][1], walked[-1][1])) for walked in walks)
    return median(way_m(walked) / line for walked, line in straight if line >= 20)


def bots_way(m: Match) -> Part:
    return over_the_straight_line(m, m.bots_carries)


def hunter_behind_m(m: Match) -> Part:
    """Where a carrier fell: how far the nearest enemy behind him was."""

    def cases() -> Iterator[float]:
        for carry in m.carries:
            seen = list(m.carried(carry))
            if carry.how != "died" or not seen:
                continue
            world, his = seen[-1]
            enemies = world.living(1 - carry.team).values()
            behind = [e for e in enemies if (ground_angle(his.at, m.base(carry.team), e.at) or 0) > 120]
            if behind:
                yield min(math.dist(e.at, his.at) for e in behind)

    return median(cases())


# --- lives, waves and traps


def dies_fresh(m: Match) -> Part:
    """Of the bots a wave brought back, those who fell within 10 s."""
    back = [r for r in m.story["story"]["returns"] if r["by"] != m.person]
    return share(any(place == r["by"] and 0 < t - r["wave"] <= 10_000 for t, place in m.deaths) for r in back)


def wave_walks_s(m: Match) -> Part:
    """From a wave to the first step of the last bot it brought back; one who fell before his first step is left out."""
    waves: dict[int, int] = {}
    for r in m.story["story"]["returns"]:
        if r["by"] != m.person and r["walks"] is not None:
            waves[r["wave"]] = max(waves.get(r["wave"], 0), r["walks"] - r["wave"])
    return mean(last / 1000 for last in waves.values())


def traps_in_the_way(m: Match) -> Part:
    """Bots' traps where the bots lay none: by a base or by a place where the artefact appears."""
    kept = [(base, m.story["base_keep_m"]) for base in m.story["bases"]] + [(point, ARTEFACT_KEEP_OUT_M) for point in m.story["points"]]
    laid = [at for placer, at in m.traps if placer != m.person]
    return Part(sum(any(across(at, place) < clear - LANDS_OFF_M for place, clear in kept) for at in laid), 1)


# --- the model player


def persons_speed(m: Match) -> Part:
    """Over a whole carry, of those of 8 s and more, m/s."""
    walks = (trail(m, carry) for carry in m.persons_carries)
    timed = ((walked, (walked[-1][0] - walked[0][0]) / 1000) for walked in walks)
    return median(way_m(walked) / seconds for walked, seconds in timed if seconds >= 8)


def persons_way(m: Match) -> Part:
    return over_the_straight_line(m, m.persons_carries)


def steps(seen: Iterable[tuple[int, Any]]) -> Iterator[tuple[tuple[int, Any], tuple[int, Any]]]:
    """The pairs of moments a step apart ([`STEP_MS`])."""
    last = None
    for moment in seen:
        if last is not None and moment[0] - last[0] < STEP_MS:
            continue
        if last is not None and moment[0] - last[0] <= STEP_MOST_MS:
            yield last, moment
        last = moment


def persons_standing(m: Match) -> Part:
    """Steps with it under 0.4 m/s."""
    trails = ([(world.t, body.at) for world, body in m.carried(carry)] for carry in m.persons_carries)
    pairs = (pair for trail in trails for pair in steps(trail))
    return share(math.dist(before[1], after[1]) / (after[0] - before[0]) * 1000 < 0.4 for before, after in pairs)


def persons_shots(m: Match) -> Part:
    """Steps with it in which he fired."""

    def cases() -> Iterator[bool]:
        for carry in m.persons_carries:
            until = math.inf if carry.until is None else carry.until
            fired = [(t, shots) for t, place, shots in m.shots if place == carry.by and carry.since <= t < until]
            yield from (after[1] > before[1] for before, after in steps(fired))

    return share(cases())


def persons_deliveries(m: Match) -> Part:
    return share(carry.delivered for carry in m.persons_carries if carry.how)


def persons_deaths(m: Match) -> Part:
    return Part(sum(place == m.person for _, place in m.deaths), m.minutes)


def person_dies_once_in_s(m: Match) -> Part:
    """The seconds he had it over his deaths with it."""
    until_end = m.story["played_s"] * 1000
    held = sum((until_end if carry.until is None else carry.until) - carry.since for carry in m.persons_carries)
    return Part(held / 1000, sum(carry.how == "died" for carry in m.persons_carries))


def won_by_keeping_it(m: Match) -> Part:
    """Whether his side won by the clock while he had it."""
    result = m.story["result"]
    has_it = any(carry.until is None for carry in m.persons_carries)
    won = result is not None and result["why"] == "time out" and result["won"] == m.story["teams"][m.person]
    return share([won and has_it])


# --- the limits


class Over(enum.Enum):
    """How the matches' parts become a run's value."""

    MATCHES = "mean of the matches"
    CASES = "all cases together"
    WORST = "the greatest of the matches"


@dataclass(frozen=True)
class Line:
    """A number of a run and the limits it is held to, both within it."""

    name: str
    unit: str
    part: Callable[[Match], Part]
    low: float | None = None
    high: float | None = None
    # The run fails by it; the others are told, and a miss of theirs is a decision.
    must: bool = False
    over: Over = Over.MATCHES

    def limit(self) -> str:
        low, high = (None if bound is None else show(bound, self.unit) for bound in (self.low, self.high))
        if low is None:
            return "-" if high is None else f"at most {high}"
        return f"at least {low}" if high is None else f"{low} to {high}"

    def read(self, matches: Sequence[Match]) -> Reading:
        parts = [part for part in map(self.part, matches) if part.value is not None]
        match self.over:
            case Over.CASES:
                value = Part(sum(part.num for part in parts), sum(part.den for part in parts)).value
            case Over.MATCHES:
                value = statistics.fmean(part.value for part in parts) if parts else None
            case Over.WORST:
                value = max((part.value for part in parts), default=None)
        return Reading(self, value, len(parts), sum(part.den for part in parts))


class State(enum.Enum):
    OK = "ok"
    MISS = "MISS"
    NO_CASE = "no case"
    TOLD = ""


@dataclass(frozen=True)
class Reading:
    line: Line
    value: float | None
    matches: int
    cases: float

    @property
    def state(self) -> State:
        if self.line.low is None and self.line.high is None:
            return State.TOLD
        if self.value is None:
            return State.NO_CASE
        low = -math.inf if self.line.low is None else self.line.low
        high = math.inf if self.line.high is None else self.line.high
        return State.OK if low <= self.value <= high else State.MISS


def show(value: float, unit: str) -> str:
    return f"{100 * value:.0f} %" if unit == "%" else f"{value:g} {unit}".rstrip()


# The model carrier's floor goes by the bots' level: they hunt as well as they can at every one, and aim better at the top.
CARRIES_HOME_AT_LEAST = {"4-5": 0.33, "9-10": 0.25, "13-15": 0.15}

WHOLE = (
    Line("keys and turns a bot is given in a round's fade and countdown", "", held_keys, high=0, must=True),
    Line("matches won with five deliveries", "%", by_deliveries),
    Line("matches that the side behind at half time wins", "%", behind_at_half_time_wins, high=0.33),
    Line("matches that come to sudden death", "%", sudden_death, high=0.35, must=True),
    Line("matches that end in a draw", "%", draw, high=0.10),
    Line("a round, from its start to its delivery", "s", round_s, high=196, must=True),
    Line("the longest round that a match's end cut", "s", undecided_round_s, over=Over.WORST),
    Line("artefacts delivered in 10 minutes", "", deliveries, low=2.5),
    Line("at the appearance: bots past the middle", "%", past_the_middle, low=0.30, high=0.50),
    Line("at the appearance: bots within 20 m of their base", "%", near_their_base, high=0.19),
    Line("at the appearance: bots on the ground of a point", "%", on_the_ground, low=0.35, high=0.65),
    Line("the wait from 20 s on: a bot's time in stays of 15 s within 6 m", "%", in_stays, high=0.25),
    Line("the wait: deaths in a minute that a bot lives", "", deaths_in_the_wait, low=0.45, high=1.0),
    Line("from the appearance to the first take", "s", first_take_s, low=9.5, high=16.6),
    Line("it lies and is offered to no bot of a side that has one near", "s", offered_to_nobody_s, high=0, must=True),
    Line("it lies and zones keep every bot near from it", "s", left_for_zones_s),
    Line("artefacts nobody takes", "%", untaken, high=0.05),
    Line("artefacts that zones put out of every bot's reach", "%", out_of_reach_for_zones),
    Line("takers dead within 10 s", "%", taker_dies, high=0.39),
    Line("until a dropped one is taken again", "s", taken_again_s, high=10),
    Line("bots' carries that end in a delivery", "%", delivered, low=0.33, high=0.62, must=True),
    Line("bots' carries longer than two minutes, a match", "", endless_carries, high=0, must=True),
    Line("bots' deliveries through a zone that hurt the carrier, a match", "", home_through_a_zone),
    Line("bots a zone killed with it, a match", "", killed_by_a_zone),
    Line("5 s after a far take: an enemy nearer to the taker's base than he is", "%", hunter_ahead, low=0.60),
    Line("carries with an enemy at the base while its carrier is far off", "%", base_camped, high=0.05),
    Line("carries with two of the bots sent to cut him off side by side", "%", hunters_together, high=0.10),
    Line("mates ahead of a bot that carries it", "", escorts_ahead, low=0.5),
    Line("carries with the carrier stuck for 5 s", "%", carrier_stuck, high=0.02, must=True),
    Line("a bot's way with it over the straight line", "", bots_way),
    Line("where a carrier falls: the nearest enemy behind him", "m", hunter_behind_m),
    Line("lives ended within 10 s of a wave", "%", dies_fresh, high=0.15),
    Line("from a wave to its last bot's first step", "s", wave_walks_s, high=1.0),
    Line("bots' traps by a base or by a point", "", traps_in_the_way, high=0, must=True),
)

LATE = (Line("matches that end in a draw, begun level near the end", "%", draw, high=0.25, must=True),)

HOLDER = (
    Line("he dies with it once in", "s", person_dies_once_in_s, high=25, must=True, over=Over.CASES),
    Line("matches his side wins by the clock while he has it", "%", won_by_keeping_it, high=0.10, must=True),
)


def carrier_lines(tier: str) -> tuple[Line, ...]:
    """The model carrier's, against bots of `tier`. His own four numbers come first: one who does not carry as people do measures nothing."""
    return (
        Line("his speed with it", "m/s", persons_speed, low=2.5, high=3.1, must=True),
        Line("his way with it over the straight line", "", persons_way, high=1.3, must=True),
        Line("his steps with it that he stands", "%", persons_standing, high=0.05, must=True, over=Over.CASES),
        Line("his steps with it that he shoots in", "%", persons_shots, low=0.05, high=0.12, must=True, over=Over.CASES),
        Line(
            f"his carries that end in a delivery, bots of {tier}", "%", persons_deliveries,
            low=CARRIES_HOME_AT_LEAST.get(tier), high=0.62, over=Over.CASES,
        ),
        Line("his deaths a minute", "", persons_deaths, low=0.5, high=1.3),
    )


def rounds_won(tested: dict[str, int]) -> Line:
    """The rounds won by the side with the change, which it is worth its place from: the bots who cut the carrier off, on one side alone."""

    def part(m: Match) -> Part:
        won = [r["won"]["team"] for r in m.story["story"]["rounds"] if r["won"]]
        return share(team == tested[m.arm] for team in won)

    return Line("rounds won by the side that has the change", "%", part, low=0.60, must=True, over=Over.CASES)


def lines_of(kind: Kind, tier: str, tested: dict[str, int] | None) -> tuple[Line, ...]:
    match kind:
        case Kind.HEAD_TO_HEAD:
            return (rounds_won(tested),)
        case Kind.CARRIER:
            return carrier_lines(tier)
        case Kind.HOLDER:
            return HOLDER
        case Kind.LATE:
            return LATE
        case Kind.WHOLE:
            return WHOLE


def pace(matches: Sequence[Match]) -> list[str]:
    """How the matches went on each map: whether one runs dry, or is over in ten minutes."""

    def map_of(m: Match) -> str:
        return m.story["map"].rsplit("-", 1)[0]

    out = [f"  {'map':18} {'deliveries':>10} {'minutes':>8}  each match"]
    for name, on_it in itertools.groupby(sorted(matches, key=map_of), key=map_of):
        played = list(on_it)
        delivered = statistics.fmean(sum(m.story["score"]) for m in played)
        ends = ", ".join(f"{m.story['score'][0]}:{m.story['score'][1]} in {m.minutes:.1f}" for m in played)
        out.append(f"  {name:18} {delivered:10.1f} {statistics.fmean(m.minutes for m in played):8.1f}  {ends}")
    return out


def verdict(readings: Iterable[Reading]) -> str:
    must = [reading for reading in readings if reading.line.must]
    if missed := [r.line.name for r in must if r.state is State.MISS]:
        return "MISS: " + "; ".join(missed)
    if unread := [r.line.name for r in must if r.state is State.NO_CASE]:
        return "INCOMPLETE, no case of: " + "; ".join(unread)
    return "PASS"


def report(matches: Sequence[Match], tested: dict[str, int] | None) -> list[str]:
    """Every kind of match read for itself; the model carrier's by the bots' level too."""

    def group(m: Match) -> tuple[Kind, str]:
        kind = Kind.HEAD_TO_HEAD if tested else m.kind
        return kind, m.story["tier"] if kind is Kind.CARRIER else ""

    out: list[str] = []
    for kind, tier in dict.fromkeys(map(group, matches)):
        of_kind = [m for m in matches if group(m) == (kind, tier)]
        readings = [line.read(of_kind) for line in lines_of(kind, tier, tested)]
        out.append(f"hunt, {kind.value}: {len(of_kind)} matches")
        out.append(f"  {'':68} {'value':>9}  {'limit':18} {'matches':>7} {'over':>7}")
        for r in readings:
            value = "-" if r.value is None else show(round(r.value, 2), r.line.unit)
            word = r.state.value if r.line.must or r.state is not State.MISS else "missed, to decide"
            out.append(f"  {r.line.name:68} {value:>9}  {r.line.limit():18} {r.matches:7} {r.cases:7.0f}  {word}".rstrip())
        if kind is Kind.WHOLE:
            out += pace(of_kind)
        out.append(f"hunt verdict, {kind.value}{f', bots of {tier}' if tier else ''}: {verdict(readings)}")
    return out


def parse_tested(text: str) -> dict[str, int]:
    if not (found := re.fullmatch(r"A=([01]),B=([01])", text)) or found[1] == found[2]:
        raise argparse.ArgumentTypeError(f"{text!r}: the side with the change in each arm, A=0,B=1 or A=1,B=0")
    return {"A": int(found[1]), "B": int(found[2])}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("run_dir", type=pathlib.Path, nargs="+")
    parser.add_argument("--tested", type=parse_tested, help="a head-to-head: the side with the change in each arm, A=0,B=1")
    args = parser.parse_args(argv)
    logs = [log for folder in args.run_dir for log in sorted(folder.iterdir()) if CELL.match(log.name)]
    read = {log: Match.read(log) for log in logs}
    if unread := [log.name for log, match in read.items() if match is None]:
        print(f"no story in {len(unread)} logs: {', '.join(unread)}")
    matches = [match for match in read.values() if match]
    print("\n".join(report(matches, args.tested)) if matches else "hunt verdict: NO-DATA")
    return 0


if __name__ == "__main__":
    sys.exit(main())
