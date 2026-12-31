//! How alarmed a man of a mission's group gets (`alert`): what he hears and sees while he is not fighting and from how far, and
//! the times he goes by. First values of the right size, chosen or read from the game's sounds; play sets them.

use mission::shared::Difficulty;
use mission_rule::calm_eyes;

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
    /// A silenced bullet that strikes something, from where it strikes.
    pub(crate) bullet_strike_m: Metres,
    /// Such a bullet was meant for the man if it passes him within this. A choice, not measured: no wider of him than he is tall, for
    /// who misses by more has fired at something else.
    pub(crate) near_miss_m: Metres,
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
            bullet_strike_m: Metres::of(10.0),
            near_miss_m: Metres::of(2.6),
            cry_m: Metres::of(8.0),
            near_bang_m: Metres::of(60.0),
            passing_shot_m: Metres::of(10.0),
        }
    }
}

/// How a man finds a mate who lies dead.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct BodiesTuning {
    /// A man who lies there does not move, so he is seen no farther off than this...
    pub(crate) seen_m: Metres,
    /// ...or than this, if leaves and grass hide so much of him.
    pub(crate) seen_in_grass_m: Metres,
    /// A share of him.
    pub(crate) grass_hides: Positive,
}

impl Default for BodiesTuning {
    fn default() -> Self {
        Self { seen_m: Metres::of(15.0), seen_in_grass_m: Metres::of(3.0), grass_hides: Positive::of(0.7) }
    }
}

/// How a man who neither searches nor fights sees, and how soon he is sure of somebody.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct EyesTuning {
    /// The whole width of his view, degrees.
    pub(crate) cone_deg: Positive,
    /// So far he sees straight ahead...
    pub(crate) ahead_m: Metres,
    /// ...and at the edge of his view while he is calm...
    pub(crate) edge_calm_m: Metres,
    /// ...or not any more. Unease makes him faster, and no better at seeing far ahead.
    pub(crate) edge_uneasy_m: Metres,
    /// He is sure of a man who walks upright close to him after this...
    pub(crate) sure_near_s: Positive,
    /// ...and of one as far off as he sees after so much more.
    pub(crate) sure_far_s: Positive,
    /// Factors on that time, by what the other does...
    pub(crate) crouched: Positive,
    pub(crate) keeps_still: Positive,
    pub(crate) sprints: Positive,
    pub(crate) fires: Positive,
    /// ...and by the man himself: he is suspicious or looks into something, or he is wary.
    pub(crate) uneasy: Positive,
    pub(crate) wary: Positive,
}

impl Default for EyesTuning {
    fn default() -> Self {
        Self {
            cone_deg: Positive::of(calm_eyes::CONE_DEG),
            ahead_m: Metres::of(calm_eyes::AHEAD_M),
            edge_calm_m: Metres::of(calm_eyes::EDGE_M),
            edge_uneasy_m: Metres::of(25.0),
            sure_near_s: Positive::of(calm_eyes::SURE_NEAR_S),
            sure_far_s: Positive::of(calm_eyes::SURE_FAR_S),
            crouched: Positive::of(calm_eyes::CROUCHED),
            keeps_still: Positive::of(1.5),
            sprints: Positive::of(0.5),
            fires: Positive::of(0.3),
            uneasy: Positive::of(0.6),
            wary: Positive::of(0.5),
        }
    }
}

/// Who runs to the bell of a site, and how long he takes there: a player has a fair chance to stop him.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct BellTuning {
    /// The longest way to it.
    pub(crate) within_m: Metres,
    /// Nobody runs with less health than this, of 1: with as little a bot falls back.
    pub(crate) badly_hurt: Positive,
    /// He rings it for this long before anybody hears it.
    pub(crate) ring_s: Positive,
}

impl Default for BellTuning {
    fn default() -> Self {
        Self { within_m: Metres::of(40.0), badly_hurt: Positive::of(0.35), ring_s: Positive::of(1.0) }
    }
}

/// How a man goes to a thing that he is to wreck. All are choices, which play sets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct WreckTuning {
    /// An enemy this near to the thing, with a shot at whoever works there, keeps him from it.
    pub(crate) watched_within_m: Metres,
    /// Such an enemy is still there for this long after he was last sensed.
    pub(crate) seen_s: Positive,
    /// After a man who was stopped, or a work that is done, the next one goes this much later.
    pub(crate) rest_s: Positive,
}

impl Default for WreckTuning {
    fn default() -> Self {
        Self { watched_within_m: Metres::of(30.0), seen_s: Positive::of(4.0), rest_s: Positive::of(4.0) }
    }
}

/// The times that a mission's difficulty sets. Its file gives them, for as many levels as it likes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LevelTimes {
    /// From the first thing a man has to tell to his first shot or shout: the time in which a player can still stop him.
    pub(crate) startle_s: Positive,
    /// He searches for this long after he last knew of an enemy.
    pub(crate) search_s: Positive,
    /// A factor on every time he needs to be sure of somebody.
    pub(crate) notice: Positive,
}

#[cfg(test)]
impl LevelTimes {
    /// Those of the design's middle level.
    pub(crate) const NORMAL: Self = Self { startle_s: Positive::of(2.0), search_s: Positive::of(30.0), notice: Positive::of(1.0) };
}

impl LevelTimes {
    /// Those of a mission's level.
    pub(crate) fn of(level: &Difficulty) -> Result<Self, String> {
        let positive = |what: &str, value: f64| Positive::try_from(value as f32).map_err(|why| format!("a level's {what}: {why}"));
        Ok(Self {
            startle_s: positive("startle", level.startle.0)?,
            search_s: positive("search", level.search.0)?,
            notice: positive("notice", level.notice)?,
        })
    }
}

