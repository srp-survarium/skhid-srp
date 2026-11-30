//! Play 17, every bot's default: go forward toward the enemy base (where
//! humans fight best, `player_bots_behaviour.md` §3 play 15).
//!
//! **By the routes humans took** (`routes.rs`, `SRP_BOT_ROUTES`), when the
//! map has them: each route out of the bot's base is weighed by what a
//! human life on it gave for the bot's task (shrunk toward the side's mean
//! when few lives went that way), and one is drawn by weight, not always
//! the best, so the bots stay hard to read (research B2 "dual utility").
//! The task ([`Task`]): a route's fights (kills and assists a life) always
//! count; its batteries (found and put in a life) count by the share of
//! the mode's batteries still out (neither home nor carried by the team),
//! less for a bot that likes a fight (push at least `fighter_push`). So a
//! bot takes battery routes while there are batteries to find, and
//! fighting routes once they are in, in Team Deathmatch, and when it hunts
//! kills. What the bot knows shifts the weights:
//! - a known enemy on a route (any sense, a callout, the radar): less, or
//!   more for a bot that likes a fight (push at least `fighter_push`);
//! - a teammate killed on it in the last 20 s: less;
//! - teammates already out on it: less, so the team spreads;
//! - a sneaky bot (sneak at least `wide_sneak`) likes the wide ones.
//!
//! Points in the enemy's spawn area or a live hazard are left out. A known
//! battery, a thief or a carrier are other plays' business (collect,
//! intercept, escort win over a roam), so they do not weigh here. A route
//! that turns bad on the way (a teammate killed by its next point) ends
//! the run, and the commander picks again from where the bot stands. A
//! route already bad where a run would start on it is not drawn: drawn, it
//! ended at its first step, and the commander drew it again (Cologne
//! 0x60aeff4f: 218 such ends, a bot 57 times in 17 s in its spawn).
//!
//! **Without routes**, to the exits of the enemy base, by a way of its
//! own: a waypoint off the straight way, drawn per run. The team spreads
//! over the exits (`FriendsNearTarget` inverted).
//!
//! **A run joins a route ahead of the bot**, not behind it: it starts at the
//! first point from the nearest on that is not farther back than
//! `behind_tol` by the walk (`Tactics::progress_at`, 0 at the bot's home, 1 at
//! the enemy's), and a route whose start is far off is drawn less (`join_m`,
//! floored at `join_min`). Root cause (`push-record.md` R2): the start was the
//! point nearest the bot whatever its progress, so on a map whose routes
//! wind a bot could be sent back along a route toward its base (about 17 % of
//! Mamayev Kurgan's draws started 0.15 or more behind a bot at 30 % or more
//! of the way, PROVEN from the weights), and a route's far start counted
//! the same as a near one.
//!
//! The leader of a pair whose follower is left behind it (farther from the
//! route's end, [`BEHIND_M`]) eases to a walk for a few seconds on its way
//! instead of standing (play 25); a follower ahead of it is not waited for.
//!
//! It sprints only far from known danger ([`Ctx::pace_toward`]). At the
//! end it looks about a few seconds, then the commander picks again.
//!
//! **No headway:** on its way, a bot that has not got `headway_m` further
//! in `headway_s` ends the run and the commander picks again (another
//! detour, route or play). On level_06's Team Deathmatch whole teams stood
//! at one point by their base with a way open to the goal, unseen by the
//! stuck watch (it pushed nowhere); only the plays that failed at once
//! there (HoldExit and Crossfire with no spot) restarted them now and then.

use super::*;
use crate::v026g::bots::curve::{Consideration, Curve, Input};
use crate::v026g::bots::routes::RouteRole;

/// Maximum vertical gap (m) for a position to count as on the same floor as a
/// route waypoint (storeys on stacked maps are >= 3.0 m apart).
const FLOOR_BAND_M: f32 = 2.6;
/// Roles whose wide lateral starts and slight wrap-around bends should not be
/// heavily clipped by `join_ahead` / `behind_tol`.
const WIDE_ROLES: &[RouteRole] = &[RouteRole::Flank, RouteRole::Perimeter, RouteRole::Sneak];
const WIDE_BEHIND_TOL: f32 = 0.15;
const WIDE_JOIN_MIN: f32 = 0.65;
const HOLDER_HOLD_MIN: f32 = 1.3;

/// Whether `at` lies within `radius_m` horizontally of `point` and on the same
/// storey (vertical separation <= [`FLOOR_BAND_M`] when both heights are finite).
fn on_same_floor(point: Vec3, at: Vec3, radius_m: f32) -> bool {
    point.distance_xz(at) < radius_m
        && !(point.y.is_finite() && at.y.is_finite() && (at.y - point.y).abs() > FLOOR_BAND_M)
}

/// Role-aware personality multiplier for route selection (1.0 for untagged routes).
fn role_weight(
    route: &crate::v026g::bots::routes::HumanRoute,
    personality: &crate::v026g::bots::tuning::Personality,
    fighter: bool,
    sneaky: bool,
    claimed_or_standing: usize,
) -> f32 {
    if route.roles.is_empty() {
        return 1.0;
    }
    let mut mult = 1.0_f32;
    if sneaky && route.has_any_role(WIDE_ROLES) {
        mult *= 1.45;
    }
    if fighter && route.has_any_role(&[RouteRole::Attack, RouteRole::Flank]) {
        mult *= 1.35;
    }
    if personality.hold >= HOLDER_HOLD_MIN
        && route.has_any_role(&[RouteRole::Camp, RouteRole::High])
    {
        mult *= 1.45;
    }
    if route.has_role(RouteRole::High) && claimed_or_standing == 0 {
        mult *= 1.25;
    }
    mult
}

pub const NUMBERS: &[(&str, f32)] = &[
    ("detour_min_m", 10.0),
    ("detour_max_m", 30.0),
    ("look_min_s", 3.0),
    ("look_max_s", 8.0),
    ("give_up_s", 90.0),
    // Human routes: lives worth of the side's mean reward added to each
    // route's own (a group of few lives says little).
    ("prior_lives", 10.0),
    // Within this of a route's point, a thing is "on" it, metres.
    ("on_route_m", 20.0),
    // Weight factors per thing on a route.
    ("enemy_factor", 0.6),
    ("fighter_enemy_factor", 1.3),
    ("fighter_push", 1.3),
    ("death_factor", 0.4),
    ("friend_factor", 0.6),
    ("wide_sneak", 1.3),
    // A route's batteries count this much for a bot that likes a fight
    // (against 1 for the others), of the share still out. GUESS: half; a
    // fighter still goes for batteries when nothing else is on.
    ("fighter_battery", 0.5),
    // A route's point counts as reached within this, metres.
    ("reach_m", 5.0),
    // A run may start on a route's point this much behind the bot by the
    // walk's progress (0-1), no farther back (a route may wind a little).
    ("behind_tol", 0.05),
    // Switches (0 off, the old behaviour; 1 on, the default): a pair's leader walks on at a walk for
    // a follower behind it instead of standing (N2); a run joins its route ahead of the
    // bot by the walk's progress and a far start is drawn less (R2).
    ("leader_eases", 1.0),
    ("join_ahead", 1.0),
    // A route whose start is `join_m` metres off counts `join_min` of one
    // starting at the bot, between them in proportion.
    ("join_m", 150.0),
    ("join_min", 0.3),
    // Switch (0 off, the old behaviour; 1 on, the default): a teammate's run drawn on a route not more
    // than `fresh_s` seconds ago counts as one standing on it (`friend_factor`) in the draw,
    // though it is still on its way there, so bots that leave the spawn together do not all
    // draw the same route (A111).
    ("fresh_claims", 1.0),
    ("fresh_s", 15.0),
    // On its way, not this much further in `headway_s`: the run ends,
    // metres and seconds. GUESS: past a pair's wait for its follower (6 s)
    // and a short fight, well short of the 90 s give-up; measured on the
    // real-map bench (level_06 Team Deathmatch, where teams stood).
    ("headway_m", 3.0),
    ("headway_s", 10.0),
];

