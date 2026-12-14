//! Smoke grenades (`bots/smoke.rs`): what a cloud hides from a bot's eyes. The cloud's own size and times are the
//! game's (`smoke::CloudShape`), not tuned here.

use super::{Deserialize, Metres, Positive, Serialize, check};

/// A cloud hides what lies behind it from a bot's eyes, as it does from a player's: a sight line that runs through
/// a live cloud for more than [`Self::thin_m`] sees nothing past it. Bullets go through as before.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct SmokeTuning {
    /// After its target went into smoke, a bot that was firing keeps firing at the last point it saw of him this
    /// long, ms, as a player sprays a smoke he just lost a man in: continuing fire only, never a new burst at a
    /// man it did not see, and at where he was, not where he is (0: it stops at once). The owner's cap for fire
    /// through cover, 0.75 s.
    pub(crate) spray_ms: u32,
    /// The least length of a sight line inside the clouds that hides, metres (summed over the clouds it crosses).
    pub(crate) thin_m: Positive,
    /// A cloud is seen from this far at most, metres (its middle in the view and a clear line to it).
    pub(crate) see_m: Metres,
    /// An enemy cloud's edge within this is watched, metres.
    pub(crate) watch_m: Metres,
    /// A watch lasts this long, and comes again this often while the cloud lasts, ms (the glance of a callout).
    pub(crate) watch_ms: u32,
    pub(crate) watch_every_ms: u32,
    /// A cloud's pop is heard whatever way the bot faces within this, metres, while it begins to pour
    /// (`heard_ms`).
    pub(crate) heard_m: Metres,
    pub(crate) heard_ms: u32,
    /// A mate's smoke is known to the thrower's team this long after its pop, ms: a callout.
    pub(crate) told_ms: u32,
    /// The crossing is this near ahead on the route, metres.
    pub(crate) lane_ahead_m: Metres,
    /// A lane is smoked only while its shooter is known to be there now: the team sensed him at the spot within this,
    /// ms (its own sight or hearing, or the kill feed of a death to him), and the spot has a clear line onto the
    /// crossing.
    pub(crate) lane_sensed_ms: u32,
    /// A life smokes this many lanes at most.
    pub(crate) lanes_a_life: u32,
    /// A lane is smoked only where the route its shooter sees runs this far from the crossing on, metres.
    pub(crate) lane_open_m: Metres,
    /// A life smokes this many snipers' lines at most; its own count beside `lanes_a_life`.
    pub(crate) snipers_a_life: u32,
    /// A sniper's crossing is one he sees from his sensed eye and from this far to either side of it, nearer and farther along
    /// the line to the bot, and crouched if he was seen standing, metres.
    pub(crate) sniper_eye_spread_m: Metres,
    /// A mate's planned smoke keeps others off within this of its landing, metres: RDG-M's cloud radius.
    pub(crate) claim_m: Metres,
    /// For this long after it was planned, ms.
    pub(crate) claim_ms: u32,
    /// [A208] Smoke first, then the crossing (`WaitForCloud`): after a smoke's launch the thrower walks its route on to the
    /// last point short of the crossing its threat does not see, and holds there until the cloud hides the planned line.
    pub(crate) wait_for_cloud: WaitForCloud,
    /// [A291] Where on its line a CrossLane or AntiSniper smoke lands (`AimPoint`).
    pub(crate) aim_point: AimPoint,
    /// [A291 `ShooterSpot`] When no landing covers the shooter's line, a smoke on his own spot if a throw comes to rest there.
    pub(crate) shooter_spot: ShooterSpot,
}

/// [A291] `SmokeTuning::shooter_spot`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ShooterSpot {
    /// The throw counts when it rests this near his feet across the ground, metres.
    pub(crate) rest_within_m: Metres,
}

impl Default for ShooterSpot {
    fn default() -> Self {
        Self { rest_within_m: Metres::of(4.0) }
    }
}

/// [A291] `SmokeTuning::aim_point`: where on the line from the shooter to the crossing the cloud goes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AimPoint {
    /// Between the two, the shooter outside the cloud, hiding the most of the crossing's stretch.
    MidLine(MidLine),
    /// A few metres in front of the shooter (the owner, 2026-11-04: "maybe smoke not middle but closer to shooter?"): a
    /// cloud near him fills more of his view, never on his feet.
    NearShooter(NearShooter),
    /// The landing whose poured cloud covers the most of the shooter's line over the crossing, whatever their heights (the
    /// owner, 2026-11-04: "smoke should block line of view for target. including when shooter below"): a shooter on a
    /// ledge over the crossing is covered from his own floor or where the line comes down, not by a cloud on the ground
    /// under his line; one below it by a cloud on the crossing's floor or at his spot.
    BestCover(BestCover),
}

impl AimPoint {
    /// The crossing's stretch judged, metres.
    pub(crate) fn stretch_m(self) -> f32 {
        match self {
            Self::MidLine(m) => m.stretch_m.get(),
            Self::NearShooter(n) => n.stretch_m.get(),
            Self::BestCover(b) => b.stretch_m.get(),
        }
    }
}

