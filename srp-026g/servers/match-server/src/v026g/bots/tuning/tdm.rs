//! A297: team tactics in Team Deathmatch (`traces-20261028/fx-team-a297-design.md`). Each part is off by default until its
//! by-side bench against the hunter stand-in decides.
//!
//! Root cause of `group` (PROVEN on the owner's 8 matches of 2026-11-03): the bots stand near each other (74 % of his
//! victims had a mate within 20 m) but not where they see what their mate fights (19 % of those mates had a line to him at
//! the death; he was traded within 3 s after 6 % of his kills). The trade partner was paired by place order, a median 34 m
//! off at the fight start, and the trade walked onto the body's spot after the death.

use super::{Deserialize, Metres, PlayKind, Positive, Serialize};

/// [A297 item 1] Group up and trade, in TDM only: pairs by position, and the partner covers its mate's fight from a second
/// bearing before the mate dies (a trade with a cover goal; F.E.A.R.'s cover-while-advancing, Killzone's position picking
/// by line of fire to the threat). Never onto the spot a mate just died on, never in file behind the mate.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct GroupUp {
    /// A pair is kept while both live and stand within this, m; else the commander pairs the team's bots again, nearest
    /// first. GUESS: the near ring of the cover goal (`answer_m`) plus a little.
    keep_m: Metres,
    /// The partner answers its mate's fight within this of the mate, m (the live humans' Breach comers stood within 35 m of
    /// the camper at his death, `fx-gear-breach-human-note.md`).
    pub(crate) answer_m: Metres,
    /// The cover spot lies this far from the mate, m: at least, at most (the humans' nearest pair at a camper's death: P25
    /// 7 m, median 12 m).
    pub(crate) min_m: Metres,
    pub(crate) max_m: Metres,
    /// Seen from the enemy, the cover spot's bearing differs from the mate's by this at least, degrees: a second angle, no
    /// file (84 % of the humans' pushes came from two or more 45-degree sectors).
    pub(crate) bearing_min_deg: f32,
    /// ... or lies this far to the side of the mate's line from the enemy, m (a far enemy sees a 15 m offset under 30 degrees;
    /// the bench's file guard is 6 m). GUESS.
    pub(crate) lateral_m: Metres,
    /// No cover spot within this of a teammate's death in the last `dead_s`, m: the lane that just killed is not re-entered.
    pub(crate) dead_m: Metres,
    pub(crate) dead_s: Positive,
    /// The cover lasts while the mate's fight lasts and this long after, s; and this long at most in all.
    pub(crate) linger_s: Positive,
    pub(crate) max_s: Positive,
    /// It runs to the spot until this near, then walks with the sights on the enemy's known place, m.
    pub(crate) walk_m: Metres,
}

impl Default for GroupUp {
    fn default() -> Self {
        Self {
            keep_m: Metres::of(35.0),
            answer_m: Metres::of(30.0),
            min_m: Metres::of(6.0),
            max_m: Metres::of(15.0),
            bearing_min_deg: 30.0,
            lateral_m: Metres::of(5.0),
            dead_m: Metres::of(8.0),
            dead_s: Positive::of(20.0),
            linger_s: Positive::of(2.0),
            max_s: Positive::of(8.0),
            walk_m: Metres::of(10.0),
        }
    }
}

/// [A297 item 2] Hold, not feed, when behind, in TDM only: the team behind on tickets (0 level to 1 from `full_tickets`
/// down) weighs the angle holds that kill the human up and the long cut-offs down. Measured (PROVEN, 168 matches
/// vs the hunter stand-in, the tip's bots): his deaths per 10 bot-minutes of the killer's play were HoldExit 1.66, Crossfire
/// 1.24, Roam 0.72, Cut 0.42, Buddy 0.05; Cut held 32 % of the bots' time for 14 % of his deaths.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct BehindHolds {
    /// Crossfire and HoldExit scores times `1 + hold_gain * behind`. GUESS (the bench decides).
    hold_gain: f32,
    /// Cut scores times `1 - cut_cut * behind`, `[0, 1]`. GUESS.
    cut_cut: f32,
    /// Fully behind from this many tickets (deaths) down. Not `MatchSignals::behind`: that one is full only 30 tickets down
    /// in TDM (its gap is tickets / 10, full at 3), and the first bench (168 pairs vs the hunter, full at 30) moved the play
    /// time by under 1 % (Cut 32.3 -> 31.8 %, Crossfire 34.5 -> 35.3 %): the hunter level. GUESS: 5 (the design's).
    full_tickets: f32,
}

