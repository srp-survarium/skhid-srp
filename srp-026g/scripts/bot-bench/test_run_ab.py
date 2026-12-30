"""Tests of run-ab.sh with a stand-in for the test binary, which writes the settings it was given and a match's log (no game data
or compiled binaries required). What is tested is the cells run-ab.sh makes, and the environment each of them runs in."""

from __future__ import annotations

import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
STAND_IN = """#!{python}
import json, os, sys
sys.path.insert(0, {here!r})
from test_hunt_read import story
from test_lone_read import crew, lone_log
for name in sorted(n for n in os.environ if n.startswith("SRP_")):
    print("ENV", name + "=" + os.environ[name])
places = os.environ.get("SRP_BENCH_PLACES")
if os.path.exists(__file__ + ".stops-at-7") and os.environ["SRP_BENCH_SEED"] == "7":
    sys.exit("test result: FAILED. 0 passed; 1 failed")
if places is None:
    if os.environ["SRP_BENCH_MAPS"].endswith("/13"):
        print("  hunt story:", json.dumps(story()))
    print("test result: ok. 1 passed; 0 failed")
else:
    level, mode = os.environ["SRP_BENCH_MAPS"].split("/")
    version = os.environ.get("SRP_BENCH_TWIST") or {{"8": "ffa", "19": "catch", "20": "race"}}[mode]
    arms = os.environ.get("SRP_BENCH_ARMS", "one")
    half = int(places) // 2
    crews = None if arms == "one" else [crew(half, 20), crew(half, 20)]
    print(lone_log(f"{{version}}{{places}}-m{{level}}-s{{os.environ['SRP_BENCH_SEED']}}", arms=arms, crews=crews))
"""


