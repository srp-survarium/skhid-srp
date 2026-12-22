"""Unit tests for ab-read.py (no game data or compiled binaries required)."""

from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import pathlib
import tempfile
import unittest

from test_lone_read import lone_log

HERE = pathlib.Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("ab_read", HERE / "ab-read.py")
assert SPEC and SPEC.loader
ab_read = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(ab_read)


def make_log(
    *,
    project: str = "level_01/day_2",
    digest: str = "deadbeef",
    kills: int = 40,
    deaths: int = 40,
    delivered: int = 5,
    zone_deaths: int = 0,
    deaths_dry: int = 0,
    stuck: int = 5,
    no_way: int = 20,
    floors: int = 1_000_000,
    jumps_presses: int = 10,
    jumps_failed: int = 1,
    reloads: int = 20,
    deaths_reloading: int = 2,
    cpu_ms: float = 42.0,
    p99_us: int = 4000,
    max_us: int = 18000,
    dead_failures: int = 3,
    dead_shut: int = 1,
    stuckep_lines: list[str] | None = None,
    ok: bool = True,
) -> str:
    sums = {
        "kills": kills,
        "deaths": deaths,
        "delivered": delivered,
        "carriers_killed": 2,
        "zone_deaths": zone_deaths,
        "owner": {
            "dry_s": 0.0,
            "deaths_dry": deaths_dry,
            "reloads": reloads,
            "deaths_reloading": deaths_reloading,
            "reloads_in_line": 4,
            "fire_far_close_class_pct": 10.0,
            "turned_3s_pct": 50.0,
            "died_unturned": 3,
            "fire_hidden_pct": 5.0,
            "switches_off_hurter": 2,
            "switches_for_worth": 10,
            "switches_other": 10,
            "fire_by_move": {"sprint": 0, "air": 10},
            "fire_air_by_flight": {"jump": 0, "unplanned_fall": 1, "planned_drop": 3, "short_step": 6},
            "jumps_wrong": 2,
            "jumps_failed": jumps_failed,
            "jump_flags": {
                "TOO_LOW": 0,
                "NO_SPRINT": 1,
                "PRESSED_LOW": 0,
                "STAND_TURN": 1,
                "FWD_RELEASED": 0,
                "BACK_SIDE": 0,
                "REPEAT": 0,
                "NOT_UP": 0,
                "NOT_FREED": 0,
            },
            "missed_jump": 0,
            "stall_at_step": 0,
            "gaps": {"gap_takes": 8, "gap_failed": 1},
            "stuck": stuck,
            "stuck_s": float(stuck * 10),
            "stuck_blips": 2,
            "stuck_spots_2": 1,
            "calm_sprint_pct": 60.0,
            "idle_s": 50,
            "drops_4m": 2,
            "takes_moving": 100,
            "uturns": 10,
            "close_pairs": 10,
            "one_body": 12,
            "grenade_self_dmg": 0.0,
            "grenade_mate_dmg": 0.0,
            "grenade_walk_ins": [0, 0],
            "team_hits": 2,
            "deaths_in_row_3": 1,
            "reentries": 20,
            "reentries_fatal": 4,
            "reentries_lane": 10,
            "trades_died_to_killer": 2,
            "trade_kills": 3,
            "counter_runs": 2,
            "camper_kills_off_lane": 1,
            "camper_runs_3": 1,
            "camper_run_kills": 3,
            "hold_runs_2": 4,
            "hold_runs_3": 1,
            "holders_killed_after_2": 2,
            "holders_killed_flank": 1,
            "collect_at": {"deaths": 4, "in_killer_lane": 1, "in_team_lane": 1},
            "steals": {"by_team": {"1": {"steals": 1, "chance_s": 100.0, "chance_tried_s": 25.0}}},
        },
    }
    lines = [
        f"routes: idle 10 idle_s 100 stuck {stuck} reversals 20 falls_off 5 no_way {no_way} lost 1 zone_entries 4",
        f"grid searches 1000 avg 20, 10 failed; floors expanded: {floors} in all",
        "quick_ends 10 flips 4 of takes 120",
        "stood with a goal and no route: 100",
        f"owner-test jumps: presses {jumps_presses} good 8; wrong 2 failed {jumps_failed}; ok",
        f"dead_link_failures {dead_failures} dead_links_shut {dead_shut}",
        "entries into a held line 20 fatal 4, in the killed lane 10 fatal 2",
        "raids: 4 raids; came within 5 m 2, 2 m 1; used 1; stole 1; died on one 1",
        f"sums: {json.dumps(sums)}",
        *(stuckep_lines or []),
        f"  {project} 8v8: decisions {digest}",
        "  rays 1000 team kills 0",
        f"  of play: bots {cpu_ms + 0.1:.2f} ms a second",
        f"  thread CPU: bots {cpu_ms:.2f} ms a second",
        f"  poll µs p50 500, p99 {p99_us + 5}, p99.9 {p99_us + 50}, max {max_us + 10}",
        f"  thread CPU poll µs p50 490, p99 {p99_us}, p99.9 {p99_us + 40}, max {max_us}",
        "test result: ok. 1 passed; 0 failed" if ok else "test result: FAILED. 0 passed; 1 failed",
    ]
    return "\n".join(lines) + "\n"