impl Default for BehindHolds {
    fn default() -> Self {
        Self { hold_gain: 1.0, cut_cut: 0.75, full_tickets: 5.0 }
    }
}

impl BehindHolds {
    /// How far behind a team with `ours` tickets against `theirs` is, `[0, 1]`.
    pub(crate) fn behind(&self, ours: u32, theirs: u32) -> f32 {
        ((theirs as f32 - ours as f32) / self.full_tickets).clamp(0.0, 1.0)
    }

    /// The factor on a candidate of `kind` for a team `behind` (`[0, 1]`); `None` for the plays it leaves as they are.
    pub(crate) fn factor(&self, kind: PlayKind, behind: f32) -> Option<f32> {
        match kind {
            PlayKind::Crossfire | PlayKind::HoldExit => Some(1.0 + self.hold_gain * behind),
            PlayKind::Cut => Some(1.0 - self.cut_cut * behind),
            PlayKind::Roam | PlayKind::Collect | PlayKind::Ambush | PlayKind::Intercept | PlayKind::Escort
            | PlayKind::Sneak | PlayKind::Flank | PlayKind::Retreat | PlayKind::CoverHuman | PlayKind::PairUp
            | PlayKind::LateDenial | PlayKind::GuardLead | PlayKind::Trade | PlayKind::Heal | PlayKind::Hunt
            | PlayKind::Station | PlayKind::Raid | PlayKind::Buddy | PlayKind::Resupply | PlayKind::Breach
            | PlayKind::TrapSpot | PlayKind::Capture | PlayKind::Contest
            | PlayKind::Grab | PlayKind::Evade | PlayKind::Strike | PlayKind::Prowl | PlayKind::Bring | PlayKind::Sentry | PlayKind::LookInto | PlayKind::Round | PlayKind::Follow | PlayKind::Lead | PlayKind::Carry | PlayKind::Shelter => None,
        }
    }
}

/// Coordinated 2–3 bot split-angle strike in Team Deathmatch (`bots/tdm_strike.rs`) when trailing on tickets
/// and still able to respawn: gathers out of enemy sight, verifies local confidence, commits from separated
/// bearings, then rests.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct TdmStrikeTuning {
    /// Minimum ticket deficit to launch a strike at any time (raw tickets behind).
    pub(crate) behind_tickets: f32,
    /// Smaller ticket deficit allowed when less than `late_left_s` remains on the clock.
    pub(crate) late_tickets: f32,
    /// Match time remaining (s) below which `late_tickets` applies.
    pub(crate) late_left_s: f32,
    /// Minimum and maximum strikers recruited per strike.
    pub(crate) min_group: u8,
    pub(crate) max_group: u8,
    /// Minimum health fraction required to recruit a bot into a strike.
    pub(crate) min_health: f32,
    /// Radius around `gather_at` (m) within which `>= min_group` strikers must assemble before committing.
    pub(crate) gather_m: f32,
    /// Maximum gather duration (s) before aborting to `Resting`.
    pub(crate) gather_s: f32,
    /// Maximum commit duration (s) before transitioning to `Resting`.
    pub(crate) commit_s: f32,
    /// Cooldown duration (s) in `Resting` after a strike ends or aborts.
    pub(crate) rest_s: f32,
    /// Maximum age (s) of a `Track::own` enemy sense to seed a cluster target.
    pub(crate) sensed_s: f32,
    /// Minimum local confidence required to transition `Gather -> Commit` (never commit 2 into 3+).
    pub(crate) start_confidence: f32,
    /// Local confidence floor below which an active `Gather` or `Commit` aborts.
    pub(crate) drop_confidence: f32,
    /// Minimum bearing separation (degrees) between split-angle strikers around the target.
    pub(crate) bearing_min_deg: f32,
}

impl Default for TdmStrikeTuning {
    fn default() -> Self {
        Self {
            behind_tickets: 3.0,
            late_tickets: 2.0,
            late_left_s: 180.0,
            min_group: 2,
            max_group: 4,
            min_health: 0.60,
            gather_m: 14.0,
            gather_s: 10.0,
            commit_s: 15.0,
            rest_s: 12.0,
            sensed_s: 10.0,
            start_confidence: 0.75,
            drop_confidence: 0.45,
            bearing_min_deg: 30.0,
        }
    }
}

impl TdmStrikeTuning {
    /// Whether a side `gap` tickets ahead (below 0: behind) with `time_left_s` of the match left trails enough to begin a strike.
    pub(crate) fn trails(&self, gap: f32, time_left_s: f32) -> bool {
        gap <= -self.behind_tickets || (gap <= -self.late_tickets && time_left_s < self.late_left_s)
    }

