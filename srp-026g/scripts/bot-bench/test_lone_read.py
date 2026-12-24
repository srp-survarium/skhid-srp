"""Tests of lone_read.py: each limit of lone play read from made-up logs (no game data or compiled binaries required)."""

from __future__ import annotations

import io
import json
import pathlib
import re
import tempfile
import unittest
from typing import Any

import lone_read
from lone_read import Cell, CleanMatch, Evidence, Gate, Verdict

HERE = pathlib.Path(__file__).resolve().parent
GATE = {gate.name: gate for gate in lone_read.GATES}
EVENTS_SEEN = Evidence(no_way_verdict="SPREAD")


def crew(places: int, kills: int, **fields: float | None) -> dict[str, float]:
    """One crew's numbers in a 240 s match that meets every limit. A None in `fields` takes a number out."""
    numbers = {
        "places": places,
        "kills": kills,
        "deaths": kills,
        "living_s": 200.0 * places,
        "lives": kills + places,
        "lives_ended": kills,
        "short_lives": 0,
        "stranded": 0,
        "closed_spawns": 0,
        "dry_deaths": 0,
        "gave_up": 0,
        "no_enemy_s": 20.0 * places,
        "no_play_runs": 0,
        "piled_deaths": 0,
        "traps_laid": 1,
        "traps_near_spawn": 0,
    } | fields
    return {field: number for field, number in numbers.items() if number is not None}


def lone_log(
    cell: str,
    *,
    arms: str = "one",
    crews: list[dict[str, float]] | None = None,
    kills: int = 40,
    fields: dict[str, float | None] | None = None,
    ended_by: str = "clock",
    played_s: float = 240.0,
    models: str = "ZONE_DAMAGE=1",
    zone_deaths: int = 0,
    stuck: int = 0,
    ok: bool = True,
    **more: Any,
) -> str:
    """A lone match's log, of one crew with `kills` and `fields` unless it has `crews`. `more` goes over its lone sums, and a
    None there takes a field out."""
    parsed = Cell.parse(cell)
    assert parsed, cell
    crews = crews or [crew(parsed.places, kills, **(fields or {}))]
    lone = {
        "map": "level_03/day_8",
        "seed": parsed.seed,
        "places": parsed.places,
        "arms": arms,
        "twist": parsed.version if parsed.version in lone_read.TWISTS else None,
        "played_s": played_s,
        "ended_by": ended_by,
        "by_crew": crews,
        "by_place": [{"place": 0, "crew": 0, "role": "rusher", "human": True, "kills": 8, "deaths": 4, "rank": 1}],
        "human": {"place": 0, "bot_shots": 700, "bot_shots_at_him": 100, "trap_catches": 70, "trap_catches_of_him": 10},
        "commander_passes_max": 2,
        "side_state_bytes": 3_000_000,
        "searches_under_way_max": 2,
    }
    if parsed.version == "catch":
        lone["catch"] = {"lying_s": 48.0, "lying_to_taken_s": [6.0, 14.0], "holds_s": [[12.0, 30.0] for _ in crews]}
    if parsed.version == "race":
        lone["race"] = {"battery_rung_at_s": None, "strikes_pressed": [0] * len(crews), "strikes_landed": [0] * len(crews)}
    lone = {key: value for key, value in (lone | more).items() if value is not None or key == "twist"}
    sums = {"kills": [40, 0], "zone_deaths": zone_deaths, "owner": {"stuck": stuck}}
    lines = [
        f"bench models: DAMAGE=(per weapon) {models} WORLD_MS=(the server's)",
        f"  lone sums: {json.dumps(lone)}",
        f"  sums: {json.dumps(sums)}",
        f"  level_03/day_8 {parsed.places}ffa: decisions aa (10 inputs, 2 notes)",
        "test result: ok. 1 passed; 0 failed" if ok else "test result: FAILED. 0 passed; 1 failed",
    ]
    return "\n".join(lines) + "\n"


