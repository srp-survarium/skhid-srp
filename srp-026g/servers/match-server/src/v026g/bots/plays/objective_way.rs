//! [objective way] A way to an objective by a route humans took, drawn at the play's start against the direct way.
//!
//! Before it, a bot on its way to a Research unit had the lane draw's two lanes at most, and none under 60 m: a team's bots, and its
//! lives, came to one unit from one side. Good players come to it by two or three ways, and the routes' table (`routes.rs`) has them.
//!
//! - **Which routes** ([`waypoints`]): the bot's side's, of any role or none, that pass within [`APPROACH_GOAL_M`] of the goal, from
//!   their point nearest the bot to their point nearest the goal: up to [`APPROACH_MAX_WP`] points of it, by the guards of Collect's
//!   way out (`collect::ways`: forward of the bot, off both ends, a floor for a goal, out of the spawn areas, a way there).
//! - **Another way**: a route counts only with a waypoint `away_m` (15 m) or more off the direct way's regions
//!   (`lane_draw::farthest_off`). One that follows the direct way is the direct way: counted as a choice of its own, it took the
//!   draw's share from it and brought nobody by another side. 15 m separates a second way from a copy of the direct one in the
//!   table's routes: the sampling of their points alone puts them up to about 12 m off.
//! - **What it may cost** ([`most_m`]): the walk through the waypoints against the direct one, both on the regions' graph as the lane
//!   draw counts a lane (`lane_draw::way_through`), within `spacing.objective_way`'s two limits.
//! - **The draw** ([`weight`]): a route weighs what the live humans' dearer lanes are walked (`lane_draw::human_weight`) against the
//!   direct way's 1. These odds are borrowed for a route 15 to 30 m off the direct way, not measured: the humans' legs were counted
//!   on lanes 30 m apart (`lane_draw::LANE_TEST_M`). It weighs less for each mate drawn on it
//!   lately and each mate killed by its waypoints (Roam's factors). One with a known enemy by its waypoints is out when the direct way
//!   has none by it.
//! - **The walk** ([`Via`]): its waypoints in order by the plain search, with no second lane on top (`Intent::way_drawn`); the play's
//!   own walk from [`APPROACH_CLOSE_M`] on. A waypoint turned bad is passed by: a proof, not a new draw.
//!
//! User: Capture's bot going inside. Not Contest (a race against the unit's timer), not Collect (its own way out,
//! `collect::ways::way_out_approach`), not Station: its wait is offered 25 s before the battery's mark, so a bot has about 15 s to be
//! there, 46 m of walking, too little for a second way to a goal 35 m off or more (none drawn in 558 waits over the 8 Timed maps).

use super::collect::ways::{APPROACH_CLOSE_M, APPROACH_GOAL_M, APPROACH_MAX_WP, APPROACH_MIN_M, is_forward_approach};
use super::{Ctx, Intent, Rng, Vec3, roam};
use crate::v026g::bots::lane_draw::{WayThrough, farthest_off, human_weight, way_through};
use crate::v026g::bots::pincer;
use crate::v026g::bots::routes::HumanRoute;
use crate::v026g::bots::tuning::ObjectiveWayTuning;

/// A waypoint this near the bot is behind it already, m (Collect's way out's).
const OFF_START_M: f32 = 8.0;
/// A waypoint this near the goal is the goal's own last steps, m (Collect's way out's).
const OFF_GOAL_M: f32 = 6.0;
/// A waypoint no more than this much nearer the goal than the bot is passed by on the walk, m (Collect's way out's).
const PASSED_M: f32 = 3.0;
/// Mates killed this lately count against a route, ms (Roam's draw's).
const DEATHS_MS: u32 = 20_000;

/// The walk to an objective by a route humans took.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Via {
    /// The waypoint it heads for.
    at: Vec3,
    /// The ones after it, in order.
    rest: Vec<Vec3>,
    /// Which of the side's routes it is, and when it was drawn (the team's fresh claims).
    route: usize,
    drawn: u32,
}

impl Via {
    /// The route's claim (`TeamKnowledge::claim_route`): its number among the side's, and when it was drawn.
    pub(super) fn claim(&self) -> (usize, u32) {
        (self.route, self.drawn)
    }

