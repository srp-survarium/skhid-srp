"""release/perf-table's reading of the hit registration lines (logs/hits.log): the lines are the
match server's own (`client_report.rs`, `hits_line`: its tests hold the same text), an ordinary
match's and one that plays the confirmed-view trial.

  python3 release/test_perf_table.py
"""

import contextlib
import importlib.machinery
import importlib.util
import io
import pathlib
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
loader = importlib.machinery.SourceFileLoader("perf_table", str(HERE / "perf-table"))
perf_table = importlib.util.module_from_spec(importlib.util.spec_from_loader("perf_table", loader))
loader.exec_module(perf_table)

STAMP = "2026-12-11T10:00:00Z [hits] "
ORDINARY = (STAMP + "Ivan (account 7), match 0x1, minute 1, shots 900, markers 120, confirmed 118, markers without a "
            "confirmed hit 6, confirmed without a marker 4, markers unsettled 1, kills 9, deaths 7, both died 1, trial none")
TRIAL = (STAMP + "Ivan (account 7), match 0x80000001, ended, shots 900, markers 120, confirmed 118, markers without a "
         "confirmed hit 6, confirmed without a marker 4, markers unsettled 0, kills 0, deaths 0, both died 0, trial "
         "confirmed-view, seconds by age 1/0/0/0/0/0/2/0/0/0/0, shown jump 0/0/0/0/1 sum 450, shown reversal "
         "0/1/0/0/0 sum 90, shown stop 0/0/1/0/0 sum 130, shown crouch 0/0/0/0/0 sum 0, shown rest 1/1/0/0/0 sum "
         "54, greatest 450, under 0/1/0, moved 1 ticks 3 cm, steps late 0/0/1 age 0/1/0 knot 1/0/0 other 0/0/0, "
         "shooting levels 0/0/0/0/0/1/0/0/0/0 declared 120 mm 0/1/0/0/0 sum 55 cover 0 lower 1 sum 55 cover 0, hit "
         "levels 0/0/0/0/0/0/0/0/0/1 declared 150 mm 0/0/0/1/0 sum 260 cover 1 lower 1 sum 260 cover 1")
# revision 92's line: no kills, no trial's counters
BEFORE = (STAMP + "Olga (account 9), match 0x2, ended, shots 10, markers 2, confirmed 2, markers without a "
          "confirmed hit 0, confirmed without a marker 0, markers unsettled 0, trial none")


class HitLines(unittest.TestCase):
    def test_an_ordinary_match(self):
        h = perf_table.parse_hits(ORDINARY)
        self.assertEqual((h["account"], h["match"], h["shots"], h["markers_unconfirmed"]), (7, "0x1", 900, 6))
        self.assertEqual((h["kills"], h["deaths"], h["both_died"], h["trial"]), (9, 7, 1, None))
        before = perf_table.parse_hits(BEFORE)
        self.assertEqual((before["shots"], before["kills"], before["trial"]), (10, None, None))

    def test_a_trial_match(self):
        t = perf_table.parse_hits(TRIAL)["trial"]
        self.assertEqual(t["seconds"], [1, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0])
        self.assertEqual(t["shown"]["jump"], {"bins": [0, 0, 0, 0, 1], "sum_mm": 450})
        self.assertEqual(t["shown"]["rest"], {"bins": [1, 1, 0, 0, 0], "sum_mm": 54})
        self.assertEqual((t["greatest_mm"], t["under"], t["moved"]), (450, [0, 1, 0], {"ticks": 1, "sum_cm": 3}))
        self.assertEqual(t["steps"], {"late": [0, 0, 1], "age": [0, 1, 0], "knot": [1, 0, 0], "other": [0, 0, 0]})
        self.assertEqual(t["shooting"], {"levels": [0, 0, 0, 0, 0, 1, 0, 0, 0, 0], "declared_ms": 120,
                                         "bins": [0, 1, 0, 0, 0], "sum_mm": 55, "cover": 0, "lower": 1,
                                         "lower_sum_mm": 55, "lower_cover": 0})
        self.assertEqual((t["hit"]["levels"][9], t["hit"]["cover"], t["hit"]["lower_cover"]), (1, 1, 1))
        # words this tool does not know are no trial's counters
        self.assertIsNone(perf_table.parse_trial("confirmed-view, seconds by age 1/0"))

    def test_the_tables(self):
        with tempfile.TemporaryDirectory() as folder:
            perf, hits = pathlib.Path(folder, "perf.log"), pathlib.Path(folder, "hits.log")
            perf.write_text("")
            hits.write_text("\n".join([ORDINARY, TRIAL, BEFORE]) + "\n")
            out = io.StringIO()
            sys.argv = ["perf-table", str(perf), "--hits", str(hits)]
            with contextlib.redirect_stdout(out):
                perf_table.main()
        text = out.getvalue()
        self.assertIn("3 hit registrations, 1 of matches that play the confirmed-view trial", text)
        # ordinary: both lines' counts, the trades a hundred deaths (1 of 7)
        self.assertIn("| ordinary | 2 | 2 | 2 | 910 | 122 | 120 | 49.2 | 33.3 | 9 | 7 | 1 | 14.3 | - | - | - |", text)
        self.assertIn("| trial | 1 | 1 | 1 | 900 | 120 | 118 | 50.0 | 33.9 | 0 | 0 | 0 | - | - | - | - |", text)
        # the same accounts: account 7 alone has both kinds
        self.assertIn("| ordinary | 1 | 1 | 1 | 900 |", text)
        # shown: 5 ticks, 724 mm in all, 4 of them over 5 cm; a third of the seconds at no age, mean 60 ms;
        # 5 ticks are a quarter second of a drawn player: a step in it is 240 a minute
        self.assertIn("| all | 1 | 33.3 | 60 | 5 | 144.8 | 80.0 | 40.0 | 20.0 | 20.0 | 450 | 200.0 | 0.0 | 20.0 | 3.0 | "
                      "240.0/240.0/240.0 | 240.0/240.0/0.0 | 240.0/0.0/0.0 | 0.0/0.0/0.0 |", text)
        self.assertIn("| 7 Ivan | 1 | 33.3 | 60 | 5 |", text)
        self.assertIn("| jump | 1 | 20.0 | 450.0 | 0.0 | 0.0 | 0.0 | 0.0 | 100.0 |", text)
        self.assertIn("| all | 1 | 1 | 90 | 120 | 0/0/0/0/0/1/0/0/0/0 | 55.0 | 0.0 | 0.0 | 0.0 | 0 | 0.0 | 1 | 55.0 | 0.0 |", text)
        self.assertIn("| 0x80000001 | 1 | 1 | 150 | 150 | 0/0/0/0/0/0/0/0/0/1 | 260.0 | 0.0 | 100.0 | 100.0 | 1 | 100.0 | 1 | "
                      "260.0 | 100.0 |", text)


if __name__ == "__main__":
    unittest.main()