@unittest.skipUnless(os.name == "posix" and shutil.which("bash") and shutil.which("xargs"), "run-ab.sh is run on Linux")
class RunAb(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = pathlib.Path(tmp.name)
        self.binary = self.root / "stand-in"
        self.binary.write_text(STAND_IN.format(python=sys.executable, here=str(HERE)), encoding="utf-8")
        self.binary.chmod(0o755)
        (self.root / "mapdata").mkdir()
        (self.root / "mapdata" / "bot-routes.json").touch()
        (self.root / "game.db").touch()
        self.runs = 0

    def run_ab(self, **settings: str) -> tuple[int, str, pathlib.Path]:
        self.runs += 1
        out = self.root / f"out{self.runs}"
        env = {name: value for name, value in os.environ.items() if not name.startswith(("SRP_", "BENCH_"))}
        env |= {"SRP_MAPDATA_DIR": str(self.root / "mapdata"), "SRP_GAME_DATA": str(self.root / "game.db"), "OUT_DIR": str(out)}
        env |= {"BIN_A": str(self.binary), "JOBS": "2"} | settings
        done = subprocess.run(["bash", str(HERE / "run-ab.sh")], env=env, capture_output=True, text=True, timeout=120)
        return done.returncode, done.stdout + done.stderr, out

    def cells(self, out: pathlib.Path) -> dict[str, dict[str, str]]:
        """Each log's name and the bench settings its match ran with."""
        logs = {}
        for log in sorted(out.glob("[AB]-*.log")):
            settings = dict(re.findall(r"^ENV SRP_BENCH_(\w+)=(.*)$", log.read_text(encoding="utf-8"), re.M))
            logs[log.stem] = settings
        return logs

    def test_a_team_cells_settings_are_the_presets(self) -> None:
        rc, text, out = self.run_ab(BIN_B=str(self.binary), MODES="batt timed factions", MAPS="3 6", TIMED_MAPS="3", SEEDS="7")
        cells = self.cells(out)
        self.assertEqual(len(cells), 2 * 5, text)
        preset = {"MAPS": "3/2", "SECONDS": "180", "SIDES": "8", "BATTERIES": "10", "USE_LINE": "1", "SPREAD": "1", "PING": "20-150", "SEED": "7"}
        self.assertEqual(cells["A-batt-m3-s7"], preset)
        self.assertEqual(cells["B-timed-m3-s7"], preset | {"MAPS": "3/3"})
        self.assertEqual(cells["A-factions-m6-s7"], preset | {"MAPS": "6/2", "FACTION_WARS": "on"})
        # The stand-in plays no Faction Wars: its cells are failed ones.
        self.assertIn("FAILED A factions m3 s7", (out / "FAILED").read_text(encoding="utf-8"))
        self.assertEqual(rc, 1)

    def test_rooms_of_one_arm(self) -> None:
        rc, text, out = self.run_ab(
            BIN_B=str(self.binary), CELLS="cells-ffa.env", MAPS="3", SEEDS="1 2", END_MAPS="17", END_SEEDS="4", EVENTS="0", CPU_CHECK="1",
        )
        self.assertEqual(rc, 0, text)
        cells = self.cells(out)
        rooms = [f"ffa{places}-m3-s{seed}" for places in (8, 10) for seed in (1, 2)] + ["ffa8end-m17-s4", "ffa10end-m17-s4"]
        self.assertEqual(sorted(cells), sorted(f"{arm}-{room}" for arm in "AB" for room in rooms))
        short = cells["B-ffa10-m3-s2"]
        self.assertEqual(short | {"PLACES": "10", "MAPS": "3/8", "SECONDS": "240", "HUMAN": "0", "SEED": "2"}, short)
        self.assertEqual((short["ZONE_DAMAGE"], short["STUCK_EPISODES"]), ("1", "1"))
        self.assertNotIn("ARMS", short)
        self.assertEqual((cells["A-ffa8end-m17-s4"]["SECONDS"], cells["A-ffa8end-m17-s4"]["MAPS"]), ("match", "17/8"))
        self.assertEqual(sorted(log.name for log in (out / "clean-cpu-j4").glob("*.log")), ["ffa10-m3-s7.log", "ffa8-m3-s7.log"])
        self.assertIn("verdict lone ffa: INCOMPLETE", text)

    def test_the_lone_modes_digest_cells_are_whole_matches_that_must_decide_the_same(self) -> None:
        both = {"BIN_B": str(self.binary), "CELLS": "cells-digest-lone.env"}
        rc, text, out = self.run_ab(**both)
        self.assertEqual(rc, 0, text)
        cells = self.cells(out)
        rooms = [f"{mode}10end-m{map}-s1" for mode in "ffa racket cowboy roulette pistols catch race".split() for map in (3, 17)]
        self.assertEqual(sorted(cells), sorted(f"{arm}-{room}" for arm in "AB" for room in rooms))
        for name, cell in cells.items():
            self.assertEqual((cell["SECONDS"], cell["HUMAN"], cell["HUMAN_DIAL"]), ("match", "0", "on"), name)
            self.assertIn("FINGERPRINT", cell, name)
        self.assertIn("14 of 14", (out / "digest-compare.log").read_text(encoding="utf-8"))
        # A cell that decided otherwise fails the run.
        other = self.root / "other"
        other.write_text(self.binary.read_text(encoding="utf-8") + 'print("  level_03/day_8 10ffa: decisions bb (10 inputs, 3 notes)")\n', encoding="utf-8")
        other.chmod(0o755)
        rc, text, _ = self.run_ab(**both | {"BIN_B": str(other)}, MODES="race")
        self.assertEqual(rc, 1, text)

    def test_both_arms_in_a_room_change_places_between_a_seeds_logs(self) -> None:
        rc, text, out = self.run_ab(
            CELLS="cells-ffa.env", ARMS="by-place", MODES="racket", MAPS="3", PLACES="8", SEEDS="1", EVENTS="0",
            SRP_BENCH_TUNING_B='{"traps":{"ring_m":2.0}}',
        )
        self.assertEqual(rc, 0, text)
        cells = self.cells(out)
        self.assertEqual(sorted(cells), ["A-racket8-m3-s1", "B-racket8-m3-s1"])
        for arm, arms in (("A", "by-place"), ("B", "by-place-swapped")):
            cell = cells[f"{arm}-racket8-m3-s1"]
            self.assertEqual((cell["ARMS"], cell["TWIST"], cell["SEED"]), (arms, "racket", "1"))
            self.assertEqual(cell["TUNING"], '{"traps": {"cap_crew": 2}}')
            self.assertEqual(cell["SIDE1_TUNING"], '{"traps": {"cap_crew": 2, "ring_m": 2.0}}')
            self.assertNotIn("HUMAN", cell)
            self.assertNotIn("HIT_MODEL", cell)

    def routes(self, out: pathlib.Path, log: str) -> str | None:
        found = re.search(r"^ENV SRP_BOT_ROUTES=(.*)$", (out / log).read_text(encoding="utf-8"), re.M)
        return found and found[1]

    def test_the_hunts_cells_are_whole_matches_of_one_program_on_two_seeds(self) -> None:
        run = {"CELLS": "cells-hunt.env", "MAPS": "3 6", "SEEDS": "201"}
        rc, text, out = self.run_ab(**run, SRP_BENCH_TIER="4-5", SIDES="5")
        self.assertEqual(rc, 0, text)
        cells = self.cells(out)
        self.assertEqual(sorted(cells), ["A-hunt-m3-s201", "A-hunt-m6-s201", "B-hunt-m3-s201", "B-hunt-m6-s201"])
        cell = cells["B-hunt-m3-s201"]
        expected = {"MAPS": "3/13", "SECONDS": "match", "SEED": "202", "SIDES": "5", "TIER": "4-5", "HIT_MODEL": "on", "ZONE_DAMAGE": "1", "STUCK_EPISODES": "on", "SCORE_SKILL": "on"}
        self.assertEqual(cell | expected, cell)
        self.assertNotIn("HUMAN_DIAL", cell, "nobody for the dial to read")
        self.assertIn("hunt, bots alone, the whole mode: 4 matches", (out / "hunt-read.log").read_text(encoding="utf-8"))
        # A late start, and a model player: the dial reads him.
        rc, text, out = self.run_ab(**run, SEED_OFFSET_B="10", SRP_BENCH_HUNT_START="2,2,870", SRP_BENCH_HUMAN="3")
        cell = self.cells(out)["B-hunt-m3-s201"]
        self.assertEqual((cell["HUNT_START"], cell["HUMAN"], cell["HUMAN_DIAL"], cell["SEED"]), ("2,2,870", "3", "on", "211"), text)
        # The one who keeps the artefact, on a side that leads.
        rc, text, out = self.run_ab(**run, HOLDER="0", SRP_BENCH_CAMPER_KEEPS="moving")
        cell = self.cells(out)["B-hunt-m6-s201"]
        his = {"CAMPER": "0", "HUMAN": "0", "HUMAN_DIAL": "on", "CAMPER_KEEPS": "moving", "CAMPER_AIM": "hunter", "HUNT_START": "3,2,600"}
        self.assertEqual(cell | his, cell, text)
        self.assertEqual((cell["ONE_SIDE"], json.loads(cell["TUNING"])["plays"]["grab"]["numbers"]["on"]), ("on", 0), "his mates leave it to him")
        self.assertNotIn("SIDE1_TUNING", cell)
        self.assertEqual(cell["SCORE_SKILL"], "on", "it is no head-to-head")
        # A head-to-head is read for the rounds of the side with the change.
        sides = {"SRP_BENCH_ONE_SIDE": "on", "SRP_BENCH_TUNING_A": "{}", "SRP_BENCH_SIDE1_TUNING_B": "{}", "H2H_TESTED": "A=0,B=1"}
        rc, text, out = self.run_ab(**run, **sides)
        self.assertIn("rounds won by the side that has the change", (out / "hunt-read.log").read_text(encoding="utf-8"), text)
        cells = self.cells(out)
        self.assertEqual([cells[f"{arm}-hunt-m3-s201"]["SEED"] for arm in "AB"], ["201", "201"])
        self.assertNotIn("SCORE_SKILL", cells["A-hunt-m3-s201"], "it works against the better side")
        self.assertFalse((out / "h2h-read.log").exists())

    def test_the_bots_have_the_live_servers_routes(self) -> None:
        run = {"BIN_B": str(self.binary), "MODES": "tdm", "MAPS": "3", "SEEDS": "7"}
        beside = self.root / "mapdata" / "bot-routes.json"
        rc, text, out = self.run_ab(**run)
        self.assertEqual((rc, self.routes(out, "A-tdm-m3-s7.log")), (0, str(beside)), text)
        _, _, out = self.run_ab(**run, SRP_BOT_ROUTES="off")
        self.assertIsNone(self.routes(out, "B-tdm-m3-s7.log"))
        beside.unlink()
        rc, text, _ = self.run_ab(**run)
        self.assertEqual(rc, 1)
        self.assertIn("the live server has the routes", text)
        # No lone mode has any.
        rc, text, _ = self.run_ab(**run | {"MODES": "ffa", "PLACES": "8"})
        self.assertEqual(rc, 0, text)

    def test_the_holder_and_his_spots(self) -> None:
        rc, text, out = self.run_ab(BIN_B=str(self.binary), CELLS="cells-catch-spots.env", END_MAPS="7 8", EVENTS="0", HOLDER_AS_BOT="B", CHANGE="mark")
        self.assertEqual(rc, 0, text)
        cells = self.cells(out)
        self.assertEqual(sorted(cells), sorted(f"{arm}-catch10end-m{level}-s{seed}" for arm in "AB" for level in (7, 8) for seed in (1, 2, 3, 4)))
        first, second = cells["A-catch10end-m7-s1"], cells["A-catch10end-m7-s2"]
        self.assertEqual([first["CAMPER_SPOT_AT"], second["CAMPER_SPOT_AT"]], ["13.5,11.6,-25.6", "-7.3,20.9,37.3"])
        self.assertEqual({cells[f"A-catch10end-m8-s{seed}"]["CAMPER_SPOT_AT"] for seed in (1, 2, 3, 4)}, {"30.9,32.9,15.3"})
        holder = {"CAMPER": "0", "CAMPER_SPOT": "nook", "CAMPER_CROUCH": "1", "CAMPER_WATCH": "known", "SECONDS": "match", "HUMAN": "0"}
        holder |= {"CAMPER_AIM": "hunter", "TIER": "13-15", "HIT_MODEL": "on", "HUMAN_DIAL": "on"}
        self.assertEqual(first | holder, first)
        self.assertNotIn("HUMAN", cells["B-catch10end-m7-s1"])
        _, _, out = self.run_ab(BIN_B=str(self.binary), CELLS="cells-catch-holder.env", END_MAPS="23", END_SEEDS="1", EVENTS="0")
        self.assertNotIn("CAMPER_SPOT_AT", self.cells(out)["A-catch10end-m23-s1"])
        for wrong, why in (
            ({"HOLDER_SPOTS": "7=1,2"}, "is no <map>=<x>,<y>,<z>"),
            ({"END_MAPS": "3"}, "no spot on map 3"),
            ({"HOLDER_AS_BOT": "A"}, "is no setting"),
            ({"MODES": "race"}, "MODES=catch"),
            ({"CHANGE": "mark"}, "needs HOLDER_AS_BOT=B"),
        ):
            with self.subTest(why):
                rc, text, _ = self.run_ab(**{"BIN_B": str(self.binary), "CELLS": "cells-catch-spots.env"} | wrong)
                self.assertEqual(rc, 1)
                self.assertIn(why, text)

    def test_an_aa_run_plays_arm_b_on_other_seeds(self) -> None:
        rc, text, out = self.run_ab(
            CELLS="cells-ffa.env", LENGTHS="short", MAPS="3", PLACES="8", SEEDS="1", EVENTS="0", CHANGE="aa", SEED_OFFSET_B="100",
        )
        self.assertEqual(rc, 1 if "FAILED" in text else 0, text)
        cells = self.cells(out)
        self.assertEqual((cells["A-ffa8-m3-s1"]["SEED"], cells["B-ffa8-m3-s1"]["SEED"]), ("1", "101"))
        self.assertIn("CHANGE=aa", text)

    def test_a_cpu_match_that_stops_fails_the_run(self) -> None:
        cells = {"BIN_B": str(self.binary), "MODES": "tdm", "MAPS": "3", "SEEDS": "1", "CPU_CHECK": "1"}
        rc, text, _ = self.run_ab(**cells)
        self.assertEqual(rc, 0, text)
        pathlib.Path(f"{self.binary}.stops-at-7").touch()
        rc, text, _ = self.run_ab(**cells)
        self.assertEqual(rc, 1, text)
        self.assertIn("FAILED cpu tdm m3", text)

    def test_a_versions_mode_number_twist_and_tier(self) -> None:
        both = {"BIN_B": str(self.binary), "CELLS": "cells-ffa.env", "LENGTHS": "short", "MAPS": "3", "PLACES": "8", "SEEDS": "1", "EVENTS": "0"}
        versions = "ffa racket cowboy roulette pistols catch race"
        _, text, out = self.run_ab(**both, MODES=versions)
        cells = self.cells(out)
        told = {name: tuple(cells[f"A-{name}8-m3-s1"].get(key) for key in ("MAPS", "TWIST", "TIER")) for name in versions.split()}
        # The lowest tier's rooms are dealt no Arms Race.
        self.assertEqual(told, {
            "ffa": ("3/8", None, None),
            "racket": ("3/8", "racket", None),
            "cowboy": ("3/8", "cowboy", None),
            "roulette": ("3/8", "roulette", None),
            "pistols": ("3/8", "pistols", None),
            "catch": ("3/19", None, None),
            "race": ("3/20", None, "9-10"),
        }, text)
        _, text, out = self.run_ab(**both, MODES="race", SRP_BENCH_TIER="13-15")
        self.assertEqual(self.cells(out)["A-race8-m3-s1"]["TIER"], "13-15", text)

    def test_a_run_that_would_read_wrong_is_refused(self) -> None:
        both, mixed = {"BIN_B": str(self.binary)}, {"MODES": "ffa", "ARMS": "by-place"}
        for settings, said in (
            (both | {"MODES": "ffa tdm"}, "team and lone modes"),
            (both | {"MODES": "tdm", "CHANGE": "pace"}, "are for lone modes"),
            (both | {"MODES": "tdm", "SEED_OFFSET_B": "1"}, "is of one program"),
            (both | {"MODES": "tdm", "SRP_BENCH_HUNT_START": "2,2,870"}, "MODES=hunt"),
            (both | {"CELLS": "cells-hunt.env", "HOLDER": "8"}, "for team 0, which leads"),
            (both | {"CELLS": "cells-hunt.env", "HOLDER": "0", "SRP_BENCH_HUNT_START": "2,2,600"}, "for team 0, which leads"),
            (both | {"MODES": "ffa", "CHANGE": "aa"}, "needs SEED_OFFSET_B"),
            (both | {"MODES": "ffa", "SRP_BENCH_ONE_SIDE": "on"}, "are of two teams"),
            (both | {"MODES": "ffa", "LENGTHS": "long"}, "is no length"),
            (both | mixed, "BIN_A (or SRC_A) alone"),
            (mixed, "the arms' tunings are the same"),
            (mixed | {"SRP_BENCH_TUNING_B": "{}", "SRP_BENCH_HUMAN": "0"}, "a stand-in human"),
            (mixed | {"SRP_BENCH_TUNING_B": "{"}, "is no JSON"),
        ):
            with self.subTest(said):
                rc, text, out = self.run_ab(**settings)
                self.assertEqual((rc, self.cells(out)), (1, {}))
                self.assertIn(said, text)

    def test_an_unknown_mode_stops_the_run(self) -> None:
        rc, text, _ = self.run_ab(BIN_B=str(self.binary), MODES="tdmm", MAPS="3", SEEDS="1")
        self.assertNotEqual(rc, 0)
        self.assertIn("no such mode: tdmm", text)


if __name__ == "__main__":
    unittest.main()
