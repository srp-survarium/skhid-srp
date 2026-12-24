//! How a team's skill follows the score (`bots/score_skill.rs`): how much of it either side gets, and the leads that call for it.

use serde::Deserialize;
use serde::Serialize;

use super::Check;
use super::check;

/// On top of the difficulty dial ([`super::SkillTuning`]): the bots of the side behind get better, those of the side clearly ahead
/// aim and react worse, the more decided the match is. With the gain and the loss 0 the score moves nobody's
/// skill.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ScoreTuning {
    /// The most the skill of the side behind gains, tactics too; 0: it gains nothing.
    pub(crate) behind_gain: f32,
    /// The most the aim and the reactions of the side ahead lose, its tactics nothing; 0: they lose nothing.
    pub(crate) ahead_loss: f32,
    /// The most either changes at one look (`skill.every_s`), both ways.
    pub(crate) step: f32,
    /// The leads that call for it, by mode.
    pub(crate) leads: ScoreLeads,
}

impl Default for ScoreTuning {
    fn default() -> Self {
        Self { behind_gain: 0.3, ahead_loss: 0.2, step: 0.1, leads: ScoreLeads::default() }
    }
}

/// A table of leads for each mode of two teams, in the mode's own points: batteries home, tickets, Research's points, rounds. Blackout and
/// Faction Wars are matches of Batteries.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ScoreLeads {
    pub(crate) batteries: LeadTable,
    pub(crate) timed: LeadTable,
    pub(crate) tdm: LeadTable,
    pub(crate) research: LeadTable,
    pub(crate) hunt: LeadTable,
}

impl Default for ScoreLeads {
    fn default() -> Self {
        let table = |early: (f32, f32), middle: (f32, f32), late: (f32, f32)| {
            let at = |left_min, (start, whole)| LeadAt { left_min, start, whole };
            LeadTable([at(12.5, early), at(7.5, middle), at(3.5, late)])
        };
        // The early and the middle column: how wide the score swings in the time left, from the live matches. The late one: set by
        // what still decides a match at its end.
        Self {
            batteries: table((2.0, 6.0), (2.0, 4.0), (1.0, 2.0)),
            timed: table((2.0, 6.0), (2.0, 5.0), (1.0, 2.0)),
            tdm: table((7.0, 24.0), (5.0, 19.0), (4.0, 10.0)),
            research: table((18.0, 67.0), (15.0, 52.0), (5.0, 20.0)),
            // No match of it with bots yet: set by the five rounds that win.
            hunt: table((2.0, 4.0), (2.0, 3.0), (1.0, 2.0)),
        }
    }
}

/// The leads that call for it at one time left.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LeadAt {
    /// Minutes left of the match.
    pub(crate) left_min: f32,
    /// The least lead that calls for any of it.
    pub(crate) start: f32,
    /// The lead from which on it is whole.
    pub(crate) whole: f32,
}

/// A mode's leads at three times left, from the earliest to the latest: straight lines between them, the ends' own outside.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct LeadTable(pub(crate) [LeadAt; 3]);

impl LeadTable {
    /// How much of it a lead of `lead` points calls for with `left_min` minutes left, `[0, 1]`: nothing under the start, a first
    /// part at it, all of it from the whole on.
    pub(crate) fn share(&self, lead: f32, left_min: f32) -> f32 {
        let (start, whole) = self.limits(left_min);
        if lead < start { 0.0 } else { ((lead - start + 1.0) / (whole - start + 1.0)).min(1.0) }
    }

    /// The start and the whole with `left_min` minutes left.
    fn limits(&self, left_min: f32) -> (f32, f32) {
        let [early, middle, late] = self.0;
        let (from, to) = if left_min > middle.left_min { (early, middle) } else { (middle, late) };
        let way = ((from.left_min - left_min) / (from.left_min - to.left_min)).clamp(0.0, 1.0);
        let at = |a: f32, b: f32| a + (b - a) * way;
        (at(from.start, to.start), at(from.whole, to.whole))
    }

    /// The times fall, and every lead is a lead: a level score never calls for any of it.
    fn is_ordered(&self) -> bool {
        self.0.windows(2).all(|pair| pair[0].left_min > pair[1].left_min)
            && self.0.iter().all(|at| at.left_min >= 0.0 && 1.0 <= at.start && at.start <= at.whole && at.whole.is_finite())
    }
}

