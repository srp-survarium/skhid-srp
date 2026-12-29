//! How a bot comes at a man who stays where he is, whom every map shows ([`Stay`]): for [`super::prowl`], which chooses whom a player alone
//! goes for and calls this once he is that man, and for [`super::intercept`], whose man carries the prize home and does not come.
//!
//! A bot that walks to such a man's feet is shot as it comes round the last corner: he looks at it already. A person who knows of a man in a
//! corner comes to a place that sees the corner, with his view on it, waits a moment for him to show himself, and then goes in, his view
//! still on it. So does the bot:
//! - its walk ends on a floor that sees his place, of any storey, the nearest its gun fights well from ([`AtStay::find`]);
//! - there it stands and looks at the place, until it sees him, sees the floor empty, or has looked for a while;
//! - it does so once for each floor he may be on, and goes in then ([`AtStay::step`] says none). With no such floor it goes in at once.
//!
//! In sight of him it fights him from that floor ([`AtStay::fight`]), and from anywhere else closes in on him as on any man
//! (`prowl::close_in`). Bots of one side take floors apart from each other, if there are.
//!
//! What it has done of this at one stay ([`AtStay`]) lasts over the runs of the play and a turn to another man (`memory::BotState::at_stay`).
//! Its numbers are in Prowl's table, for a tuning gives each number to a play.

use std::sync::Arc;

use super::memo::STOREY_GAP_M;
use super::prowl::n;
use super::search_area::{SPOT_REACH_M, through_spawns, walk_at};
use super::{Ctx, Go, Intent, Look, PlayKind, Rng, Step, Vec3};
use crate::v026g::bots::know::{Stay, Track, one_floor};
use crate::v026g::bots::tactics::{SpotQuery, Tactics};
use crate::v026g::bots::threat::JOB_LEVELS_M;
use crate::v026g::bots::view::{Place, still_eye};

/// The lists of floors that see a place are kept for so long, ms: the ground does not change.
const SPOTS_KEEP_MS: u32 = 60_000;
/// Two bots of a side that watch one man do not stand within this of each other while there is another floor to watch from, metres: one
/// grenade would be for both, and he would look at both at once (GUESS).
const MATES_APART_M: f32 = 6.0;

/// What a bot has done at a man's stay.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AtStay {
    /// Whose stay, and since when: at another it starts afresh.
    who: Place,
    since: u32,
    /// The floor it goes to or watches from.
    spot: Option<Spot>,
    /// The heights of his it has watched for long enough, or seen empty from its spot.
    watched: Vec<f32>,
    /// The spots no way led to.
    shut: Vec<Vec3>,
}

/// A floor that sees his place.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    at: Vec3,
    /// The height of his it was found for.
    his: f32,
    /// Since when it has watched from here, once it has got here.
    watching: Option<u32>,
}

impl AtStay {
    pub(super) fn of(stay: Stay) -> Self {
        Self { who: stay.who, since: stay.since, spot: None, watched: Vec::new(), shut: Vec::new() }
    }

    /// What it does about his `stay` short of going in; none: it goes in.
    pub(super) fn step(&mut self, stay: Stay, cx: &Ctx) -> Option<Step> {
        self.look(stay, cx.num(n::AT_STAY_START_M), cx)
    }

    /// The same for one that may not go in to him: it comes to a floor that sees his place from however far, and once it has watched it watches
    /// again. None: no floor open to it sees him.
    pub(super) fn look_from_outside(&mut self, stay: Stay, cx: &Ctx) -> Option<Step> {
        self.look(stay, f32::MAX, cx).or_else(|| {
            self.again();
            self.look(stay, f32::MAX, cx)
        })
    }

    /// A step of the look at him, which begins within `start_m` of him by the walk.
    fn look(&mut self, stay: Stay, start_m: f32, cx: &Ctx) -> Option<Step> {
        if (self.who, self.since) != (stay.who, stay.since) {
            *self = Self::of(stay);
        }
        self.keep_spot(stay, cx);
        if let Some(spot) = &mut self.spot
            && spot.is_at(cx.me.feet, SPOT_REACH_M)
        {
            let since = *spot.watching.get_or_insert(cx.now);
            if cx.now.saturating_sub(since) < (cx.num(n::AT_STAY_WATCH_S) * 1_000.0) as u32 {
                return Some(Step::Continue(Intent::stay().looking(Look::Watch(stay.at))));
            }
            self.watched.push(spot.his);
            self.spot = None;
        }
        if self.spot.is_none() {
            self.spot = self.find(stay, start_m, cx);
        }
        self.spot.map(|spot| looking(walk_at(cx, spot.at, cx.num(n::AT_STAY_LOOK_M)), stay, cx))
    }

    /// Lets go of a spot that is none any more: he is taken to be on another floor by now, his dot is out of its sight, or no way leads
    /// to it.
    fn keep_spot(&mut self, stay: Stay, cx: &Ctx) {
        let Some(spot) = self.spot else {
            return;
        };
        let no_way = !spot.is_at(cx.me.feet, SPOT_REACH_M) && !can_go(cx, spot.at);
        if no_way {
            self.shut.push(spot.at);
        }
        let other_floor = !one_floor(spot.his, stay.at.y);
        if other_floor && spot.watching.is_some() {
            self.watched.push(spot.his);
        }
        if no_way || other_floor || !sees(cx, spot.at, stay) {
            self.spot = None;
        }
    }

