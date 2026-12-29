"""Tests of open_fire_read.py on made-up logs."""

from __future__ import annotations

import contextlib
import io
import json
import pathlib
import tempfile
import unittest

import open_fire_read

BANDS = [0, 5, 10, 25, 50, 70, 85]


def log(*rows: list[int]) -> str:
    return "  routes: idle 1\n  opened fire by hidden share: " + json.dumps({"bands": BANDS, "rows": rows}) + "\n"


class OpenFireRead(unittest.TestCase):
    def test_a_hidden_man_is_held_against_an_open_one_as_far_away(self) -> None:
        # Near men in the open are fired at every second time, far ones one time in ten; the hidden ones, all far, one in twenty.
        counts = open_fire_read.read_log(log([0, 0, 0, 1, 100, 50], [0, 0, 0, 8, 100, 10], [0, 0, 6, 8, 40, 2]))
        self.assertEqual(open_fire_read.at_like_distance([counts], "all"), {85: (0.5, 40, 2)})

    def test_a_distance_with_few_open_men_says_nothing(self) -> None:
        counts = open_fire_read.read_log(log([0, 0, 0, 1, 14, 7], [0, 0, 4, 1, 40, 2]))
        self.assertEqual(open_fire_read.at_like_distance([counts], "all"), {})

    def test_a_line_just_opened_is_in_both_tables_and_held_against_its_own(self) -> None:
        rows = [0, 1, 0, 2, 20, 10], [0, 0, 0, 2, 20, 0], [0, 1, 5, 2, 20, 5], [1, 1, 5, 2, 20, 10]
        counts = open_fire_read.read_log(log(*rows), crew=0)
        self.assertEqual(open_fire_read.at_like_distance([counts], "just opened"), {70: (0.5, 20, 5)})
        self.assertEqual(open_fire_read.at_like_distance([counts], "all"), {70: (1.0, 20, 5)})

    def test_the_arms_of_a_folder(self) -> None:
        with tempfile.TemporaryDirectory() as name:
            folder = pathlib.Path(name)
            for arm, opened in (("A", 8), ("B", 2)):
                text = log([0, 0, 0, 2, 20, 10], [0, 0, 4, 2, 20, opened])
                (folder / f"{arm}-m1-s7.log").write_text(text, encoding="utf-8")
            (folder / "build-A.log").write_text("nothing\n", encoding="utf-8")
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(open_fire_read.main([name]), 0)
            self.assertIn("arm A    50 %+ 0.80 ± 0.00 (8 of 20)   [1 matches]", out.getvalue())
            self.assertIn("arm B    50 %+ 0.20 ± 0.00 (2 of 20)", out.getvalue())

    def test_a_folder_that_says_nothing_is_not_a_pass(self) -> None:
        with tempfile.TemporaryDirectory() as name, contextlib.redirect_stderr(io.StringIO()):
            (pathlib.Path(name) / "A-m1-s7.log").write_text("  routes: idle 1\n", encoding="utf-8")
            self.assertEqual(open_fire_read.main([name]), 1)


if __name__ == "__main__":
    unittest.main()
