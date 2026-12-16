"""Unit tests for h2h-read.py (no game data or compiled binaries required)."""

from __future__ import annotations

import contextlib
import importlib.util
import io
import pathlib
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("h2h_read", HERE / "h2h-read.py")
assert SPEC and SPEC.loader
h2h_read = importlib.util.module_from_spec(SPEC)
# Registered before it runs: its dataclass looks its module up.
sys.modules["h2h_read"] = h2h_read
SPEC.loader.exec_module(h2h_read)


def write(folder: pathlib.Path, name: str, scores: tuple[int, int] | None, goal_s: int | None = None) -> None:
    lines = ["running 1 test", "  owner-test research answers: attacks on an owned unit 0"]
    if scores is not None:
        goal = f"reached at {goal_s} s" if goal_s is not None else "not reached"
        lines.append(f"  owner-test research: scores [{scores[0]}, {scores[1]}], the goal {goal}")
    lines.append("test result: ok. 1 passed")
    (folder / name).write_text("\n".join(lines) + "\n", encoding="utf-8")


def run(folder: pathlib.Path, tested: str = "A=0,B=1") -> str:
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        assert h2h_read.main([str(folder), "--tested", tested]) == 0
    return out.getvalue()


class H2hReadTest(unittest.TestCase):
    def test_the_tested_side_is_read_by_arm_and_paired_by_map_and_seed(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            # Map 1 seed 7: arm A tested team 0 wins 100-60 at the goal; arm B tested team 1 loses 40-50.
            write(folder, "A-research-m1-s7.log", (100, 60), goal_s=600)
            write(folder, "B-research-m1-s7.log", (50, 40))
            # Map 2 seed 7: a tie in A (half a win), B tested team 1 wins 30-20.
            write(folder, "A-research-m2-s7.log", (25, 25))
            write(folder, "B-research-m2-s7.log", (20, 30))
            # Another mode's cell, an unpaired one and a failed one are left out.
            write(folder, "A-tdm-m1-s7.log", (0, 0))
            write(folder, "A-research-m3-s7.log", (10, 0))
            write(folder, "B-research-m4-s7.log", None)
            text = run(folder)
        self.assertIn("2 pairs (4 matches), 1 unpaired, 1 logs with no score line", text)
        # Wins: 1 + 0 + 0.5 + 1.
        self.assertIn("wins: 2.5 of 4 (62.5 %), ties 1", text)
        self.assertIn("arm A 1.5/2, arm B 1/2", text)
        # Pair means: (40 - 10) / 2 = 15 and (0 + 10) / 2 = 5: mean 10, sd 7.07, z 2.
        self.assertIn("mean +10.00 a match, sd of the pair means 7.07, z +2.00", text)
        self.assertIn("the goal: reached in 1 of 4 matches, the tested side first in 1, median at 600 s", text)
        self.assertIn("m1 1/2 +15.0 | m2 1.5/2 +5.0", text)
        self.assertIn("verdict: TESTED-BETTER", text)

    def test_the_sides_swap_with_tested(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            write(folder, "A-research-m1-s7.log", (100, 60))
            write(folder, "B-research-m1-s7.log", (50, 40))
            write(folder, "A-research-m1-s8.log", (70, 60))
            write(folder, "B-research-m1-s8.log", (55, 40))
            text = run(folder, "A=1,B=0")
        # The tested side is team 1 in A and team 0 in B: margins -40 and +10, -10 and +15.
        self.assertIn("wins: 2 of 4", text)
        self.assertIn("mean -6.25 a match", text)

    def test_a_team_read_pairs_one_teams_margin_across_the_arms(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            # Team 0: +40 in A, +10 in B (diff +30); -10 in A, -15 in B (diff +5); a tie in A, -10 in B (diff +10).
            write(folder, "A-research-m1-s7.log", (100, 60))
            write(folder, "B-research-m1-s7.log", (50, 40))
            write(folder, "A-research-m1-s8.log", (60, 70))
            write(folder, "B-research-m1-s8.log", (40, 55))
            write(folder, "A-research-m2-s7.log", (30, 30))
            write(folder, "B-research-m2-s7.log", (20, 30))
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                assert h2h_read.main([str(folder), "--team", "0"]) == 0
            text = out.getvalue()
        self.assertIn("ab research: team 0 in both arms; 3 pairs (6 matches)", text)
        self.assertIn("arm A: wins 1.5 of 3 (50.0 %), mean margin +10.00", text)
        self.assertIn("arm B: wins 1 of 3 (33.3 %), mean margin -5.00", text)
        # Diffs 30, 5, 10: mean 15, sd 13.23, z 1.96.
        self.assertIn("mean +15.00 a match, sd 13.23, z +1.96", text)
        self.assertIn("verdict: LEVEL", text)

    def test_tested_names_both_arms_on_different_teams(self) -> None:
        for bad in ("A=0", "A=0,B=0", "A=2,B=1", "C=0,B=1", "A=0,A=1"):
            with self.assertRaises(ValueError, msg=bad):
                h2h_read.parse_tested(bad)
        self.assertEqual(h2h_read.parse_tested("B=0, A=1"), {"A": 1, "B": 0})


if __name__ == "__main__":
    unittest.main()
