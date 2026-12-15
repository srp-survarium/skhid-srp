//! Sprint on the calm stretches (N1, the owner's one sprint rule: "sprint on calm stretches"). Bots walked 83 % of the
//! ticks of calm walking (a sprint on 17-25 % of them against the live players' 59-60 %) because the plays' pace rule
//! (`Ctx::pace_toward`) walked whenever a track or a death spot was within 30 m of the bot or of the point it was
//! handed. With `calm_sprint` the plays hand `Pace::Cruise` and the bot's own gate (`bots/pace.rs`) decides it, along
//! the path it is about to walk, with a hysteresis on the ring and a bar reserve for the sprint (`reserve`).

use super::{Deserialize, Metres, PlayKind, Positive, Serialize, Span};

/// The bar a sprint is given up at and taken up again over, drawn for each life: no two bots breathe together, and one
/// bot's cycle is not one number.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Reserve {
    /// The sprint is let go of at a bar this low (units of 100), drawn from this span.
    pub(crate) stop: Span,
    /// It is taken up again over the stop plus this much, drawn from this span.
    pub(crate) gap: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct PaceTuning {
    /// A known danger within this of the bot or of a point of the path ahead walks it, metres.
    pub(crate) ring_m: Metres,
    /// The walk entered at the ring is left only when nothing is within this, metres: a track that moves a metre does not
    /// toggle the sprint key every think.
    pub(crate) leave_m: Metres,
    /// How far ahead along the path the ring is looked at, seconds of a sprint at the kinematics' sprint speed.
    pub(crate) look_s: Positive,
    /// A walk entered at the ring lasts at least this long, ms (two thinks).
    pub(crate) hold_ms: u32,
    /// A play that goes to a destination (`Pace::Arrive`) walks the last `goal_walk_m` metres to it when a known danger is within the ring of the destination.
    pub(crate) goal_walk_m: Metres,
    /// A track older than this does not walk the bot, ms.
    pub(crate) track_age_ms: u32,
    /// Plays that keep the plays' own pace rule (the ring of the feet and of the point handed).
    pub(crate) old_rule_plays: Vec<PlayKind>,
    /// The bar reserve: a sprint given up and taken up again at a bar drawn for each life.
    pub(crate) reserve: Reserve,
}

impl PaceTuning {
    /// The defaults before A300: a 30 m ring left at 34, tracks of 20 s, Collect on the plays' own rule.
    #[cfg(test)]
    pub(crate) fn ring_30() -> Self {
        Self {
            ring_m: Metres::of(30.0),
            leave_m: Metres::of(34.0),
            track_age_ms: 20_000,
            old_rule_plays: vec![PlayKind::Collect],
            ..Self::default()
        }
    }
}

impl Default for PaceTuning {
    fn default() -> Self {
        Self {
            ring_m: Metres::of(15.0),
            leave_m: Metres::of(19.0),
            look_s: Positive::of(2.4),
            hold_ms: 600,
            track_age_ms: 5_000,
            goal_walk_m: Metres::of(30.0),
            old_rule_plays: Vec::new(),
            reserve: Reserve { stop: Span::of(10.0, 25.0), gap: Span::of(15.0, 30.0) },
        }
    }
}