    /// The way from here on to `goal`: the waypoints there, passed or turned bad left behind; none with none left, or near the goal:
    /// the play's own walk.
    pub(super) fn onward(self, cx: &Ctx, goal: Vec3) -> Option<Self> {
        let Self { at, rest, route, drawn } = self;
        let to_goal = cx.me.feet.distance_xz(goal);
        if to_goal <= APPROACH_CLOSE_M {
            return None;
        }
        let reach = cx.num(roam::n::REACH_M);
        let behind = |p: Vec3| cx.me.feet.distance_xz(p) < reach || to_goal <= p.distance_xz(goal) + PASSED_M;
        let mut left = std::iter::once(at).chain(rest).skip_while(|&p| behind(p) || !holds_good(cx, p));
        left.next().map(|at| Self { at, rest: left.collect(), route, drawn })
    }

    /// The leg to its waypoint.
    pub(super) fn leg(&self, cx: &Ctx) -> Intent {
        Intent::to(self.at, cx.pace_en_route(self.at)).within(cx.num(roam::n::REACH_M) * 0.6).way_drawn()
    }
}

/// Whether `p` is a waypoint to walk to now: a floor for a goal, with no proof against it and not in a held shooter's lanes.
fn holds_good(cx: &Ctx, p: Vec3) -> bool {
    cx.tactics.fine_goal(p, cx.now, cx.bot.map_side)
        && !cx.no_way_lately(p)
        && !cx.team.orders.threat.held.iter().any(|line| line.covers(p))
}

/// A way to `goal` by a route of the bot's side, drawn against the direct way; none when the goal is near, no route fits, each is too
/// long, or the draw keeps the direct way.
pub(super) fn objective_way(cx: &Ctx, goal: Vec3, rng: &mut Rng) -> Option<Via> {
    let choices = choices(cx, goal)?;
    if choices.is_empty() {
        return None;
    }
    // Drawn against the direct way's 1.
    let mut pick = rng.unit() * (1.0 + choices.iter().map(|choice| choice.weight).sum::<f32>()) - 1.0;
    if pick < 0.0 {
        return None;
    }
    let drawn = choices.into_iter().find(|choice| {
        pick -= choice.weight;
        choice.weight > 0.0 && pick < 0.0
    })?;
    let mut way = drawn.way.into_iter();
    way.next().map(|at| Via { at, rest: way.collect(), route: drawn.route, drawn: cx.now })
}

/// A route that may be drawn against the direct way.
#[derive(Debug)]
struct Choice {
    /// Against the direct way's 1 ([`weight`]).
    weight: f32,
    /// Which of the side's routes it is.
    route: usize,
    /// Its waypoints, in order ([`waypoints`]).
    way: Vec<Vec3>,
}

/// The routes a walk to `goal` draws from ([`objective_way`]); none with no side, a near goal or no direct way to it.
fn choices(cx: &Ctx, goal: Vec3) -> Option<Vec<Choice>> {
    let set = &cx.tuning.spacing.objective_way;
    let side = cx.bot.map_side?;
    let me = cx.me.feet;
    if me.distance_xz(goal) < APPROACH_MIN_M {
        return None;
    }
    let ways: Vec<(usize, Vec<Vec3>)> =
        cx.tactics.routes_of(side).enumerate().filter_map(|(route, row)| Some((route, waypoints(cx, row, goal)?))).collect();
    if ways.is_empty() {
        return Some(Vec::new());
    }
    let open = |region: u32| cx.tactics.region_allowed_from(region, cx.now, cx.bot.map_side, false, me);
    let direct = way_through(cx.tactics, &[me, goal], &open)?;
    let most = most_m(direct.cost, set);
    let direct_met = enemy_by(cx, &direct.points) || enemy_by(cx, &[goal]);
    let choices = ways
        .into_iter()
        .filter(|(_, way)| farthest_off(way, &direct.points) >= set.away_m.get() && (!enemy_by(cx, way) || direct_met))
        .filter_map(|(route, way)| {
            let stops: Vec<Vec3> = std::iter::once(me).chain(way.iter().copied()).chain([goal]).collect();
            // The straight legs are no longer than the regions' way: past the limit by them, no search.
            if stops.windows(2).map(|leg| leg[0].distance_xz(leg[1])).sum::<f32>() > most {
                return None;
            }
            let WayThrough { cost, .. } = way_through(cx.tactics, &stops, &open).filter(|through| through.cost <= most)?;
            Some(Choice { weight: weight(cx, side, route, &way, cost / direct.cost), route, way })
        })
        .collect();
    Some(choices)
}

