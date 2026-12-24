//! Play 26: cut the enemy's best way (the owner's idea, 2026-10-14:
//! "countering enemies best paths to reduce their win chances").
//!
//! The ways the enemy side's humans take out of their base, and what each
//! gave them, are play 17's table (`routes.rs`). The way most used and
//! best paid is the one to cut: a bot holds a spot off it where it comes
//! into our half, with a sight line onto it from the side, so whoever comes
//! that way walks into a held angle. The recordings of the players'
//! matches: when one of two saw the other first and was already looking
//! his way (by more than 5 degrees nearer), he won 64 % of the duels
//! decided (by the shots of a man who never fired back).
//!
//! - One candidate per enemy route (its slot), weighed by the route's
//!   share of the side's lives times what a life on it gave, so the bots
//!   spread over the best ways first. Only the best `most_cuts` ways are
//!   cut, and ways whose cut points lie within `merge_m` of a better one's
//!   are that one's cut: with the top players' routes in the table a side
//!   has up to 10 ways, several through the same place.
//! - The cut point: where the route first comes `cut_progress` of the way
//!   from their base to ours (past the middle: the owner's "never in the
//!   middle"), on the floor there, out of every spawn area; the end of that
//!   leg when no fine floor is there. A route point moved a little (a 3D
//!   point onto the players' floor) moves the cut a little: taken at the
//!   first point past `cut_progress`, a point at 0.600 moved 0.3 m sent the
//!   cut a leg on, 25 m, by their base's (level_01 day 4: 2 kills in 64
//!   holds there against 5 in 10).
//! - The spot: `spot_min_m`-`spot_max_m` from it with a sight line to it,
//!   off the route's line by at least `side_deg` (a side angle, not in
//!   their face), not on their side of it, higher ground preferred; one of
//!   the best few, drawn. With no such spot, straight down their way, then
//!   in a wider ring. The spots are looked for once and kept a while for
//!   the side, and a cut is offered only where one is fine for the bot:
//!   taken to find none, it ended within the second (2,992 times in the
//!   Team Deathmatch bench with the routes, 16 seeds; the audit's churn).
//! - Held crouched, looking where they come from. Team Deathmatch: a long
//!   hold; the battery modes: brief (the fights follow the batteries).
//!   Moved on after 1-2 kills.

use super::{
    Candidate, Ctx, Family, Intent, Look, Num, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Vec3,
    considerations, goals,
};
use crate::v026g::bots::curve::{Consideration, Curve, Input, Score};
use crate::v026g::bots::objective::ByMode;
use crate::v026g::bots::routes::RouteRole;
use crate::v026g::bots::tactics::{SpotQuery, Tactics};

/// Enemy route roles eligible for reserved flanking/stealing cut slots beyond top central lanes.
const CUT_FLANK_ROLES: &[RouteRole] = &[
    RouteRole::Flank,
    RouteRole::Perimeter,
    RouteRole::Steal,
    RouteRole::Sneak,
];
/// Minimum normalized weight for reserved flank/perimeter/steal/sneak cut corridors.
const CUT_FLANK_WEIGHT_FLOOR: f32 = 0.25;

super::num::numbers! { Cut {
    /// The cut point: this share of the way from their base to ours.
    CUT_PROGRESS = 0.6,
    SPOT_MIN_M = 12.0,
    SPOT_MAX_M = 28.0,
    /// Off the route's line by at least this, degrees.
    SIDE_DEG = 35.0,
    PREFER_HIGH = 0.5,
    /// Spots on the storeys over the anchor are looked at up to this many metres
    /// over it (0: only the floor the grid finds, at most 2 m over it). GUESS: 8 m,
    /// a storey or two (the players' heights span 9-18 m a map); V-S2a.
    UP_M = 8.0,
    PICK_OF = 3.0,
    REACH_M = 2.0,
    SNEAK_M = 10.0,
    HOLD_TDM_MIN_S = 30.0,
    HOLD_TDM_MAX_S = 60.0,
    HOLD_BATTERIES_MIN_S = 10.0,
    HOLD_BATTERIES_MAX_S = 20.0,
    WEIGHT_TDM = 1.0,
    WEIGHT_BATTERIES = 0.6,
    WEIGHT_TIMED = 0.5,
    /// Research: Team Deathmatch's until a bench says otherwise (a fight for the map around the units).
    WEIGHT_RESEARCH = 1.0,
    /// Artifact Hunt: Team Deathmatch's until a bench says otherwise.
    WEIGHT_HUNT = 1.0,
    KILLS_MIN = 1.0,
    KILLS_MAX = 2.0,
    GIVE_UP_S = 60.0,
    SAMPLES = 64.0,
    /// A cut's spots are looked for once and kept this long for the side,
    /// seconds: the sight rays cast once a minute a cut, and a hazard on a
    /// spot is still checked at each poll.
    SPOTS_KEEP_S = 60.0,
    /// Cut points this near are one cut (the better way's), metres; and
    /// at most this many ways are cut. GUESS: a cut's spot ring is 12-28 m,
    /// so two points 10 m apart are held from the same spots; 4 is the old
    /// table's most ways a side.
    MERGE_M = 10.0,
    MOST_CUTS = 6.0,
}}