impl Check for ScoreTuning {
    /// The numbers within a skill's 0 to 1, a step that moves, every table in order.
    fn check(&self) -> Result<(), String> {
        check((0.0..=1.0).contains(&self.behind_gain), "skill.score.behind_gain")?;
        check((0.0..=1.0).contains(&self.ahead_loss), "skill.score.ahead_loss")?;
        check(self.step > 0.0 && self.step <= 1.0, "skill.score.step")?;
        let ScoreLeads { batteries, timed, tdm, research, hunt } = &self.leads;
        for (mode, table) in [("batteries", batteries), ("timed", timed), ("tdm", tdm), ("research", research), ("hunt", hunt)] {
            check(table.is_ordered(), &format!("skill.score.leads.{mode} (left_min falling, 1 <= start <= whole)"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Leads, each with how much of it it calls for, %.
    type Shares = &'static [(f32, u32)];

    /// How much of it a lead calls for, %, at a time left in minutes: the rule's own table and what lies between its times.
    #[test]
    fn a_lead_calls_for_as_much_as_the_table_says() {
        let ScoreLeads { batteries, timed, tdm, research, hunt } = ScoreLeads::default();
        let cases: [(&str, LeadTable, f32, Shares); 20] = [
            ("batteries", batteries, 12.5, &[(1.0, 0), (2.0, 20), (3.0, 40), (4.0, 60), (5.0, 80), (6.0, 100), (9.0, 100)]),
            ("batteries", batteries, 7.5, &[(1.0, 0), (2.0, 33), (3.0, 67), (4.0, 100)]),
            ("batteries", batteries, 5.0, &[(1.0, 0), (2.0, 68), (3.0, 100)]),
            ("batteries", batteries, 3.5, &[(0.0, 0), (1.0, 50), (2.0, 100)]),
            ("timed", timed, 12.5, &[(1.0, 0), (2.0, 20), (4.0, 60), (6.0, 100)]),
            ("timed", timed, 7.5, &[(1.0, 0), (2.0, 25), (3.0, 50), (4.0, 75), (5.0, 100)]),
            ("timed", timed, 5.0, &[(1.0, 0), (2.0, 59), (3.0, 95), (4.0, 100)]),
            ("timed", timed, 3.5, &[(0.0, 0), (1.0, 50), (2.0, 100)]),
            ("tdm", tdm, 12.5, &[(5.0, 0), (6.0, 0), (7.0, 6), (10.0, 22), (15.0, 50), (20.0, 78), (24.0, 100)]),
            ("tdm", tdm, 7.5, &[(4.0, 0), (5.0, 7), (7.0, 20), (10.0, 40), (15.0, 73), (19.0, 100)]),
            ("tdm", tdm, 5.0, &[(4.0, 0), (5.0, 16), (7.0, 36), (10.0, 66), (15.0, 100)]),
            ("tdm", tdm, 3.5, &[(3.0, 0), (4.0, 14), (5.0, 29), (7.0, 57), (10.0, 100)]),
            ("research", research, 12.5, &[(17.0, 0), (20.0, 6), (35.0, 36), (50.0, 66), (67.0, 100)]),
            ("research", research, 7.5, &[(14.0, 0), (15.0, 3), (20.0, 16), (35.0, 55), (50.0, 95), (52.0, 100)]),
            ("research", research, 5.0, &[(5.0, 0), (10.0, 9), (15.0, 30), (20.0, 51), (35.0, 100)]),
            ("research", research, 3.5, &[(4.0, 0), (5.0, 6), (10.0, 38), (15.0, 69), (20.0, 100)]),
            ("hunt", hunt, 12.5, &[(1.0, 0), (2.0, 33), (3.0, 67), (4.0, 100)]),
            ("hunt", hunt, 7.5, &[(1.0, 0), (2.0, 50), (3.0, 100)]),
            ("hunt", hunt, 5.0, &[(1.0, 0), (2.0, 81), (3.0, 100)]),
            ("hunt", hunt, 3.5, &[(0.0, 0), (1.0, 50), (2.0, 100)]),
        ];
        for (mode, table, left_min, leads) in cases {
            for &(lead, percent) in leads {
                let share = 100.0 * table.share(lead, left_min);
                assert!((share - percent as f32).abs() <= 0.5, "{mode}, {left_min} min left, {lead} ahead: {share} %, not {percent}");
            }
            // The ends hold outside the table's times.
            let lead = leads[leads.len() / 2].0;
            assert_eq!(table.share(lead, 15.0), table.share(lead, 12.5), "{mode}");
            for left_min in [2.5, 1.0, 0.0] {
                assert_eq!(table.share(lead, left_min), table.share(lead, 3.5), "{mode}, {left_min} min left");
            }
        }
    }

    #[test]
    fn a_table_out_of_order_and_a_number_over_a_skill_are_refused() {
        let wrong = |change: fn(&mut ScoreTuning)| {
            let mut tuning = ScoreTuning::default();
            change(&mut tuning);
            tuning.check().unwrap_err()
        };
        assert_eq!(ScoreTuning::default().check(), Ok(()));
        assert_eq!(wrong(|t| t.behind_gain = 1.1), "skill.score.behind_gain");
        assert_eq!(wrong(|t| t.ahead_loss = -0.1), "skill.score.ahead_loss");
        assert_eq!(wrong(|t| t.step = 0.0), "skill.score.step");
        assert!(wrong(|t| t.leads.tdm.0.swap(0, 1)).starts_with("skill.score.leads.tdm"));
        assert!(wrong(|t| t.leads.timed.0[2].start = 0.0).starts_with("skill.score.leads.timed"), "a level score calls for nothing");
        assert!(wrong(|t| t.leads.research.0[1].whole = 1.0).starts_with("skill.score.leads.research"));
    }
}