pub fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Roam,
        considerations: vec![
            considerations::near(250.0),
            Consideration::new(Input::FriendsNearTarget, 0.0, 3.0, Curve::Linear).inverted(),
        ],
        numbers: super::named(PlayKind::Roam, &["leader_eases", "join_ahead", "fresh_claims"]),
    }
}

pub fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    // A pair's follower keeps with its leader instead (play 25).
    if super::buddy::leader(cx).is_some() {
        return;
    }
    // Human routes: one candidate; the route is drawn when it starts.
    if cx
        .bot
        .side
        .is_some_and(|side| cx.tactics.routes_of(side).next().is_some())
    {
        out.extend(cx.candidate(PlayKind::Roam, TargetRef::None, None));
        return;
    }
    let Some(enemy) = cx.bot.side.and_then(|side| cx.enemy_side(side)) else {
        // No side known yet: anywhere ahead will do.
        out.extend(cx.candidate(PlayKind::Roam, TargetRef::None, None));
        return;
    };
    let exits = cx.tactics.exits(enemy);
    for index in 0..exits.len() {
        out.extend(cx.candidate(PlayKind::Roam, TargetRef::Exit(index), None));
    }
    if exits.is_empty() {
        out.extend(cx.candidate(PlayKind::Roam, TargetRef::None, None));
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Along a human route's points; `next` is the one it heads for.
    Route {
        points: Vec<Vec3>,
        /// Which of the side's routes it is, and when it was drawn (the team's fresh claims).
        route: usize,
        drawn: u32,
        next: usize,
        /// Until when it waits for its pair's follower (0: not yet).
        wait_until: u32,
        headway: Headway,
    },
    /// To the waypoint off the straight way, then to the goal.
    Via {
        via: Vec3,
        goal: Vec3,
        headway: Headway,
    },
    Going {
        goal: Vec3,
        headway: Headway,
    },
    Looking {
        until: u32,
    },
}

/// Where the bot last got `headway_m` further on its way, and when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Headway {
    at: Vec3,
    time: u32,
}

impl Headway {
    fn new(cx: &Ctx) -> Self {
        Self {
            at: cx.me.feet,
            time: cx.now,
        }
    }

    /// Whether the bot has got nowhere for `headway_s` (it stood or went
    /// round within `headway_m`).
    fn none(&mut self, cx: &Ctx) -> bool {
        let num = |name| cx.num(PlayKind::Roam, name);
        if cx.me.feet.distance_xz(self.at) > num("headway_m") {
            *self = Self::new(cx);
            return false;
        }
        cx.now > self.time + (num("headway_s") * 1000.0) as u32
    }
}

impl Ctx<'_> {
    /// Run (sprint where the way allows) unless a known danger is within
    /// 30 m of the bot or of `at`; walk then (play 17's sprint rule). With
    /// `pace.calm_sprint` the play only says that it may run: `Cruise`, and the
    /// bot's gate looks at the path (`bots/pace.rs`).
    pub fn pace_toward(&self, at: Vec3) -> Pace {
        if self.gated() {
            return if self.tuning.pace.goal_clause { Pace::Arrive } else { Pace::Cruise };
        }
        self.old_pace(at)
    }

    /// The same for a waypoint on the way, not the destination (a route's next point): `Cruise` with the calm sprint, whatever the goal clause says.
    pub fn pace_en_route(&self, at: Vec3) -> Pace {
        if self.gated() { Pace::Cruise } else { self.old_pace(at) }
    }

    /// Whether the bot's gate decides the pace of the play it runs (`pace.calm_sprint`, the play not among `pace.old_rule_plays`).
    fn gated(&self) -> bool {
        let kind = self.bot.current.map(|(kind, ..)| kind);
        self.tuning.pace.calm_sprint && !kind.is_some_and(|kind| self.tuning.pace.old_rule_plays.contains(&kind))
    }

    /// The plays' own rule.
    fn old_pace(&self, at: Vec3) -> Pace {
        let near = |p: Vec3| {
            self.memory
                .tracks()
                .iter()
                .any(|t| t.at.distance_xz(p) < 30.0)
                || self
                    .team
                    .danger_within(self.now, 20_000)
                    .any(|d| d.at.distance_xz(p) < 30.0)
        };
        if near(self.me.feet) || near(at) {
            Pace::Walk
        } else {
            Pace::Run
        }
    }

    /// Where roaming heads for `target`: the exit, else a floor ahead
    /// toward the other side's spawns.
    fn roam_goal(&self, target: TargetRef) -> Option<Vec3> {
        self.point_of(target).or_else(|| {
            let enemy = self.bot.side.and_then(|side| self.enemy_side(side))?;
            let spawns: Vec<Vec3> = self
                .tactics
                .world
                .map
                .spawns
                .iter()
                .filter(|s| s.team == enemy)
                .map(|s| s.position)
                .collect();
            let first = *spawns.first()?;
            // Halfway there: never into their spawn area.
            Some(self.me.feet + (first - self.me.feet) * 0.5)
        })
    }
}

/// What a human route is worth to a bot now: its fights, and its
/// batteries by how many are still to be had (the module's doc).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Task {
    pub fight: f32,
    pub battery: f32,
}

impl Task {
    /// The bot's task now.
    pub fn of(cx: &Ctx) -> Self {
        use crate::v026g::bots::view::BatteryState;
        let batteries = &cx.view.batteries;
        if !cx.view.objective().has_homes() || batteries.is_empty() {
            return Self {
                fight: 1.0,
                battery: 0.0,
            };
        }
        // Out: neither in a container nor carried by a teammate.
        let out = batteries
            .iter()
            .filter(|state| match state {
                BatteryState::Home(_) => false,
                BatteryState::Carried(Some(carrier)) => {
                    cx.view.place(*carrier).is_none_or(|p| p.team != cx.me.team)
                }
                _ => true,
            })
            .count();
        let fighter = cx.bot.personality.push >= cx.num(PlayKind::Roam, "fighter_push");
        let like = if fighter {
            cx.num(PlayKind::Roam, "fighter_battery")
        } else {
            1.0
        };
        Self {
            fight: 1.0,
            battery: like * out as f32 / batteries.len() as f32,
        }
    }

    /// A route's worth for this task: as its reward (fights + 2 ×
    /// batteries) with every battery still out.
    pub fn value(&self, route: &crate::v026g::bots::routes::HumanRoute) -> f32 {
        (self.fight * route.fight + self.battery * 2.0 * route.battery).max(0.0)
    }
}

/// How much farther from the route's end than the leader the follower must
/// be to count as behind it, metres.
///
/// Root cause (`push-record.md` N2): the wait stood a leader still for 6 s
/// for any follower 25-90 m off, whichever side of it it was on (in the
/// owner's matches 0.9 % of alive time, the most visible unreasonable stand
/// of a bot), and a bot that stands is a bot that is easy to hit and to
/// read. A follower farther from the end than the leader is the one left
/// behind; one nearer it has gone ahead. Walking on at a walk lets the
/// follower close up without the leader stopping.
const BEHIND_M: f32 = 5.0;

/// Whether `follower` is behind the bot on `points`: farther from the
/// route's end by more than [`BEHIND_M`].
fn follower_behind(cx: &Ctx, follower: &PlaceView, points: &[Vec3]) -> bool {
    points.last().is_some_and(|&end| {
        follower.feet.distance_xz(end) > cx.me.feet.distance_xz(end) + BEHIND_M
    })
}