/// The longest that a man left alone may take to be at his post again, seconds: a player waits for it.
pub(crate) const BACK_WITHIN_S: f32 = 60.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct AlertTuning {
    pub(crate) hears: HearingTuning,
    pub(crate) eyes: EyesTuning,
    pub(crate) bodies: BodiesTuning,
    pub(crate) bell: BellTuning,
    pub(crate) wreck: WreckTuning,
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
    /// His mates miss him if he has not reported this long after the time his way may take: `walk_s` and this are 29 s
    /// together. It is longer than `look_s` by the second in which his word reaches them.
    pub(crate) report_s: Positive,
    /// Whoever walks or sits with a man misses him after this once he gives no answer.
    pub(crate) answer_s: Positive,
    /// He is wary for this long after a small scare.
    pub(crate) wary_s: Positive,
    /// His shout carries this far, walls or not, and his gunfire tells his mates as much as a shout.
    pub(crate) shout_m: Metres,
    /// A fight is a search once he has sensed no enemy for this long.
    pub(crate) contact_s: Positive,
    /// A man gives up a search after a time of his own, drawn once a search: of the level's time, this share at the soonest...
    pub(crate) tires_soonest: Positive,
    /// ...and this share at the latest, but never so late that he is longer from his post than a man may be.
    pub(crate) tires_latest: Positive,
    /// A group remembers a look that found nothing for this long...
    pub(crate) vain_look_s: Positive,
    /// ...and so many of them leave it wary for the rest of the run.
    pub(crate) vain_looks: u8,
    /// The players fight on for this long after the last shot, for the men who go with them.
    pub(crate) squad_fights_s: Positive,
    /// A man who goes with the players walks calmly once he and the players beside him have stood for this long...
    pub(crate) calm_settles_s: Positive,
    /// ...and after a trouble no sooner than a time of his own, between this...
    pub(crate) calm_again_soonest_s: Positive,
    /// ...and this.
    pub(crate) calm_again_latest_s: Positive,
    /// An enemy of whom he knows within this is a trouble to him.
    pub(crate) calm_enemy_m: Metres,
    /// The players within this are beside him: he is calm only while they stand too.
    pub(crate) calm_beside_m: Metres,
    /// Such a man who has more than this to go jogs calmly instead of walking.
    pub(crate) calm_jog_from_m: Metres,
    /// He signals with his arm only to a player within this, before him...
    pub(crate) signal_m: Metres,
    /// ...and no sooner again than this after a signal.
    pub(crate) signal_again_s: Positive,
}

impl Default for AlertTuning {
    fn default() -> Self {
        Self {
            hears: HearingTuning::default(),
            eyes: EyesTuning::default(),
            bodies: BodiesTuning::default(),
            bell: BellTuning::default(),
            wreck: WreckTuning::default(),
            turn_s: Positive::of(1.0),
            faces_s: Positive::of(5.0),
            second_sign_s: Positive::of(20.0),
            walk_s: Positive::of(20.0),
            look_s: Positive::of(8.0),
            one_look_m: Metres::of(10.0),
            report_s: Positive::of(9.0),
            answer_s: Positive::of(3.0),
            wary_s: Positive::of(90.0),
            shout_m: Metres::of(34.0),
            contact_s: Positive::of(8.0),
            // 25 to 40 s of the design's 30.
            tires_soonest: Positive::of(5.0 / 6.0),
            tires_latest: Positive::of(4.0 / 3.0),
            vain_look_s: Positive::of(180.0),
            vain_looks: 3,
            squad_fights_s: Positive::of(10.0),
            calm_settles_s: Positive::of(3.0),
            calm_again_soonest_s: Positive::of(8.0),
            calm_again_latest_s: Positive::of(10.0),
            calm_enemy_m: Metres::of(40.0),
            calm_beside_m: Metres::of(10.0),
            // The calm walk takes five seconds for this much, in which a player gets eleven metres further.
            calm_jog_from_m: Metres::of(8.0),
            signal_m: Metres::of(40.0),
            signal_again_s: Positive::of(30.0),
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
        let EyesTuning { cone_deg, ahead_m, edge_calm_m, edge_uneasy_m, .. } = self.eyes;
        check(cone_deg.get() <= 360.0, "alert.eyes.cone_deg (360 at the most)")?;
        check(edge_calm_m <= edge_uneasy_m && edge_uneasy_m <= ahead_m, "alert.eyes: edge_calm_m, edge_uneasy_m, ahead_m (none under the one before)")?;
        check(self.walk_s.get() + self.look_s.get() <= BACK_WITHIN_S, "alert.walk_s and look_s (60 together at the most)")?;
        check(self.look_s.get() < self.report_s.get(), "alert.look_s (under report_s)")?;
        check(self.tires_soonest.get() <= 1.0 && self.tires_latest.get() >= 1.0, "alert.tires_soonest (1 at the most) and tires_latest (1 at the least)")?;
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
        assert!(!with(|t| t.eyes.cone_deg = Positive::of(361.0)));
        assert!(!with(|t| t.eyes.edge_calm_m = Metres::of(26.0)));
        assert!(!with(|t| t.eyes.ahead_m = Metres::of(24.0)));
    }

    #[test]
    fn a_level_whose_times_no_man_can_go_by_is_refused() {
        for (startle, search, taken) in [(7.9, 52.0, true), (8.0, 52.0, false), (2.0, 2.0, false), (2.0, 52.1, false)] {
            let level = LevelTimes { startle_s: Positive::of(startle), search_s: Positive::of(search), ..LevelTimes::NORMAL };
            assert_eq!(AlertTuning::default().takes(&level).is_ok(), taken, "{level:?}");
        }
    }
}
