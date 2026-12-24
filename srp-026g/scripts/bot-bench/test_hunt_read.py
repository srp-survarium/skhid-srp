"""Tests of hunt_read.py and hunt_match.py: each limit of Artifact Hunt read from made-up matches (no game data or compiled binaries)."""

from __future__ import annotations

import contextlib
import io
import json
import pathlib
import tempfile
import unittest
from typing import Any, Callable, Iterable

import hunt_match
import hunt_read
from hunt_match import Kind, Match
from hunt_read import Line, State

HERE = pathlib.Path(__file__).resolve().parent
BASES = [[-60.0, 0.0, 0.0], [60.0, 0.0, 0.0]]
POINT = [0.0, 0.0, 0.0]
TABLES = {
    Kind.WHOLE: hunt_read.WHOLE,
    Kind.LATE: hunt_read.LATE,
    Kind.HOLDER: hunt_read.HOLDER,
    Kind.CARRIER: hunt_read.carrier_lines("13-15"),
    Kind.HEAD_TO_HEAD: (hunt_read.rounds_won({"A": 0, "B": 1}),),
}


def ended(at: int, how: str, lies: list[float] | None = None) -> dict[str, Any]:
    return {"at": at, "how": how, "lies": lies}


def carry(by: int, since: int, end: dict[str, Any] | None, lay: list[float] = POINT, artefact: int = 0,
          zones: dict[str, Any] | None = None) -> dict[str, Any]:
    return {"artefact": artefact, "by": by, "from": since, "lay": lay, "end": end, "zones": zones}


def artefact(since: int, gone: tuple[int, str] | None) -> dict[str, Any]:
    return {"from": since, "lies": POINT, "gone": gone and {"at": gone[0], "how": gone[1]}}


def played_round(since: int, won: tuple[int, int] | None) -> dict[str, Any]:
    return {"from": since, "won": won and {"at": won[0], "team": won[1]}}


def story(told: dict[str, Any] | None = None, **changes: Any) -> dict[str, Any]:
    """Two a side, one round from 0 to a delivery of team 0 at 100 s; `told` changes the story's own rows."""
    rows = {
        "rounds": [played_round(0, (100_000, 0))],
        "appearances": [artefact(60_000, (100_000, "delivered"))],
        "carries": [carry(0, 70_000, ended(100_000, "delivered"))],
        "returns": [],
        "sudden_death": None,
    }
    return {
        "map": "level_01/day-2v2", "seed": 1, "tier": "13-15", "played_s": 600, "teams": [0, 0, 1, 1], "human": None, "holder": None,
        "points": [POINT], "ground_m": 25.0, "bases": BASES, "base_keep_m": 20.0, "goal": 5, "score": [5, 1], "result": {"won": 0, "why": "collected", "at": 600_000},
        "held_inputs": 0, "lying": [], "story": rows | (told or {}),
    } | changes


# Where everybody is who is not told otherwise: far from every place of the map that a line looks at.
AWAY = (0.0, 500.0)


def world(t: int, at: dict[int, tuple[float, float]], teams: Iterable[int] = (0, 0, 1, 1), dead: Iterable[int] = (),
          plays: dict[int, str] | None = None, walks: Iterable[int] = ()) -> dict[str, Any]:
    """A world's row, by the columns of `BenchEvents::world`; `at` on the ground."""
    bodies = [
        [place, team, place not in dead, *at.get(place, AWAY), 0.0, (plays or {}).get(place), False, place in walks, False, None, 0.0]
        for place, team in enumerate(teams)
    ]
    return {"t": t, "w": bodies}


def match(rows: Iterable[dict[str, Any]] = (), told: dict[str, Any] | None = None, arm: str = "A", **changes: Any) -> Match:
    return Match.of(arm, "hunt-m1-s1", story(told, **changes), rows)


def line(name: str) -> Line:
    return next(line for table in TABLES.values() for line in table if line.name.startswith(name))


class HuntReadTest(unittest.TestCase):
    def value(self, name: str, *matches: Match) -> float | None:
        return line(name).read(matches).value