/// A human route of the bot's side, drawn by weight (the module's doc);
/// its points from the first one ahead of the bot.
fn draw_route(cx: &Ctx, rng: &mut Rng) -> Option<(Vec<Vec3>, usize)> {
    let side = cx.bot.side?;
    let num = |name| cx.num(PlayKind::Roam, name);
    // The first point of a run is not back along the route by more than this (infinite: the switch `join_ahead` is off).
    let tol = if num("join_ahead") > 0.5 { num("behind_tol") } else { f32::INFINITY };
    let all: Vec<_> = cx.tactics.routes_of(side).collect();
    let lives: f32 = all.iter().map(|r| r.lives as f32).sum();
    if lives <= 0.0 {
        return None;
    }
    let task = Task::of(cx);
    let mean = all
        .iter()
        .map(|r| task.value(r) * r.lives as f32)
        .sum::<f32>()
        / lives;
    let routes: Vec<Vec<Vec3>> = all
        .iter()
        .map(|route| {
            route
                .points
                .iter()
                .copied()
                .filter(|&p| cx.tactics.fine_goal(p, cx.now, Some(side)))
                .collect()
        })
        .collect();
    // How wide a route swings off the straight line from its first point
    // to its last (for the sneaky).
    let width = |points: &[Vec3]| -> f32 {
        let (Some(&a), Some(&b)) = (points.first(), points.last()) else {
            return 0.0;
        };
        let (dx, dz) = (b.x - a.x, b.z - a.z);
        let length = dx.hypot(dz).max(1.0);
        points
            .iter()
            .map(|p| ((p.x - a.x) * dz - (p.z - a.z) * dx).abs() / length)
            .fold(0.0, f32::max)
    };
    let widest = routes.iter().map(|p| width(p)).fold(1.0, f32::max);
    let on = num("on_route_m");
    let fighter = cx.bot.personality.push >= num("fighter_push");
    let sneaky = cx.bot.personality.sneak >= num("wide_sneak");
    let mine = cx.me.feet;
    let fresh_on = num("fresh_claims") > 0.5;
    let fresh_ms = (num("fresh_s") * 1000.0) as u32;
    // [threat.concede.refuse_fights.roam_avoid, A256 P2] While the team refuses fights into its tried areas, no route by a
    // mate's death of the window (the step's turned-bad reach): the bot it refused goes another way.
    let avoid_ms = cx.tuning.threat.concede.and_then(|c| c.refuse_fights).and_then(|r| r.roam_avoid).map(|a| a.window_ms());
    let by_death = |points: &[Vec3], ms: u32| {
        let bad = on * 0.75;
        cx.team
            .danger_within(cx.now, ms)
            .any(|d| points.iter().any(|&p| on_same_floor(p, d.at, bad)))
    };
    // Test only: each route's weight without the fresh claims, and the claims it counted.
    #[cfg(test)]
    let mut plain: Vec<(f32, usize)> = Vec::new();
    let weights: Vec<f32> = all
        .iter()
        .zip(&routes)
        .enumerate()
        .map(|(number, (route, points))| {
            let wide_role = route.has_any_role(WIDE_ROLES);
            let route_tol = if tol.is_finite() && wide_role {
                tol.max(WIDE_BEHIND_TOL)
            } else {
                tol
            };
            let Some(first) = start_index(cx, points, side, num("reach_m"), route_tol) else {
                #[cfg(test)]
                plain.push((0.0, 0));
                return 0.0;
            };
            if turned_bad(cx, points[first]) {
                #[cfg(test)]
                plain.push((0.0, 0));
                return 0.0;
            }
            if avoid_ms.is_some_and(|ms| by_death(&points[first..], ms)) {
                crate::v026g::bots::concede::tally(cx.me.team, crate::v026g::bots::concede::Tally::RoamRouteAvoided);
                #[cfg(test)]
                plain.push((0.0, 0));
                return 0.0;
            }
            let near = |at: Vec3| points.iter().any(|&p| on_same_floor(p, at, on));
            let prior = num("prior_lives");
            let mut w = (task.value(route) * route.lives as f32 + mean * prior)
                / (route.lives as f32 + prior);
            let enemies = cx.memory.tracks().iter().filter(|t| near(t.at)).count();
            let factor = if fighter {
                num("fighter_enemy_factor")
            } else {
                num("enemy_factor")
            };
            w *= factor.powi(enemies as i32);
            let deaths = cx
                .team
                .danger_within(cx.now, 20_000)
                .filter(|d| near(d.at))
                .count();
            w *= num("death_factor").powi(deaths as i32);
            // Teammates out on it (not those still about the bot).
            let standing: Vec<_> = cx
                .view
                .team(cx.me.team)
                .filter(|p| {
                    p.place != cx.me.place
                        && Some(p.place) != cx.bot.partner
                        && p.feet.distance_xz(mine) > on
                        && near(p.feet)
                })
                .map(|p| p.place)
                .collect();
            // A teammate alive and drawn on it lately, not yet there to be counted as standing.
            let fresh = if fresh_on {
                cx.team
                    .route_claims_of_others(cx.me.place, side, number, cx.now, fresh_ms)
                    .filter(|c| {
                        Some(c.who) != cx.bot.partner
                            && !standing.contains(&c.who)
                            && cx.view.team(cx.me.team).any(|p| p.place == c.who)
                    })
                    .count()
            } else {
                0
            };
            let claimed = num("friend_factor").powi(fresh as i32);
            w *= num("friend_factor").powi(standing.len() as i32) * claimed;
            if num("join_ahead") > 0.5 {
                let off = points[first].distance_xz(mine);
                let floor = if wide_role {
                    num("join_min").max(WIDE_JOIN_MIN)
                } else {
                    num("join_min")
                };
                w *= (1.0 - off / num("join_m")).max(floor);
            }
            if sneaky {
                w *= 1.0 + 0.5 * width(points) / widest;
            }
            w *= role_weight(
                route,
                cx.bot.personality,
                fighter,
                sneaky,
                standing.len() + fresh,
            );
            #[cfg(test)]
            plain.push((w / claimed, fresh));
            w.max(0.0)
        })
        .collect();
    let total: f32 = weights.iter().sum();
    if total <= 0.0 {
        if avoid_ms.is_some() {
            crate::v026g::bots::concede::tally(cx.me.team, crate::v026g::bots::concede::Tally::RoamNoRouteLeft);
        }
        return None;
    }
    let mut pick = rng.unit() * total;
    let index = weights
        .iter()
        .position(|&w| {
            pick -= w;
            w > 0.0 && pick < 0.0
        })
        .or_else(|| weights.iter().rposition(|&w| w > 0.0))?;
    let points = &routes[index];
    let chosen_tol = if tol.is_finite() && all[index].has_any_role(WIDE_ROLES) {
        tol.max(WIDE_BEHIND_TOL)
    } else {
        tol
    };
    let first = start_index(cx, points, side, num("reach_m"), chosen_tol)?;
    if !all[index].roles.is_empty() {
        log::debug!(
            "roam: bot {} drew route {} ({:?}, roles {:?}, weight {:.2}/{:.2}, start {}/{}) at {} ms",
            cx.me.place,
            index,
            all[index].name.as_deref().unwrap_or(""),
            all[index].roles,
            weights[index],
            total,
            first,
            points.len(),
            cx.now
        );
    }
    #[cfg(test)]
    {
        let best = plain
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.0.total_cmp(&b.1.0))
            .map(|(i, _)| i);
        super::super::route_twins::claims(plain[index].1, best.is_some_and(|b| b != index && plain[b].1 > 0));
    }
    #[cfg(test)]
    super::super::route_twins::drawn(cx.me.place, i32::from(cx.me.team), cx.bot.partner, side, index, cx.now);
    #[cfg(test)]
    if tol.is_finite() && start_index(cx, points, side, num("reach_m"), f32::INFINITY) != Some(first) {
        super::super::pair_counts::joined_elsewhere();
    }
    Some((points[first..].to_vec(), index))
}