/// The longest a drawn way may be, m, for a direct one of `direct` m: the lower of `set`'s two limits.
fn most_m(direct: f32, set: &ObjectiveWayTuning) -> f32 {
    (direct * set.dearer.get()).min(direct + set.extra_s.get() * pincer::SPEED_MPS)
}

/// The waypoints of `row` for a walk to `goal`: evenly from its point nearest the bot to its point nearest the goal, the last among
/// them, each by the guards (the module's doc); none when it does not pass within [`APPROACH_GOAL_M`] of the goal, nearer it than the
/// bot is, or no point of it passes.
fn waypoints(cx: &Ctx, row: &HumanRoute, goal: Vec3) -> Option<Vec<Vec3>> {
    let me = cx.me.feet;
    let direct = me.distance_xz(goal);
    let nearest = |points: &[Vec3], to: Vec3| {
        points.iter().map(|p| p.distance_xz(to)).enumerate().min_by(|a, b| a.1.total_cmp(&b.1))
    };
    let (end, off) = nearest(&row.points, goal)?;
    if off > APPROACH_GOAL_M || off >= direct {
        return None;
    }
    let (start, _) = nearest(&row.points[..=end], me)?;
    let way: Vec<Vec3> = row.points[start..=end]
        .iter()
        .copied()
        .filter(|&p| {
            let left = p.distance_xz(goal);
            p.distance_xz(me) >= OFF_START_M
                && (OFF_GOAL_M..direct).contains(&left)
                && is_forward_approach(me, goal, direct, p)
                && holds_good(cx, p)
                && !cx.tactics.in_spawn_area(p, None)
                && cx.can_go(p)
        })
        .collect();
    let last = way.len().checked_sub(1)?;
    if way.len() <= APPROACH_MAX_WP {
        return Some(way);
    }
    Some((0..APPROACH_MAX_WP).map(|slot| way[slot * last / (APPROACH_MAX_WP - 1)]).collect())
}

/// Whether an enemy the bot knows of is by one of `points`, on its floor.
fn enemy_by(cx: &Ctx, points: &[Vec3]) -> bool {
    let on = cx.num(roam::n::ON_ROUTE_M);
    cx.threats().iter().any(|track| points.iter().any(|&p| roam::on_same_floor(p, track.at, on)))
}

/// What route `route` of `side`, `ratio` times the direct way's cost, weighs in the draw against the direct way's 1 (`way` its
/// waypoints): the humans' weight of a lane so much dearer, times Roam's factors for a mate drawn on it lately and for a mate killed by
/// its waypoints.
fn weight(cx: &Ctx, side: i32, route: usize, way: &[Vec3], ratio: f32) -> f32 {
    let num = |number| cx.num(number);
    let fresh_ms = (num(roam::n::FRESH_S) * 1000.0) as u32;
    let mates = cx
        .team
        .route_claims_of_others(cx.me.place, side, route, cx.now, fresh_ms)
        .filter(|claim| cx.view.mates_of(cx.me.scope()).any(|mate| mate.place == claim.who))
        .count();
    let on = num(roam::n::ON_ROUTE_M);
    let deaths = cx
        .team
        .danger_within(cx.now, DEATHS_MS)
        .filter(|death| way.iter().any(|&p| roam::on_same_floor(p, death.at, on)))
        .count();
    human_weight(ratio) * num(roam::n::FRIEND_FACTOR).powi(mates as i32) * num(roam::n::DEATH_FACTOR).powi(deaths as i32)
}

#[cfg(test)]
pub(super) mod tests;