class Tables(HuntReadTest):
    def test_baseline_has_every_limit_as_it_is_read(self) -> None:
        text = (HERE / "baseline.md").read_text(encoding="utf-8")
        section = text[text.index("# Artifact Hunt") :]
        rows = [[part.strip() for part in row.strip("|").split("|")] for row in section.splitlines() if row.startswith("| ")]
        written = [(name, limit, must == "yes") for name, limit, must, *_ in rows if name != "line"]
        self.assertEqual(written, [(line.name, line.limit(), line.must) for table in TABLES.values() for line in table])

    def test_the_carriers_floor_goes_by_the_bots_level(self) -> None:
        floors = {tier: hunt_read.carrier_lines(tier)[4].low for tier in ("4-5", "9-10", "13-15", "6")}
        self.assertEqual(floors, {"4-5": 0.33, "9-10": 0.25, "13-15": 0.15, "6": None})


class TheMatch(HuntReadTest):
    def test_how_matches_end(self) -> None:
        five, clock, level = (
            match(),
            match(score=[3, 2], result={"won": 0, "why": "time out", "at": 900_000}),
            match({}, {"sudden_death": 900_000}, score=[2, 2], result={"won": None, "why": "time out", "at": 1_080_000}),
        )
        self.assertAlmostEqual(self.value("matches won with five deliveries", five, clock, level), 1 / 3)
        self.assertAlmostEqual(self.value("matches that come to sudden death", five, clock, level), 1 / 3)
        self.assertAlmostEqual(self.value("matches that end in a draw", five, clock, level), 1 / 3)

    def test_the_side_behind_at_half_time_wins(self) -> None:
        def won_by(winner: int | None, *deliveries: tuple[int, int]) -> Match:
            result = {"won": winner, "why": "time out", "at": 900_000}
            return match(told={"rounds": [played_round(at - 90_000, (at, team)) for at, team in deliveries]}, result=result)

        ahead_early = ((100_000, 0), (450_000, 0), (450_001, 1), (600_000, 1), (700_000, 1))
        name = "matches that the side behind at half time wins"
        self.assertEqual(self.value(name, won_by(1, *ahead_early)), 1)
        self.assertEqual(self.value(name, won_by(0, *ahead_early)), 0)
        self.assertEqual(self.value(name, won_by(None, *ahead_early)), 0, "a draw is no win")
        self.assertIsNone(self.value(name, won_by(1, (100_000, 0), (200_000, 1), (600_000, 1))), "level at half time")

    def test_a_rounds_length_is_the_median_of_a_match_and_the_mean_of_the_matches(self) -> None:
        rounds = [played_round(0, (100_000, 0)), played_round(110_000, (230_000, 1)), played_round(240_000, (540_000, 0)), played_round(550_000, None)]
        self.assertEqual(self.value("a round,", match(told={"rounds": rounds})), 120)
        self.assertEqual(self.value("a round,", match(told={"rounds": rounds}), match()), 110)

    def test_the_longest_round_that_the_end_cut(self) -> None:
        cut = [match(told={"rounds": [played_round(0, (100_000, 0)), played_round(since, None)]}) for since in (400_000, 550_000)]
        self.assertEqual(self.value("the longest round", *cut, match()), 200)
        self.assertIsNone(self.value("the longest round", match()))

    def test_one_key_while_the_players_stand_is_a_miss(self) -> None:
        self.assertIs(line("keys and turns").read([match(), match()]).state, State.OK)
        self.assertIs(line("keys and turns").read([match(held_inputs=1), match()]).state, State.MISS)

    def test_the_kinds(self) -> None:
        self.assertIs(match().kind, Kind.WHOLE)
        self.assertIs(match(human=3).kind, Kind.CARRIER)
        self.assertIs(match(human=3, holder=3).kind, Kind.HOLDER)
        self.assertIs(match(told={"rounds": [played_round(-90_000, None)]}).kind, Kind.LATE)