/// Where a run on a route's `points` starts: the point nearest the bot, or
/// the next one if it is there already. None when that is past the end.
fn start_index(
    cx: &Ctx,
    points: &[Vec3],
    side: i32,
    reach: f32,
    behind_tol: f32,
) -> Option<usize> {
    let mine = cx.me.feet;
    let nearest = (0..points.len())
        .min_by(|&a, &b| points[a].distance_xz(mine).total_cmp(&points[b].distance_xz(mine)))?;
    // Not back along the route: the first point from the nearest on that
    // is not farther back than the bot, by the walk.
    // (`behind_tol` infinite: the switch `join_ahead` is off, the nearest point.)
    let start = if behind_tol.is_finite() {
        let floor = cx.tactics.progress_at(mine, side) - behind_tol;
        (nearest..points.len()).find(|&i| cx.tactics.progress_at(points[i], side) >= floor)?
    } else {
        nearest
    };
    let first = if points[start].distance_xz(mine) < reach * 3.0 {
        start + 1
    } else {
        start
    };
    (first < points.len()).then_some(first)
}

/// A teammate killed by `at` in the last 10 s: a route whose next point
/// this is has turned bad. The step asks it of the next point, the draw of
/// the first, so a route is never drawn to end at its first step.
fn turned_bad(cx: &Ctx, at: Vec3) -> bool {
    let on = cx.num(PlayKind::Roam, "on_route_m") * 0.75;
    cx.team
        .danger_within(cx.now, 10_000)
        .any(|d| on_same_floor(at, d.at, on))
}

pub fn start(target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    if target == TargetRef::None
        && let Some((points, route)) = draw_route(cx, rng)
    {
        return State::Route {
            points,
            route,
            drawn: cx.now,
            next: 0,
            wait_until: 0,
            headway: Headway::new(cx),
        };
    }
    // The exit or the way ahead; with no side known, a floor 20-60 m off.
    let goal = cx.roam_goal(target).or_else(|| {
        let grid = &cx.tactics.world.grid;
        (0..32).find_map(|_| {
            let point = grid.position(rng.below(grid.len()) as mapdata::NodeId);
            ((20.0..=60.0).contains(&point.distance_xz(cx.me.feet))
                && cx.tactics.fine_goal(point, cx.now, cx.bot.side))
            .then_some(point)
        })
    });
    let Some(goal) = goal else {
        return State::Looking {
            until: cx.now + 2_000,
        };
    };
    let me = cx.me.feet;
    let (dx, dz) = (goal.x - me.x, goal.z - me.z);
    let length = dx.hypot(dz);
    let headway = Headway::new(cx);
    if length < 30.0 {
        return State::Going { goal, headway };
    }
    for _ in 0..6 {
        let offset = rng.range(
            cx.num(PlayKind::Roam, "detour_min_m"),
            cx.num(PlayKind::Roam, "detour_max_m"),
        ) * if rng.unit() < 0.5 { -1.0 } else { 1.0 };
        let t = rng.range(0.35, 0.65);
        let via = Vec3::new(
            me.x + dx * t - dz / length * offset,
            me.y,
            me.z + dz * t + dx / length * offset,
        );
        if cx.tactics.fine_goal(via, cx.now, cx.bot.side) {
            return State::Via { via, goal, headway };
        }
    }
    State::Going { goal, headway }
}

