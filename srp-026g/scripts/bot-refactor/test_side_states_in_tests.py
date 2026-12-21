"""Unit tests of moves/ffa-s2a-side-states-in-tests.py (`tools/check bot-refactor`)."""

import importlib.util
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("side_states_in_tests", HERE / "moves/ffa-s2a-side-states-in-tests.py")
ss = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ss)


class SideStatesInTests(unittest.TestCase):
    def test_rewrites(self):
        for src, want in [
            ("assert!(bots.teams[0].knowledge.x.is_empty());", "assert!(bots.sides.of(Side::FIRST).knowledge.x.is_empty());"),
            ("let k = mixed.teams[1].clock;", "let k = mixed.sides.of(Side::SECOND).clock;"),
            ("let own = bots.teams[usize::from(body.team)]", "let own = bots.sides.of(Side::of_byte(body.team))"),
            ("assert_eq!(bots.teams[1].last_commander, Some(now));", "assert_eq!(bots.sides.of(Side::SECOND).clock.last, Some(now));"),
            ("    bots.teams[0].next_commander = wake;", "    bots.sides.of_mut(Side::FIRST).clock.next = wake;"),
            ("    bots.teams[0].next_commander == wake", "    bots.sides.of(Side::FIRST).clock.next == wake"),
            ("    let state = &mut bots.teams[usize::from(team)];", "    let state = bots.sides.of_mut(Side::of_byte(team));"),
            ("let mut t = TeamTunings::new(a);\nt.give_team1(b);", "let mut t = CrewTunings::new(a);\nt.give_second(b);"),
            ("bots.tunings.of(bot.side).aim", "bots.sides.tuning_of(bot.side).aim"),
            ("&bots.tunings.match_wide().hazard", "&bots.sides.match_wide().hazard"),
            ("pockets(tunings.of(Side::of_byte(team)))", "pockets(tunings.of_side(Side::of_byte(team)))"),
        ]:
            self.assertEqual(ss.rewrite(src)[0], want, src)

    def test_leaves_production_and_numbers_of_their_own(self):
        for src in ["self.teams[0].skill", "bots.teams[team].knowledge", "bots.teams.get(team)", "x.tunings_of(a)", "gate.teams[0]"]:
            self.assertEqual(ss.rewrite(src), (src, 0), src)


if __name__ == "__main__":
    unittest.main()