    fn check(&self) -> Result<(), String> {
        let ok = self.behind_tickets >= 1.0
            && self.late_tickets >= 1.0
            && self.late_tickets <= self.behind_tickets
            && (0.0..=1800.0).contains(&self.late_left_s)
            && self.min_group >= 2
            && self.max_group >= self.min_group
            && self.max_group <= 6
            && (0.1..=1.0).contains(&self.min_health)
            && (4.0..=40.0).contains(&self.gather_m)
            && (2.0..=60.0).contains(&self.gather_s)
            && (3.0..=60.0).contains(&self.commit_s)
            && (0.0..=120.0).contains(&self.rest_s)
            && (1.0..=60.0).contains(&self.sensed_s)
            && (0.5..=4.0).contains(&self.start_confidence)
            && (0.1..=self.start_confidence).contains(&self.drop_confidence)
            && (0.0..=120.0).contains(&self.bearing_min_deg);
        if ok { Ok(()) } else { Err("tdm.strike".into()) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct TdmTuning {
    /// ON (2026-11-05): 336 pairs vs the hunter stand-in, his deaths vs the ON team +0.125 a match (z ~ +2.5), the
    /// no-group-feed guards level (#1269). `all_off/tdm.json` names it null.
    pub(crate) behind_holds: Option<BehindHolds>,
    /// [fix-team 4] The team's score gap in Team Deathmatch is fully behind ([`crate::v026g::bots::signals::BEHIND_FULL`]
    /// points) at this many tickets: 5, `behind_holds.full_tickets`'s value, so the aggression, the endgame's time and the
    /// TDM holds read one "fully behind". It is a design value, not a measured one. `None`: a tenth a ticket, fully behind
    /// at 30 tickets, which the loser of the 16 local matches at 9694ea576 never reached (its gap read 0.4-1.8, aggression
    /// 0.23-0.47).
    pub(crate) gap_full_tickets: Option<Positive>,
    /// Coordinated 2–3 bot strike when trailing in TDM (`bots/tdm_strike.rs`).
    pub(crate) strike: Option<TdmStrikeTuning>,
}

impl Default for TdmTuning {
    fn default() -> Self {
        Self {
            behind_holds: Some(BehindHolds::default()),
            gap_full_tickets: Some(Positive::of(5.0)),
            strike: Some(TdmStrikeTuning::default()),
        }
    }
}

impl TdmTuning {
    pub(super) fn check(&self) -> Result<(), String> {
        if let Some(b) = self.behind_holds
            && (!(0.0..=4.0).contains(&b.hold_gain) || !(0.0..=1.0).contains(&b.cut_cut) || !(1.0..=60.0).contains(&b.full_tickets))
        {
            return Err("tdm.behind_holds".into());
        }
        if let Some(s) = self.strike {
            s.check()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::Tuning;
    use super::*;

    /// Level: no change; behind: the holds up and Cut down by the share behind; other plays untouched.
    #[test]
    fn behind_holds_weighs_the_holds_up_and_cut_down_by_the_share_behind() {
        let rule = BehindHolds::default();
        assert_eq!(rule.factor(PlayKind::Crossfire, 0.0), Some(1.0));
        assert_eq!(rule.factor(PlayKind::HoldExit, 0.5), Some(1.5));
        assert_eq!(rule.factor(PlayKind::Cut, 1.0), Some(0.25));
        assert_eq!(rule.factor(PlayKind::Roam, 1.0), None);
        assert_eq!(rule.behind(60, 60), 0.0);
        assert_eq!(rule.behind(58, 60), 0.4);
        assert_eq!(rule.behind(40, 60), 1.0);
        assert_eq!(rule.behind(60, 50), 0.0, "ahead");
        let bad = TdmTuning { behind_holds: Some(BehindHolds { cut_cut: 1.5, ..BehindHolds::default() }), ..Default::default() };
        assert!(bad.check().is_err());
        assert!(TdmTuning::default().behind_holds.is_some(), "on by default");
        assert!(Tuning::all_off().tdm.behind_holds.is_none(), "all_off names it off");
        assert!(TdmTuning::default().strike.is_some(), "tdm.strike on by default");
        assert!(Tuning::all_off().tdm.strike.is_none(), "all_off names tdm.strike off");
        let bad_strike = TdmTuning {
            strike: Some(TdmStrikeTuning { drop_confidence: 1.5, ..TdmStrikeTuning::default() }),
            ..Default::default()
        };
        assert!(bad_strike.check().is_err());
    }
}
