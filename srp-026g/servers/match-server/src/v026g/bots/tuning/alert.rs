//! How alarmed a man of a mission's group gets (`alert`): what he hears while he is not fighting and from how far, and the times
//! he goes by. First values of the right size, chosen or read from the game's sounds; play sets them.

use super::limits::{Metres, Positive};
use super::{Check, Deserialize, Serialize, check};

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

/// The times that a mission's difficulty sets. Its file gives them, for as many levels as it likes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LevelTimes {
    /// From the first thing a man has to tell to his first shot or shout: the time in which a player can still stop him.
    pub(crate) startle_s: Positive,
    /// He searches for this long after he last knew of an enemy.
    pub(crate) search_s: Positive,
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
    /// His shout carries this far, walls or not, and his gunfire tells his mates as much as a shout.
    pub(crate) shout_m: Metres,
    /// A fight is a search once he has sensed no enemy for this long.
    pub(crate) contact_s: Positive,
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
            shout_m: Metres::of(25.0),
            contact_s: Positive::of(8.0),
            vain_look_s: Positive::of(180.0),
            vain_looks: 3,
        }
    }
}

impl AlertTuning {
    /// Whether a man can go by the times of `level` too: he tells what he knows before he gives up, and is soon at his post once he is
    /// left alone.
    pub(crate) fn takes(&self, level: &LevelTimes) -> Result<(), String> {
        let (contact, startle, search) = (self.contact_s.get(), level.startle_s.get(), level.search_s.get());
        check(startle < contact.min(search), "a level's startle_s (under alert.contact_s and its search_s)")?;
        check(contact + search <= BACK_WITHIN_S, "a level's search_s (60 with alert.contact_s at the most)")
    }
}

impl Check for AlertTuning {
    /// Whoever is left alone is soon at his post, and nobody holds a man at a place by walking round him.
    fn check(&self) -> Result<(), String> {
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
        assert!(!with(|t| t.walk_s = Positive::of(53.0)));
        assert!(!with(|t| t.look_s = Positive::of(20.0)));
        assert!(!with(|t| t.turn_s = Positive::of(5.0)));
        assert!(!with(|t| t.one_look_m = Metres::of(8.9)));
    }

    #[test]
    fn a_level_whose_times_no_man_can_go_by_is_refused() {
        for (startle, search, taken) in [(7.9, 52.0, true), (8.0, 52.0, false), (2.0, 2.0, false), (2.0, 52.1, false)] {
            let level = LevelTimes { startle_s: Positive::of(startle), search_s: Positive::of(search) };
            assert_eq!(AlertTuning::default().takes(&level).is_ok(), taken, "{level:?}");
        }
    }
}
