//! Play 4, sneak into their base (`player_bots_behaviour.md` §3 play 4;
//! §4 "several enemies dead at once: push or sneak window"): when several
//! enemies are dead (respawn timers) or none is known near their
//! container, and it holds batteries, go round their known places, crouch
//! the last metres, steal one, and leave by another way.
//!
//! - The way in goes by a waypoint off the straight way, drawn per run as
//!   roam's detour, the one farthest from every known enemy of a few
//!   tries; the waypoint is never in their spawn area (`fine_goal`). From
//!   it, the way to their container is the objective's (`into_base`: their
//!   spawn area is open for it).
//! - The last `sneak_m` are crouched (`Pace::Sneak`), fire held: a sneak
//!   fires only once found, and a seen enemy within `contact_m` aborts it
//!   (`Step::Failed("contact")`), the reflex taking over.
//! - At the container: use (bit 21) every ~1.2 s, at most `tries`. With
//!   the battery, out by a waypoint toward our container, the farthest from
//!   the way it came of a few tries; there the play is done and `collect`
//!   brings it home. While it carries, its candidate is an alarm at the
//!   top, so the getaway is not cut short by `collect`'s own alarm.
//! - One bot per container (its slot); a personality of the sneak family
//!   takes it most.

use super::{
    Candidate, Ctx, Explain, Family, Has, Intent, Look, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Score, SlotKey, Step,
    TargetRef, Vec3, considerations, goals,
};
use crate::v026g::bots::curve::{Consideration, Curve, Input};
use crate::v026g::bots::nav_log;
use crate::v026g::bots::routes::RouteRole;
use crate::v026g::bots::view;
use crate::v026g::drive::key;

/// Route roles preferred for stealth approaches into the enemy container.
const SNEAK_ROLES: &[RouteRole] = &[RouteRole::Sneak, RouteRole::Steal, RouteRole::Flank];
/// Vertical storey band (m) for 3D enemy/hazard clearance along stealth routes.
const FLOOR_BAND_M: f32 = 2.6;
/// Maximum distance (m) from a stealth route's endpoint to the target container.
const ROUTE_NEAR_GOAL_M: f32 = 45.0;
/// Minimum same-floor horizontal clearance (m) from known enemies along a stealth route.
const ROUTE_ENEMY_CLEAR_M: f32 = 18.0;
/// Minimum same-floor horizontal clearance (m) from recent teammate deaths along a stealth route.
const ROUTE_DEATH_CLEAR_M: f32 = 15.0;
/// Relaxed behind-progress tolerance (0-1) so lateral stealth starts are not clipped.
const ROUTE_BEHIND_TOL: f32 = 0.15;

super::num::numbers! { Sneak {
    /// The share of their team dead that opens the window...
    DEAD_SHARE = 0.4,
    /// ...or no enemy known this near their container.
    FAR_M = 50.0,
    /// The way in: a waypoint this far off the straight way, of this many
    /// tries.
    DETOUR_MIN_M = 15.0,
    DETOUR_MAX_M = 35.0,
    DETOUR_TRIES = 8.0,
    VIA_REACH_M = 4.0,
    /// Crouched this near their container.
    SNEAK_M = 20.0,
    REACH_M = 2.0,
    USE_NEAR_M = 1.6,
    USE_EVERY_S = 1.2,
    TRIES = 4.0,
    /// A seen enemy this near aborts it.
    CONTACT_M = 25.0,
    /// The way out: a waypoint this far from their container, toward ours
    /// (within `leave_spread_deg` of that way), of `detour_tries` tries.
    LEAVE_MIN_M = 30.0,
    LEAVE_MAX_M = 45.0,
    LEAVE_SPREAD_DEG = 70.0,
    GIVE_UP_MIN_S = 100.0,
    GIVE_UP_MAX_S = 130.0,
}}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Objective,
        considerations: vec![
            considerations::personality(),
            considerations::pushing(),
            // Enemies dead make it; none dead leaves it a third (the
            // window was opened by their being far).
            Consideration::new(
                Input::EnemiesDead,
                0.0,
                1.0,
                Curve::Piecewise {
                    points: vec![(0.0, 0.35), (0.5, 1.0), (1.0, 1.0)],
                },
            ),
            Consideration::new(Input::EnemiesNearTarget, 0.0, 3.0, Curve::Linear).inverted(),
            considerations::near(250.0),
            considerations::health_above(0.5),
            considerations::cooldown(45.0),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Sneak,
    family: Family::Sneak,
    seeks_fight: false,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: true,
    needs: Has::Base,
    tuning,
    numbers: NUMBERS,
};

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if !cx.view.objective().has_items() {
        return;
    }
    let Some(theirs) = cx.view.containers.iter().find(|c| !c.is_of(cx.me.side)) else {
        return;
    };
    let target = TargetRef::Container(theirs.id);
    let slot = Some(u32::from(theirs.id));
    let running = matches!(cx.bot.current, Some((PlayKind::Sneak, t, _)) if t == target);
    if running && cx.me.carried.battery().is_some() {
        // The getaway: at the top until it is out (the step ends it).
        out.push(Candidate {
            kind: PlayKind::Sneak,
            target,
            rank: Rank::Alarm,
            score: Score::ONE,
            why: Explain::default(),
            slot: slot.map(|key| SlotKey {
                kind: PlayKind::Sneak,
                key,
            }),
        });
        return;
    }
    if cx.me.carried.battery().is_some() || theirs.batteries == 0 {
        return;
    }
    let num = |number| cx.num(number);
    let window =
        cx.sig.enemies_dead >= num(n::DEAD_SHARE) || cx.enemies_near(theirs.at, num(n::FAR_M)) == 0;
    if running || window {
        out.extend(cx.candidate(PlayKind::Sneak, target, slot));
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// Along a 3D stealth route's waypoints before closing on their container.
    Route {
        points: Vec<Vec3>,
        next: usize,
        until: u32,
    },
    /// To the waypoint off the straight way.
    Round { via: Vec3, until: u32 },
    /// To their container; `came` is where the way in came from.
    Approach { came: Vec3, until: u32 },
    Steal {
        came: Vec3,
        tries: u8,
        last_use: u32,
        until: u32,
    },
    /// Out with it, by another way.
    Leave { via: Vec3, until: u32 },
}