/// Its weight in each mode.
pub(crate) const WEIGHT: ByMode<Num> = ByMode {
    tdm: n::WEIGHT_TDM,
    batteries: n::WEIGHT_BATTERIES,
    timed: n::WEIGHT_TIMED,
    research: n::WEIGHT_RESEARCH,
    hunt: n::WEIGHT_HUNT,
};
/// Its hold at the spot, the shortest and the longest, in each mode: both battery modes have the batteries', Research
/// and Artifact Hunt Team Deathmatch's.
pub(crate) const HOLD_S: ByMode<(Num, Num)> = ByMode {
    tdm: (n::HOLD_TDM_MIN_S, n::HOLD_TDM_MAX_S),
    batteries: (n::HOLD_BATTERIES_MIN_S, n::HOLD_BATTERIES_MAX_S),
    timed: (n::HOLD_BATTERIES_MIN_S, n::HOLD_BATTERIES_MAX_S),
    research: (n::HOLD_TDM_MIN_S, n::HOLD_TDM_MAX_S),
    hunt: (n::HOLD_TDM_MIN_S, n::HOLD_TDM_MAX_S),
};

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Fight,
        considerations: vec![
            considerations::personality(),
            considerations::holding(),
            considerations::not_behind_late(),
            considerations::near(250.0),
            Consideration::new(Input::FriendsNearTarget, 0.0, 3.0, Curve::Linear).inverted(),
            considerations::health_above(0.3),
            considerations::cooldown(30.0),
            considerations::runtime(90.0),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Cut,
    family: Family::Hold,
    seeks_fight: true,
    holds_angle: true,
    takes_post: true,
    keeps_alive: false,
    attacks_container: false,
    lone: false,
    tuning,
    numbers: NUMBERS,
};

/// The spawn centre of a side.
fn centre(tactics: &crate::v026g::bots::tactics::Tactics, side: i32) -> Option<Vec3> {
    let s: Vec<Vec3> = tactics.spawns.of_side(Some(side)).map(|s| s.position).collect();
    (!s.is_empty()).then(|| s.iter().fold(Vec3::ZERO, |a, b| a + *b) * (1.0 / s.len() as f32))
}

/// Share of the way from `from` to `to` that `at` stands at.
fn progress(from: Vec3, to: Vec3, at: Vec3) -> f32 {
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let l = dx * dx + dz * dz;
    if l <= 0.0 {
        return 0.0;
    }
    ((at.x - from.x) * dx + (at.z - from.z) * dz) / l
}

