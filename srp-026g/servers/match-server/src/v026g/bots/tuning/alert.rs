//! How alarmed a man of a mission's group gets (`alert`): what he hears while he is not fighting and from how far, and the times
//! he goes by. First values of the right size, chosen or read from the game's sounds; play sets them.

use super::limits::{Metres, Positive};
use super::{Check, Deserialize, Serialize, check};

/// How hard the enemies of a mission are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Difficulty {
    Easy,
    Normal,
    Hard,
}

/// A time that the difficulty sets, seconds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ByDifficulty {
    pub(crate) easy: Positive,
    pub(crate) normal: Positive,
    pub(crate) hard: Positive,
}

impl ByDifficulty {
    const fn of(easy: f32, normal: f32, hard: f32) -> Self {
        Self { easy: Positive::of(easy), normal: Positive::of(normal), hard: Positive::of(hard) }
    }

    pub(crate) fn at(self, difficulty: Difficulty) -> Positive {
        match difficulty {
            Difficulty::Easy => self.easy,
            Difficulty::Normal => self.normal,
            Difficulty::Hard => self.hard,
        }
    }
}

/// How far each sound carries to a man who is not fighting. One table for every kind of man and every difficulty: what a player
/// learns by ear must not change under him.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct HearingTuning {
    /// More than the reach of a gun's stock (1.7 m), less than two men keep between them: a man can be taken by hand, but not the
    /// one whose mate walks beside him.
    pub(crate) crouched_step_m: Metres,
    pub(crate) use_m: Metres,
    /// The game plays a step a tenth as loud here.
    pub(crate) step_m: Metres,
    /// The game's own sound of a reload ends here.
    pub(crate) handling_m: Metres,
    pub(crate) stock_blow_m: Metres,
    /// The game's own sound of a step ends here: he hears a run from as far as a player would.
    pub(crate) run_m: Metres,
    pub(crate) trap_snap_m: Metres,
    /// Of a gun with a silencer built in, from the gun.
    pub(crate) silenced_shot_m: Metres,
    /// The game plays a dying man's cry a tenth as loud here.
    pub(crate) cry_m: Metres,
    /// A gun with no silencer, or a blast, is near within this. Farther off it is only far away...
    pub(crate) near_bang_m: Metres,
    /// ...unless its bullet passes the man within this.
    pub(crate) passing_shot_m: Metres,
}

impl Default for HearingTuning {
    fn default() -> Self {
        Self {
            crouched_step_m: Metres::of(3.0),
            use_m: Metres::of(5.0),
            step_m: Metres::of(9.0),
            handling_m: Metres::of(9.0),
            stock_blow_m: Metres::of(4.0),
            run_m: Metres::of(17.0),
            trap_snap_m: Metres::of(10.0),
            silenced_shot_m: Metres::of(20.0),
            cry_m: Metres::of(8.0),
            near_bang_m: Metres::of(60.0),
            passing_shot_m: Metres::of(10.0),
        }
    }
}

/// The longest that a man left alone may take to be at his post again, seconds: a player waits for it.
const BACK_WITHIN_S: f32 = 60.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct AlertTuning {
    pub(crate) hears: HearingTuning,
    /// He turns to a thing in this time. What he goes on hearing until then is still the same sign.
    pub(crate) turn_s: Positive,
    /// He stands and faces a thing so long with nothing more.
    pub(crate) faces_s: Positive,
    /// A faint sign this soon after another is the second one.
    pub(crate) second_sign_s: Positive,
    /// He gives up the way to a sign after this.
    pub(crate) walk_s: Positive,
    /// He looks round at the place for this long.
    pub(crate) look_s: Positive,
    /// What he senses this near the place belongs to the same look.
    pub(crate) one_look_m: Metres,
    /// His mates miss him if he has not reported this long after the time his way may take.
    pub(crate) report_s: Positive,
    /// He is wary for this long after a small scare.
    pub(crate) wary_s: Positive,
    /// From the first thing he has to tell to his first shot or shout: the time in which a player can still stop him.
    pub(crate) startle_s: ByDifficulty,
    /// A fight is a search once he has sensed no enemy for this long.
    pub(crate) contact_s: Positive,
    pub(crate) search_s: ByDifficulty,
    /// A group remembers a look that found nothing for this long...
    pub(crate) vain_look_s: Positive,
    /// ...and so many of them leave it wary for the rest of the run.
    pub(crate) vain_looks: u8,
}

impl Default for AlertTuning {
    fn default() -> Self {
        Self {
            hears: HearingTuning::default(),
            turn_s: Positive::of(1.0),
            faces_s: Positive::of(5.0),
            second_sign_s: Positive::of(20.0),
            walk_s: Positive::of(45.0),
            look_s: Positive::of(8.0),
            one_look_m: Metres::of(10.0),
            report_s: Positive::of(20.0),
            wary_s: Positive::of(90.0),
            startle_s: ByDifficulty::of(3.0, 2.0, 1.2),
            contact_s: Positive::of(8.0),
            search_s: ByDifficulty::of(20.0, 30.0, 45.0),
            vain_look_s: Positive::of(180.0),
            vain_looks: 3,
        }
    }
}

impl Check for AlertTuning {
    /// He tells what he knows before he gives up, whoever is left alone is soon at his post, and nobody holds a man at a place by
    /// walking round him.
    fn check(&self) -> Result<(), String> {
        let contact = self.contact_s.get();
        for difficulty in [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard] {
            let search = self.search_s.at(difficulty).get();
            check(self.startle_s.at(difficulty).get() < contact.min(search), "alert.startle_s (under contact_s and search_s)")?;
            check(contact + search <= BACK_WITHIN_S, "alert.contact_s and search_s (60 together at the most)")?;
        }
        check(self.walk_s.get() + self.look_s.get() <= BACK_WITHIN_S, "alert.walk_s and look_s (60 together at the most)")?;
        check(self.look_s.get() < self.report_s.get(), "alert.look_s (under report_s)")?;
        check(self.turn_s.get() < self.faces_s.get(), "alert.turn_s (under faces_s)")?;
        check(self.hears.step_m <= self.one_look_m, "alert.one_look_m (hears.step_m at the least)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_that_do_not_fit_together_are_refused() {
        let with = |change: fn(&mut AlertTuning)| {
            let mut tuning = AlertTuning::default();
            change(&mut tuning);
            tuning.check().is_ok()
        };
        assert!(with(|_| {}));
        assert!(!with(|t| t.search_s.hard = Positive::of(53.0)));
        assert!(!with(|t| t.walk_s = Positive::of(53.0)));
        assert!(!with(|t| t.startle_s.easy = Positive::of(8.0)));
        assert!(!with(|t| t.look_s = Positive::of(20.0)));
        assert!(!with(|t| t.turn_s = Positive::of(5.0)));
        assert!(!with(|t| t.one_look_m = Metres::of(8.9)));
    }
}