class TheWait(HuntReadTest):
    def test_who_is_where_at_the_appearance(self) -> None:
        # Of four, one is past the middle, one at his base, two near the point, and the dead one is nowhere.
        bodies = {0: (10.0, 0.0), 1: (-50.0, 0.0), 2: (20.0, 0.0), 3: (-10.0, 0.0)}
        seen = match([world(58_000, {}), world(60_400, bodies, dead=[3]), world(62_000, {})])
        self.assertAlmostEqual(self.value("at the appearance: bots past the middle", seen), 1 / 3)
        self.assertAlmostEqual(self.value("at the appearance: bots within 20 m of their base", seen), 1 / 3)
        self.assertAlmostEqual(self.value("at the appearance: bots on the ground of a point", seen), 2 / 3)
        self.assertIsNone(self.value("at the appearance: bots past", match([world(57_000, bodies)])), "no world is near")

    def test_a_stay_is_fifteen_seconds_within_six_metres_from_twenty_seconds_on(self) -> None:
        def trail(place: int, t: int) -> tuple[float, float]:
            # 0 stands from 30 s to 50 s, 1 for a moment at a time, 2 walks, 3 stood in the first twenty seconds alone.
            walks = (t / 1000 * 3.0, 0.0)
            return {0: (0.0, 0.0) if 30_000 <= t <= 50_000 else walks, 3: (0.0, 0.0) if t <= 20_000 else walks}.get(place, walks)

        rows = [world(t, {place: trail(place, t) for place in range(4)}) for t in range(0, 61_000, 1_000)]
        self.assertAlmostEqual(self.value("the wait from 20 s on", match(rows)), 20 / 160)
        # A death between two places is two lives, and neither stood for so long.
        rows = [world(t, {}, dead=range(4) if t == 40_000 else ()) for t in range(26_000, 54_000, 1_000)]
        waits = {"appearances": [artefact(54_000, None)]}
        self.assertEqual(self.value("the wait from 20 s on", match(rows, waits)), 0)

    def test_a_wait_begins_with_the_round_or_when_the_last_one_went(self) -> None:
        told = {
            "rounds": [played_round(0, (300_000, 0)), played_round(309_000, None)],
            "appearances": [artefact(60_000, (180_000, "untaken")), artefact(240_000, (300_000, "delivered")), artefact(370_000, None)],
        }
        kills = [{"t": 10_000, "kill": [1, 2]}, {"t": 100_000, "kill": [1, 2]}, {"t": 200_000, "kill": [2, 0]}]
        waited = match([*kills, *(world(t, {}, dead=[2] if t in (20_000, 30_000) else ()) for t in range(0, 371_000, 10_000))], told)
        self.assertEqual(waited.waits, [(0, 60_000), (180_000, 240_000), (309_000, 370_000)])
        self.assertAlmostEqual(self.value("the wait: deaths", waited), 2 / ((3 * 4 * 50 - 20) / 60), msg="one of the four is dead for 20 s")
        self.assertEqual(self.value("artefacts nobody takes", waited), 0.5)

    def test_one_that_lay_before_the_match_began_is_no_case(self) -> None:
        late = match(told={"rounds": [played_round(-90_000, None)], "appearances": [artefact(-5_000, None)], "carries": [carry(0, 3_000, None)]})
        self.assertEqual(late.waits, [])
        self.assertIsNone(self.value("from the appearance to the first take", late))