impl State {
    fn until(&self) -> u32 {
        match *self {
            Self::Route { until, .. }
            | Self::Round { until, .. }
            | Self::Approach { until, .. }
            | Self::Steal { until, .. }
            | Self::Leave { until, .. } => until,
        }
    }
}

impl Ctx<'_> {
    /// The nearest known enemy to `at`, metres (far if none).
    fn sneak_clearance(&self, at: Vec3) -> f32 {
        self.memory
            .tracks()
            .iter()
            .map(|t| t.at.distance_xz(at))
            .fold(1e6, f32::min)
    }

    /// Nearest known enemy to `at` on the same storey (ignoring enemies more than
    /// [`FLOOR_BAND_M`] vertically apart when both heights are finite).
    fn sneak_clearance_3d(&self, at: Vec3) -> f32 {
        self.memory
            .tracks()
            .iter()
            .filter(|t| {
                !(at.y.is_finite()
                    && t.at.y.is_finite()
                    && (t.at.y - at.y).abs() > FLOOR_BAND_M)
            })
            .map(|t| t.at.distance_xz(at))
            .fold(1e6, f32::min)
    }

    /// Own-side 3D stealth route (`Sneak | Steal | Flank`, or an off-center route in untagged
    /// tables) passing within [`ROUTE_NEAR_GOAL_M`] of `goal` and clear of known same-floor
    /// enemies and recent team deaths.
    fn sneak_route(&self, goal: Vec3, rng: &mut Rng) -> Option<Vec<Vec3>> {
        let side = self.bot.map_side?;
        let num = |number| self.num(number);
        let me = self.me.feet;
        let straight = me.distance_xz(goal);
        if straight < num(n::SNEAK_M) * 1.5 {
            return None;
        }
        let all: Vec<_> = self.tactics.routes_of(side).collect();
        if all.is_empty() {
            return None;
        }
        let has_tagged = all.iter().any(|r| r.has_any_role(SNEAK_ROLES));
        let (dx, dz) = (goal.x - me.x, goal.z - me.z);
        let line_len = dx.hypot(dz).max(1.0);
        let off_axis = |p: Vec3| ((p.x - me.x) * dz - (p.z - me.z) * dx).abs() / line_len;
        let min_off = num(n::DETOUR_MIN_M) * 0.5;
        let via_reach = num(n::VIA_REACH_M);
        let max_len = straight.max(30.0) * 2.2;
        let floor = self.tactics.progress_at(me, side) - ROUTE_BEHIND_TOL;

        let mut candidates: Vec<(f32, usize, Vec<Vec3>)> = all
            .iter()
            .enumerate()
            .filter_map(|(idx, route)| {
                if has_tagged && !route.has_any_role(SNEAK_ROLES) {
                    return None;
                }
                let end = (0..route.points.len())
                    .min_by(|&a, &b| {
                        route.points[a]
                            .distance_xz(goal)
                            .total_cmp(&route.points[b].distance_xz(goal))
                    })
                    .filter(|&i| route.points[i].distance_xz(goal) <= ROUTE_NEAR_GOAL_M)?;
                let nearest = (0..=end).min_by(|&a, &b| {
                    route.points[a]
                        .distance_xz(me)
                        .total_cmp(&route.points[b].distance_xz(me))
                })?;
                let start = (nearest..=end)
                    .find(|&i| self.tactics.progress_at(route.points[i], side) >= floor)
                    .unwrap_or(nearest);
                let mut waypoints: Vec<Vec3> = route.points[start..=end]
                    .iter()
                    .copied()
                    .filter(|&p| self.tactics.fine_goal(p, self.now, Some(side)))
                    .collect();
                while waypoints.len() > 1 && waypoints[0].distance_xz(me) <= via_reach * 1.5 {
                    waypoints.remove(0);
                }
                if waypoints.is_empty() {
                    return None;
                }
                if !has_tagged
                    && waypoints
                        .iter()
                        .map(|&p| off_axis(p))
                        .fold(0.0, f32::max)
                        < min_off
                {
                    return None;
                }
                let min_clear = waypoints
                    .iter()
                    .map(|&p| self.sneak_clearance_3d(p))
                    .fold(1e6, f32::min);
                if min_clear < ROUTE_ENEMY_CLEAR_M {
                    return None;
                }
                let near_death = self.team.danger_within(self.now, 20_000).any(|d| {
                    waypoints.iter().any(|&p| {
                        p.distance_xz(d.at) < ROUTE_DEATH_CLEAR_M
                            && !(p.y.is_finite()
                                && d.at.y.is_finite()
                                && (d.at.y - p.y).abs() > FLOOR_BAND_M)
                    })
                });
                if near_death {
                    return None;
                }
                let len = me.distance_xz(waypoints[0])
                    + waypoints
                        .windows(2)
                        .map(|w| w[0].distance_xz(w[1]))
                        .sum::<f32>()
                    + waypoints.last().unwrap().distance_xz(goal);
                if len > max_len {
                    return None;
                }
                let role_bonus = if route.has_any_role(&[RouteRole::Sneak, RouteRole::Steal]) {
                    25.0
                } else if route.has_role(RouteRole::Flank) {
                    15.0
                } else {
                    0.0
                };
                let score = role_bonus + min_clear.min(60.0) - 0.35 * (len - straight).max(0.0);
                Some((score, idx, waypoints))
            })
            .collect();

        if candidates.is_empty() {
            return None;
        }
        candidates.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let top_score = candidates[0].0;
        let pool = if candidates.len() >= 2 && candidates[1].0 >= top_score - 12.0 {
            2
        } else {
            1
        };
        let pick = if pool == 2 && rng.unit() < 0.4 { 1 } else { 0 };
        let (_, route_idx, waypoints) = candidates.into_iter().nth(pick)?;
        log::debug!(
            "sneak: bot {} picked 3D route {} ({} waypoints, tagged={}) toward ({:.1}, {:.1}) at {} ms",
            self.me.place,
            route_idx,
            waypoints.len(),
            has_tagged,
            goal.x,
            goal.z,
            self.now
        );
        Some(waypoints)
    }

    /// The way in: a waypoint off the straight way to `goal`, the clearest
    /// of a few drawn. [NV5] Each draw is taken where the drive will take it, on its floor
    /// ([`goals::drive_goal`]: drawn at the bot's own height, it may lie over a floor a storey down), and only when a way may
    /// ever lead there ([`Ctx::reachable_spot`]); none: the direct way (`State::Approach`).
    fn sneak_via(&self, goal: Vec3, rng: &mut Rng) -> Option<Vec3> {
        let num = |number| self.num(number);
        let me = self.me.feet;
        let (dx, dz) = (goal.x - me.x, goal.z - me.z);
        let length = dx.hypot(dz);
        if length < num(n::SNEAK_M) * 1.5 {
            return None;
        }
        let grid = &self.tactics.world.grid;
        let tries = num(n::DETOUR_TRIES) as usize;
        let mut no_way = 0;
        let mut best: Option<(f32, Vec3)> = None;
        for _ in 0..tries {
            let offset = rng.range(num(n::DETOUR_MIN_M), num(n::DETOUR_MAX_M))
                * if rng.unit() < 0.5 { -1.0 } else { 1.0 };
            let t = rng.range(0.35, 0.65);
            let drawn = Vec3::new(
                me.x + dx * t - dz / length * offset,
                me.y,
                me.z + dz * t + dx / length * offset,
            );
            let Some(via) = goals::drive_goal(grid, drawn) else {
                continue;
            };
            if !self.tactics.fine_goal(via, self.now, self.bot.map_side) {
                continue;
            }
            if !self.reachable_spot(via) {
                no_way += 1;
                continue;
            }
            let clear = self.sneak_clearance(via);
            if best.is_none_or(|(c, _)| clear > c) {
                best = Some((clear, via));
            }
        }
        // [NV5] No via: how many draws no way ever leads to (with one, the line comes if its way is shut: a line of the same
        // kind 2 s before it would hold it back).
        if best.is_none() && no_way > 0 {
            self.lines.push(
                nav_log::Kind::Play,
                None,
                format!(
                    "{}sneak: no via, {no_way} of {tries} draws with no way ever: the direct way",
                    nav_log::PREFIX
                ),
            );
        }
        best.map(|(_, via)| via)
    }

    /// The way out from their container at `from`: a waypoint toward our
    /// container, the farthest from `came` (and from known enemies) of a
    /// few drawn, each on its floor with a way that may ever lead there (as [`Self::sneak_via`]'s).
    fn sneak_out(&self, from: Vec3, came: Vec3, rng: &mut Rng) -> Option<Vec3> {
        let num = |number| self.num(number);
        let home = self.own_container()?.at;
        let toward = (home.z - from.z).atan2(home.x - from.x);
        let spread = num(n::LEAVE_SPREAD_DEG).to_radians();
        let mut best: Option<(f32, Vec3)> = None;
        for _ in 0..num(n::DETOUR_TRIES) as usize {
            let angle = toward + rng.range(-spread, spread);
            let r = rng.range(num(n::LEAVE_MIN_M), num(n::LEAVE_MAX_M));
            let drawn = Vec3::new(from.x + r * angle.cos(), from.y, from.z + r * angle.sin());
            // [NV5] On its floor, as the drive takes it, and with a way that may ever lead there (`sneak_via`); the way out
            // walks with their spawn area open (`Intent::into_base`).
            let Some(via) = goals::drive_goal(&self.tactics.world.grid, drawn) else {
                continue;
            };
            if !self.tactics.fine_goal(via, self.now, self.bot.map_side) || !self.way_ever(via, true) {
                continue;
            }
            let worth = via.distance_xz(came) + self.sneak_clearance(via).min(30.0);
            if best.is_none_or(|(w, _)| worth > w) {
                best = Some((worth, via));
            }
        }
        best.map(|(_, via)| via)
    }
}

