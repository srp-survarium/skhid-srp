"""Unit tests of moves/ffa-s3-standing-in-tests.py (`tools/check bot-refactor`)."""

import importlib.util
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("standing_in_tests", HERE / "moves/ffa-s3-standing-in-tests.py")
st = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(st)


class StandingInTests(unittest.TestCase):
    def test_rewrites(self):
        for src, want in [
            ("            s.view.points = [30, 10];", "            s.view.standing.set_points([30, 10]);"),
            ("        self.view.points = [ours, theirs];", "        self.view.standing.set_points([ours, theirs]);"),
            ("        view_t1.points = [2, 4];", "        view_t1.standing.set_points([2, 4]);"),
            (
                "    s.view.points = if behind { [u32::from(team == 1), u32::from(team == 0)] } else { [0, 0] };",
                "    s.view.standing.set_points(if behind { [u32::from(team == 1), u32::from(team == 0)] } else { [0, 0] });",
            ),
            ("        s.view.can_respawn = [true, false];", "        s.view.standing.set_can_respawn([true, false]);"),
            ("        view.can_respawn = [can_respawn, true];", "        view.standing.set_can_respawn([can_respawn, true]);"),
            ("MatchSignals { score_gap: -2.0, ..MatchSignals::default() }", "MatchSignals { score_gap: Some(-2.0), ..MatchSignals::default() }"),
            ("let at = |gap| MatchSignals { score_gap: gap, ..MatchSignals::default() }", "let at = |gap| MatchSignals { score_gap: Some(gap), ..MatchSignals::default() }"),
            ("ZoneErrand::Carry { time_left_s: 60.0, score_gap: 0.0 }", "ZoneErrand::Carry { time_left_s: 60.0, score_gap: Some(0.0) }"),
            ("        s.sig.score_gap = -2.0;", "        s.sig.score_gap = Some(-2.0);"),
            ("let out = assign_trapped(asking, now, 0.0, &[], shaky, Pass::default());", "let out = assign_trapped(asking, now, Some(0.0), &[], shaky, Pass::default());"),
        ]:
            self.assertEqual(st.rewrite(src)[0], want, src)

    def test_leaves_production_and_other_points(self):
        for src in [
            "    game.points[0] = 1;",
            "    state.points = scores.map(|s| u32::from(s) * MICRO);",
            "    game.points = [0, 3];",
            "            score_gap: view.objective().score_gap_full_at(view, side, full_tickets),",
            "    pub(super) score_gap: Option<f32>,",
            "    Carry { time_left_s: f32, score_gap: Option<f32> },",
            "        ZoneErrand::Carry { time_left_s: view.time_left_s, score_gap }",
            "            score_gap: Some(2.0),",
            "            standing: self.standing,",
        ]:
            self.assertEqual(st.rewrite(src), (src, 0), src)


if __name__ == "__main__":
    unittest.main()
