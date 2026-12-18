//! How much the team pulls its bots together: the plays and the callouts that gather them (A151, the bots keep 3.5
//! teammates within 30 m against 1.65 for the live players). Today's behaviour is the default of each; the other
//! settings are the bench's diagnosis arms (which of them brings the clump), read per team.

use super::{Deserialize, Metres, Positive, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct SpacingTuning {
    /// The distance inside which a teammate is in the way, metres on the ground (and less than 2 m apart in height).
    pub(crate) apart_m: Metres,
    /// A212: queuing settings for giving way to a teammate just ahead along the path (`apart::queue`).
    pub(crate) queue: QueueTuning,
    /// [lane draw] (the lane-spreading root cause, 2026-11-26): at the start of a walk to a new goal over `long_m`,
    /// a second lane kept `away_m` off the first is searched, and one of the two is taken (`bots/lane_draw.rs`).
    /// Off: every walk takes the least-cost way.
    pub(crate) lane_draw: Option<LaneDrawTuning>,
    /// [objective way] A bot on its way to a Research unit it captures draws a way by a route humans took against the direct one
    /// (`plays/objective_way.rs`). Off: the direct way.
    pub(crate) objective_way: Option<ObjectiveWayTuning>,
}

/// The lane draw's settings ([`SpacingTuning::lane_draw`]). Each is a measure of the root cause's lane test or of the live humans'
/// lanes, not a fit (`bots/lane_draw.rs` says why each holds).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct LaneDrawTuning {
    /// A walk whose least-cost way is longer than this is a long leg, m: the lane test's long legs (60 m walked).
    pub(crate) long_m: Metres,
    /// A second lane costs at most this times the least-cost way (the cap): +30 %, the owner's band (at least +30 %), through the
    /// bins where the live humans' lanes off their cheapest thin out (per 5 % of cost: 870, 658, 529 legs to +15 %, then 295, 355,
    /// 260 to +30 %; 27,255 legs of 2,712 recordings). Within it the draw weighs a lane by the humans' legs in its bin
    /// (`bots/lane_draw.rs` `HUMAN_LEGS`), apart from the cap.
    pub(crate) band: Positive,
    /// The second lane keeps this far off the first, m: the root cause's C2 search (floors within 15 m of the first lane shut).
    pub(crate) away_m: Metres,
    /// … but within this of the walk's ends, where both lanes start and end, m (the C2 search's 25 m).
    pub(crate) ends_m: Metres,
}

impl LaneDrawTuning {
    /// The band is a cost ratio over 1 (a second lane is dearer than the first).
    pub(super) fn check(&self) -> Result<(), String> {
        if self.band.get() <= 1.0 {
            return Err("spacing.lane_draw.band".into());
        }
        Ok(())
    }
}

impl Default for LaneDrawTuning {
    fn default() -> Self {
        Self { long_m: Metres::of(60.0), band: Positive::of(1.42), away_m: Metres::of(15.0), ends_m: Metres::of(25.0) }
    }
}

/// The objective way's limits ([`SpacingTuning::objective_way`]): what a way by a human route may cost over the direct one, and how far
/// off it the way goes. The costs are from the good players' second ways to one objective: three quarters of them cost up to 1.28-1.34 times the first, 12-15 s more.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ObjectiveWayTuning {
    /// At most this times the direct way's cost ...
    pub(crate) dearer: Positive,
    /// ... and at most this much more walking, s at the bots' long walks' speed (`pincer::SPEED_MPS`).
    pub(crate) extra_s: Positive,
    /// One of its waypoints lies this far or more off the direct way, m: nearer, it is the direct way (the sampling of the table's
    /// points alone puts them up to about 12 m off). Not the lane draw's number: its second lane comes 30 m off.
    pub(crate) away_m: Metres,
}

impl ObjectiveWayTuning {
    /// The limit is a cost ratio over 1 (a human route is dearer than the direct way).
    pub(super) fn check(&self) -> Result<(), String> {
        if self.dearer.get() <= 1.0 {
            return Err("spacing.objective_way.dearer".into());
        }
        Ok(())
    }
}

impl Default for ObjectiveWayTuning {
    fn default() -> Self {
        Self { dearer: Positive::of(1.3), extra_s: Positive::of(10.0), away_m: Metres::of(15.0) }
    }
}

/// The queue's settings (A212): how near a teammate ahead is given way to.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct QueueTuning {
    /// A teammate this near ahead on the bot's way, or nearer, is given way to by dropping the sprint, m (live players walking the same way keep 1 m or more across or
    /// 2 m or more along in 92 % of the pairs within 16 m, `A175/human_file.txt`).
    pub(crate) gap_m: Metres,
    /// … and this near, by letting go of forward for the tick, m. 1.5: a released run coasts about 0.26 s of its speed (`motor/landing.rs`
    /// `LANDING_COAST_S`, the J0 client rows), so a stop at 1.1 m (the step apart's reach) came to rest inside 1 m of a mate. 1.5 against
    /// 1.1 by side (192 pairs, seeds 29-36): the young 1 m overlap -32 % z -8.2, all 1 m -31 % z -5.2, score -0.1 % z -0.1, no guard flagged.
    pub(crate) stop_m: Metres,
    /// Ahead: within this of the bot's way, degrees.
    pub(crate) cone_deg: Positive,
}

impl Default for QueueTuning {
    fn default() -> Self {
        Self { gap_m: Metres::of(2.0), stop_m: Metres::of(1.5), cone_deg: Positive::of(60.0) }
    }
}

impl Default for SpacingTuning {
    fn default() -> Self {
        Self {
            apart_m: Metres::of(1.1),
            queue: QueueTuning::default(),
            lane_draw: Some(LaneDrawTuning::default()),
            objective_way: Some(ObjectiveWayTuning::default()),
        }
    }
}