/// Where `route` first comes `min` of the way from `theirs` to `ours`, and
/// the point before it they come from: on the leg that crosses `min`, where
/// it crosses, on the floor there; else that leg's end. None when that is
/// in a spawn area or no fine goal for `side`.
fn cut_on(
    cx: &Ctx,
    route: &super::super::routes::HumanRoute,
    (theirs, ours): (Vec3, Vec3),
    min: f32,
    side: i32,
) -> Option<(Vec3, Vec3)> {
    let points = &route.points;
    let i = points
        .iter()
        .position(|&p| progress(theirs, ours, p) >= min)?;
    let before = |k: usize| if k > 0 { points[k - 1] } else { theirs };
    let fine =
        |p: Vec3| !cx.tactics.in_spawn_area(p, None) && cx.tactics.fine_goal(p, cx.now, Some(side));
    if i > 0 {
        let (a, b) = (points[i - 1], points[i]);
        let (pa, pb) = (progress(theirs, ours, a), progress(theirs, ours, b));
        let t = if pb > pa {
            ((min - pa) / (pb - pa)).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let grid = &cx.tactics.world.grid;
        let on_leg = a + (b - a) * t;
        // On the storey the leg is on there: the nearest floor in three
        // dimensions can be the floor above or below on a stacked map.
        if let Some(at) = grid
            .locate(on_leg, ON_FLOOR_M)
            .map(|n| grid.position(n))
            .filter(|at| (at.y - on_leg.y).abs() <= ON_LEVEL_M)
            && fine(at)
        {
            let from = if at.distance_xz(a) >= 1.0 {
                a
            } else {
                before(i - 1)
            };
            return Some((at, from));
        }
    }
    let at = points[i];
    fine(at).then(|| (at, before(i)))
}

/// How far from a point on a route's leg its floor may lie (the bots'
/// goals' reach, `Tactics::fine_goal`).
const ON_FLOOR_M: f32 = 3.0;

/// How far in height from the point on a route's leg the floor under the
/// cut may lie, metres: well under a storey (3 m or more), over the
/// slope of a ramp the leg's straight line misses.
///
/// Root cause (`push-record.md` V-S2, audit item 5): `locate` takes the
/// nearest floor in three dimensions within 2.5 m below and 1 m above, so
/// on a stacked map a cut on a leg that climbs a storey could land on the
/// other storey's floor, and the hold stood where the enemy does not walk.
const ON_LEVEL_M: f32 = 1.5;

/// The enemy's best ways' cuts, best first: (route index, cut point, the
/// point before it they come from, weight in (0, 1]); one a place
/// (`merge_m`), `most_cuts` at most.
#[cfg(test)]
fn cuts(cx: &Ctx) -> Vec<(usize, Vec3, Vec3, f32)> {
    cuts_cached(cx).as_ref().clone()
}

/// Per-tick memoized [`cuts`] shared across all bots of `cx.bot.map_side` in one commander pass.
fn cuts_cached(cx: &Ctx) -> std::sync::Arc<Vec<(usize, Vec3, Vec3, f32)>> {
    let Some(side) = cx.bot.map_side else {
        return std::sync::Arc::new(Vec::new());
    };
    let min = cx.num(n::CUT_PROGRESS);
    let merge = cx.num(n::MERGE_M);
    let most_f = cx.num(n::MOST_CUTS);
    let key = (side, min.to_bits(), merge.to_bits(), most_f.to_bits());
    cx.memo.cuts(cx.tactics, cx.now, key, || {
        let Some(enemy) = cx.enemy_side(side) else {
            return Vec::new();
        };
        let (Some(theirs), Some(ours)) = (centre(cx.tactics, enemy), centre(cx.tactics, side)) else {
            return Vec::new();
        };
        let routes: Vec<_> = cx.tactics.routes_of(enemy).collect();
        let worth = |r: &super::super::routes::HumanRoute| r.lives as f32 * r.reward.max(0.1);
        let best = routes.iter().map(|r| worth(r)).fold(0.0, f32::max);
        if best <= 0.0 {
            return Vec::new();
        }
        let mut all = routes
            .iter()
            .enumerate()
            .filter_map(|(index, route)| {
                let (at, from) = cut_on(cx, route, (theirs, ours), min, side)?;
                let is_flank = route.has_any_role(CUT_FLANK_ROLES);
                Some((index, at, from, worth(route) / best, is_flank))
            })
            .collect::<Vec<_>>();
        all.sort_by(|a, b| b.3.total_cmp(&a.3).then(a.0.cmp(&b.0)));
        let most = most_f.max(0.0) as usize;
        let flank_reserve = most.saturating_sub(4).min(2);
        let base_cap = most.saturating_sub(flank_reserve);
        let mut out: Vec<(usize, Vec3, Vec3, f32)> = Vec::new();
        let distinct = |out: &[(usize, Vec3, Vec3, f32)], at: Vec3| {
            out.iter().all(|kept| kept.1.distance_xz(at) >= merge)
        };
        // Pass 1: top overall/central enemy highways up to `base_cap`.
        for &(index, at, from, w, _) in &all {
            if out.len() >= base_cap {
                break;
            }
            if distinct(&out, at) {
                out.push((index, at, from, w));
            }
        }
        // Pass 2: reserve up to `flank_reserve` extra slots for distinct flank/perimeter/steal/sneak corridors.
        let mut reserved_added = 0usize;
        for &(index, at, from, w, is_flank) in &all {
            if out.len() >= most || reserved_added >= flank_reserve {
                break;
            }
            if is_flank && distinct(&out, at) {
                out.push((index, at, from, w.clamp(CUT_FLANK_WEIGHT_FLOOR, 1.0)));
                reserved_added += 1;
            }
        }
        // Pass 3: fill any unused slots up to `most` with the next best distinct routes.
        for &(index, at, from, w, _) in &all {
            if out.len() >= most {
                break;
            }
            if distinct(&out, at) {
                out.push((index, at, from, w));
            }
        }
        if reserved_added > 0 {
            log::trace!(
                "cut: side {side} selected {} cuts ({} reserved flank/steal corridors) at {} ms",
                out.len(),
                reserved_added,
                cx.now
            );
        }
        out
    })
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if !cx.view.objective().free_for_a_job(cx.me) || !cx.bot_can_offer(PlayKind::Cut) {
        return;
    }
    let Some(weight) = cx.view.objective().by_mode(WEIGHT).map(|weight| cx.num(weight)) else {
        return;
    };
    if weight <= 0.0 {
        return;
    }
    let running = match cx.bot.current {
        Some((PlayKind::Cut, TargetRef::Point(p), _)) => Some(p),
        _ => None,
    };
    let cuts = cuts_cached(cx);
    for &(index, at, from, worth) in cuts.iter() {
        let target = TargetRef::Point(at);
        if cx.set_aside(PlayKind::Cut, target) || cx.lone_into_cued(PlayKind::Cut, target) {
            continue;
        }
        // Offered only where a spot is fine for it now.
        let runs = running.is_some_and(|p| p.distance_xz(at) < 1.0);
        if !runs && !super::goals::fine_any::checked(super::goals::fine_any::Play::Cut, has_fine_spot(cx, at, from), || !fine_spots(cx, at, from).is_empty()) {
            continue;
        }
        // A Cut the bot runs is not judged by the crowd that has come to its
        // point (the friends there are the cut).
        let given: &[(Input, f32)] = if runs {
            &[(Input::FriendsNearTarget, 0.0)]
        } else {
            &[]
        };
        if let Some(mut c) =
            cx.candidate_given(PlayKind::Cut, target, Some(index as u32), given)
        {
            c.score = Score::new(c.score.get() * worth * weight);
            if !c.score.is_zero() {
                out.push(c);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    NoSpot,
    Going {
        spot: Vec3,
        from: Vec3,
    },
    Hold {
        from: Vec3,
        until: u32,
        kills_at: u32,
        kills: u32,
    },
}

/// The spots of `pick`'s `try_` (0-2) to cut the way through `at` (coming
/// from `from`), best first: in sight of it, in the try's ring and angle,
/// outside every spawn area; found once for the side and kept
/// `spots_keep_s`.
fn spots_by(cx: &Ctx, at: Vec3, from: Vec3, try_: u32) -> std::sync::Arc<Vec<Vec3>> {
    let num = |number| cx.num(number);
    // Their way's direction at the cut.
    let (wx, wz) = (at.x - from.x, at.z - from.z);
    let wl = wx.hypot(wz).max(0.01);
    let side_cos = num(n::SIDE_DEG).to_radians().cos();
    // Along their way: 1 straight ahead of them (our side), -1 back where
    // they come from.
    let along = |spot: &Vec3| {
        let (sx, sz) = (spot.x - at.x, spot.z - at.z);
        (sx * wx + sz * wz) / (sx.hypot(sz).max(0.01) * wl)
    };
    // A side angle first; then straight down their way (still not on their
    // side); then a wider ring.
    let (min_m, max_m, most) = match try_ {
        0 => (num(n::SPOT_MIN_M), num(n::SPOT_MAX_M), side_cos),
        1 => (num(n::SPOT_MIN_M), num(n::SPOT_MAX_M), 1.0),
        _ => (num(n::SPOT_MIN_M) * 0.6, num(n::SPOT_MAX_M) * 1.5, 1.0),
    };
    let key = Tactics::spot_key(PlayKind::Cut as u32 + 64 * try_, cx.bot.map_side, at);
    let keep = (num(n::SPOTS_KEEP_S) * 1000.0) as u32;
    cx.tactics.spots_kept(key, cx.now, keep, || {
        let query = SpotQuery {
            sight_to: Some(at),
            prefer_high: num(n::PREFER_HIGH),
            up_m: num(n::UP_M),
            side: cx.bot.map_side,
            samples: num(n::SAMPLES) as usize,
            ..SpotQuery::ring(at, min_m, max_m)
        };
        let mut rng = Rng::new(key ^ u64::from(cx.now));
        cx.tactics
            // More than a plain hold asks for: the side rule drops many.
            .spots(&query, cx.now, 40, &mut rng)
            .into_iter()
            .map(|s| s.at)
            .filter(|spot| (-0.2..=most).contains(&along(spot)))
            .filter(|spot| !cx.tactics.in_spawn_area(*spot, None))
            .collect()
    })
}

/// The spots this bot may take now to cut the way through `at`, best
/// first: those of the first of [`spots_by`]'s tries with a fine goal that
/// this bot has a way to ([`Ctx::reachable`], no search lately proved none):
/// the ring's high spots in sight of the cut point are often ledges no walk
/// gets onto, and a bot sent there stood with no way.
fn fine_spots(cx: &Ctx, at: Vec3, from: Vec3) -> Vec<Vec3> {
    (0..3)
        .map(|try_| spots_by(cx, at, from, try_).iter().copied().filter(|spot| fine(cx, *spot, at)).collect::<Vec<_>>())
        .find(|fine| !fine.is_empty())
        .unwrap_or_default()
}

/// Whether a spot of the ring round `at` is one this bot may take now ([`fine_spots`]' test).
fn fine(cx: &Ctx, spot: Vec3, at: Vec3) -> bool {
    cx.tactics.fine_goal(spot, cx.now, cx.bot.map_side)
        && !cx.spot_taken(spot, super::goals::APART_M)
        && cx.can_go(spot)
        && !cx.exposed_climb(spot, at)
}

/// [fine any] Whether [`fine_spots`] has one: scans non-storey spots first (0 pierce raycasts in
/// `exposed_climb`) before storey spots within each try, stopping at the first that passes.
fn has_fine_spot(cx: &Ctx, at: Vec3, from: Vec3) -> bool {
    (0..3).any(|try_| {
        let spots = spots_by(cx, at, from, try_);
        super::goals::any_fine_spot(&spots, at, |spot| fine(cx, spot, at))
    })
}

/// A spot to cut the way through `at` (coming from `from`).
fn pick(cx: &Ctx, at: Vec3, from: Vec3, rng: &mut Rng) -> Option<Vec3> {
    let fine = super::goals::apart_from_posts(cx, PlayKind::Cut, at, fine_spots(cx, at, from));
    let fine = super::goals::perch_first(cx, at, rng, fine);
    let n = fine.len().min(cx.num(n::PICK_OF).max(1.0) as usize);
    (n > 0).then(|| fine[rng.below(n)])
}

pub(super) fn start(target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    let Some(at) = cx.point_of(target) else {
        return State::NoSpot;
    };
    let from = cuts_cached(cx)
        .iter()
        .find(|c| c.1.distance_xz(at) < 1.0)
        .map_or(at, |c| c.2);
    match pick(cx, at, from, rng) {
        Some(spot) => State::Going { spot, from },
        None => State::NoSpot,
    }
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    let num = |number| cx.num(number);
    let Some(at) = cx.point_of(target) else {
        return Step::Failed("no cut point");
    };
    match state {
        State::NoSpot => Step::Failed("no spot by their way"),
        State::Going { spot, from } => {
            // Its spot proved no way to: another of the fine ones (none:
            // kept, and the think leaves the play, `goal_shut`).
            goals::repick_if_shut(cx, spot, || pick(cx, at, *from, rng));
            let (spot, from) = (*spot, *from);
            if let Some((_, _, started)) = cx.bot.current
                && cx.now > started + (num(n::GIVE_UP_S) * 1000.0) as u32
            {
                return Step::Failed("could not reach its spot");
            }
            let d = cx.me.feet.distance_xz(spot);
            if d <= num(n::REACH_M) {
                let Some((lo, hi)) = cx.view.objective().by_mode(HOLD_S) else {
                    return Step::Failed("a hold of two teams alone");
                };
                let (lo, hi) = (num(lo), num(hi));
                let kills = rng
                    .range(num(n::KILLS_MIN), num(n::KILLS_MAX) + 1.0)
                    .floor()
                    .clamp(num(n::KILLS_MIN), num(n::KILLS_MAX))
                    .max(1.0) as u32;
                *state = State::Hold {
                    from,
                    until: cx.now + (rng.range(lo, hi) * 1000.0) as u32,
                    kills_at: cx.me.kills,
                    kills,
                };
                return Step::Continue(Intent::stay().crouched().looking(Look::At(from)));
            }
            let pace = if d < num(n::SNEAK_M) {
                Pace::Sneak
            } else {
                cx.pace_toward(spot)
            };
            Step::Continue(Intent::to(spot, pace).within(num(n::REACH_M) * 0.7))
        }
        State::Hold {
            from,
            until,
            kills_at,
            kills,
        } => {
            if cx.me.kills >= *kills_at + *kills {
                return Step::Done("moved on after its kills");
            }
            if cx.now >= *until {
                return Step::Done("held long enough");
            }
            Step::Continue(Intent::stay().crouched().looking(Look::At(*from)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::super::routes::HumanRoute;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::objective::{Mode, TeamMode};

    /// The enemy side (1, spawns at x 75) has a busy, well paid way along
    /// z 30 and a poor one along z 5; bot 0 of side 0 at (20, 0, 20).
    fn field(mode: Mode) -> Scenario {
        let mut s = Scenario::field(mode);
        s.bot(0, 0, Vec3::new(20.0, 0.0, 20.0));
        let route = |lives: u32, reward: f32, z: f32| HumanRoute {
            team: 1,
            lives,
            reward,
            fight: reward,
            points: [65.0, 55.0, 45.0, 35.0, 25.0]
                .iter()
                .map(|&x| Vec3::new(x, 0.0, z))
                .collect(),
            ..Default::default()
        };
        s.tactics
            .set_routes(vec![route(30, 3.0, 30.0), route(10, 1.0, 5.0)]);
        s
    }

    fn cut_candidates(s: &Scenario) -> Vec<Candidate> {
        let mut out = Vec::new();
        candidates(&s.cx(0), &mut out);
        out
    }

    #[test]
    fn the_best_enemy_way_is_cut_first_and_past_the_middle() {
        let s = field(Mode::Teams(TeamMode::TeamDeathmatch));
        let cx = s.cx(0);
        let cuts = cuts(&cx);
        assert_eq!(cuts.len(), 2, "{cuts:?}");
        // 60 % of the way from x 75 to x 5 is x 33, on the leg from x 35
        // to x 25. (Points sit on the grid's floors, within a cell.)
        assert!(cuts[0].1.distance_xz(Vec3::new(33.0, 0.0, 30.0)) < 0.5);
        assert!(cuts[0].2.distance_xz(Vec3::new(35.0, 0.0, 30.0)) < 0.5);
        let out = cut_candidates(&s);
        assert_eq!(out.len(), 2);
        let busy = out
            .iter()
            .find(|c| c.slot.map(|k| k.key) == Some(0))
            .unwrap();
        let poor = out
            .iter()
            .find(|c| c.slot.map(|k| k.key) == Some(1))
            .unwrap();
        assert!(busy.score.get() > 3.0 * poor.score.get());
        // Less in the battery modes; none for a carrier or with no routes.
        let b = cut_candidates(&field(Mode::Teams(TeamMode::Batteries)));
        assert!(b.iter().map(|c| c.score.get()).fold(0.0, f32::max) < busy.score.get());
        let mut s = field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.view.places[0].carried = Carried::Battery(0);
        assert!(cut_candidates(&s).is_empty());
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 20.0));
        assert!(cut_candidates(&s).is_empty());
    }

    /// A route point moved a little across `cut_progress` (x 33 is 60 % of
    /// the way from x 75 to x 5) moves the cut a little, not a leg on.
    #[test]
    fn a_point_moved_a_little_moves_the_cut_a_little() {
        let cut_at = |x: f32| {
            let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
            s.bot(0, 0, Vec3::new(20.0, 0.0, 20.0));
            s.tactics.set_routes(vec![HumanRoute {
                team: 1,
                lives: 10,
                reward: 1.0,
                fight: 1.0,
                points: [65.0, 55.0, 45.0, x, 15.0]
                    .iter()
                    .map(|&x| Vec3::new(x, 0.0, 30.0))
                    .collect(),
                ..Default::default()
            }]);
            cuts(&s.cx(0))[0].1
        };
        let (short, past) = (cut_at(33.2), cut_at(32.8));
        assert!(short.distance_xz(past) < 1.5, "{short:?} {past:?}");
        assert!(
            past.distance_xz(Vec3::new(33.0, 0.0, 30.0)) < 1.0,
            "{past:?}"
        );
    }

    /// A cut is on the floor of the storey the leg is on: where the
    /// nearest floor lies 2 m off the leg's height, the leg's end stands in
    /// for it, not that floor. The world has a platform 4 m up over
    /// x 20..32 (ground under it); the leg runs from the ground at x 36 up
    /// to the platform at x 30, so at the cut (x 33) it is 2 m up and only
    /// the ground is there.
    #[test]
    fn a_cut_is_not_put_on_a_floor_a_storey_off_the_leg() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.tactics = Tactics::new(crate::v026g::bots::tactics::tests::platform_world(), 1.0);
        s.bot(0, 0, Vec3::new(20.0, 0.0, 20.0));
        s.tactics.set_routes(vec![HumanRoute {
            team: 1,
            lives: 10,
            reward: 1.0,
            fight: 1.0,
            points: [(65.0, 0.0), (55.0, 0.0), (45.0, 0.0), (36.0, 0.0), (30.0, 4.0)]
                .iter()
                .map(|&(x, y)| Vec3::new(x, y, 33.0))
                .collect(),
            ..Default::default()
        }]);
        let cuts = cuts(&s.cx(0));
        assert_eq!(cuts.len(), 1, "{cuts:?}");
        assert!(cuts[0].1.y > 3.5, "on the platform: {:?}", cuts[0].1);
    }

    /// Ways through one place are one cut (the better way's), and only the
    /// best `most_cuts` ways are cut.
    #[test]
    fn ways_through_one_place_are_one_cut_and_only_the_best_are_cut() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 20.0));
        let route = |lives: u32, z: f32| HumanRoute {
            team: 1,
            lives,
            reward: 1.0,
            fight: 1.0,
            points: [65.0, 55.0, 45.0, 35.0, 25.0]
                .iter()
                .map(|&x| Vec3::new(x, 0.0, z))
                .collect(),
            ..Default::default()
        };
        // Four ways: z 30 and 34 through one place (the second better), the
        // others 12 m apart and less used.
        s.tactics.set_routes(vec![
            route(20, 30.0),
            route(30, 34.0),
            route(12, 5.0),
            route(11, 17.0),
        ]);
        let ways = |s: &Scenario| cuts(&s.cx(0)).iter().map(|c| c.0).collect::<Vec<_>>();
        assert_eq!(ways(&s), vec![1, 2, 3]);
        s.tuning
            .plays
            .entry(PlayKind::Cut)
            .or_insert_with(|| crate::v026g::bots::plays::default_tuning(PlayKind::Cut))
            .numbers
            .insert(n::MOST_CUTS.name().into(), 2.0);
        assert_eq!(ways(&s), vec![1, 2]);
        let cuts = cuts(&s.cx(0));
        assert!((cuts[0].3 - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_crowd_at_the_cut_drops_a_running_cut_unless_the_switch_is_on() {
        let mut s = field(Mode::Teams(TeamMode::TeamDeathmatch));
        let (_, at, _, _) = cuts(&s.cx(0))[0];
        // Three friends at the cut: no Cut is offered there to start.
        for place in 1..=3 {
            s.bot(place, 0, at + Vec3::new(2.0 * place as f32, 0.0, 0.0));
        }
        let offered = |s: &Scenario| {
            cut_candidates(s)
                .iter()
                .any(|c| c.kind == PlayKind::Cut && c.target == TargetRef::Point(at))
        };
        assert!(!offered(&s));
        // The bot runs it already: the crowd is no reason to leave it.
        s.current = Some((PlayKind::Cut, TargetRef::Point(at), 0));
        assert!(offered(&s));
        // And a Cut it does not run is still not started into the crowd.
        s.current = None;
        assert!(!offered(&s));
    }

    #[test]
    fn it_holds_a_side_spot_looking_where_they_come_from() {
        let mut s = field(Mode::Teams(TeamMode::TeamDeathmatch));
        let (_, at, from, _) = cuts(&s.cx(0))[0];
        let steps = s.run(0, PlayKind::Cut, TargetRef::Point(at), 60, 250, 5.0);
        let held = steps.iter().find_map(|st| match st {
            Step::Continue(i) if i.go == Go::Stay => Some(*i),
            _ => None,
        });
        let held = held.unwrap_or_else(|| panic!("{steps:?}"));
        assert_eq!(held.look, Look::At(from));
        let me = s.view.places[0].feet;
        let d = me.distance_xz(at);
        assert!((10.0..=30.0).contains(&d), "{me:?} {d}");
        // Off their line (z 30) to the side, not straight down it.
        let (sx, sz) = (me.x - at.x, me.z - at.z);
        let along = (sx * -10.0) / (sx.hypot(sz) * 10.0);
        assert!(
            (-0.2..=35f32.to_radians().cos() + 1e-3).contains(&along),
            "{me:?}"
        );
    }

    /// The real routes on the real maps (private files): each side with
    /// enemy routes gets cuts, and a bot at its spawns finds a spot for
    /// most of them. Run with `SRP_MAPDATA_DIR` and `SRP_BOT_ROUTES` set,
    /// in release.
    #[test]
    #[ignore = "needs the private map files and route table"]
    fn the_real_enemy_ways_get_cuts_with_spots_on_the_real_maps() {
        use super::super::super::routes::RouteTable;
        use survarium::v026g::maps::RuleMode;
        let (Some(dir), Some(table)) = (
            crate::v026g::bots::tests::real_maps::dir(),
            std::env::var_os("SRP_BOT_ROUTES"),
        ) else {
            panic!("set SRP_MAPDATA_DIR and SRP_BOT_ROUTES");
        };
        let table = RouteTable::load(table.as_ref()).unwrap();
        let (mut sides, mut with_cuts, mut cuts_n, mut spots) = (0, 0, 0, 0);
        for level in 1..=8u8 {
            for (mode, view_mode) in [
                (RuleMode::Batteries, Mode::Teams(TeamMode::Batteries)),
                (RuleMode::TimedBatteries, Mode::Teams(TeamMode::TimedBatteries)),
                (RuleMode::TeamDeathmatch, Mode::Teams(TeamMode::TeamDeathmatch)),
            ] {
                let path =
                    std::path::Path::new(&dir).join(format!("level_{level:02}_day_{mode}.mapdata"));
                let map = mapdata::MapData::read(&path).unwrap();
                let world = std::sync::Arc::new(mapdata::World::build(
                    map,
                    mapdata::CELL,
                    mapdata::Body::default(),
                ));
                for side in [0, 1] {
                    let mut s = Scenario::field(view_mode);
                    s.tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
                    s.tactics.set_routes(table.for_map(level, mode));
                    s.side = Some(side);
                    let Some(home) = centre(&s.tactics, side) else {
                        continue;
                    };
                    s.bot(0, side as u8, home);
                    if s.tactics.routes_of(1 - side).next().is_none() {
                        continue;
                    }
                    sides += 1;
                    let found = cuts(&s.cx(0));
                    if !found.is_empty() {
                        with_cuts += 1;
                    }
                    for (_, at, _, _) in &found {
                        cuts_n += 1;
                        let mut rng = Rng::new(3);
                        if matches!(
                            start(TargetRef::Point(*at), &s.cx(0), &mut rng),
                            State::Going { .. }
                        ) {
                            spots += 1;
                        }
                    }
                    eprintln!(
                        "level {level} mode {mode} side {side}: {} cuts",
                        found.len()
                    );
                }
            }
        }
        eprintln!(
            "{sides} sides with enemy routes, {with_cuts} with cuts; {cuts_n} cuts, {spots} with a spot"
        );
        assert!(with_cuts * 10 >= sides * 9, "{with_cuts} of {sides}");
        assert!(spots * 10 >= cuts_n * 8, "{spots} of {cuts_n}");
    }

    /// A spot its bot proved no way to is left for another fine one.
    #[test]
    fn a_spot_proved_no_way_to_is_left_for_another() {
        let mut s = field(Mode::Teams(TeamMode::TeamDeathmatch));
        let (_, at, _, _) = cuts(&s.cx(0))[0];
        let target = TargetRef::Point(at);
        let mut rng = Rng::new(4);
        let mut state = start(target, &s.cx(0), &mut rng);
        let State::Going { spot: first, .. } = state else {
            panic!("{state:?}")
        };
        s.no_way_to = vec![(first, s.view.clock + 5_000)];
        step(&mut state, target, &s.cx(0), &mut rng);
        let State::Going { spot, .. } = state else {
            panic!("{state:?}")
        };
        assert!(!s.cx(0).no_way_lately(spot), "{first:?} {spot:?}");
    }

    #[test]
    fn cut_broadens_beyond_top_four_central_routes_to_include_distinct_flank_corridors() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 20.0));
        // Use 5 m merge radius so 7 parallel corridors fit cleanly on the 40 m test field.
        s.tuning
            .plays
            .entry(PlayKind::Cut)
            .or_insert_with(|| crate::v026g::bots::plays::default_tuning(PlayKind::Cut))
            .numbers
            .insert(n::MERGE_M.name().into(), 5.0);
        let route = |lives: u32, z: f32, roles: Vec<RouteRole>| HumanRoute {
            team: 1,
            lives,
            reward: 1.0,
            fight: 1.0,
            points: [65.0, 55.0, 45.0, 35.0, 25.0]
                .iter()
                .map(|&x| Vec3::new(x, 0.0, z))
                .collect(),
            roles,
            ..Default::default()
        };
        // 5 high-lives central routes (indices 0..5) + 2 low-lives flank/steal routes (indices 5, 6).
        s.tactics.set_routes(vec![
            route(50, 9.0, vec![]),
            route(45, 15.0, vec![]),
            route(40, 21.0, vec![]),
            route(35, 27.0, vec![]),
            route(30, 33.0, vec![]),
            route(8, 3.0, vec![RouteRole::Flank, RouteRole::Perimeter]),
            route(6, 39.0, vec![RouteRole::Steal, RouteRole::Sneak]),
        ]);
        let found = cuts(&s.cx(0));
        let ids: Vec<usize> = found.iter().map(|c| c.0).collect();
        assert_eq!(found.len(), 6, "default most_cuts=6 should yield 6 cuts: {found:?}");
        // Top 4 central routes + both reserved flank/steal corridors (dropping 5th central route 4).
        assert_eq!(ids, vec![0, 1, 2, 3, 5, 6], "expected 4 central + 2 flank corridors: {ids:?}");
        // Reserved flank corridors retain a competitive normalized weight floor.
        assert!(found[4].3 >= CUT_FLANK_WEIGHT_FLOOR && found[5].3 >= CUT_FLANK_WEIGHT_FLOOR);
    }

    #[test]
    fn bot_level_gates_skip_cut_candidates_when_dry_hurt_or_on_cooldown() {
        let mut s = field(Mode::Teams(TeamMode::TeamDeathmatch));
        let mut normal = Vec::new();
        candidates(&s.cx(0), &mut normal);
        assert!(!normal.is_empty(), "healthy armed bot should offer Cut candidates");

        // Dry bot: gated out before fine-spot scans.
        s.dry = true;
        let mut out = Vec::new();
        candidates(&s.cx(0), &mut out);
        assert!(out.is_empty());
        assert!(!s.cx(0).bot_can_offer(PlayKind::Cut));
        s.dry = false;

        // Hurt bot (health <= 0.3): gated out before fine-spot scans.
        s.view.places[0].health = 0.25;
        candidates(&s.cx(0), &mut out);
        assert!(out.is_empty());
        assert!(!s.cx(0).bot_can_offer(PlayKind::Cut));
        s.view.places[0].health = 1.0;

        // Bot on cooldown (< 30 s since last Cut): gated out before fine-spot scans.
        s.view.clock = 10_000;
        s.last_ran.push((PlayKind::Cut, 5_000));
        candidates(&s.cx(0), &mut out);
        assert!(out.is_empty());
        assert!(!s.cx(0).bot_can_offer(PlayKind::Cut));
    }
}
