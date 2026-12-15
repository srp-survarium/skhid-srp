"""Unit tests of test_counts.py (`tools/check bot-refactor`)."""

import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import test_counts as tc  # noqa: E402


class Counts(unittest.TestCase):
    def test_sums_result_lines(self):
        log = "test result: ok. 12 passed; 0 failed; 1 ignored\n...\ntest result: FAILED. 3 passed; 2 failed; 0 ignored\n"
        self.assertEqual(tc.counts(log), (15, 2, 2))

    def test_a_filter_that_matched_nothing_is_zero(self):
        log = "running 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5120 filtered out\n"
        self.assertEqual(tc.counts(log), (0, 0, 1))
        with tempfile.NamedTemporaryFile("w", suffix=".log", delete=False) as f:
            f.write(log)
        try:
            self.assertEqual(tc.main([f.name, "--min", "1"]), 1)
            self.assertEqual(tc.main([f.name]), 0)
        finally:
            os.unlink(f.name)


if __name__ == "__main__":
    unittest.main()
