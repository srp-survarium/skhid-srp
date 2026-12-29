"""Unit tests of moves/ffa-m1a-mode-nested.py (`tools/check bot-refactor`)."""

import importlib.util
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("mode_nested", HERE / "moves/ffa-m1a-mode-nested.py")
mn = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(mn)

BOTS = "crate::v026g::bots"


class ModeNested(unittest.TestCase):
    def test_nests_a_mode_and_its_path(self):
        for src, want in [
            ("//! let s = field(Mode::Batteries);", "//! let s = field(Mode::Teams(TeamMode::Batteries));"),
            ("a(super::view::Mode::Research)", f"a(super::view::Mode::Teams({BOTS}::objective::TeamMode::Research))"),
            (f"a({BOTS}::objective::Mode::Batteries)", f"a({BOTS}::objective::Mode::Teams({BOTS}::objective::TeamMode::Batteries))"),
        ]:
            self.assertEqual(mn.rewrite(src), (want, 1), src)
            self.assertEqual(mn.rewrite(want), (want, 0), want)

    def test_leaves_other_modes(self):
        for src in ["RuleMode::Batteries", "GameMode::Research", "Mode::Verify(1.0)", "Mode::ALL", "TeamMode::Batteries", "Mode::Researched"]:
            self.assertEqual(mn.rewrite(src), (src, 0), src)

    def test_imports_beside_the_scopes_own(self):
        src = (
            f"mod tests {{\n    use {BOTS}::view::{{Mode, Sound}};\n    fn a() {{ f(Mode::Batteries); }}\n}}\n"
            f"mod more {{\n    use {BOTS}::view::Mode;\n    fn a() {{ f(Mode::ALL); }}\n}}\n"
        )
        new, edits = mn.rewrite(src)
        self.assertEqual(edits, 1)
        self.assertIn(f"    use {BOTS}::objective::{{Mode, TeamMode}};\n    use {BOTS}::view::Sound;\n", new)
        self.assertIn(f"    use {BOTS}::view::Mode;\n", new)

    def test_imports_by_the_glob_where_only_the_server_names_mode(self):
        src = (
            "use super::view::{MatchView, Mode};\nfn f(m: Mode) {}\n#[cfg(test)]\nmod tests {\n    use super::*;\n"
            "    fn a() { f(Mode::Batteries); g(Mode::Research); }\n}\n"
        )
        new, _ = mn.rewrite(src)
        self.assertIn("use super::view::{MatchView, Mode};\n", new)
        self.assertEqual(new.count(f"    use super::*;\n    use {BOTS}::objective::TeamMode;\n"), 1)
        self.assertEqual(mn.rewrite(new), (new, 0))


if __name__ == "__main__":
    unittest.main()
