//! What the difficulty dial of a room of lone players did where it counts the stand-in as a human (`SRP_BENCH_HUMAN_DIAL=on`): `dial`
//! of the bench's `lone sums:` line.

use super::super::side_states::CrewState;
use super::*;
use survarium::v026g::loadouts::BotTier;

#[derive(Debug, Default, PartialEq)]
pub(super) struct DialTally {
    /// From and to: what the dial reads (`objective::DialReads`) at which it stays where it is.
    band: (f32, f32),
    /// The last look read, once, after its own poll: later the window holds events the look did not have.
    looked: u32,
    /// The first look of the dial that read its window inside the band, ms. Its own looks alone: a reading of the match so far
    /// crosses any band by chance.
    in_band_at: Option<u32>,
    /// Polls with the skill outside the bracket of the bots' tier.
    outside_bracket_polls: u32,
}

impl DialTally {
    /// The dial of `crew`, bots of `tier`, after a poll.
    pub(super) fn polled(&mut self, crew: &CrewState, tier: BotTier) {
        let (tuning, dial) = (&crew.tuning.skill, &crew.dial);
        self.band = tuning.dial_band(dial.reads.expect("a lone mode's dial goes by something"));
        let bracket = tuning.of_tier(tier);
        self.outside_bracket_polls += u32::from(!(bracket.min..=bracket.max).contains(&dial.skill));
        let (at, read) = dial.last_look(tuning);
        if at != std::mem::replace(&mut self.looked, at) && self.in_band_at.is_none() {
            self.in_band_at = read.filter(|read| (self.band.0..=self.band.1).contains(read)).map(|_| at);
        }
    }

    pub(super) fn json(&self) -> serde_json::Value {
        let rounded = |read: f32| (f64::from(read) * 1000.0).round() / 1000.0;
        serde_json::json!({
            "band": [rounded(self.band.0), rounded(self.band.1)],
            "in_band_at_s": self.in_band_at.map(|at| f64::from(at) / 1000.0),
            "outside_bracket_polls": self.outside_bracket_polls,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::objective::DialReads;
    use super::super::super::side::Side;
    use super::super::super::side_states::SideStates;
    use super::super::super::signals::Duel;
    use super::super::super::tuning::{CrewTunings, SkillBracket};
    use super::*;
    use survarium::v026g::maps::Sides;

    /// The first look with duels enough and a K/D inside the band is the one told, not a moment between two looks.
    #[test]
    fn the_first_look_inside_the_band_is_told() {
        let mut tuning = Tuning::default();
        // The top tier's floor over the skill this dial comes to.
        tuning.skill.tiers.get_mut(&SkillBracket::High).unwrap().min = 0.6;
        let mut sides = SideStates::new(&[(Side::Lone(0), true), (Side::Lone(1), true)], CrewTunings::new(Arc::new(tuning.clone())));
        let reads = DialReads::Duels(Sides::Own);
        sides.set_dials(BotTier::default(), Some(reads));
        let slot = sides.slot_of(Scope::whole(Side::Lone(0)));
        let mut tally = DialTally::default();
        // The bots win every duel up to the first look, then lose until two of three are the human's.
        let duels = [(1, true), (2, true), (3, true), (4, true), (61, false), (62, false), (63, false), (64, false), (65, false), (66, false)];
        for second in 1..=120 {
            let crew = sides.crew_of_mut(slot);
            duels.iter().filter(|(at, _)| *at == second).for_each(|&(at, bot_won)| crew.dial.duel(Duel { time: at * 1000, bot_won }));
            if second % 60 == 0 {
                crew.dial.balance(second * 1000, &tuning.skill);
            }
            tally.polled(sides.crew_of(slot), BotTier::default());
        }
        let (low, high) = tuning.skill.dial_band(reads);
        assert!(low < 4.0 / 6.0 && 4.0 / 6.0 < high, "{low} to {high}");
        assert_eq!(tally, DialTally { band: (low, high), looked: 120_000, in_band_at: Some(120_000), outside_bracket_polls: 0 });
        // A dial made for another tier than the match's bots are of.
        assert!(tuning.skill.of_tier(BotTier::High).min > sides.crew_of(slot).dial.skill);
        tally.polled(sides.crew_of(slot), BotTier::High);
        assert_eq!(tally.outside_bracket_polls, 1);
    }
}
