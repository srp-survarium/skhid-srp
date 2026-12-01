//! How much the team pulls its bots together: the plays and the callouts that gather them (A151, the bots keep 3.5
//! teammates within 30 m against 1.65 for the live players). Today's behaviour is the default of each; the other
//! settings are the bench's diagnosis arms (which of them brings the clump), read per team.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpacingTuning {
    /// The Buddy play (a follower within trading reach of its leader) is offered. Today: yes.
    pub buddy: bool,
    /// A175 (the owner 2026-10-30: they should NOT stack, "too close to each other or maybe even inside each other, as there is no collision for teammates"; 0.87 % of the
    /// bench's living teammate pair-seconds are within 1 m against the live players' 0.09 %, two thirds of it two bodies walking the same way in file): a bot with a living teammate
    /// inside `apart_m` steps aside, away from him, where the ground that side is clear for a stride (`bots/apart.rs`, the fight's own side-step test). Off: the bots go through each other.
    pub apart: bool,
    /// The distance inside which a teammate is in the way, metres on the ground (and less than 2 m apart in height). The live players are within 1 m of a teammate in 0.38 % of the world samples.
    pub apart_m: Metres,
    /// The follow plays (Escort, Buddy, PairUp, CoverHuman) hold a teammate at a short distance on purpose: with this off they do not step aside (the carrier's escort stays at its post).
    pub apart_follow: bool,
    /// A212 (the owner: bots stand inside each other, "before release"): at a match's opening a team's bodies leave adjacent spawn points together and close up on the way out,
    /// 83 % of the overlap in a life's first 20 s; in 55 % of it the bot behind walks on into a teammate ahead of it, and the side step is refused in 57 % (no clear ground that side;
    /// `traces-20261028/fx-zones-a212.md`). With a queue a bot with a teammate just ahead on its way gives way (`bots/apart.rs` [`apart::queue`]): it drops its sprint inside
    /// `gap_m` and lets go of forward inside `stop_m` (Reynolds' "queuing at a doorway"). Off: nothing keeps a gap along the path. On by default (#956's by-side gate, 192
    /// pairs: the young 1 m overlap -44 % z -12.5, the 4v4 opening 26.4 -> 11.4 per 1,000 pair-seconds against the live humans' 12.7, score +0.9 % z +0.6, no guard failed).
    pub queue: Option<QueueTuning>,
    /// [lane draw] (the lane-spreading root cause, 2026-11-26: every play but Roam walked the one least-cost way, so between the same
    /// start and end a team's bots and lives took one lane; top lane share 0.878 against the live humans' 0.846): at the start of a
    /// walk to a new goal over `long_m`, a second lane kept `away_m` off the first is searched, and one of the two is taken: the one
    /// more teammates walk now, else drawn per life by the humans' lanes' share at its cost within `band` and against teammates' deaths on it (`bots/lane_draw.rs`). Off: every walk
    /// takes the least-cost way.
    pub lane_draw: Option<LaneDrawTuning>,
}

/// The lane draw's settings ([`SpacingTuning::lane_draw`]). Each is a measure of the root cause's lane test or of the live humans'
/// lanes, not a fit (`bots/lane_draw.rs` says why each holds).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LaneDrawTuning {
    /// A walk whose least-cost way is longer than this is a long leg, m: the lane test's long legs (60 m walked).
    pub long_m: Metres,
    /// A second lane costs at most this times the least-cost way (the cap): +30 %, the owner's band (at least +30 %), through the
    /// bins where the live humans' lanes off their cheapest thin out (per 5 % of cost: 870, 658, 529 legs to +15 %, then 295, 355,
    /// 260 to +30 %; 27,255 legs of 2,712 recordings). Within it the draw weighs a lane by the humans' legs in its bin
    /// (`bots/lane_draw.rs` `HUMAN_LEGS`), apart from the cap.
    pub band: Positive,
    /// The second lane keeps this far off the first, m: the root cause's C2 search (floors within 15 m of the first lane shut).
    pub away_m: Metres,
    /// … but within this of the walk's ends, where both lanes start and end, m (the C2 search's 25 m).
    pub ends_m: Metres,
}

impl LaneDrawTuning {
    /// The band is a cost ratio over 1 (a second lane is dearer than the first).
    pub fn check(&self) -> Result<(), String> {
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

/// The queue's settings (A212): how near a teammate ahead is given way to.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QueueTuning {
    /// A teammate this near ahead on the bot's way, or nearer, is given way to by dropping the sprint, m (live players walking the same way keep 1 m or more across or
    /// 2 m or more along in 92 % of the pairs within 16 m, `A175/human_file.txt`).
    pub gap_m: Metres,
    /// … and this near, by letting go of forward for the tick, m. 1.5: a released run coasts about 0.26 s of its speed (motor.rs
    /// `LANDING_COAST_S`, the J0 client rows), so a stop at 1.1 m (the step apart's reach) came to rest inside 1 m of a mate. 1.5 against
    /// 1.1 by side (192 pairs, seeds 29-36): the young 1 m overlap -32 % z -8.2, all 1 m -31 % z -5.2, score -0.1 % z -0.1, no guard flagged.
    pub stop_m: Metres,
    /// Ahead: within this of the bot's way, degrees.
    pub cone_deg: Positive,
}

impl Default for QueueTuning {
    fn default() -> Self {
        Self { gap_m: Metres::of(2.0), stop_m: Metres::of(1.5), cone_deg: Positive::of(60.0) }
    }
}

impl Default for SpacingTuning {
    fn default() -> Self {
        Self {
            buddy: true,
            apart: true,
            apart_m: Metres::of(1.1),
            apart_follow: true,
            queue: Some(QueueTuning::default()),
            lane_draw: Some(LaneDrawTuning::default()),
        }
    }
}