def held_room(
    held_s: float, *, wins: bool = False, came_ended: int = 1, door: int = 2,
) -> dict[str, Any]:
    """The lone sums of a match to its end whose place 0 takes the artefact to a corner twice, `held_s` each time, and dies there."""
    def hold(by: int, seconds: float, **more: float) -> dict[str, Any]:
        counts = {"kills": 0, "hit_first": 0, "came": 0, "came_ended": 0, "grenades": 0, "grenades_staying": 0}
        return {"by": by, "from_s": 0.0, "s": seconds, "end": "death", "died_staying": True, "stays_s": 0.0} | counts | more
    def spell(seconds: float, left_by: int | None, taken_by: int | None, unoffered: float = 0.0) -> dict[str, Any]:
        return {"at": [0.0, 0.0, 0.0], "from_s": 0.0, "s": seconds, "left_by": left_by, "taken_by": taken_by, "unoffered_s": unoffered}
    round_him = {"by": 0, "held_s": 40.0, "his_deaths": 2, "others_s": 240.0, "others_deaths": 8, "door_deaths": door, "ring": 10, "ring_on_floor": 4}
    held = {"kills": 1, "hit_first": 0, "came": 2, "grenades": held_s / 40}
    return {
        "holder": 0,
        "played_s": 300.0,
        "ended_by": "goal" if wins else "clock",
        "catch": {"lying_s": 48.0, "lying_to_taken_s": [6.0], "holds_s": [[held_s]], "held_by_place_s": [2 * held_s, held_s / 2, held_s / 2]},
        "holds": {
            "people": [0],
            "holds": [hold(0, held_s, **held | {"hit_first": 1, "came_ended": came_ended}), hold(1, held_s / 2), hold(0, held_s, **held), hold(2, held_s / 2)],
            # The last one is cut off by the match's end, and 4 s of it nobody was offered it.
            "lying": [spell(5.0, None, 0), spell(6.0, 0, 1, 12.0), spell(2.0, 1, 0), spell(10.0, 0, 2), spell(1.0, 0, None, 4.0)],
            "round": [round_him],
        },
    }


class Folder:
    """A run folder's two arms."""

    def __init__(self, tmp: str) -> None:
        self.root = pathlib.Path(tmp)
        self.files: tuple[dict[str, pathlib.Path], dict[str, pathlib.Path]] = ({}, {})

    def put(self, arm: str, cell: str, text: str) -> None:
        path = self.root / f"{arm}-{cell}.log"
        path.write_text(text, encoding="utf-8")
        self.files["AB".index(arm)][cell] = path

    def rooms(self, cell: str, a: dict[str, Any] | None = None, b: dict[str, Any] | None = None) -> None:
        self.put("A", cell, lone_log(cell, **(a or {})))
        self.put("B", cell, lone_log(cell, **(b or {})))

    def mixed(self, cell: str, off: int, on: int, **fields: float) -> None:
        half = Cell.parse(cell).places // 2
        for arm, arms in (("A", "by-place"), ("B", "by-place-swapped")):
            self.put(arm, cell, lone_log(cell, arms=arms, crews=[crew(half, off), crew(half, on, **fields)], human=None))

    def read(self, *changes: str, evidence: Evidence = EVENTS_SEEN) -> Verdict:
        verdicts = lone_read.read_run(*self.files, changes, lambda *_: evidence)
        assert len(verdicts) == 1, verdicts
        return verdicts[0]