pub fn step(state: &mut State, _target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    if let Some((_, _, started)) = cx.bot.current
        && cx.now > started + (cx.num(PlayKind::Roam, "give_up_s") * 1000.0) as u32
    {
        return Step::Done("roamed long enough");
    }
    match state {
        State::Route {
            points,
            next,
            wait_until,
            headway,
            ..
        } => {
            let reach = cx.num(PlayKind::Roam, "reach_m");
            while *next < points.len() {
                let p = points[*next];
                if cx.me.feet.distance_xz(p) < reach {
                    *next += 1;
                } else if !cx.tactics.fine_goal(p, cx.now, cx.bot.side) {
                    log::debug!(
                        "roam: bot {} skipping unsafe waypoint {}/{} ({:.1}, {:.1}, {:.1}) at {} ms",
                        cx.me.place,
                        *next,
                        points.len(),
                        p.x,
                        p.y,
                        p.z,
                        cx.now
                    );
                    *next += 1;
                } else {
                    break;
                }
            }
            let Some(&at) = points.get(*next) else {
                let look = rng.range(
                    cx.num(PlayKind::Roam, "look_min_s"),
                    cx.num(PlayKind::Roam, "look_max_s"),
                );
                *state = State::Looking {
                    until: cx.now + (look * 1000.0) as u32,
                };
                return Step::Continue(Intent::stay());
            };
            // A teammate killed by the next point lately: the route has
            // turned bad; the commander picks again from here.
            if turned_bad(cx, at) {
                return Step::Done("the route turned bad");
            }
            // The pair's follower left behind, behind it on the way to the
            // route's end: the leader eases to a walk a little, once a run
            // (play 25), instead of standing in the open. A follower nearer
            // the end than the leader is not waited for.
            let eases = cx.num(PlayKind::Roam, "leader_eases") > 0.5;
            if let Some(follower) = super::buddy::lagging(cx)
                && (!eases || follower_behind(cx, follower, points))
            {
                if *wait_until == 0 {
                    *wait_until = cx.now + (cx.num(PlayKind::Buddy, "wait_s") * 1000.0) as u32;
                }
                if cx.now < *wait_until {
                    if eases {
                        #[cfg(test)]
                        super::super::pair_counts::eased();
                        return Step::Continue(Intent::to(at, Pace::Walk).within(reach * 0.6));
                    }
                    *headway = Headway::new(cx);
                    return Step::Continue(Intent::stay().looking(Look::Path));
                }
            }
            if headway.none(cx) {
                return Step::Done("made no headway");
            }
            Step::Continue(Intent::to(at, cx.pace_en_route(at)).within(reach * 0.6))
        }
        State::Via { via, goal, headway } => {
            let (via, goal) = (*via, *goal);
            if headway.none(cx) {
                return Step::Done("made no headway");
            }
            if cx.me.feet.distance_xz(via) < 4.0 {
                *state = State::Going {
                    goal,
                    headway: *headway,
                };
            }
            Step::Continue(Intent::to(via, cx.pace_en_route(via)).within(3.0))
        }
        State::Going { goal, headway } => {
            let goal = *goal;
            if cx.me.feet.distance_xz(goal) < 3.0 {
                let look = rng.range(
                    cx.num(PlayKind::Roam, "look_min_s"),
                    cx.num(PlayKind::Roam, "look_max_s"),
                );
                *state = State::Looking {
                    until: cx.now + (look * 1000.0) as u32,
                };
                return Step::Continue(Intent::stay());
            }
            if headway.none(cx) {
                return Step::Done("made no headway");
            }
            Step::Continue(Intent::to(goal, cx.pace_toward(goal)).within(2.0))
        }
        State::Looking { until } => {
            if cx.now >= *until {
                return Step::Done("looked about at its goal");
            }
            Step::Continue(Intent::stay().crouched())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::know::DangerSpot;
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::routes::HumanRoute;
    use crate::v026g::bots::view::Mode;

    /// Side 0's two human routes on the field: north past the wall's end
    /// (reward 3), south (reward 1), 20 lives each.
    fn with_routes(s: &mut Scenario) {
        let route = |reward: f32, points: &[(f32, f32)]| HumanRoute {
            team: 0,
            lives: 20,
            reward,
            fight: reward,
            points: points.iter().map(|&(x, z)| Vec3::new(x, 0.0, z)).collect(),
            ..Default::default()
        };
        s.tactics.set_routes(vec![
            route(3.0, &[(20.0, 30.0), (35.0, 33.0), (50.0, 33.0)]),
            route(1.0, &[(20.0, 8.0), (30.0, 5.0), (52.0, 5.0)]),
        ]);
    }

    /// How often each route is drawn in `n` starts (by its last point's z).
    fn draws(s: &Scenario, n: u64) -> (usize, usize) {
        let (mut north, mut south) = (0, 0);
        for seed in 0..n {
            let mut rng = Rng::new(seed);
            match start(TargetRef::None, &s.cx(0), &mut rng) {
                State::Route { points, .. } if points.last().unwrap().z > 20.0 => north += 1,
                State::Route { .. } => south += 1,
                other => panic!("{other:?}"),
            }
        }
        (north, south)
    }

    #[test]
    fn human_routes_are_drawn_by_their_reward_not_always_the_best() {
        let mut s = Scenario::field(Mode::Batteries);
        with_routes(&mut s);
        s.bot(0, 0, Vec3::new(5.0, 0.0, 15.0));
        // One roam candidate, the route drawn at its start.
        let roams: Vec<_> = s
            .candidates(0)
            .into_iter()
            .filter(|c| c.kind == PlayKind::Roam)
            .collect();
        assert_eq!(roams.len(), 1, "{roams:#?}");
        assert_eq!(roams[0].target, TargetRef::None);
        // Weights 2.67 : 1.33 (shrunk toward the mean of 2).
        let (north, south) = draws(&s, 400);
        assert!((220..=310).contains(&north), "{north} {south}");
        assert!(south >= 90, "{north} {south}");
    }

    /// A battery route is drawn while the batteries are out, a fighting
    /// route once they are all home (and always in Team Deathmatch).
    #[test]
    fn battery_routes_while_batteries_are_out_fighting_routes_once_they_are_in() {
        use crate::v026g::bots::view::BatteryState;
        let routes = |s: &mut Scenario| {
            let route = |fight: f32, battery: f32, points: &[(f32, f32)]| HumanRoute {
                team: 0,
                lives: 100,
                reward: fight + 2.0 * battery,
                fight,
                battery,
                points: points.iter().map(|&(x, z)| Vec3::new(x, 0.0, z)).collect(),
                ..Default::default()
            };
            s.tactics.set_routes(vec![
                // North: where humans found batteries; south: where they fought.
                route(0.2, 3.0, &[(20.0, 30.0), (35.0, 33.0), (50.0, 33.0)]),
                route(1.5, 0.0, &[(20.0, 8.0), (30.0, 5.0), (52.0, 5.0)]),
            ]);
            s.bot(0, 0, Vec3::new(5.0, 0.0, 15.0));
        };
        let mut out = Scenario::field(Mode::Batteries);
        routes(&mut out);
        for _ in 0..10 {
            out.battery(BatteryState::Free(Vec3::new(40.0, 0.0, 30.0)));
        }
        let (north, south) = draws(&out, 400);
        assert!(north > 220, "batteries out: {north} {south}");
        let mut home = Scenario::field(Mode::Batteries);
        routes(&mut home);
        for _ in 0..10 {
            home.battery(BatteryState::Home(0));
        }
        let (north, south) = draws(&home, 400);
        assert!(north < 120, "batteries home: {north} {south}");
        let mut tdm = Scenario::field(Mode::TeamDeathmatch);
        routes(&mut tdm);
        let (north, south) = draws(&tdm, 400);
        assert!(north < 120, "Team Deathmatch: {north} {south}");
    }

    /// A run starts ahead of the bot along the route, not on the point
    /// nearest it when that lies back toward the bot's home.
    #[test]
    fn a_run_does_not_start_on_a_route_point_behind_the_bot() {
        let mut s = Scenario::field(Mode::Batteries);
        s.bot(0, 0, Vec3::new(50.0, 0.0, 33.0));
        let cx = s.cx(0);
        let points: Vec<Vec3> = [(40.0, 33.0), (30.0, 32.0), (62.0, 33.0), (70.0, 30.0)]
            .iter()
            .map(|&(x, z)| Vec3::new(x, 0.0, z))
            .collect();
        // The nearest point is 10 m back (the walk's progress says so):
        // the run starts at the first one ahead, and then the next one
        // when that is within reach of 3 steps (15 m).
        assert!(cx.tactics.progress_at(points[0], 0) < cx.tactics.progress_at(cx.me.feet, 0) - 0.05);
        assert_eq!(start_index(&cx, &points, 0, 5.0, 0.05), Some(3));
        // With no tolerance for the walk's progress it would go back.
        assert_eq!(start_index(&cx, &points, 0, 5.0, 1.0), Some(1));
    }

    #[test]
    fn a_route_starting_far_off_is_drawn_less_than_one_starting_near() {
        let mut s = Scenario::field(Mode::Batteries);
        s.number(PlayKind::Roam, "join_ahead", 1.0);
        let route = |points: &[(f32, f32)]| HumanRoute {
            team: 0,
            lives: 20,
            reward: 1.0,
            fight: 1.0,
            points: points.iter().map(|&(x, z)| Vec3::new(x, 0.0, z)).collect(),
            ..Default::default()
        };
        s.tactics.set_routes(vec![
            // North: starts 47 m from the bot; south: 17 m.
            route(&[(50.0, 30.0), (52.0, 33.0), (54.0, 33.0)]),
            route(&[(20.0, 8.0), (30.0, 5.0), (52.0, 5.0)]),
        ]);
        s.bot(0, 0, Vec3::new(5.0, 0.0, 15.0));
        let (north, south) = draws(&s, 600);
        // About 0.89 against 0.69 of a weight: 56 % south.
        assert!(south > north + 30, "{north} {south}");
        assert!(north > 100, "still drawn: {north} {south}");
        // Switched off, the start's distance weighs nothing: the south route is drawn less.
        s.number(PlayKind::Roam, "join_ahead", 0.0);
        let (_, south_off) = draws(&s, 600);
        assert!(south_off + 20 < south, "{south_off} {south}");
    }

    #[test]
    fn a_teammate_killed_on_a_route_turns_bots_to_the_other() {
        let mut s = Scenario::field(Mode::Batteries);
        with_routes(&mut s);
        s.bot(0, 0, Vec3::new(5.0, 0.0, 15.0));
        let now = s.view.clock;
        s.team.danger.push(DangerSpot {
            at: Vec3::new(36.0, 0.0, 33.0),
            time: now - 5_000,
            victim: 3,
        });
        let (north, south) = draws(&s, 400);
        assert!(south > north, "{north} {south}");
    }

    /// `roam.fresh_claims`: a teammate's run drawn lately on the north route, still near the spawn, counts as one on it
    /// (`friend_factor`); off, or an old claim, or the partner's, does not.
    #[test]
    fn a_teammates_fresh_draw_counts_as_one_on_the_route_when_the_switch_is_on() {
        let north_of = |on: f32, drawn_ago: u32, partner: bool| {
            let mut s = Scenario::field(Mode::Batteries);
            with_routes(&mut s);
            s.number(PlayKind::Roam, "fresh_claims", on);
            s.bot(0, 0, Vec3::new(5.0, 0.0, 15.0));
            s.bot(4, 0, Vec3::new(4.0, 0.0, 14.0));
            if partner {
                s.partner = Some(4);
            }
            let now = s.view.clock;
            s.team.claim_route(4, 0, 0, now - drawn_ago, now);
            draws(&s, 600).0
        };
        let off = north_of(0.0, 2_000, false);
        let fresh = north_of(1.0, 2_000, false);
        assert!(fresh + 40 < off, "off {off} fresh {fresh}");
        assert_eq!(north_of(1.0, 40_000, false), off, "an old claim counts for nothing");
        assert_eq!(north_of(1.0, 2_000, true), off, "the partner's claim counts for nothing");
    }

    /// Only the roam draw reads the claims: every other play's candidates are the same with the switch on and off, a claimant that
    /// is gone from the view counts for nothing, and a released claim is gone.
    #[test]
    fn fresh_claims_change_only_the_roam_draw_and_end_with_the_run() {
        let world = |on: f32| {
            let mut s = Scenario::field(Mode::TeamDeathmatch);
            with_routes(&mut s);
            s.number(PlayKind::Roam, "fresh_claims", on);
            s.bot(0, 0, Vec3::new(5.0, 0.0, 15.0));
            s.bot(4, 0, Vec3::new(4.0, 0.0, 14.0));
            let now = s.view.clock;
            s.team.claim_route(4, 0, 0, now - 1_000, now);
            s
        };
        let others = |s: &Scenario| -> Vec<String> {
            s.candidates(0)
                .into_iter()
                .filter(|c| c.kind != PlayKind::Roam)
                .map(|c| format!("{c:?}"))
                .collect()
        };
        assert_eq!(others(&world(0.0)), others(&world(1.0)));
        // Released (the run ended): counts as if never made.
        let mut s = world(1.0);
        let with = draws(&s, 600).0;
        s.team.release_route(4);
        let released = draws(&s, 600).0;
        assert!(with + 40 < released, "{with} {released}");
        // Gone from the view (dead): counts for nothing.
        let mut s = world(1.0);
        s.view.places.retain(|p| p.place != 4);
        assert_eq!(draws(&s, 600).0, released);
    }

    /// A route already bad where the run would start is not drawn: drawn,
    /// it ended at its first step and was drawn again (Cologne's loops).
    #[test]
    fn a_route_bad_where_it_starts_is_not_drawn() {
        let mut s = Scenario::field(Mode::Batteries);
        with_routes(&mut s);
        s.bot(0, 0, Vec3::new(5.0, 0.0, 15.0));
        let now = s.view.clock;
        // A teammate killed 3 s ago by the north route's first point.
        s.team.danger.push(DangerSpot {
            at: Vec3::new(22.0, 0.0, 30.0),
            time: now - 3_000,
            victim: 3,
        });
        let (north, south) = draws(&s, 200);
        assert_eq!((north, south), (0, 200));
        let mut rng = Rng::new(1);
        let mut state = start(TargetRef::None, &s.cx(0), &mut rng);
        let first = step(&mut state, TargetRef::None, &s.cx(0), &mut rng);
        assert!(!matches!(first, Step::Done(_)), "{first:?}");
        // Both routes bad there: no route, the way ahead instead.
        s.team.danger.push(DangerSpot {
            at: Vec3::new(20.0, 0.0, 9.0),
            time: now - 3_000,
            victim: 5,
        });
        let state = start(TargetRef::None, &s.cx(0), &mut Rng::new(1));
        assert!(!matches!(state, State::Route { .. }), "{state:?}");
    }

    /// [A256 P2, `threat.concede.refuse_fights.roam_avoid`] A mate's death 25 s ago by the north route's last point: past the
    /// step's 10 s and the draw's 20 s it weighs nothing, so the north route is drawn by its reward; while the team refuses
    /// fights with the roam avoid on, the route is not drawn; the death past the window, it is again.
    #[test]
    fn while_fights_are_refused_a_roam_skips_a_route_by_a_recent_death() {
        use crate::v026g::bots::tuning::{Concede, RefuseFights, RoamAvoid};
        let mut s = Scenario::field(Mode::Batteries);
        with_routes(&mut s);
        s.bot(0, 0, Vec3::new(5.0, 0.0, 15.0));
        let now = s.view.clock.max(60_000);
        s.view.clock = now;
        s.team.danger.push(DangerSpot { at: Vec3::new(49.0, 0.0, 33.0), time: now - 25_000, victim: 3 });
        let (north, _) = draws(&s, 200);
        assert!(north > 100, "{north}");
        let avoid = |window_s| Some(Concede { refuse_fights: Some(RefuseFights { roam_avoid: Some(RoamAvoid { window_s }) }), ..Concede::default() });
        s.tuning.threat.concede = avoid(30.0);
        assert_eq!(draws(&s, 200), (0, 200));
        s.tuning.threat.concede = avoid(20.0);
        let (north, _) = draws(&s, 200);
        assert!(north > 100, "past the window: {north}");
        // The fight side off: nothing avoided.
        s.tuning.threat.concede = Some(Concede { refuse_fights: None, ..Concede::default() });
        let (north, _) = draws(&s, 200);
        assert!(north > 100, "{north}");
    }

    /// A bot that gets nowhere on its way for `headway_s` ends the run, so
    /// the commander picks again; one that walks on does not.
    #[test]
    fn a_bot_that_gets_nowhere_on_its_way_ends_the_run() {
        let mut s = Scenario::field(Mode::TeamDeathmatch);
        s.bot(0, 0, Vec3::new(5.0, 0.0, 15.0));
        let mut rng = Rng::new(1);
        let goal = Vec3::new(50.0, 0.0, 15.0);
        let mut state = State::Going {
            goal,
            headway: Headway::new(&s.cx(0)),
        };
        // Standing (or going round within 3 m): done after 10 s.
        let mut steps = Vec::new();
        for second in 1..=12 {
            s.view.clock += 1_000;
            s.view.places[0].feet.x = 5.0 + (second % 2) as f32;
            steps.push(step(&mut state, TargetRef::Exit(0), &s.cx(0), &mut rng));
        }
        assert!(
            steps[..9].iter().all(|st| matches!(st, Step::Continue(_))),
            "{steps:?}"
        );
        assert_eq!(steps.last(), Some(&Step::Done("made no headway")));
        // Walking 1.5 m a second: it goes on.
        s.view.places[0].feet.x = 5.0;
        let mut state = State::Going {
            goal,
            headway: Headway::new(&s.cx(0)),
        };
        for _ in 0..20 {
            s.view.clock += 1_000;
            s.view.places[0].feet.x += 1.5;
            let st = step(&mut state, TargetRef::Exit(0), &s.cx(0), &mut rng);
            assert!(matches!(st, Step::Continue(_)), "{st:?}");
        }
    }

    /// Bot 0 leads bot 2 (its partner) on the north route; `follower_x` is
    /// where bot 2 stands (z 30), the leader at (0, 30): the route's end is
    /// at (50, 33).
    fn leader_on_route(follower_x: f32) -> (Scenario, State) {
        let mut s = Scenario::field(Mode::TeamDeathmatch);
        s.number(PlayKind::Roam, "leader_eases", 1.0);
        s.bot(0, 0, Vec3::new(0.0, 0.0, 30.0));
        s.bot(2, 0, Vec3::new(follower_x, 0.0, 30.0));
        s.partner = Some(2);
        let state = State::Route {
            route: 0,
            drawn: 0,
            points: vec![
                Vec3::new(20.0, 0.0, 30.0),
                Vec3::new(35.0, 0.0, 33.0),
                Vec3::new(50.0, 0.0, 33.0),
            ],
            next: 0,
            wait_until: 0,
            headway: Headway::new(&s.cx(0)),
        };
        (s, state)
    }

    #[test]
    fn a_leader_walks_on_for_a_follower_left_behind_instead_of_standing() {
        // The follower 40 m behind (farther from the end): the leader still
        // goes to its next point, at a walk, for the wait.
        let (s, mut state) = leader_on_route(-40.0);
        let mut rng = Rng::new(3);
        let st = step(&mut state, TargetRef::None, &s.cx(0), &mut rng);
        let Step::Continue(Intent { go: Go::To { at, .. }, pace, .. }) = st else {
            panic!("{st:?}")
        };
        assert_eq!(pace, Pace::Walk, "{st:?}");
        assert!((at.x - 20.0).abs() < 0.1, "{at:?}");
        // Once the wait is over it goes on at the pace of the rest.
        let (mut s, mut state) = leader_on_route(-40.0);
        step(&mut state, TargetRef::None, &s.cx(0), &mut rng);
        s.view.clock += (s.cx(0).num(PlayKind::Buddy, "wait_s") * 1000.0) as u32 + 100;
        let st = step(&mut state, TargetRef::None, &s.cx(0), &mut rng);
        let Step::Continue(Intent { pace, .. }) = st else { panic!("{st:?}") };
        assert_eq!(pace, Pace::Run, "{st:?}");
    }

    /// With `pace.calm_sprint` the play only says it may run (`Cruise`) and the bot's gate looks at the path; with it off the
    /// play's own ring (a track within 30 m of the bot or of the point it was handed) walks as before.
    #[test]
    fn the_play_hands_cruise_with_the_calm_sprint_and_its_own_ring_without() {
        let (mut s, _) = leader_on_route(40.0);
        // A known enemy 25 m from the point handed (20, 30) and 45 m from the bot.
        s.view.clock = 1_000;
        let at = Vec3::new(20.0, 0.0, 30.0);
        s.enemy(4, 1, Vec3::new(45.0, 0.0, 30.0), Some(Source::Seen));
        // The scenario's tuning is the options-off one (the plays' own ring); the calm sprint is switched on.
        assert_eq!(s.cx(0).pace_toward(at), Pace::Walk, "the old rule: the point is within 30 m of a track");
        s.tuning.pace.calm_sprint = true;
        assert_eq!(s.cx(0).pace_toward(at), Pace::Cruise);
        assert_eq!(s.cx(0).pace_en_route(at), Pace::Cruise);
        // With the goal clause a destination is `Arrive`; a waypoint on the way stays `Cruise`.
        s.tuning.pace.goal_clause = true;
        assert_eq!(s.cx(0).pace_toward(at), Pace::Arrive);
        assert_eq!(s.cx(0).pace_en_route(at), Pace::Cruise);
        s.tuning.pace.goal_clause = false;
        s.tuning.pace.calm_sprint = false;
        assert_eq!(s.cx(0).pace_en_route(at), Pace::Walk, "off: the plays' own rule");
        s.tuning.pace.calm_sprint = true;
        s.tuning.pace.calm_sprint = false;
        assert_eq!(s.cx(0).pace_toward(Vec3::new(-60.0, 0.0, 30.0)), Pace::Run);
    }

    #[test]
    fn with_the_switch_off_a_leader_stands_for_a_follower_on_either_side_as_before() {
        for follower_x in [-40.0, 40.0] {
            let (mut s, mut state) = leader_on_route(follower_x);
            s.number(PlayKind::Roam, "leader_eases", 0.0);
            let mut rng = Rng::new(3);
            let st = step(&mut state, TargetRef::None, &s.cx(0), &mut rng);
            let Step::Continue(Intent { go, .. }) = st else { panic!("{st:?}") };
            assert_eq!(go, Go::Stay, "{follower_x} {st:?}");
        }
    }

    #[test]
    fn a_leader_does_not_wait_for_a_follower_that_is_ahead_of_it() {
        // The follower 40 m on, nearer the route's end than the leader.
        let (s, mut state) = leader_on_route(40.0);
        let mut rng = Rng::new(3);
        let st = step(&mut state, TargetRef::None, &s.cx(0), &mut rng);
        let Step::Continue(Intent { pace, .. }) = st else { panic!("{st:?}") };
        assert_eq!(pace, Pace::Run, "{st:?}");
        let State::Route { wait_until, .. } = state else { unreachable!() };
        assert_eq!(wait_until, 0, "no wait was started");
    }

    #[test]
    fn a_bot_walks_its_human_route_point_by_point_then_looks_about() {
        let mut s = Scenario::field(Mode::TeamDeathmatch);
        with_routes(&mut s);
        s.bot(0, 0, Vec3::new(5.0, 0.0, 15.0));
        let steps = s.run(0, PlayKind::Roam, TargetRef::None, 200, 300, 3.5);
        let goals: Vec<Vec3> = steps
            .iter()
            .filter_map(|s| match s {
                Step::Continue(Intent {
                    go: Go::To { at, .. },
                    ..
                }) => Some(*at),
                _ => None,
            })
            .collect();
        // Every goal is one of the route's points, in order.
        let mut last = None;
        for at in &goals {
            if last != Some(*at) {
                assert!(
                    [8.0f32, 5.0, 30.0, 33.0]
                        .iter()
                        .any(|z| (at.z - z).abs() < 0.6),
                    "{at:?}"
                );
                last = Some(*at);
            }
        }
        assert!(!goals.is_empty());
        assert_eq!(steps.last(), Some(&Step::Done("looked about at its goal")));
        let end = s.view.places[0].feet;
        assert!(end.x > 45.0, "{end:?}");
    }

    #[test]
    fn enemy_on_another_floor_does_not_block_upper_floor_route() {
        let mut s = Scenario::field(Mode::TeamDeathmatch);
        s.tactics = crate::v026g::bots::tactics::Tactics::new(
            crate::v026g::bots::tactics::tests::platform_world(),
            1.0,
        );
        // Set upper-floor route (y = 4.0 on platform x 20..32, z 33) and ground-floor route (y = 0.0, z 8).
        let route = |points: Vec<Vec3>| HumanRoute {
            team: 0,
            lives: 20,
            reward: 1.0,
            fight: 1.0,
            points,
            ..Default::default()
        };
        s.tactics.set_routes(vec![
            route(vec![
                Vec3::new(22.0, 4.0, 33.0),
                Vec3::new(26.0, 4.0, 33.0),
                Vec3::new(30.0, 4.0, 33.0),
            ]),
            route(vec![
                Vec3::new(22.0, 0.0, 8.0),
                Vec3::new(26.0, 0.0, 8.0),
                Vec3::new(30.0, 0.0, 8.0),
            ]),
        ]);
        s.bot(0, 0, Vec3::new(5.0, 0.0, 20.0));
        // Baseline without enemies.
        let (upper_clear, _) = draws(&s, 400);
        // Enemy standing directly below the upper-floor route (y = 0.0 vs y = 4.0 -> 4 m separation > 2.6 m).
        s.enemy(1, 1, Vec3::new(26.0, 0.0, 33.0), Some(Source::Seen));
        let (upper_below, _) = draws(&s, 400);
        assert!(
            (upper_below as i32 - upper_clear as i32).abs() <= 20,
            "enemy 4 m below must not penalize upper floor: clear {upper_clear} below {upper_below}"
        );
        // Same-floor enemy on the upper platform (y = 4.0) DOES penalize the upper-floor route.
        s.memory = crate::v026g::bots::know::Memory::default();
        s.enemy(2, 1, Vec3::new(26.0, 4.0, 33.0), Some(Source::Seen));
        let (upper_same, _) = draws(&s, 400);
        assert!(
            upper_same + 35 < upper_below,
            "same-floor enemy must penalize upper floor: below {upper_below} same {upper_same}"
        );
        // Unit check on on_same_floor helper directly.
        assert!(!on_same_floor(
            Vec3::new(26.0, 4.0, 33.0),
            Vec3::new(26.0, 0.0, 33.0),
            20.0
        ));
        assert!(on_same_floor(
            Vec3::new(26.0, 4.0, 33.0),
            Vec3::new(26.0, 4.0, 33.0),
            20.0
        ));
    }

    #[test]
    fn role_personality_weighting_boosts_matching_routes_and_unclaimed_high_routes() {
        use crate::v026g::bots::tuning::{Personalities, Personality};

        let make = |north_roles: Vec<RouteRole>, south_roles: Vec<RouteRole>, personality: Personality| {
            let mut s = Scenario::field(Mode::TeamDeathmatch);
            s.tuning.personalities = Personalities(vec![personality]);
            s.personality = 0;
            let route = |roles: Vec<RouteRole>, points: &[(f32, f32)]| HumanRoute {
                team: 0,
                lives: 20,
                reward: 1.0,
                fight: 1.0,
                points: points.iter().map(|&(x, z)| Vec3::new(x, 0.0, z)).collect(),
                roles,
                ..Default::default()
            };
            // Symmetric north/south routes (same start distance, same width, same reward).
            s.tactics.set_routes(vec![
                route(north_roles, &[(20.0, 30.0), (35.0, 30.0), (50.0, 30.0)]),
                route(south_roles, &[(20.0, 10.0), (35.0, 10.0), (50.0, 10.0)]),
            ]);
            s.bot(0, 0, Vec3::new(5.0, 0.0, 20.0));
            s
        };

        // Sneak personality boosts Flank/Sneak/Perimeter over Attack.
        let flanker = Personality {
            sneak: 1.6,
            ..Personality::default()
        };
        let (north, south) = draws(
            &make(vec![RouteRole::Flank], vec![RouteRole::Attack], flanker),
            500,
        );
        assert!(north > south + 40, "sneak should prefer Flank: {north} vs {south}");

        // Push personality boosts Attack over Camp.
        let rusher = Personality {
            push: 1.6,
            ..Personality::default()
        };
        let (north, south) = draws(
            &make(vec![RouteRole::Attack], vec![RouteRole::Camp], rusher),
            500,
        );
        assert!(north > south + 30, "push should prefer Attack: {north} vs {south}");

        // Hold personality boosts Camp/High over Attack.
        let camper = Personality {
            hold: 1.8,
            ..Personality::default()
        };
        let (north, south) = draws(
            &make(vec![RouteRole::Camp], vec![RouteRole::Attack], camper),
            500,
        );
        assert!(north > south + 40, "hold should prefer Camp: {north} vs {south}");

        // Unclaimed High route gets a diversity lift even for a neutral personality.
        let (north_unclaimed, south_plain) = draws(
            &make(vec![RouteRole::High], vec![], Personality::default()),
            1000,
        );
        assert!(
            north_unclaimed > south_plain + 30,
            "unclaimed High should get diversity lift: {north_unclaimed} vs {south_plain}"
        );
    }

    #[test]
    fn wide_flank_routes_keep_relaxed_join_ahead_and_behind_tol() {
        let mut s = Scenario::field(Mode::TeamDeathmatch);
        s.number(PlayKind::Roam, "join_ahead", 1.0);
        // Far lateral start (~45 m away) vs near start (~17 m away):
        // With Flank tag, join_min is relaxed (0.65 vs 0.30) so north is drawn noticeably more
        // than an identical untagged far route.
        let make_far = |roles: Vec<RouteRole>| {
            let mut sc = Scenario::field(Mode::TeamDeathmatch);
            sc.number(PlayKind::Roam, "join_ahead", 1.0);
            sc.number(PlayKind::Roam, "join_m", 60.0);
            let route = |r: Vec<RouteRole>, points: &[(f32, f32)]| HumanRoute {
                team: 0,
                lives: 20,
                reward: 1.0,
                fight: 1.0,
                points: points.iter().map(|&(x, z)| Vec3::new(x, 0.0, z)).collect(),
                roles: r,
                ..Default::default()
            };
            sc.tactics.set_routes(vec![
                route(roles, &[(50.0, 30.0), (55.0, 33.0), (60.0, 33.0)]),
                route(vec![], &[(20.0, 8.0), (30.0, 5.0), (52.0, 5.0)]),
            ]);
            sc.bot(0, 0, Vec3::new(5.0, 0.0, 15.0));
            sc
        };
        let (untagged_far, _) = draws(&make_far(vec![]), 600);
        let (flank_far, _) = draws(&make_far(vec![RouteRole::Flank]), 600);
        assert!(
            flank_far > untagged_far + 40,
            "Flank join_min floor 0.65 should keep far lateral route viable: untagged {untagged_far} flank {flank_far}"
        );

        // Relaxed behind_tol (0.15 vs 0.05) keeps a slight wrap-around waypoint (~0.10 behind,
        // > 3*reach = 15 m away laterally so it isn't skipped as already reached).
        s.bot(0, 0, Vec3::new(35.0, 0.0, 18.0));
        let wrap = vec![
            Vec3::new(28.0, 0.0, 36.0),
            Vec3::new(45.0, 0.0, 36.0),
            Vec3::new(60.0, 0.0, 30.0),
        ];
        let cx = s.cx(0);
        let delta = cx.tactics.progress_at(cx.me.feet, 0) - cx.tactics.progress_at(wrap[0], 0);
        assert!(
            delta > 0.05 && delta < 0.15,
            "wrap waypoint should sit between 0.05 and 0.15 behind: delta={delta}"
        );
        // Tight behind_tol clips wrap[0]; relaxed WIDE_BEHIND_TOL keeps wrap[0].
        assert_eq!(start_index(&cx, &wrap, 0, 5.0, 0.05), Some(1));
        assert_eq!(start_index(&cx, &wrap, 0, 5.0, WIDE_BEHIND_TOL), Some(0));
    }

    #[test]
    fn route_step_skips_waypoint_inside_active_hazard() {
        use crate::v026g::bots::anomalies::Control;
        use crate::v026g::bots::hazards::Activity;
        let hazard_at = Vec3::new(35.0, 0.0, 33.0);
        let mut s = Scenario::field(Mode::TeamDeathmatch);
        s.tactics = crate::v026g::bots::tactics::Tactics::new(
            crate::v026g::bots::tactics::tests::field_with(|map| {
                map.zones.push(mapdata::Zone {
                    kind: mapdata::ZoneKind::Damage,
                    name: "dyn_zone".into(),
                    team: -1,
                    position: hazard_at,
                    protection: None,
                    damage_type: "electro".into(),
                    damage: Some(mapdata::Damage {
                        max_hit: 0.6,
                        parts: 2,
                        continuous: true,
                        ..mapdata::Damage::default()
                    }),
                    shapes: vec![mapdata::Shape {
                        kind: mapdata::ShapeKind::Box,
                        center: hazard_at + Vec3::new(0.0, 1.0, 0.0),
                        rotation: mapdata::Rotation::IDENTITY,
                        half: Vec3::new(3.0, 2.0, 3.0),
                    }],
                });
            }),
            1.0,
        );
        // Anomaly turns ON at t = 10_000 ms.
        s.tactics.hazards.zones[0].control = Control::Timer;
        s.tactics.hazards.zones[0].activity = Activity::Spans(vec![(10_000, u32::MAX)]);
        s.bot(0, 0, Vec3::new(5.0, 0.0, 30.0));
        let next_safe = Vec3::new(50.0, 0.0, 33.0);
        let mut state = State::Route {
            points: vec![hazard_at, next_safe],
            route: 0,
            drawn: 0,
            next: 0,
            wait_until: 0,
            headway: Headway::new(&s.cx(0)),
        };
        let mut rng = Rng::new(1);
        // Before 10_000 ms, waypoint 0 is fine_goal -> bot walks toward it.
        s.view.clock = 5_000;
        let before = step(&mut state, TargetRef::None, &s.cx(0), &mut rng);
        assert!(
            matches!(before, Step::Continue(Intent { go: Go::To { at, .. }, .. }) if at.distance_xz(hazard_at) < 0.1),
            "before anomaly activates, waypoint 0 is targeted: {before:?}"
        );
        // At 12_000 ms, anomaly is active -> waypoint 0 is skipped and bot heads to waypoint 1.
        s.view.clock = 12_000;
        let after = step(&mut state, TargetRef::None, &s.cx(0), &mut rng);
        assert!(
            matches!(after, Step::Continue(Intent { go: Go::To { at, .. }, .. }) if at.distance_xz(next_safe) < 0.1),
            "active anomaly waypoint must be skipped: {after:?}"
        );
    }
}