class TheTake(HuntReadTest):
    def test_the_first_take_and_the_next(self) -> None:
        told = {"carries": [
            carry(0, 72_000, ended(80_000, "died", POINT)), carry(2, 84_000, ended(95_000, "dropped", POINT)),
            carry(1, 97_000, ended(100_000, "delivered")),
        ]}
        self.assertEqual(self.value("from the appearance to the first take", match(told=told)), 12)
        self.assertEqual(self.value("until a dropped one", match(told=told)), 3)
        self.assertAlmostEqual(self.value("takers dead", match(told=told)), 1 / 3)
        self.assertAlmostEqual(self.value("bots' carries", match(told=told)), 1 / 3)
        self.assertEqual(self.value("bots' carries", match(told=told, human=0)), 0.5, "the model player's are not the bots'")

    def test_seconds_nobody_is_sent(self) -> None:
        def lay(*spells: tuple[float, float]) -> Match:
            return match(lying=[{"unoffered_s": unoffered, "for_zones_s": for_zones} for unoffered, for_zones in spells])

        self.assertEqual(self.value("it lies and is offered", lay((11.5, 0), (0, 0), (20, 0))), 31.5)
        self.assertEqual(self.value("it lies and is offered", lay(*[(9, 0)] * 3)), 0, "the one sent died, and his mates were not asked yet")
        self.assertEqual(self.value("it lies and is offered", lay((40, 35), (60, 45))), 15)
        self.assertEqual(self.value("it lies and zones", lay((40, 35), (60, 45), (9, 9))), 80)
        reading = line("it lies and is offered").read([match(lying=None)])
        self.assertIs(reading.state, State.NO_CASE, "a build that does not count it")


    def test_one_that_zones_put_out_of_reach_is_not_left_untaken(self) -> None:
        def gone(*spells: tuple[float, bool]) -> Match:
            told = {"appearances": [artefact(60_000, (180_000, "untaken")), artefact(240_000, (300_000, "delivered"))]}
            return match(told=told, lying=[{"from_s": since, "out_of_reach_for_zones": out} for since, out in spells])

        self.assertEqual(self.value("artefacts nobody takes", gone((60.0, False), (240.0, False))), 0.5)
        self.assertEqual(self.value("artefacts nobody takes", gone((60.1, True), (240.0, False))), 0)
        self.assertEqual(self.value("artefacts that zones put", gone((60.1, True), (240.0, False))), 0.5)
        self.assertEqual(self.value("artefacts that zones put", gone((90.0, True))), 0, "where somebody dropped it, not where it appeared")
        self.assertIsNone(self.value("artefacts that zones put", match(lying=None)), "a build that does not count it")


