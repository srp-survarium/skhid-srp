"""Unit tests of digest-compare.py (`tools/check bot-bench`)."""

import importlib.util
import pathlib
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("digest_compare", HERE / "digest-compare.py")
dc = importlib.util.module_from_spec(spec)
sys.modules["digest_compare"] = dc
spec.loader.exec_module(dc)


def log(decisions: str, fingerprint: str | None = None) -> str:
    out = f"  level_03/day_2 8v8: decisions {decisions} (100 inputs, 20 notes)\n"
    if fingerprint:
        out += f"  level_03/day_2 8v8: fingerprint {fingerprint} (50 ticks)\n"
    return out + "test result: ok. 1 passed; 0 failed\n"


class Compare(unittest.TestCase):
    def folder(self, cells: dict) -> pathlib.Path:
        root = pathlib.Path(tempfile.mkdtemp())
        for name, text in cells.items():
            (root / name).write_text(text)
        return root

    def test_identical_cells_pass(self):
        f = self.folder({"A-batt-m3-s1.log": log("aa", "f1"), "B-batt-m3-s1.log": log("aa", "f1")})
        self.assertEqual(dc.compare(f)[:2], (1, 1))
        self.assertEqual(dc.main([str(f)]), 0)

    def test_a_lone_cells_line_is_read_by_its_own_label(self):
        lone = [log(digest, "f1").replace("8v8", "10ffa") for digest in ("aa", "ab")]
        self.assertEqual(dc.compare(self.folder({"A-ffa10-m3-s1.log": lone[0], "B-ffa10-m3-s1.log": lone[0]}))[:2], (1, 1))
        self.assertEqual(dc.compare(self.folder({"A-ffa10-m3-s1.log": lone[0], "B-ffa10-m3-s1.log": lone[1]}))[:2], (1, 0))

    def test_a_differing_digest_or_fingerprint_fails(self):
        f = self.folder({
            "A-batt-m3-s1.log": log("aa", "f1"), "B-batt-m3-s1.log": log("ab", "f1"),
            "A-tdm-m3-s1.log": log("aa", "f1"), "B-tdm-m3-s1.log": log("aa", "f2"),
        })
        cells, same, report = dc.compare(f)
        self.assertEqual((cells, same), (2, 0))
        self.assertTrue(any("fingerprint only" in r for r in report))
        self.assertEqual(dc.main([str(f)]), 1)

    def test_a_cell_without_its_line_fails_and_no_cells_fail(self):
        f = self.folder({"A-timed-m3-s1.log": log("aa"), "B-timed-m3-s1.log": "running 0 tests\n"})
        self.assertEqual(dc.compare(f)[:2], (1, 0))
        self.assertEqual(dc.main([str(self.folder({}))]), 1)

    def test_a_fingerprint_in_one_arm_only_compares_the_decisions(self):
        f = self.folder({"A-batt-m3-s1.log": log("aa"), "B-batt-m3-s1.log": log("aa", "f1")})
        cells, same, report = dc.compare(f)
        self.assertEqual((cells, same), (1, 1))
        self.assertIn("one arm only", report[0])

    def test_the_first_differing_tick_is_named(self):
        f = self.folder({"A-batt-m3-s1.log": log("aa", "f1"), "B-batt-m3-s1.log": log("ab", "f2")})
        for arm, rows in (("A", ["0\t11\t11", "16\t22\t33"]), ("B", ["0\t11\t11", "16\t23\t34"])):
            d = f / f"fingerprint-{arm}-batt-m3-s1"
            d.mkdir()
            (d / "level_03-2-8v8-s1.tsv").write_text("\n".join(rows) + "\n")
        report = dc.compare(f)[2]
        self.assertIn("tick 1 at clock 16 ms", report[0])


if __name__ == "__main__":
    unittest.main()