    /// The floor to watch his place from: of those that see it ([`spots`]) the nearest by the walk in the band its gun fights well in;
    /// with none there, the one the least nearer to him than that; one by a mate's only where there is no other ([`MATES_APART_M`]). None
    /// farther than that; none for a man more than `start_m` off, and for a floor of his it has watched.
    fn find(&self, stay: Stay, start_m: f32, cx: &Ctx) -> Option<Spot> {
        if self.watched.iter().any(|&his| one_floor(his, stay.at.y)) || cx.path_dist(stay.at) > start_m {
            return None;
        }
        let (low, high) = cx.bot.weapon.map_or((0.0, f32::MAX), |kind| cx.tuning.aim.combat.band(kind));
        let out_of_band = |at: Vec3| (low - at.distance_xz(stay.at)).max(0.0);
        let near = |at: &Vec3| at.distance_xz(stay.at) <= high && !self.shut.contains(at);
        let mut spots: Vec<(bool, f32, f32, Vec3)> = spots(stay, cx)
            .iter()
            .copied()
            .filter(near)
            .map(|at| (cx.spot_taken(at, MATES_APART_M), out_of_band(at), cx.path_dist(at), at))
            .collect();
        spots.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2)));
        let at = spots.into_iter().map(|(.., at)| at).find(|&at| can_go(cx, at) && sees(cx, at, stay))?;
        Some(Spot { at, his: stay.at.y, watching: None })
    }

    /// The step against its man in sight, as `track` has him, for a bot at `feet` that stands where it watches his place from: it fights him from
    /// there and does not walk on to him, for the floor under him may be the foot of a drop. None from anywhere else.
    pub(super) fn fight(&self, track: &Track, feet: Vec3) -> Option<Step> {
        // A side step of the fight takes it no farther off than that.
        let stands = self.who == track.who && self.spot.is_some_and(|spot| spot.watching.is_some() && spot.is_at(feet, 2.0 * SPOT_REACH_M));
        stands.then(|| Step::Continue(Intent::stay().looking(Look::At(track.at))))
    }

    /// Whether it stands and watches: it means to stand.
    pub(super) fn watches(&self) -> bool {
        self.spot.is_some_and(|spot| spot.watching.is_some())
    }

    /// It watches again, as if it had not yet: a new life knows as little of him as the first, and one that may not go in to him looks on. The
    /// ways that are shut stay so.
    pub(super) fn again(&mut self) {
        (self.spot, self.watched) = (None, Vec::new());
    }
}

impl Spot {
    fn is_at(&self, feet: Vec3, within_m: f32) -> bool {
        feet.distance_xz(self.at) <= within_m && (feet.y - self.at.y).abs() < STOREY_GAP_M
    }
}

/// The walk `step` with the view held on his place over its last [`n::AT_STAY_LOOK_M`].
pub(super) fn looking(step: Step, stay: Stay, cx: &Ctx) -> Step {
    match step {
        Step::Continue(intent @ Intent { go: Go::To { at, .. }, .. }) if cx.me.feet.distance_xz(at) < cx.num(n::AT_STAY_LOOK_M) => {
            Step::Continue(intent.looking(Look::Watch(stay.at)))
        }
        Step::Continue(_) | Step::Done(_) | Step::Failed(_) => step,
    }
}

/// Whether the drive takes a way to `at`: it knows of none that failed lately, and its search does not refuse it at once.
pub(super) fn can_go(cx: &Ctx, at: Vec3) -> bool {
    !cx.no_way_lately(at) && !cx.search_refuses(at, through_spawns(cx))
}

/// Whether a body crouched at `at` would see him.
fn sees(cx: &Ctx, at: Vec3, stay: Stay) -> bool {
    cx.tactics.sees(still_eye(at, true), stay.at + Vec3::new(0.0, 1.0, 0.0))
}

/// The floors round his place that see it, on every storey: the map's, so found once for all that come for him, by draws of their own.
fn spots(stay: Stay, cx: &Ctx) -> Arc<Vec<Vec3>> {
    // The key's own cell is 4 m high: his floors may be nearer each other.
    let tag = PlayKind::Prowl as u32 + 2_000 + ((stay.at.y.round() as i32 as u32) << 16);
    let key = Tactics::spot_key(tag, cx.bot.map_side, stay.at);
    cx.tactics.spots_kept(key, cx.now, SPOTS_KEEP_MS, || {
        let (near_m, far_m) = (cx.num(n::AT_STAY_NEAR_M), cx.num(n::AT_STAY_FAR_M));
        let query = SpotQuery {
            sight_to: Some(stay.at),
            up_m: JOB_LEVELS_M,
            down_m: JOB_LEVELS_M,
            side: cx.bot.map_side,
            ..SpotQuery::ring(stay.at, near_m, far_m)
        };
        let mut rng = Rng::new(key ^ u64::from(tag));
        let spots = cx.tactics.spots(&query, cx.now, query.samples, &mut rng).into_iter().map(|spot| spot.at);
        spots.filter(|&at| cx.tactics.fine_goal(at, cx.now, cx.bot.map_side) && !cx.tactics.in_spawn_area(at, None)).collect()
    })
}

#[cfg(test)]
mod tests;