class TheHunt(HuntReadTest):
    def walk(self, others: dict[int, tuple[float, float]], **kinds: Any) -> list[dict[str, Any]]:
        """Place 0 carries it home from the point at 2 m/s, thirty seconds, the others standing."""
        return [world(70_000 + 1_000 * s, {0: (-2.0 * s, 0.0)} | others, **kinds) for s in range(30)]

    def test_an_enemy_ahead_five_seconds_after_a_far_take(self) -> None:
        self.assertEqual(self.value("5 s after", match(self.walk({2: (-30.0, 0.0)}))), 1)
        self.assertEqual(self.value("5 s after", match(self.walk({2: (5.0, 0.0)}))), 0)
        self.assertIsNone(self.value("5 s after", match(self.walk({2: (-30.0, 0.0)})[:4], {"carries": [carry(0, 70_000, ended(74_000, "died", POINT))]})))
        near = {"carries": [carry(0, 70_000, ended(100_000, "delivered"), lay=[-20.0, 0.0, 0.0])]}
        self.assertIsNone(self.value("5 s after", match(self.walk({2: (-30.0, 0.0)}), near)))

    def test_an_enemy_at_the_base_while_the_carrier_is_far_off(self) -> None:
        self.assertEqual(self.value("carries with an enemy at the base", match(self.walk({2: (-60.0, 15.0)}))), 1)
        self.assertEqual(self.value("carries with an enemy at the base", match(self.walk({2: (-60.0, 25.0), 1: (-60.0, 0.0)}))), 0)
        # He came when the carrier was near.
        rows = [world(70_000 + 1_000 * s, {0: (-2.0 * s, 0.0), 2: (-60.0, 0.0) if s >= 10 else AWAY}) for s in range(30)]
        self.assertEqual(self.value("carries with an enemy at the base", match(rows)), 0)

    def test_a_carrier_in_a_zone(self) -> None:
        hurt, killed = {"ms": 3_000, "killed": False}, {"ms": 4_000, "killed": True}
        told = {"carries": [
            carry(0, 70_000, ended(80_000, "died", POINT), zones=killed), carry(1, 84_000, ended(90_000, "died", POINT), zones=hurt),
            carry(2, 92_000, ended(120_000, "delivered"), zones=hurt),
        ]}
        self.assertEqual(self.value("bots' deliveries through a zone", match(told=told), match()), 0.5)
        self.assertEqual(self.value("bots a zone killed", match(told=told), match()), 0.5)
        self.assertEqual(self.value("bots a zone killed", match(told=told, human=0)), 0)

    def test_a_carry_without_an_end(self) -> None:
        def carried(since: int, end: dict[str, Any] | None, **changes: Any) -> State:
            return line("bots' carries longer").read([match(told={"carries": [carry(0, since, end)]}, **changes), match()]).state

        self.assertIs(carried(400_000, ended(521_000, "delivered")), State.MISS)
        self.assertIs(carried(400_000, ended(520_000, "delivered")), State.OK)
        self.assertIs(carried(470_000, None), State.MISS, "he has it still as the match ends")
        self.assertIs(carried(470_000, None, human=0), State.OK, "the model player's are his own")

    def test_a_carrier_who_stays_or_is_late(self) -> None:
        def gone_for(at: Callable[[int], tuple[float, float]]) -> set[int]:
            m = match([world(70_000 + 1_000 * s, {0: at(s)}) for s in range(30)])
            return {(t - 70_000) // 1_000 for t in m.gone_for(m.carries[0])}

        self.assertEqual(gone_for(lambda s: (-2.0 * s, 0.0)), set())
        self.assertEqual(gone_for(lambda s: (-2.0 * min(s, 4), 0.0)), set(range(12, 30)), "within 5 m of where he stands for 10 s")
        self.assertEqual(gone_for(lambda s: (0.0, 8.0 * (s % 2))), set(range(15, 30)), "from side to side of a room: late before he stays")
        self.assertEqual(gone_for(lambda s: (2.0 * s, 0.0)), set(range(15, 30)), "he walks the other way")

    def test_two_hunters_side_by_side(self) -> None:
        both = {2: "Intercept", 3: "Intercept"}
        beside, apart = {2: (-40.0, 0.0), 3: (-40.0, 5.0)}, {2: (-40.0, 0.0), 3: (-40.0, 9.0)}
        self.assertEqual(self.value("carries with two", match(self.walk(beside, plays=both))), 1)
        self.assertEqual(self.value("carries with two", match(self.walk(apart, plays=both))), 0)
        self.assertEqual(self.value("carries with two", match(self.walk(beside, plays={2: "Intercept", 3: "Roam"}))), 0)
        # Where he stays they come at him together.
        rows = [world(70_000 + 1_000 * s, {0: (-2.0 * min(s, 4), 0.0)} | (beside if s >= 14 else apart), plays=both) for s in range(30)]
        self.assertEqual(self.value("carries with two", match(rows)), 0)
        # Side by side every other second is not for five.
        rows = [world(70_000 + 1_000 * s, beside if s % 2 else apart, plays=both) for s in range(30)]
        self.assertEqual(self.value("carries with two", match(rows)), 0)

    def test_mates_ahead_count_with_four_alive(self) -> None:
        def ahead(places: int, **changes: Any) -> float | None:
            teams = [0] * places + [1]
            rows = [world(70_000, {0: (0.0, 0.0), 1: (-20.0, 5.0), 2: (15.0, 0.0), 3: (-40.0, 0.0)}, teams=teams)]
            return self.value("mates ahead", match(rows, teams=teams, **changes))

        self.assertEqual(ahead(4), 1, "one is ahead within 30 m, one behind, one too far")
        self.assertIsNone(ahead(3))
        self.assertIsNone(ahead(4, human=0), "the carrier is a person")

    def test_stuck_is_five_seconds_of_wanting_to_walk(self) -> None:
        def stands(from_s: int, to_s: int, walks: list[int]) -> Match:
            return match([world(70_000 + 1_000 * s, {0: (-2.0 * min(max(s - from_s, 0), 0) if from_s <= s <= to_s else -2.0 * s, 0.0)}, walks=walks) for s in range(30)])

        self.assertEqual(self.value("carries with the carrier stuck", stands(10, 16, [0])), 1)
        self.assertEqual(self.value("carries with the carrier stuck", stands(10, 15, [0])), 0)
        self.assertEqual(self.value("carries with the carrier stuck", stands(10, 16, [])), 0)

    def test_where_a_carrier_falls(self) -> None:
        told = {"carries": [carry(0, 70_000, ended(75_500, "died", POINT))]}
        rows = self.walk({2: (12.0, 0.0), 3: (-14.0, 0.0)})
        self.assertEqual(self.value("where a carrier falls", match(rows, told)), 22, "10 m on his way at the last world he lived in")
        self.assertIsNone(self.value("where a carrier falls", match(rows)))


class Lives(HuntReadTest):
    def test_a_waves_lives(self) -> None:
        returns = [
            {"by": 0, "wave": 100_000, "walks": 100_300}, {"by": 2, "wave": 100_000, "walks": 101_400}, {"by": 3, "wave": 100_000, "walks": None},
            {"by": 1, "wave": 120_000, "walks": 120_200},
        ]
        fallen = [{"t": 100_500, "kill": [0, 3]}, {"t": 129_000, "kill": [2, 0]}, {"t": 131_000, "kill": [2, 1]}]
        lived = match(fallen, {"returns": returns})
        self.assertAlmostEqual(self.value("lives ended", lived), 1 / 4)
        self.assertAlmostEqual(self.value("from a wave", lived), (1.4 + 0.2) / 2)
        self.assertAlmostEqual(self.value("from a wave", match(fallen, {"returns": returns}, human=2)), (0.3 + 0.2) / 2)

    def test_traps_near_a_base_or_a_point(self) -> None:
        def laid(*spots: tuple[int, list[float]]) -> list[dict[str, Any]]:
            return [{"t": 1, "trap_placed": {"placer": place, "team": 0, "at": at}} for place, at in spots]

        by = laid((0, [-60.0, 19.0]), (0, [6.0, 0.0]), (1, [0.0, 4.0]))
        self.assertEqual(self.value("bots' traps", match(by)), 2)
        self.assertEqual(self.value("bots' traps", match(by, human=1)), 1)
        self.assertEqual(self.value("bots' traps", match(laid((0, [-60.0, 19.4]), (0, [4.5, 0.0])))), 0, "chosen farther off, and landed so")


class ModelPlayers(HuntReadTest):
    def carried_home(self, speed: float, shots: Iterable[int] = ()) -> Match:
        rows: list[dict[str, Any]] = []
        for s in range(20):
            rows += [
                {"t": 70_000 + 1_000 * s, "artefact": {"by": 0, "shots": 40 + sum(shot <= s for shot in shots)}},
                world(70_000 + 1_000 * s, {0: (-speed * s, 0.0)}),
            ]
        told = {"carries": [carry(0, 70_000, ended(90_000, "delivered")), carry(1, 95_000, ended(97_000, "died", POINT))]}
        return match(rows, told, human=0)

    def test_how_the_carrier_carries(self) -> None:
        walks = self.carried_home(2.8, shots=[7])
        self.assertAlmostEqual(self.value("his speed", walks), 2.8)
        self.assertAlmostEqual(self.value("his way", walks), 1)
        self.assertEqual(self.value("his steps with it that he stands", walks), 0)
        self.assertAlmostEqual(self.value("his steps with it that he shoots in", walks), 1 / 3)
        self.assertEqual(self.value("his carries", walks), 1)
        self.assertEqual(self.value("his steps with it that he stands", self.carried_home(0.3)), 1)

    def test_his_deaths_are_by_the_minute(self) -> None:
        self.assertEqual(self.value("his deaths", match([{"t": 5, "kill": [2, 0]}, {"t": 9, "kill": [0, 2]}], human=0)), 0.1)

    def test_a_holder_dies_once_in_the_time_he_has_it(self) -> None:
        held = [carry(3, 0, ended(30_000, "died", POINT)), carry(0, 40_000, ended(49_000, "died", POINT)), carry(3, 50_000, ended(60_000, "died", POINT))]
        his = match(told={"carries": held}, human=3, holder=3)
        self.assertEqual(self.value("he dies with it", his), 20)
        never = match(told={"carries": [carry(3, 580_000, None)]}, human=3, holder=3)
        self.assertEqual(self.value("he dies with it", his, never), 30)

    def test_a_match_his_side_wins_while_he_has_it(self) -> None:
        clock = {"won": 1, "why": "time out", "at": 900_000}
        def ends(result: dict[str, Any], end: dict[str, Any] | None) -> float | None:
            return self.value("matches his side wins", match(told={"carries": [carry(3, 800_000, end)]}, human=3, holder=3, result=result))

        self.assertEqual(ends(clock, None), 1)
        self.assertEqual(ends(clock, ended(850_000, "died", POINT)), 0)
        self.assertEqual(ends(clock | {"won": 0}, None), 0)

    def test_the_rounds_of_the_side_with_the_change(self) -> None:
        rounds = [played_round(0, (90_000, 0)), played_round(99_000, (200_000, 0)), played_round(209_000, (300_000, 1)), played_round(309_000, None)]
        arms = [match(told={"rounds": rounds}, arm=arm) for arm in "AB"]
        self.assertAlmostEqual(self.value("rounds won", arms[0]), 2 / 3)
        self.assertAlmostEqual(self.value("rounds won", *arms), 1 / 2)


class Reports(HuntReadTest):
    def test_the_verdict_names_what_must_hold_and_does_not(self) -> None:
        level = match(told={"sudden_death": 900_000})
        readings = [line(name).read([level]) for name in ("matches that come to sudden death", "artefacts delivered")]
        self.assertEqual([reading.state for reading in readings], [State.MISS, State.MISS])
        self.assertEqual(hunt_read.verdict(readings), "MISS: matches that come to sudden death")
        self.assertEqual(hunt_read.verdict(readings[1:]), "PASS", "the other one is told, and no stop")
        unread = [line("bots' carries").read([match(told={"carries": []})])]
        self.assertTrue(hunt_read.verdict(unread).startswith("INCOMPLETE"))

    def test_folders_are_read_as_one_run_and_the_kinds_apart(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            runs = [pathlib.Path(folder) / name for name in ("first", "again")]
            for run, seed in zip(runs, (201, 203)):
                run.mkdir()
                (run / f"A-hunt-m1-s{seed}.log").write_text(f"  hunt story: {json.dumps(story())}\n", encoding="utf-8")
                events = run / f"events-A-hunt-m1-s{seed}"
                events.mkdir()
                (events / "level_01-13-2v2.jsonl").write_text(json.dumps(world(60_000, {0: (10.0, 0.0)})) + "\n", encoding="utf-8")
            (runs[1] / "B-hunt-m1-s203.log").write_text(f"  hunt story: {json.dumps(story(human=0))}\n", encoding="utf-8")
            (runs[1] / "B-hunt-m2-s203.log").write_text("no such line\n", encoding="utf-8")
            (runs[1] / "A-tdm-m2-s203.log").write_text("another mode's\n", encoding="utf-8")
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(hunt_read.main([str(run) for run in runs]), 0)
        text = out.getvalue()
        self.assertIn("no story in 1 logs: B-hunt-m2-s203.log", text)
        self.assertIn("hunt, bots alone, the whole mode: 2 matches", text)
        self.assertIn("hunt, a model player who carries it home: 1 matches", text)
        self.assertRegex(text, r"at the appearance: bots past the middle +25 % .* 2 +8")

    def test_the_pace_by_map(self) -> None:
        there = match(map="level_03/day-8v8", score=[2, 2], played_s=900)
        rows = hunt_read.pace([match(map="level_03/day-5v5"), match(map="level_01/day-5v5"), there])
        self.assertEqual([" ".join(row.split()) for row in rows[1:]], ["level_01/day 6.0 10.0 5:1 in 10.0", "level_03/day 5.0 12.5 5:1 in 10.0, 2:2 in 15.0"])

    def test_a_side_has_the_change_in_one_arm_alone(self) -> None:
        self.assertEqual(hunt_read.parse_tested("A=1,B=0"), {"A": 1, "B": 0})
        for wrong in ("A=0,B=0", "A=0", "B=1,A=0"):
            with self.assertRaises(Exception, msg=wrong):
                hunt_read.parse_tested(wrong)

    def test_an_angle_is_over_the_ground(self) -> None:
        self.assertAlmostEqual(hunt_match.ground_angle((0, 0, 0), (-10, 5, 0), (0, -9, 4)), 90)
        self.assertIsNone(hunt_match.ground_angle((0, 0, 0), (0.2, 9, 0), (4, 0, 4)))


if __name__ == "__main__":
    unittest.main()