pub(super) fn start(target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    let num = |number| cx.num(number);
    let until = cx.now + (rng.range(num(n::GIVE_UP_MIN_S), num(n::GIVE_UP_MAX_S)) * 1000.0) as u32;
    if let Some(goal) = cx.point_of(target) {
        if let Some(points) = cx.sneak_route(goal, rng) {
            return State::Route {
                points,
                next: 0,
                until,
            };
        }
        if let Some(via) = cx.sneak_via(goal, rng) {
            return State::Round { via, until };
        }
    }
    State::Approach {
        came: cx.me.feet,
        until,
    }
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    let num = |number| cx.num(number);
    if cx.now >= state.until() {
        return Step::Failed("took too long");
    }
    let me = cx.me.feet;
    if cx
        .memory
        .all_seen(cx.now, cx.view.clock)
        .iter()
        .any(|t| t.at().distance_xz(me) < num(n::CONTACT_M))
    {
        return Step::Failed("contact");
    }
    let Some(goal) = cx.point_of(target) else {
        return Step::Failed("no such container");
    };
    let count = match target {
        TargetRef::Container(id) => cx
            .view
            .containers
            .iter()
            .find(|c| c.id == id)
            .map_or(0, |c| c.batteries),
        _ => 0,
    };
    let until = state.until();
    let reach = num(n::REACH_M);
    // With the battery: out.
    if cx.me.carried.battery().is_some()
        && let State::Approach { came, .. } | State::Steal { came, .. } = *state
    {
        let Some(via) = cx.sneak_out(goal, came, rng) else {
            return Step::Done("stole it; no way out but the straight one");
        };
        *state = State::Leave { via, until };
    }
    match *state {
        State::Route {
            ref points,
            ref mut next,
            ..
        } => {
            if count == 0 {
                return Step::Failed("their container is empty");
            }
            let via_reach = num(n::VIA_REACH_M);
            while *next < points.len() {
                let p = points[*next];
                if me.distance_xz(p) <= via_reach {
                    *next += 1;
                } else if !cx.tactics.fine_goal(p, cx.now, cx.bot.map_side) {
                    log::debug!(
                        "sneak: bot {} skipping unsafe route waypoint {}/{} ({:.1}, {:.1}, {:.1}) at {} ms",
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
            if let Some(&wp) = points.get(*next) {
                let intent = if me.distance_xz(goal) < num(n::SNEAK_M) {
                    Intent::to(wp, Pace::Sneak).hold_fire()
                } else {
                    Intent::to(wp, cx.pace_toward(wp))
                };
                Step::Continue(intent.within(via_reach * 0.7))
            } else {
                let came = points.last().copied().unwrap_or(me);
                *state = State::Approach { came, until };
                let d = me.distance_xz(goal);
                let intent = if d < num(n::SNEAK_M) {
                    Intent::to(goal, Pace::Sneak).hold_fire()
                } else {
                    Intent::to(goal, cx.pace_toward(goal))
                };
                Step::Continue(intent.within(reach * 0.7).into_base())
            }
        }
        State::Round { via, .. } => {
            if me.distance_xz(via) <= num(n::VIA_REACH_M) {
                *state = State::Approach { came: via, until };
            } else if cx.no_way_lately(via) {
                // [NV5] Its own search proved no way to the via: the think leaves the play (`goals::goal_shut`), the via being
                // the point the drive searched (`goals::drive_goal`).
                cx.lines.push(
                    nav_log::Kind::Play,
                    None,
                    format!(
                        "{}sneak: no way to its via, searched at {} (its floor)",
                        nav_log::PREFIX,
                        nav_log::at(via)
                    ),
                );
            }
            Step::Continue(Intent::to(via, cx.pace_toward(via)).within(num(n::VIA_REACH_M) * 0.7))
        }
        State::Approach { came, .. } => {
            if count == 0 {
                return Step::Failed("their container is empty");
            }
            let d = me.distance_xz(goal);
            if d <= reach {
                *state = State::Steal {
                    came,
                    tries: 0,
                    last_use: 0,
                    until,
                };
                return Step::Continue(
                    Intent::stay()
                        .crouched()
                        .looking(Look::use_box(goal))
                        .hold_fire()
                        .into_base(),
                );
            }
            let intent = if d < num(n::SNEAK_M) {
                Intent::to(goal, Pace::Sneak).hold_fire()
            } else {
                Intent::to(goal, cx.pace_toward(goal))
            };
            Step::Continue(intent.within(reach * 0.7).into_base())
        }
        State::Steal {
            ref mut tries,
            ref mut last_use,
            ..
        } => {
            if count == 0 {
                return Step::Failed("their container is empty");
            }
            if *tries >= num(n::TRIES) as u8 {
                return Step::Failed("took nothing: blocked");
            }
            let mut intent = Intent::stay()
                .crouched()
                .looking(Look::use_box(goal))
                .hold_fire()
                .into_base();
            let eye = view::still_eye(cx.me.feet, true);
            if (goal + Vec3::new(0.0, 1.0, 0.0) - eye).length() > num(n::USE_NEAR_M) {
                intent = Intent::to(goal, Pace::Sneak)
                    .within(0.5)
                    .crouched()
                    .looking(Look::use_box(goal))
                    .hold_fire()
                    .into_base();
            }
            if cx.now >= *last_use + (num(n::USE_EVERY_S) * 1000.0) as u32 {
                *tries += 1;
                *last_use = cx.now;
                intent = intent.pressing(key::USE);
            }
            Step::Continue(intent)
        }
        State::Leave { via, .. } => {
            if cx.me.carried.battery().is_none() {
                return Step::Failed("lost it on the way out");
            }
            if me.distance_xz(via) <= num(n::VIA_REACH_M) {
                return Step::Done("got out with it");
            }
            // A carrier cannot shoot, and does not sprint (PROVEN, `collect`'s carry); the way
            // out may start in their spawn area.
            Step::Continue(
                Intent::to(via, Pace::Walk)
                    .within(num(n::VIA_REACH_M) * 0.7)
                    .hold_fire()
                    .into_base(),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Go, Place};
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::team::{Asking, Commit, assign};
    use crate::v026g::bots::objective::{Mode, TeamMode};

    const THEIRS: Vec3 = Vec3::new(68.0, 0.0, 30.0);

    /// Two of their three dead, their container (68, 30) holding two
    /// batteries, the bot at (20, 35).
    fn scene() -> Scenario {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 35.0));
        for place in [1, 2] {
            s.enemy(place, 1, Vec3::new(75.0, 0.0, 15.0), None);
            s.view.places[place].alive = false;
        }
        s.enemy(3, 1, Vec3::new(70.0, 0.0, 5.0), None);
        s.container_count(1, 2);
        s.signals();
        s
    }

    fn sneaks(s: &Scenario, place: Place) -> Vec<Candidate> {
        let mut out = Vec::new();
        candidates(&s.cx(place), &mut out);
        out
    }

    #[test]
    fn a_sneak_when_they_are_dead_or_far_and_their_container_holds_batteries() {
        let s = scene();
        let found = sneaks(&s, 0);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].target, TargetRef::Container(1));
        // Their container empty: none.
        let mut s = scene();
        s.container_count(1, 0);
        assert!(sneaks(&s, 0).is_empty());
        // All alive and one known by their container: none.
        let mut s = scene();
        for place in [1, 2] {
            s.view.places[place].alive = true;
        }
        s.signals();
        assert!(!sneaks(&s, 0).is_empty(), "far: still a window");
        s.enemy(3, 1, Vec3::new(62.0, 0.0, 30.0), Some(Source::Heard));
        assert!(sneaks(&s, 0).is_empty());
        // Team Deathmatch: never.
        let mut s = scene();
        s.view.mode = Mode::Teams(TeamMode::TeamDeathmatch);
        assert!(sneaks(&s, 0).is_empty());
        // Running and carrying: an alarm, the getaway.
        let mut s = scene();
        s.current = Some((PlayKind::Sneak, TargetRef::Container(1), s.view.clock));
        s.view.places[0].carried = Carried::Battery(0);
        let found = sneaks(&s, 0);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].rank, Rank::Alarm);
    }

    #[test]
    fn one_sneak_per_container() {
        let mut s = scene();
        s.bot(4, 0, Vec3::new(20.0, 0.0, 38.0));
        let asking = [0, 4]
            .into_iter()
            .map(|place| Asking {
                place,
                candidates: sneaks(&s, place),
                current: None,
                commit: Commit::Free,
            })
            .collect();
        assert_eq!(assign(asking, s.view.clock).len(), 1);
    }

    /// [NV5] [`scene`] on a world of `triangles` (the field's map: spawns, containers), with `spawns` for the map's.
    fn scene_on(triangles: &[mapdata::Triangle], spawns: Option<Vec<mapdata::Spawn>>) -> Scenario {
        use mapdata::{RayTree, WalkGrid, World};
        let mut s = scene();
        let grid = WalkGrid::build(
            triangles,
            [0.0, 0.0, 80.0, 40.0],
            0.25,
            mapdata::Body::default(),
        );
        let mut map = s.tactics.world.map.clone();
        if let Some(spawns) = spawns {
            map.spawns = spawns;
        }
        let world = std::sync::Arc::new(World::assemble(
            map,
            grid.into(),
            RayTree::build(triangles).into(),
        ));
        s.tactics = crate::v026g::bots::tactics::Tactics::new(world, 1.0);
        s
    }

    /// [NV5] 18f76552, bot 15: Sneak taken on a deck 1.31 m over the floor its via lay over. The via was drawn at the feet's
    /// height, the drive searched the floor under it and marked no way there, and the play's goal stayed 1.31 m over the mark
    /// (more than `NO_WAY_UP_M`), so the think never left it: 46 s stood. Now the via is the floor the drive searches, and a
    /// mark there shuts the play's goal.
    #[test]
    fn a_via_over_a_lower_floor_is_the_floor_the_drive_searches_and_its_no_way_shuts_it() {
        use crate::v026g::bots::body::tests::floor;
        let deck = 1.31;
        let mut triangles = floor(0.0, 0.0, 80.0, 40.0, 0.0).to_vec();
        triangles.extend(floor(14.0, 30.0, 26.0, 40.0, deck));
        let mut s = scene_on(&triangles, None);
        s.bot(0, 0, Vec3::new(20.0, deck, 35.0));
        s.current = Some((PlayKind::Sneak, TargetRef::Container(1), s.view.clock));
        let mut rng = Rng::new(11);
        let mut state = start(TargetRef::Container(1), &s.cx(0), &mut rng);
        let State::Round { via, .. } = state else {
            panic!("{state:?}");
        };
        // On the floor under the line, not at the deck's height.
        assert!(via.y.abs() < 0.05, "{via:?}");
        let grid = &s.tactics.world.grid;
        assert_eq!(
            goals::drive_goal(grid, via),
            Some(via),
            "the drive searches the via itself"
        );
        let Step::Continue(intent) = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng)
        else {
            panic!("goes round");
        };
        assert!(
            matches!(intent.go, Go::To { at, .. } if at == via),
            "{intent:?}"
        );
        // The drive's no-way mark at the point it searched shuts the play's goal (it did not with the via 1.31 m over it).
        let now = s.view.clock;
        let marked = [(via, now + 5_000)];
        assert!(goals::goal_shut(&intent, &s.view.places[0], s.view.objective(), &marked, now));
        let raw = Intent {
            go: Go::To {
                at: Vec3::new(via.x, deck, via.z),
                within_m: 2.8,
            },
            ..intent
        };
        assert!(
            !goals::goal_shut(&raw, &s.view.places[0], s.view.objective(), &marked, now),
            "the old via, over the mark"
        );
        // The step's line names the via the drive searched.
        s.no_way_to = marked.to_vec();
        let cx = s.cx(0);
        step(&mut state, TargetRef::Container(1), &cx, &mut rng);
        let lines = cx.lines.take();
        assert!(
            lines
                .iter()
                .any(|(_, _, text, _)| text.starts_with("nav: sneak: no way to its via, searched at")),
            "{lines:?}"
        );
    }

    /// [NV5] A via no way ever leads to (an island past a gap no link crosses, a spawn of theirs on it) is not drawn: the
    /// play goes the direct way, as with no via. Before, the via was drawn there and the drive searched it every 0.5 s.
    #[test]
    fn a_via_no_way_leads_to_is_not_drawn() {
        use crate::v026g::bots::body::tests::floor;
        let spawn = |team: i32, x: f32, z: f32| mapdata::Spawn {
            position: Vec3::new(x, 0.0, z),
            rotation: Vec3::ZERO,
            team,
            priority: 0,
            point_id: 0,
            layer: "default".into(),
        };
        // The ground the bot and both containers are on (z 22-40), and an island (z 0-14) 8 m past a gap.
        let mut triangles = floor(0.0, 22.0, 80.0, 40.0, 0.0).to_vec();
        triangles.extend(floor(0.0, 0.0, 80.0, 14.0, 0.0));
        let spawns = vec![
            spawn(0, 5.0, 30.0),
            spawn(1, 75.0, 25.0),
            spawn(1, 75.0, 8.0),
        ];
        let mut s = scene_on(&triangles, Some(spawns));
        s.enemy(3, 1, Vec3::new(70.0, 0.0, 25.0), None);
        s.current = Some((PlayKind::Sneak, TargetRef::Container(1), s.view.clock));
        let grid = &s.tactics.world.grid;
        let island = grid.locate(Vec3::new(45.0, 0.0, 7.0), 1.0).unwrap();
        assert!(
            s.tactics.walkable(island),
            "a walk from their spawn gets there"
        );
        assert!(
            !s.cx(0).reachable_spot(grid.position(island)),
            "none from the bot's ground"
        );
        for seed in 1..=20 {
            let mut rng = Rng::new(seed);
            let state = start(TargetRef::Container(1), &s.cx(0), &mut rng);
            match state {
                State::Approach { .. } => {}
                State::Round { via, .. } => {
                    assert!(via.z > 20.0, "seed {seed}: a via on the island {via:?}")
                }
                other => panic!("seed {seed}: {other:?}"),
            }
        }
    }

    #[test]
    fn it_goes_round_crouches_the_last_metres_into_their_base_and_tries_four_uses() {
        let mut s = scene();
        let steps = s.run(0, PlayKind::Sneak, TargetRef::Container(1), 300, 300, 3.5);
        // The first goal is the waypoint, off the straight way.
        let Step::Continue(Intent {
            go: Go::To { at: via, .. },
            objective: false,
            ..
        }) = steps[0]
        else {
            panic!("{:?}", steps[0]);
        };
        let (me, dir) = (
            Vec3::new(20.0, 0.0, 35.0),
            THEIRS - Vec3::new(20.0, 0.0, 35.0),
        );
        let off = ((via.x - me.x) * dir.z - (via.z - me.z) * dir.x).abs() / dir.x.hypot(dir.z);
        assert!(off >= 10.0, "{via:?} {off}");
        // Crouched, fire held and into their base for the last metres.
        assert!(steps.iter().any(|step| matches!(
            step,
            Step::Continue(Intent {
                go: Go::To { .. },
                pace: Pace::Sneak,
                fire: false,
                objective: true,
                ..
            })
        )));
        let uses = steps
            .iter()
            .filter(|s| matches!(s, Step::Continue(i) if i.press & key::USE != 0))
            .count();
        assert_eq!(uses, 4, "{steps:?}");
        assert_eq!(steps.last(), Some(&Step::Failed("took nothing: blocked")));
    }

    #[test]
    fn it_aborts_on_contact_and_leaves_with_the_battery_by_another_way() {
        let mut s = scene();
        let mut rng = Rng::new(4);
        s.current = Some((PlayKind::Sneak, TargetRef::Container(1), s.view.clock));
        let mut state = start(TargetRef::Container(1), &s.cx(0), &mut rng);
        let State::Round { via: came, .. } = state else {
            panic!("{state:?}");
        };
        // At the container, it steals one.
        s.view.places[0].feet = Vec3::new(67.0, 0.0, 31.0);
        state = State::Approach {
            came,
            until: state.until(),
        };
        let _ = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng);
        assert!(matches!(state, State::Steal { .. }), "{state:?}");
        s.view.places[0].carried = Carried::Battery(0);
        let out = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng);
        let State::Leave { via, .. } = state else {
            panic!("{state:?}");
        };
        assert!(via.distance_xz(came) > 15.0, "{via:?} {came:?}");
        assert!(s.tactics.fine_goal(via, s.view.clock, Some(0)));
        assert!(matches!(out, Step::Continue(Intent { fire: false, .. })));
        s.view.places[0].feet = via;
        assert_eq!(
            step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng),
            Step::Done("got out with it")
        );
        // A seen enemy near: contact.
        s.enemy(5, 1, via + Vec3::new(10.0, 0.0, 0.0), Some(Source::Seen));
        assert_eq!(
            step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng),
            Step::Failed("contact")
        );
    }

    #[test]
    fn steal_steps_in_to_use_near_m_with_into_base() {
        let mut s = scene();
        s.view.places[0].feet = THEIRS - Vec3::new(1.9, 0.0, 0.0);
        let mut rng = Rng::new(1);
        let mut state = State::Steal {
            came: Vec3::new(20.0, 0.0, 35.0),
            tries: 0,
            last_use: 0,
            until: s.view.clock + 60_000,
        };
        let Step::Continue(far) = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert!(matches!(far.go, Go::To { at, .. } if at == THEIRS), "steps in at 1.9 m: {far:?}");
        assert!(far.objective && !far.fire, "step-in allows entering enemy base with fire held: {far:?}");
        s.view.places[0].feet = THEIRS - Vec3::new(1.2, 0.0, 0.0);
        let Step::Continue(near) = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_eq!(near.go, Go::Stay, "stays put within use_near_m: {near:?}");
    }

    #[test]
    fn sneak_uses_3d_stealth_route_when_available_and_falls_back_otherwise() {
        use crate::v026g::bots::routes::HumanRoute;
        let target = TargetRef::Container(1);

        // No routes: falls back cleanly to State::Round perpendicular probe.
        let s_plain = scene();
        let state_plain = start(target, &s_plain.cx(0), &mut Rng::new(3));
        assert!(
            matches!(state_plain, State::Round { .. }),
            "without routes, Sneak must fall back to Round: {state_plain:?}"
        );

        // Tagged Sneak/Steal route present: Sneak selects State::Route and walks its waypoints.
        let mut s = scene();
        s.tactics.set_routes(vec![HumanRoute {
            team: 0,
            lives: 18,
            reward: 2.0,
            fight: 0.5,
            battery: 0.75,
            points: vec![
                Vec3::new(30.0, 0.0, 6.0),
                Vec3::new(45.0, 0.0, 6.0),
                Vec3::new(50.0, 0.0, 14.0),
            ],
            roles: vec![RouteRole::Sneak, RouteRole::Steal],
            name: Some("south_stealth".into()),
            ..Default::default()
        }]);
        let mut rng = Rng::new(3);
        let mut state = start(target, &s.cx(0), &mut rng);
        let State::Route { ref points, next: 0, .. } = state else {
            panic!("expected State::Route with stealth route: {state:?}");
        };
        assert_eq!(points.len(), 3, "{points:?}");
        assert!(points[0].distance_xz(Vec3::new(30.0, 0.0, 6.0)) < 1.0);
        // Step through waypoints and confirm clean transition to Approach.
        let pts = points.clone();
        for p in &pts {
            let Step::Continue(intent) = step(&mut state, target, &s.cx(0), &mut rng) else {
                panic!("expected continue");
            };
            assert!(
                matches!(intent.go, Go::To { at, .. } if at.distance_xz(*p) < 0.1),
                "{intent:?} vs {p:?}"
            );
            s.view.places[0].feet = *p;
        }
        let _ = step(&mut state, target, &s.cx(0), &mut rng);
        assert!(matches!(state, State::Approach { .. }), "{state:?}");

        // Same-floor enemy blocking the stealth route -> rejected, falls back to Round.
        let mut s_blocked = scene();
        s_blocked.tactics.set_routes(vec![HumanRoute {
            team: 0,
            lives: 18,
            reward: 2.0,
            points: vec![
                Vec3::new(30.0, 0.0, 6.0),
                Vec3::new(45.0, 0.0, 6.0),
                Vec3::new(50.0, 0.0, 14.0),
            ],
            roles: vec![RouteRole::Sneak],
            ..Default::default()
        }]);
        s_blocked.enemy(6, 1, Vec3::new(45.0, 0.0, 8.0), Some(Source::Heard));
        let st_blocked = start(target, &s_blocked.cx(0), &mut Rng::new(3));
        assert!(
            matches!(st_blocked, State::Round { .. }),
            "enemy on stealth route must reject it and fall back: {st_blocked:?}"
        );
    }

    #[test]
    fn sneak_route_skips_waypoint_inside_active_hazard() {
        use crate::v026g::bots::anomalies::Control;
        use crate::v026g::bots::hazards::Activity;
        let target = TargetRef::Container(1);
        let hazard_at = Vec3::new(35.0, 0.0, 8.0);
        let safe_next = Vec3::new(52.0, 0.0, 10.0);
        let mut s = scene();
        s.tactics = crate::v026g::bots::tactics::Tactics::new(
            crate::v026g::bots::tactics::tests::field_with(|map| {
                map.zones.push(mapdata::Zone {
                    kind: mapdata::ZoneKind::Damage,
                    name: "sneak_zone".into(),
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
        s.tactics.hazards.zones[0].control = Control::Timer;
        s.tactics.hazards.zones[0].activity = Activity::Spans(vec![(10_000, u32::MAX)]);
        s.view.clock = 12_000;
        let mut state = State::Route {
            points: vec![hazard_at, safe_next],
            next: 0,
            until: 60_000,
        };
        let mut rng = Rng::new(1);
        let Step::Continue(intent) = step(&mut state, target, &s.cx(0), &mut rng) else {
            panic!("expected continue");
        };
        assert!(
            matches!(intent.go, Go::To { at, .. } if at.distance_xz(safe_next) < 0.1),
            "active hazard waypoint must be skipped in Sneak::Route: {intent:?}"
        );
    }
}