/// [A291] `AimPoint::MidLine`: a smoke between the shooter and the crossing that hides the most of the crossing's
/// stretch (the route points from the crossing on that the shooter sees), with the shooter outside the cloud.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct MidLine {
    /// The cloud's centre stays this much farther from the shooter than its radius, metres: he is not in it, so a step
    /// aside does not take him out of it to a clear line.
    pub(crate) shooter_clear_m: Metres,
    /// The candidate points along the line, metres apart (each one a flown throw).
    pub(crate) step_m: Positive,
    /// The crossing's stretch judged, metres of route from the crossing on (1 m steps, those the shooter sees).
    stretch_m: Metres,
}

impl Default for MidLine {
    fn default() -> Self {
        Self { shooter_clear_m: Metres::of(2.0), step_m: Positive::of(2.0), stretch_m: Metres::of(12.0) }
    }
}

/// [A291] `AimPoint::NearShooter`: the cloud's centre on the line `short_m` in front of the shooter (toward the crossing),
/// within `min_m`..`max_m` of him, as near `short_m` as a throw that covers the line lands.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct NearShooter {
    pub(crate) short_m: Metres,
    /// Never nearer him than this, metres (on his feet he steps out of it).
    pub(crate) min_m: Metres,
    pub(crate) max_m: Metres,
    /// The crossing's stretch judged for the counters and the tie, metres.
    stretch_m: Metres,
}

/// [A291] `AimPoint::BestCover`: of the points of the 3D line from the shooter's eye to the crossing (`step_m` apart), each
/// projected to where a thrown smoke rests on the floor under it, those whose throw reaches and whose cloud covers the line,
/// the one hiding the most of the crossing's stretch; on a tie, one at least `avoid_m` from the shooter (on his feet he
/// may step out of it), then the most smoke on the line.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct BestCover {
    pub(crate) avoid_m: Metres,
    pub(crate) step_m: Positive,
    stretch_m: Metres,
}

impl Default for BestCover {
    fn default() -> Self {
        Self { avoid_m: Metres::of(3.0), step_m: Positive::of(1.0), stretch_m: Metres::of(12.0) }
    }
}

impl Default for NearShooter {
    fn default() -> Self {
        Self { short_m: Metres::of(6.0), min_m: Metres::of(3.0), max_m: Metres::of(10.0), stretch_m: Metres::of(12.0) }
    }
}

/// [A208] `SmokeTuning::wait_for_cloud`: who holds for a cloud, and what ends the hold before the cloud hides the line.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct WaitForCloud {
    pub(crate) who: CloudWaiters,
    /// The hold ends this long after the cloud should hide, ms: past the press + the fuse + the forming (the team's
    /// rule, `smoke::Forming`) for its own smoke; past now + those for a mate's in the air. The landing and the
    /// rule's lag are the margin.
    pub(crate) margin_ms: u32,
    /// An enemy its own senses (seen, heard, told) put this near within `close_sensed_ms` ends the hold, metres:
    /// a fight is coming to it, and the crossing is not the danger then. Humans throw smokes at a nearest enemy
    /// of 32 m median, 14 m at P10 (`fx-smoke-data.md` section 5).
    pub(crate) close_m: Metres,
    pub(crate) close_sensed_ms: u32,
}

impl Default for WaitForCloud {
    fn default() -> Self {
        Self { who: CloudWaiters::Thrower, margin_ms: 500, close_m: Metres::of(15.0), close_sensed_ms: 2_000 }
    }
}

/// [A208] Who holds short of a crossing for a cloud.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CloudWaiters {
    /// The thrower, for its own smoke (every use: the lanes, the sniper, an objective actor's, a Breach thrower's).
    #[default]
    Thrower,
    /// The thrower, and every bot (a carrier too) whose next crossing of a held lane a team cloud in the air or
    /// forming will hide, until it hides.
    Crossers,
}

impl SmokeTuning {
    pub(super) fn check(&self) -> Result<(), String> {
        check(self.lane_sensed_ms <= super::super::smoke::FAIR_SENSED_MS, "smoke.lane_sensed_ms")
    }
}

impl Default for SmokeTuning {
    fn default() -> Self {
        Self {
            spray_ms: 750,
            thin_m: Positive::of(2.0),
            see_m: Metres::of(80.0),
            watch_m: Metres::of(40.0),
            watch_ms: 1_500,
            watch_every_ms: 4_000,
            heard_m: Metres::of(15.0),
            heard_ms: 2_000,
            told_ms: 400,
            lane_ahead_m: Metres::of(10.0),
            lane_sensed_ms: 5_000,
            lanes_a_life: 1,
            lane_open_m: Metres::of(5.0),
            snipers_a_life: 1,
            sniper_eye_spread_m: Metres::of(0.5),
            claim_m: Metres::of(8.0),
            claim_ms: 3_000,
            wait_for_cloud: WaitForCloud { who: CloudWaiters::Crossers, ..WaitForCloud::default() },
            aim_point: AimPoint::BestCover(BestCover::default()),
            shooter_spot: ShooterSpot::default(),
        }
    }
}