class AbReadTests(unittest.TestCase):
    def test_identical_run_passes_all_gates(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            for seed in (7, 8, 9, 10):
                content = make_log(digest=f"aaaa000{seed}")
                (root / f"A-batt-m1-s{seed}.log").write_text(content, encoding="utf-8")
                (root / f"B-batt-m1-s{seed}.log").write_text(content, encoding="utf-8")
            result = ab_read.analyze(
                ab_read.discover_logs(root, "A"),
                ab_read.discover_logs(root, "B"),
                events_root=root,
            )
            self.assertEqual(result["core"]["pairs"], 4)
            self.assertEqual(result["core"]["identical_decisions"], 4)
            self.assertEqual(result["core"]["verdict"], "PASS")
            self.assertEqual(result["cpu"]["verdict"], "CPU-OK")
            self.assertEqual(result["stuck"]["stuck_verdict"], "SPREAD")
            self.assertEqual(result["gate"]["deaths_dry_b"], 0)
            self.assertEqual(result["gate"]["zone_deaths_b"], 0)
            buf = io.StringIO()
            ab_read.print_report(result, out=buf)
            self.assertIn("verdict: PASS", buf.getvalue())
            self.assertIn("verdict=PASS", buf.getvalue())

    def test_regression_triggers_fail_and_strict_exit(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            for seed in (7, 8, 9, 10, 11, 12):
                (root / f"A-batt-m1-s{seed}.log").write_text(
                    make_log(digest=f"a{seed}", stuck=5, floors=1_000_000),
                    encoding="utf-8",
                )
                (root / f"B-batt-m1-s{seed}.log").write_text(
                    make_log(digest=f"b{seed}", stuck=20, floors=1_400_000, deaths_dry=1),
                    encoding="utf-8",
                )
            rc = ab_read.main([str(root), "--strict"])
            self.assertEqual(rc, 1)

    def test_failed_log_marks_verdict_fail(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            (root / "A-batt-m1-s7.log").write_text(make_log(ok=True), encoding="utf-8")
            (root / "B-batt-m1-s7.log").write_text(make_log(ok=False), encoding="utf-8")
            result = ab_read.analyze(
                ab_read.discover_logs(root, "A"),
                ab_read.discover_logs(root, "B"),
            )
            self.assertEqual(result["core"]["verdict"], "FAIL")
            self.assertEqual(result["core"]["bad_b"], ["B-batt-m1-s7.log"])

    def test_cpu_warn_and_spike_tripwire(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            (root / "A-batt-m1-s7.log").write_text(
                make_log(cpu_ms=40.0, max_us=20_000), encoding="utf-8"
            )
            (root / "B-batt-m1-s7.log").write_text(
                make_log(cpu_ms=43.0, max_us=36_000), encoding="utf-8"
            )
            cpu = ab_read.compute_cpu_tripwire(
                ab_read.discover_logs(root, "A"),
                ab_read.discover_logs(root, "B"),
            )
            self.assertIn("CPU-WARN", cpu["verdict"])
            self.assertIn("CPU-SPIKE", cpu["verdict"])

    def test_stuck_lockout_and_clean_cpu_summary(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            (root / "A-batt-m1-s7.log").write_text(make_log(), encoding="utf-8")
            (root / "B-batt-m1-s7.log").write_text(
                make_log(
                    stuckep_lines=[
                        "STUCKEP place=2 team=1 t0=10.0 t1=30.0 at=12.0,1.0,16.0",
                        "STUCKEP place=2 team=1 t0=40.0 t1=65.0 at=12.5,1.0,16.5",
                    ]
                ),
                encoding="utf-8",
            )
            clean = root / "clean-cpu-j4"
            clean.mkdir()
            (clean / "batt-m1-s7.log").write_text(make_log(cpu_ms=44.5, p99_us=3500, max_us=19000), encoding="utf-8")
            (clean / "tdm-m1-s7.log").write_text(make_log(cpu_ms=39.5, p99_us=3100, max_us=15000), encoding="utf-8")

            result = ab_read.analyze(
                ab_read.discover_logs(root, "A"),
                ab_read.discover_logs(root, "B"),
                events_root=root,
                clean_cpu_dir=clean,
            )
            self.assertEqual(result["stuck"]["stuck_verdict"], "LOCKOUT")
            self.assertIsNotNone(result["clean_cpu"])
            self.assertAlmostEqual(result["clean_cpu"]["mean_ms"], 42.0, places=2)
            self.assertTrue(result["clean_cpu"]["target_met"])

    def test_a_clean_cpu_match_that_stopped_or_was_not_played_is_told(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            clean = root / "clean-cpu-j4"
            clean.mkdir()
            for cell in ("batt-m1", "tdm-m1", "tdm-m3"):
                for arm in "AB":
                    (root / f"{arm}-{cell}-s7.log").write_text(make_log(), encoding="utf-8")
                (clean / f"{cell}-s7.log").write_text(make_log(cpu_ms=40.0, p99_us=3500, max_us=19000), encoding="utf-8")

            def strict() -> tuple[int, str]:
                with contextlib.redirect_stdout(io.StringIO()) as out:
                    return ab_read.main([str(root), "--strict"]), out.getvalue()

            rc, text = strict()
            self.assertEqual(rc, 0, text)
            self.assertNotIn("does not tell", text)
            (clean / "tdm-m3-s7.log").write_text("the match stopped\n", encoding="utf-8")
            (clean / "batt-m1-s7.log").unlink()
            rc, text = strict()
            self.assertEqual(rc, 1)
            self.assertIn("FAIL: the clean CPU run does not tell tdm-m3-s7, batt-m1 (rerun it)", text)
            self.assertIn("target <= 50 ms/s: not met", text)


class LoneFolderTests(unittest.TestCase):
    """A run folder of lone cells: the limits of lone play decide, by the evidence this reader finds in the logs."""

    def folder(self, tmp: str, **b: object) -> pathlib.Path:
        root = pathlib.Path(tmp)
        for seed in (1, 2):
            cell = f"ffa8-m3-s{seed}"
            for arm, more in (("A", {}), ("B", b)):
                (root / f"{arm}-{cell}.log").write_text(lone_log(cell, **more), encoding="utf-8")
                # The bots' notes: an empty folder of them is a run that wrote notes and had no loop.
                (root / f"events-{arm}-{cell}").mkdir()
        return root

    def report(self, root: pathlib.Path, *args: str) -> tuple[int, str]:
        with contextlib.redirect_stdout(io.StringIO()) as out:
            rc = ab_read.main([str(root), "--strict", *args])
        return rc, out.getvalue()

    def test_the_lone_limits_decide(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            rc, text = self.report(self.folder(tmp))
            self.assertEqual(rc, 0, text)
            self.assertIn("pairs 2 (A only 0, B only 0)", text)
            self.assertIn("verdict lone ffa: PASS", text)
            self.assertNotIn("release gate summary", text)

    def test_a_missed_limit_fails_strict_and_is_in_the_json(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = self.folder(tmp, fields={"stranded": 1})
            rc, text = self.report(root, "--json", str(root / "out.json"))
            self.assertEqual(rc, 1)
            self.assertIn("verdict lone ffa: FAIL (stranded lives)", text)
            lone = json.loads((root / "out.json").read_text(encoding="utf-8"))["lone"]["ffa"]
            self.assertEqual(lone["gates"]["stranded lives"]["value"], 2)

    def test_the_clean_cpu_folder_and_the_stuck_spots_are_read_for_lone_cells(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = self.folder(tmp)
            path = root / "B-ffa8-m3-s1.log"
            spot = "STUCKEP place=2 team=0 t0=10.0 t1=90.0 at=12.0,1.0,16.0\n"
            path.write_text(spot + path.read_text(encoding="utf-8"), encoding="utf-8")
            (root / "clean-cpu-j4").mkdir()
            cost = "  thread CPU: bots 61.0 ms a second\n"
            poll = "  thread CPU poll us p50 490, p99 4000, p99.9 9000, max 20000\ntest result: ok. 1 passed\n"
            log = root / "clean-cpu-j4" / "ffa8-m3-s7.log"
            log.write_text(cost + poll, encoding="utf-8")
            rc, text = self.report(root)
            self.assertEqual(rc, 1)
            self.assertIn("verdict lone ffa: FAIL (lockouts and loops;CPU, clean mean of a size)", text)
            self.assertRegex(text, r"own stuck spots.*: 80 s, 2\.5 % of the living time\n    m3 \(14, 1, 18\) 80 s \(matches 1, bots 1\)")
            # A match that stopped, or told no worst poll, is no cheap one.
            for part in (cost, cost + "test result: ok. 1 passed\n", cost + poll.replace("ok", "FAILED")):
                log.write_text(part, encoding="utf-8")
                self.assertIn("the clean CPU run does not tell m3 of 8", self.report(root)[1])
            log.unlink()
            self.assertIn("the clean CPU run does not tell m3 of 8", self.report(root)[1])

    def test_the_teams_sums_line_is_not_taken_from_the_lone_one(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = self.folder(tmp)
            rows, bad = ab_read.parse_logs(ab_read.discover_logs(root, "A"))
            self.assertEqual(bad, [])
            self.assertEqual([row["kills"] for row in rows.values()], [40, 40])

    def test_the_changes_word_is_one_of_the_table(self) -> None:
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stderr(io.StringIO()):
            root = self.folder(tmp)
            with self.assertRaises(SystemExit):
                self.report(root, "--change", "speed")
            self.assertEqual(self.report(root, "--change", "pace,piling")[0], 0)


if __name__ == "__main__":
    unittest.main()
