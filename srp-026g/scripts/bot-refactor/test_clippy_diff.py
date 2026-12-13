"""Unit tests of clippy_diff.py (`tools/check bot-refactor`)."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import clippy_diff as cd  # noqa: E402

LOG = """    Checking match-server v0.1.0 (/src/servers/match-server)
error: using `clone` on type `Estimate` which implements the `Copy` trait
   --> servers/match-server/src/v026g/bots/contact.rs:120:9
    |
error: using `clone` on type `Estimate` which implements the `Copy` trait
   --> servers/match-server/src/v026g/bots/contact.rs:300:9
error: items after a test module
  --> servers/match-server/src/v026g/bots/plays/memo.rs:10:1
error: could not compile `match-server` (lib test) due to 3 previous errors
"""


class Findings(unittest.TestCase):
    def test_counts_by_message_and_file_without_lines(self):
        found, errors, unlocated = cd.findings(LOG)
        self.assertEqual(found["using `clone` on type `Estimate` which implements the `Copy` trait | servers/match-server/src/v026g/bots/contact.rs"], 2)
        self.assertEqual(sum(found.values()), 3)
        self.assertEqual(errors, 0)
        self.assertEqual(unlocated, [])

    def test_a_compiler_error_is_counted_apart(self):
        found, errors, _ = cd.findings("error[E0425]: cannot find value `x` in this scope\n --> a.rs:1:1\n")
        self.assertEqual(errors, 1)

    def test_only_findings_beyond_the_base_are_new(self):
        now, _, _ = cd.findings(LOG + "error: items after a test module\n  --> servers/match-server/src/v026g/bots/plays/memo.rs:99:1\n")
        base, _, _ = cd.findings(LOG)
        self.assertEqual(sum((now - base).values()), 1)
        self.assertEqual(sum((base - base).values()), 0)

    def test_a_finding_moved_with_its_module_into_its_own_file_is_the_bases(self):
        lint = "error: field assignment outside of initializer\n  --> servers/match-server/src/v026g/bots/{}:{}:1\n"
        base, _, _ = cd.findings(lint.format("reflex.rs", 10) * 2)
        now, _, _ = cd.findings(lint.format("reflex/tests.rs", 3) * 3 + lint.format("motor/tests.rs", 4))
        moved = cd.moved_from_parent(now - base, base - now)
        self.assertEqual(sum(moved.values()), 2)
        # Two of the base's moved; the third in reflex/tests.rs and the one in motor/tests.rs are new.
        self.assertEqual(sum(((now - base) - moved).values()), 2)
        # Still in the parent file: the base's own, nothing left over to excuse a child's.
        now, _, _ = cd.findings(lint.format("reflex.rs", 10) * 2 + lint.format("reflex/tests.rs", 3))
        self.assertEqual(sum(cd.moved_from_parent(now - base, base - now).values()), 0)


class Failures(unittest.TestCase):
    def run_main(self, text, *args):
        import tempfile
        with tempfile.NamedTemporaryFile("w", suffix=".log", delete=False, encoding="utf-8") as f:
            f.write(text)
        try:
            return cd.main([f.name, *args])
        finally:
            os.unlink(f.name)

    def test_a_failure_with_no_location_is_an_error(self):
        for log in [
            "error: no such command: `clippy`\n",
            "error: could not compile `match-server` (lib)\n\nCaused by:\n  process didn't exit successfully (signal: 9, SIGKILL: kill)\n",
            "error: failed to run custom build command for `skhid-patches v0.1.0`\n",
        ]:
            self.assertEqual(self.run_main(log, "--failed", "--crate", "match-server"), 1, log)

    def test_lint_findings_of_the_crate_explain_a_failure_the_base_had(self):
        self.assertEqual(self.run_main(LOG, "--failed", "--crate", "match-server"), 1)
        import tempfile
        with tempfile.NamedTemporaryFile("w", suffix=".log", delete=False, encoding="utf-8") as f:
            f.write(LOG)
        try:
            self.assertEqual(self.run_main(LOG, "--base", f.name, "--failed", "--crate", "match-server"), 0)
            other = LOG.replace("`match-server` (lib test)", "`mapdata` (lib)")
            self.assertEqual(self.run_main(other, "--base", f.name, "--failed", "--crate", "match-server"), 1)
        finally:
            os.unlink(f.name)


if __name__ == "__main__":
    unittest.main()