class LoneReadTest(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Folder(tmp.name)

    def status(self, verdict: Verdict, gate: str) -> str:
        assert gate in GATE, gate
        return next(result.status for result in verdict.results if result.gate.name == gate)

    def value(self, verdict: Verdict, gate: str) -> float:
        reading = next(result.reading for result in verdict.results if result.gate.name == gate)
        assert reading, gate
        return reading.value

    def assert_only_failure(self, verdict: Verdict, gate: str) -> None:
        self.assertEqual([r.gate.name for r in verdict.results if r.status not in ("PASS", "not here")], [gate])
        self.assertEqual(verdict.word, "FAIL")


class Tables(unittest.TestCase):
    def test_baseline_has_every_limit_as_it_is_read(self) -> None:
        text = (HERE / "baseline.md").read_text(encoding="utf-8")
        table = text[text.index("# Lone play") : text.index("# Artifact Hunt")]
        rows = [[part.strip() for part in line.strip("|").split("|")] for line in table.splitlines() if line.startswith("| ")]
        self.assertEqual(rows.pop(0)[:3], ["gate", "limit", "mark"])
        written = [(name, limit, mark == "GUESS") for name, limit, mark, *_ in rows]
        self.assertEqual(written, [(gate.name, str(gate.limit), gate.guess) for gate in lone_read.GATES])
        for (name, _, _, runs, *_), gate in zip(rows, lone_read.GATES):
            with self.subTest(name):
                self.assertEqual("CHANGE=" + gate.only in runs if gate.only else "CHANGE=" not in runs, True)

    def test_a_cells_name_says_version_size_length_map_and_seed(self) -> None:
        self.assertEqual(Cell.parse("ffa10-m17-s7"), Cell("ffa", 10, False, 17, 7))
        self.assertEqual(Cell.parse("race8end-m3-s2"), Cell("race", 8, True, 3, 2))
        for other in ("batt-m1-s7", "ffa-m1-s7", "tdm-m1-s1", "ffa10end-m1"):
            self.assertIsNone(Cell.parse(other), other)

    def test_a_folder_of_team_and_lone_cells_is_refused(self) -> None:
        self.assertTrue(lone_read.is_lone(["ffa8-m1-s1", "catch8-m1-s1"]))
        self.assertFalse(lone_read.is_lone(["batt-m1-s1"]))
        self.assertFalse(lone_read.is_lone([]))
        with self.assertRaises(SystemExit):
            lone_read.is_lone(["batt-m1-s1", "ffa8-m1-s1"])


class Rooms(LoneReadTest):
    def rooms(self, a: dict[str, Any] | None = None, b: dict[str, Any] | None = None, version: str = "ffa", end: bool = True) -> None:
        for seed in (1, 2, 3):
            for level in (3, 6):
                for places in (8, 10):
                    self.folder.rooms(f"{version}{places}-m{level}-s{seed}", a, b)
                    if end:
                        ended = {"played_s": 700.0, "ended_by": "goal"}
                        self.folder.rooms(f"{version}{places}end-m{level}-s{seed}", (a or {}) | ended, (b or {}) | ended)

    def test_a_run_that_meets_every_limit_passes(self) -> None:
        self.rooms()
        clean = {Cell("ffa", places, False, level, 7): CleanMatch(40.0, 20_000) for places in (8, 10) for level in (3, 6)}
        verdict = self.folder.read(evidence=Evidence(no_way_verdict="SPREAD", clean_cpu=clean, offline_peak_mb=900))
        self.assertEqual(verdict.word, "PASS")
        absent = {result.gate.name for result in verdict.results if result.status == "not here"}
        self.assertEqual(absent, {
            "mixed room, pace", "mixed room, worst map's pace", "three on one, ON less OFF",
            "the dial in its band", "the dial out of its bracket", "A/A, off level", "A/A, worst map's spread",
        })
        out = io.StringIO()
        lone_read.print_verdict(verdict, out)
        self.assertIn("verdict lone ffa: PASS", out.getvalue())
        self.assertIn("not in this run: mixed room, pace (read in a run of by-place)", out.getvalue())
        self.assertRegex(out.getvalue(), r"m3 of 10 +\d\.\d\d +11\.7 min +3/3  rusher")

    def test_stranded_lives_counted_by_the_way_they_went_are_not_measured(self) -> None:
        self.rooms(b={"fields": {"closed_spawns": None}}, end=False)
        verdict = self.folder.read()
        for gate in ("stranded lives", "spawns with no way off"):
            self.assertEqual(self.status(verdict, gate), "NOT-MEASURED")
        self.assertEqual(verdict.word, "INCOMPLETE")

    def test_one_pair_of_matches_has_no_spread(self) -> None:
        self.folder.rooms("ffa8-m3-s1")
        over = {result.gate.name: result.reading.over for result in self.folder.read().results if result.reading}
        self.assertEqual(over["room against room, pace"], "80 kills, one pair, so no spread")
        for gate in ("A/A, off level", "A/A, worst map's spread"):
            self.assertEqual(self.status(self.folder.read("aa"), gate), "NOT-MEASURED")

    def test_each_limit_on_a_crews_numbers_fails_alone(self) -> None:
        for gate, fields in {
            "bots without a play": {"no_play_runs": 1},
            "traps near a spawn": {"traps_near_spawn": 1},
            "stranded lives": {"stranded": 1},
            "spawns with no way off": {"closed_spawns": 1},
            "lives ended in 10 s": {"short_lives": 8},
            "deaths out of rounds": {"dry_deaths": 1},
            "knows of no enemy": {"no_enemy_s": 600.0},
            "three on one": {"piled_deaths": 5},
        }.items():
            with self.subTest(gate):
                self.folder.files[0].clear(), self.folder.files[1].clear()
                self.rooms(b={"fields": fields}, end=False)
                self.assert_only_failure(self.folder.read(), gate)

    def test_one_life_given_up_is_no_miss_but_two_in_a_match_or_one_in_many_are(self) -> None:
        for given_up, missed in (
            ({"ffa8-m3-s1": 1}, None),
            ({"ffa8-m3-s1": 2}, "lives given up in a match"),
            ({"ffa8-m3-s1": 1, "ffa10-m6-s2": 1}, "matches with a life given up"),
        ):
            with self.subTest(given_up):
                self.folder.files[0].clear(), self.folder.files[1].clear()
                self.rooms(end=False)
                for cell, lives in given_up.items():
                    self.folder.put("B", cell, lone_log(cell, fields={"gave_up": lives}))
                verdict = self.folder.read()
                if missed:
                    self.assert_only_failure(verdict, missed)
                else:
                    self.assertEqual(verdict.word, "PASS")

    def test_what_the_off_arm_misses_is_not_the_changes(self) -> None:
        self.rooms(a={"fields": {"stranded": 1, "short_lives": 30}, "zone_deaths": 1, "commander_passes_max": 9}, end=False)
        self.assertEqual(self.folder.read().word, "PASS")

    def test_each_limit_on_a_whole_match_fails_alone(self) -> None:
        human = {"place": 0, "bot_shots": 700, "bot_shots_at_him": 100, "trap_catches": 70, "trap_catches_of_him": 10}
        for gate, more in {
            "zone deaths": {"zone_deaths": 1},
            "commander passes a poll": {"commander_passes_max": 3},
            "memory of the side states": {"side_state_bytes": 9_000_000},
            "searches under way": {"searches_under_way_max": 3},
            "the human's share of shots": {"human": human | {"bot_shots_at_him": 200}},
            "the human's share of traps": {"human": human | {"trap_catches_of_him": 1}},
        }.items():
            with self.subTest(gate):
                self.folder.files[0].clear(), self.folder.files[1].clear()
                self.rooms(b=more, end=False)
                self.assert_only_failure(self.folder.read(), gate)

    def test_the_worst_room_and_map_are_read_where_the_table_says_so(self) -> None:
        self.rooms(end=False)
        for seed in (1, 2, 3):
            self.folder.put("B", f"ffa8-m6-s{seed}", lone_log(f"ffa8-m6-s{seed}", fields={"dry_deaths": 1, "no_enemy_s": 300.0}))
        verdict = self.folder.read()
        self.assertAlmostEqual(self.value(verdict, "deaths out of rounds"), 1 / 40)
        self.assertEqual(self.status(verdict, "deaths out of rounds"), "FAIL")
        # 300 of 1600 s in the room of 8, 200 of 2000 s in that of 10: the map is read, not the room.
        self.assertAlmostEqual(self.value(verdict, "knows of no enemy"), 500 / 3600)

    def test_pace_and_time_to_the_goal_of_rooms(self) -> None:
        self.rooms(b={"kills": 45})
        verdict = self.folder.read()
        self.assertAlmostEqual(self.value(verdict, "room against room, pace"), 1.125)
        self.assertEqual(self.status(verdict, "room against room, pace"), "FAIL")
        self.assertEqual(self.value(verdict, "room against room, time to the goal"), 1.0)
        # A change that is meant to make the game faster is not held to the old pace.
        self.assertEqual(self.status(self.folder.read("pace"), "room against room, pace"), "not here")
        self.assertEqual(self.folder.read("pace").word, "PASS")

    def test_the_clean_cpu_run_is_read_by_size(self) -> None:
        self.rooms(end=False)
        costs = {(8, 3): (30.0, 10_000), (8, 6): (34.0, 10_000), (10, 3): (48.0, 31_000), (10, 6): (54.0, 20_000)}
        clean = {Cell("ffa", places, False, level, 7): CleanMatch(*cost) for (places, level), cost in costs.items()}
        verdict = self.folder.read(evidence=Evidence(no_way_verdict="SPREAD", clean_cpu=clean))
        self.assertEqual(self.value(verdict, "CPU, clean mean of a size"), 51.0)
        self.assertEqual(self.status(verdict, "CPU, clean mean of a size"), "FAIL")
        self.assertEqual(self.status(verdict, "CPU, worst clean poll"), "FAIL")

    def test_a_clean_cpu_run_that_lacks_a_map_is_not_measured(self) -> None:
        self.rooms(end=False)
        whole = {Cell("ffa", places, False, level, 7): CleanMatch(40.0, 20_000) for places in (8, 10) for level in (3, 6)}
        worst = Cell("ffa", 10, False, 6, 7)
        extra = Cell("ffa", 10, False, 8, 7)
        for clean in ({}, {c: m for c, m in whole.items() if c != worst}, whole | {worst: None}, whole | {extra: None}):
            with self.subTest(clean):
                verdict = self.folder.read(evidence=Evidence(no_way_verdict="SPREAD", clean_cpu=clean))
                for gate in ("CPU, clean mean of a size", "CPU, worst clean poll"):
                    self.assertEqual(self.status(verdict, gate), "NOT-MEASURED")
        self.assertEqual(self.status(self.folder.read(), "CPU, worst clean poll"), "not here")

    def test_no_trap_laid_is_no_pass(self) -> None:
        self.rooms(b={"fields": {"traps_laid": 0}}, end=False)
        self.assertEqual(self.status(self.folder.read(), "traps near a spawn"), "TOO-FEW")

    def test_an_aa_run_reads_both_arms(self) -> None:
        self.rooms(a={"fields": {"stranded": 1, "closed_spawns": 1}}, end=False)
        self.assertEqual(self.status(self.folder.read(), "stranded lives"), "PASS")
        verdict = self.folder.read("aa")
        self.assertEqual(self.value(verdict, "stranded lives"), 12)
        # Equal matches are no A/A: the seeds were the same.
        self.assertEqual(self.status(verdict, "A/A, off level"), "NOT-MEASURED")

    def test_lockouts_and_loops_come_from_the_team_readers_verdicts(self) -> None:
        self.rooms(end=False)
        for evidence, status in (
            (Evidence("SPREAD", "CONCENTRATED"), "PASS"),
            (Evidence("LOCKOUT", "SPREAD"), "FAIL"),
            (Evidence("SPREAD", "LOOP"), "FAIL"),
            (Evidence("SPREAD", "NO_EVENTS"), "NOT-MEASURED"),
        ):
            with self.subTest(evidence):
                self.assertEqual(self.status(self.folder.read(evidence=evidence), "lockouts and loops"), status)

    def test_a_log_without_its_crews_or_its_length_is_no_match(self) -> None:
        for more in ({"by_crew": None}, {"played_s": None}, {"arms": None}, {"places": 10}):
            with self.subTest(more):
                text = lone_log("ffa8-m3-s1", **{k: v for k, v in more.items() if k != "arms"})
                text = text.replace('"arms": "one"', '"arms": "two"') if "arms" in more else text
                self.assertIsNone(lone_read.Match.parse(Cell.parse("ffa8-m3-s1"), text))

    def test_a_number_the_log_lacks_is_no_pass(self) -> None:
        self.rooms(b={"commander_passes_max": None}, end=False)
        verdict = self.folder.read()
        self.assertEqual(self.status(verdict, "commander passes a poll"), "NOT-MEASURED")
        self.assertEqual(verdict.word, "INCOMPLETE")

    def test_zones_that_hurt_nobody_and_untold_stuck_bots_are_no_pass(self) -> None:
        self.rooms(b={"models": "ZONE_DAMAGE=(off)", "stuck": 2}, end=False)
        verdict = self.folder.read()
        self.assertEqual(self.status(verdict, "zone deaths"), "NOT-MEASURED")
        self.assertEqual(self.status(verdict, "lockouts and loops"), "NOT-MEASURED")

    def test_an_even_share_of_few_events_says_nothing(self) -> None:
        self.folder.rooms("ffa8-m3-s1", b={"human": {"bot_shots": 700, "bot_shots_at_him": 100, "trap_catches": 7, "trap_catches_of_him": 1}})
        verdict = self.folder.read()
        self.assertEqual(self.status(verdict, "the human's share of traps"), "TOO-FEW")
        self.assertEqual(self.status(verdict, "the human's share of shots"), "PASS")

    def test_the_piling_rules_are_read_on_against_off(self) -> None:
        self.rooms(a={"fields": {"piled_deaths": 1}}, b={"fields": {"piled_deaths": 2}}, end=False)
        self.assertEqual(self.status(self.folder.read(), "three on one, ON less OFF"), "not here")
        self.assert_only_failure(self.folder.read("piling"), "three on one, ON less OFF")

    def test_the_dial_is_read_from_its_own_looks(self) -> None:
        for seed in range(1, 11):
            dial = {"band": [0.5, 0.77], "in_band_at_s": {1: 400.0, 2: None}.get(seed, 200.0), "outside_bracket_polls": 0}
            self.folder.rooms(f"ffa10end-m3-s{seed}", b={"dial": dial})
        verdict = self.folder.read()
        self.assertEqual(self.value(verdict, "the dial in its band"), 0.8)
        self.assertEqual(self.status(verdict, "the dial in its band"), "PASS")
        self.assertEqual(self.status(verdict, "the dial out of its bracket"), "PASS")

    def test_a_missing_or_failed_match_fails_the_run(self) -> None:
        self.rooms(end=False)
        self.folder.put("B", "ffa8-m3-s1", lone_log("ffa8-m3-s1", ok=False))
        del self.folder.files[0]["ffa8-m3-s2"]
        verdict = self.folder.read()
        self.assertEqual(verdict.broken, ("A-ffa8-m3-s2", "B-ffa8-m3-s1.log"))
        self.assertEqual(verdict.word, "FAIL")


class Versions(LoneReadTest):
    def test_a_twist_is_read_against_the_plain_games_limits(self) -> None:
        self.folder.rooms("racket8-m3-s1", b={"fields": {"stranded": 1}})
        verdict = self.folder.read()
        self.assertEqual(self.status(verdict, "stranded lives"), "FAIL")
        self.assertNotIn("the artefact lies", [result.gate.name for result in verdict.results])

    def test_a_twists_pace_decides_nothing(self) -> None:
        for version, pace, word in (("cowboy", "SIGN", "PASS"), ("catch", "FAIL", "FAIL")):
            with self.subTest(version):
                self.folder.files[0].clear(), self.folder.files[1].clear()
                for seed in range(1, 5):
                    self.folder.rooms(f"{version}10-m3-s{seed}", b={"kills": 60})
                verdict = self.folder.read()
                self.assertEqual(self.status(verdict, "room against room, pace"), pace)
                self.assertAlmostEqual(self.value(verdict, "room against room, pace"), 1.5)
                self.assertEqual(verdict.word, word)
                out = io.StringIO()
                lone_read.print_verdict(verdict, out)
                self.assertRegex(out.getvalue(), rf"room against room, pace +1\.50  0\.90 to 1\.10 +{pace} ")

    def test_a_build_that_plays_another_version_is_no_match_of_the_cell(self) -> None:
        for cell, more in (("racket8-m3-s1", {"twist": "cowboy"}), ("catch8-m3-s1", {"catch": None}), ("race8-m3-s1", {"race": None})):
            with self.subTest(cell):
                self.folder.files[0].clear(), self.folder.files[1].clear()
                self.folder.rooms(cell, b=more)
                self.assertEqual(self.folder.read().broken, (f"B-{cell}.log",))
        text = lone_log("racket8-m3-s1").replace('"twist": "racket"', '"twist": null')
        self.assertIsNone(lone_read.Match.parse(Cell.parse("racket8-m3-s1"), text))

    def test_catch_the_battery(self) -> None:
        def catch(lying: float, waits: list[float], held: list[float]) -> dict[str, Any]:
            return {"catch": {"lying_s": lying, "lying_to_taken_s": waits, "holds_s": [held]}}
        for seed, by in ((1, "goal"), (2, "clock"), (3, "clock"), (4, "clock")):
            self.folder.rooms(f"catch8-m3-s{seed}", catch(60, [10], [10.0, 12.0]), catch(80, [30, 25, 5], [12.0, 11.0]))
            self.folder.rooms(f"catch8end-m3-s{seed}", b={"ended_by": by})
        verdict = self.folder.read("evade")
        self.assertAlmostEqual(self.value(verdict, "the artefact lies"), 80 / 240)
        self.assertEqual(self.status(verdict, "the artefact lies"), "FAIL")
        self.assertEqual(self.value(verdict, "from lying to taken"), 25)
        self.assertEqual(self.status(verdict, "from lying to taken"), "FAIL")
        self.assertEqual(self.status(verdict, "a carrier's hold"), "PASS")
        self.assertAlmostEqual(self.value(verdict, "a carrier's hold, ON over OFF"), 11.5 / 11)
        self.assertEqual(self.status(verdict, "a carrier's hold, ON over OFF"), "FAIL")
        self.assertEqual(self.status(verdict, "matches the hold ends"), "PASS")
        self.assertEqual(self.status(verdict, "he dies once in"), "not here")

    def test_a_holder_who_stays(self) -> None:
        for seed in (1, 2, 3, 4):
            self.folder.rooms(f"catch10end-m7-s{seed}", held_room(50.0, wins=True), held_room(20.0, wins=seed == 1))
        verdict = self.folder.read()
        # Of the bots among themselves: not read with him in the room.
        for gate in ("matches the hold ends", "room against room, time to the goal"):
            self.assertEqual(self.status(verdict, gate), "not here")
        read = {result.gate.name: (result.status, result.reading and round(result.reading.value, 3)) for result in verdict.results if result.gate.held}
        self.assertEqual(read, {
            "he dies once in": ("PASS", 20.0),
            "his hold, mean": ("PASS", 20.0),
            "of it in holds of 30 s and more": ("PASS", 0.0),
            "his share of the holding": ("FAIL", 0.667),
            "matches he wins by the hold": ("PASS", 0.25),
            "the first of them": ("FAIL", 300.0),
            "others' deaths at his door for each of his": ("PASS", 1.0),
            "who came to him, ended by him": ("PASS", 0.25),
            "his kills he hit first": ("PASS", 0.5),
            "grenades at his place, a minute": ("PASS", 1.5),
            "in the ring round him, on his floor": ("PASS", 0.4),
            "lies and is offered to nobody, a match": ("FAIL", 12.0),
            "lies after his hold": ("PASS", 8.0),
            "a bot holder dies once in": ("not here", None),
            "the others' deaths a minute each": ("PASS", 2.0),
            "the holder no person, off level": ("not here", None),
        })
        out = io.StringIO()
        lone_read.print_verdict(verdict, out)
        self.assertRegex(out.getvalue(), r"he dies once in, s +50 +20 +51 +20")
        self.assertEqual(self.value(self.folder.read("hold"), "a bot holder dies once in"), 10.0)

    def test_a_holder_who_never_dies_misses_the_limit(self) -> None:
        room = held_room(20.0)
        for hold in room["holds"]["holds"]:
            hold["end"] = "match"
        self.folder.rooms("catch10end-m7-s1", b=room)
        verdict = self.folder.read()
        self.assertEqual(self.status(verdict, "he dies once in"), "FAIL")
        # None won: the first win is not before 400 s.
        self.assertEqual(self.status(verdict, "the first of them"), "PASS")

    def test_a_word_that_changes_nothing(self) -> None:
        for seed, (a, b) in enumerate(((20.0, 22.0), (24.0, 21.0), (22.0, 23.0)), 1):
            self.folder.rooms(f"catch10end-m7-s{seed}", held_room(a, came_ended=seed), held_room(b, came_ended=4 - seed, door=2 + seed))
        self.assertEqual(self.status(self.folder.read(), "the holder no person, off level"), "not here")
        self.assertEqual(self.status(self.folder.read("mark"), "the holder no person, off level"), "FAIL")

    def test_arms_race(self) -> None:
        def race(at: float | None, pressed: int, landed: int, by: str) -> dict[str, Any]:
            return {"ended_by": by, "race": {"battery_rung_at_s": at, "strikes_pressed": [pressed], "strikes_landed": [landed]}}
        for seed in range(1, 6):
            for level, b in ((3, race(600.0, 5, 1, "goal")), (6, race(700.0, 5, 1, "clock")), (17, race(None, 0, 0, "clock"))):
                self.folder.rooms(f"race10end-m{level}-s{seed}", b=b)
        verdict = self.folder.read()
        self.assertNotIn("traps near a spawn", [result.gate.name for result in verdict.results])
        self.assertAlmostEqual(self.value(verdict, "matches at the battery rung"), 2 / 3)
        self.assertEqual(self.value(verdict, "of those, ended by a strike"), 0.5)
        self.assertEqual(self.value(verdict, "strikes landed"), 0.2)
        for gate in ("matches at the battery rung", "of those, ended by a strike", "strikes landed"):
            self.assertEqual(self.status(verdict, gate), "PASS")

    def test_a_strike_or_two_say_nothing(self) -> None:
        self.folder.rooms("race10end-m3-s1")
        self.folder.rooms("race10end-m3-s2", b=dict(race=dict(battery_rung_at_s=600.0, strikes_pressed=[1], strikes_landed=[1])))
        verdict = self.folder.read()
        self.assertEqual(self.status(verdict, "matches at the battery rung"), "PASS")
        self.assertEqual(self.status(verdict, "strikes landed"), "TOO-FEW")
        self.assertEqual(self.status(verdict, "of those, ended by a strike"), "TOO-FEW")


class Mixed(LoneReadTest):
    def test_on_is_crew_1_in_both_logs_of_a_seed(self) -> None:
        for seed in range(1, 5):
            self.folder.mixed(f"ffa8-m3-s{seed}", off=20, on=22)
            self.folder.mixed(f"ffa10-m6-s{seed}", off=20, on=17)
        verdict = self.folder.read()
        self.assertAlmostEqual(self.value(verdict, "mixed room, pace"), 39 / 40)
        self.assertEqual(self.status(verdict, "mixed room, pace"), "FAIL")
        self.assertAlmostEqual(self.value(verdict, "mixed room, worst map's pace"), 0.85)
        self.assertEqual(self.status(verdict, "mixed room, worst map's pace"), "FAIL")
        self.assertEqual(self.status(verdict, "lives ended in 10 s"), "not here")
        self.assertEqual(self.status(verdict, "stranded lives"), "PASS")

    def test_the_zeros_are_read_in_a_mixed_room_too(self) -> None:
        self.folder.mixed("ffa8-m3-s1", off=20, on=20, no_play_runs=1)
        self.assert_only_failure(self.folder.read(), "bots without a play")

    def test_rooms_and_mixed_rooms_are_runs_of_their_own(self) -> None:
        self.folder.mixed("ffa8-m3-s1", off=20, on=20)
        self.folder.rooms("ffa8-m3-s2")
        with self.assertRaises(SystemExit):
            self.folder.read()

    def test_the_spread_of_equal_arms_sets_the_seeds(self) -> None:
        for seed, (off, on) in enumerate(((22, 18), (18, 22), (21, 19), (19, 21)), start=1):
            self.folder.mixed(f"ffa8-m3-s{seed}", off=off, on=on)
        verdict = self.folder.read("aa")
        self.assertEqual(self.status(verdict, "mixed room, pace"), "not here")
        self.assertEqual(self.value(verdict, "A/A, off level"), 0.0)
        # Two logs a seed: 8 rooms of 40 kills, each off by 4 or 2 of 160 a side.
        spread = (8 / 7 * (4 * (4 / 160) ** 2 + 4 * (2 / 160) ** 2)) ** 0.5
        self.assertAlmostEqual(self.value(verdict, "A/A, worst map's spread"), spread)
        self.assertEqual(self.status(verdict, "A/A, worst map's spread"), "FAIL")
        self.assertEqual(lone_read.seeds_for_a_spread(verdict.run, spread), 6)

    def test_an_arm_far_from_level_fails_the_aa_run(self) -> None:
        for seed in range(1, 5):
            self.folder.mixed(f"ffa8-m3-s{seed}", off=40 + seed % 2, on=60)
        self.assertEqual(self.status(self.folder.read("aa"), "A/A, off level"), "FAIL")


if __name__ == "__main__":
    unittest.main()
