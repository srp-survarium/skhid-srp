//! Play 24, raid (the battery modes): take a battery out of the enemy's
//! container and bring it home, at any time of the match when their
//! container is weakly held. The statistics take one off their team when a
//! battery is taken out and give one to ours when it is put in, so a raid
//! that comes home swings the score by two.
//!
//! Why (the players' matches of 6+ players, 2026-10-14, private study): the
//! winners took batteries out of the enemy's container in 13 of the 16
//! matches where either side did, about 2.6 times as often as the losers,
//! and mostly in the middle and last thirds of the match, not only at its
//! end (play 16, late denial, drops them there instead, for the last
//! minutes). The battery modes were won by the batteries (the winners
//! picked up more in 20 of 25 matches and lost fewer on the way home), not
//! by the kills (more kills in only 64 % of them).
//!
//! It wants the enemy thinned out (some of them dead, waiting to respawn)
//! and none known by their container. Steps: go there, crouched for the
//! last metres, use (bit 21) until it carries one, then it is done: a
//! carrier's `Collect` (the alarm band) brings it home, and the partner
//! (play 25) and escorts (play 3) come along.

use super::{
    Candidate, Ctx, Family, Has, Intent, Look, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Vec3,
    considerations,
};
use crate::v026g::bots::curve::{Consideration, Curve, Input};
use crate::v026g::bots::routes::RouteRole;
use crate::v026g::bots::view;
use crate::v026g::drive::key;
use mapdata::UsePose;

/// Route roles preferred for stealth/flank raid approaches.
const RAID_FLANK_ROLES: &[RouteRole] = &[RouteRole::Steal, RouteRole::Flank, RouteRole::Sneak];
/// Relaxed behind-progress tolerance (0-1) so outward flanking raid routes are not clipped.
const RAID_FLANK_BEHIND_TOL: f32 = 0.15;
/// Effective-cost preference multiplier for `Steal | Flank | Sneak` raid routes.
const RAID_FLANK_COST_BONUS: f32 = 0.82;
/// Effective-cost multiplier applied when a raid route is already claimed by teammates.
const RAID_ROUTE_CLAIM_PENALTY: f32 = 3.0;
/// Effective-cost multiplier when a route's entry bearing is within 45 deg of a teammate raider.
const RAID_BEARING_OVERLAP_PENALTY: f32 = 2.0;
/// Number of top low-risk raid route candidates included in weighted diversification.
const RAID_DIVERSIFY_TOP_K: usize = 3;
/// Maximum effective-cost ratio over the best route to stay in the top-k diversification pool.
const RAID_DIVERSIFY_BAND: f32 = 1.45;

super::num::numbers! { Raid {
    REACH_M = 2.0,
    SNEAK_M = 5.0,
    USE_EVERY_S = 1.2,
    /// At the container the eye steps in to this from the use box's
    /// middle (the use reaches 2 m).
    USE_NEAR_M = 1.6,
    TRIES = 4.0,
    /// Not in the first this many seconds of the match (the batteries are
    /// out on the map then, not in containers).
    AFTER_S = 120.0,
    /// A team this far behind late in the match (`Input::BehindLate`)
    /// sends a second raider (two slots).
    PAIR_BEHIND = 0.5,
    GIVE_UP_S = 90.0,
    /// A running raid is left once this many enemies are known within
    /// `guard_m` of their container (a take needs fewer than two within
    /// 25 m); 2 within 15 m or 3 within 15 m measured no better.
    GUARDED = 3.0,
    GUARD_M = 25.0,
}}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Objective,
        considerations: vec![
            // Their team thinned out: some dead and waiting (none dead: a
            // fifth, for a team behind enough to push, `pushing`).
            Consideration::new(
                Input::EnemiesDead,
                0.0,
                1.0,
                Curve::Piecewise {
                    points: vec![(0.0, 0.2), (0.2, 0.5), (0.5, 1.0), (1.0, 1.0)],
                },
            ),
            considerations::pushing(),
            Consideration::new(Input::EnemiesNearTarget, 0.0, 2.0, Curve::Linear).inverted(),
            considerations::near(180.0),
            considerations::health_above(0.5),
            considerations::personality(),
            considerations::cooldown(30.0),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Raid,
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

/// [A296 items 4 and 5] What the switches did (the bench's tally): raids offered early by `mods.behind_open` (before the play's
/// own `after_s`), regroup stops by `mods.raid_regroup`, those a mate came to, those that waited the whole `wait_s`.
/// [fix-team `mods.raid_approach`] ... and the approaches chosen among the human routes, or round the container.
pub(crate) mod raid_counts {
    #[cfg(test)]
    use std::sync::atomic::{AtomicU64, Ordering};

    #[cfg(test)]
    static COUNTS: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];

    pub(super) enum Count {
        #[expect(dead_code, reason = "a column of the bench's line, zero since the rule it counted is gone")]
        EarlyOffered,
        RegroupStop,
        #[cfg_attr(not(test), expect(dead_code, reason = "only the tests and the bench make it"))]
        RegroupMate,
        #[cfg_attr(not(test), expect(dead_code, reason = "only the tests and the bench make it"))]
        RegroupTimedOut,
        ApproachRoute,
        ApproachRing,
        /// [fix-team raid re-plan] The approach priced again on the way.
        Repriced,
        /// Another approach taken by the margin.
        Switched,
        /// Another approach taken at once, the lane having turned bad.
        SwitchedLane,
    }

    #[cfg(test)]
    pub(super) fn count(what: Count) {
        COUNTS[what as usize].fetch_add(1, Ordering::Relaxed);
    }

    #[cfg(not(test))]
    pub(super) fn count(_: Count) {}

    #[cfg(test)]
    pub(crate) fn counts() -> [u64; 9] {
        [0, 1, 2, 3, 4, 5, 6, 7, 8].map(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

fn is_push_taker(cx: &Ctx, target: TargetRef) -> bool {
    cx.tuning.mods.push.is_some()
        && matches!(
            cx.team.orders.push.role(cx.me.place),
            Some(crate::v026g::bots::push::Role::Taker(t)) if t.play() == (PlayKind::Raid, target)
        )
}

fn push_has_live_mate(cx: &Ctx) -> bool {
    cx.team
        .orders.push
        .members()
        .into_iter()
        .any(|m| m != cx.me.place && cx.view.place(m).is_some_and(|p| p.alive))
}

fn push_gathering(cx: &Ctx, target: TargetRef) -> bool {
    cx.tuning.mods.push.is_some()
        && matches!(
            &cx.team.orders.push,
            crate::v026g::bots::push::Push::Gather { target: pt, taker, .. }
                if *taker == cx.me.place && pt.play() == (PlayKind::Raid, target)
        )
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if !cx.view.objective().has_items() || cx.view.objective().carries(cx.me) {
        return;
    }
    let elapsed = cx.view.total_s - cx.view.time_left_s;
    let Some(theirs) = cx.view.containers.iter().find(|c| !c.is_of(cx.me.side)) else {
        return;
    };
    if theirs.batteries == 0 {
        return;
    }
    let target = TargetRef::Container(theirs.id);
    let push_taker = is_push_taker(cx, target);
    // An active Push taker bypasses `after_s` so early deficits can mount a container push.
    if !push_taker && elapsed < cx.num(n::AFTER_S) {
        return;
    }
    out.extend(raid_candidate(cx, target, u32::from(theirs.id)));
    // Behind late: a second bot raids too (holding gains nothing then). [A296 item 5] Behind with the
    // regroup: the second slot too, a mate for the stop.
    let call = cx.tuning.mods.raid_regroup.is_some() && cx.sig.score_gap.is_some_and(|gap| gap <= -1.0);
    // [fix-team push, second taker] The push's two takers on their container: one a slot.
    let push_pair = cx.push_takers(target) >= 2;
    if (call || push_pair || cx.sig.behind_late() >= cx.num(n::PAIR_BEHIND)) && theirs.batteries >= 1 {
        out.extend(raid_candidate(cx, target, 0x100 | u32::from(theirs.id)));
    }
}

/// The raid at their container `target` on `slot`: scored by all its
/// considerations to be taken; once it runs, committed while it is
/// healthy and their container is not `guarded`, with the window it was
/// taken in left out (their dead, none known by their container).
///
/// Why (PROVEN, 2026-10-23): a raid's candidate held only while the
/// window it was taken in held, and the walk there takes 15-60 s. Live
/// (2026-10-20..23) 11,387 raids ran a median of 4.5 s and 43 stole; the
/// commander replaced them (Roam, Buddy, Collect, ...) as soon as a second
/// enemy was known within 25 m of their container or their dead came
/// back; a raid rarely ended by its own steps. In the stand-in's whole
/// matches 372 of 469 raids left were no candidate any more, 42 more
/// fell under the keep bar. Committed (real maps, 8 maps, 4v4 and 7v7,
/// 5 seeds, 600 s): raids that came within 2 m 10 -> 32, raid steals
/// 10 -> 30 (battery cheat on: 8 -> 23); 30 of the 32 that came within
/// 2 m stole. The stand-in field still gives none: its defenders stand by
/// their container (3 or more within 25 m most of the time) and their
/// spawn is 7 m from it.
fn raid_candidate(cx: &Ctx, target: TargetRef, slot: u32) -> Option<Candidate> {
    let running = matches!(cx.bot.current, Some((PlayKind::Raid, t, _)) if t == target);
    let push_grouped = is_push_taker(cx, target) && push_has_live_mate(cx);
    // [fix-team push `mods.push`] In a push the guard is counted net of the bot's group (`Ctx::push_net`), for the score and the
    // running raid's `guarded` test alike; while the push has live mates its taker is not zeroed by 2+ defenders or cooldown.
    let net = cx.point_of(target).and_then(|at| cx.push_net(target, at));
    let committed = running
        && cx.point_of(target).is_some_and(|at| {
            let near = if push_grouped {
                0.0
            } else {
                net.unwrap_or_else(|| cx.enemies_near(at, cx.num(n::GUARD_M)) as f32)
            };
            near < cx.num(n::GUARDED)
        });
    if committed {
        let given: &[(Input, f32)] = if push_grouped {
            &[
                (Input::EnemiesDead, 1.0),
                (Input::EnemiesNearTarget, 0.0),
                (Input::SinceLast, 30.0),
            ]
        } else {
            &[(Input::EnemiesDead, 1.0), (Input::EnemiesNearTarget, 0.0)]
        };
        cx.candidate_given(PlayKind::Raid, target, Some(slot), given)
    } else if push_grouped {
        cx.candidate_given(
            PlayKind::Raid,
            target,
            Some(slot),
            &[(Input::EnemiesNearTarget, 0.0), (Input::SinceLast, 30.0)],
        )
    } else if let Some(net) = net {
        cx.candidate_given(PlayKind::Raid, target, Some(slot), &[(Input::EnemiesNearTarget, net)])
    } else {
        cx.candidate(PlayKind::Raid, target, Some(slot))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    Approach,
    /// [fix-team `mods.raid_approach`] On its chosen approach: to `points[next]`, the last its gather point; there it regroups
    /// (`mods.raid_regroup`) or goes in. `priced`: when it was last priced ([fix-team `mods.raid_replan`]).
    Via { points: Vec<Vec3>, next: usize, priced: u32, route: Option<usize> },
    /// Active Push taker staged at the gather/approach ring while `Push::Gather` waits for escorts.
    PushGather,
    /// [A296 item 5, `mods.raid_regroup`] Stopped short of their container for a teammate to come, to `until`.
    Regroup { until: u32 },
    /// In after a regroup (or with no mate to wait for): no second stop.
    GoIn,
    Take { tries: u8, last_use: u32, arrived: Option<u32> },
}

pub(super) fn start(target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    match (cx.tuning.mods.raid_approach, cx.point_of(target)) {
        (Some(rule), Some(container)) => match approach(cx, container, &rule, rng) {
            Some((route, points)) => State::Via { points, next: 0, priced: cx.now, route },
            None => State::Approach,
        },
        _ => State::Approach,
    }
}

/// [fix-team `mods.raid_approach`] The way's risk by what the team knows (an influence map priced along the way, Mark's
/// threat maps; Killzone 3's squads path round the danger): each `sample_m` of the way weighs the known enemies within
/// `enemy_m` (its own senses and callouts, fading over `known_s`), the team's deaths within `death_m` (the losses, fading
/// over their 120 s), and the enemy humans' recent lanes within `lane_m` (`HumanLanes`, their own decay), each at most 1.
fn way_risk(cx: &Ctx, way: &[Vec3], rule: &crate::v026g::bots::tuning::RaidApproach) -> f32 {
    let known_ms = rule.known_s * 1000.0;
    let enemies: Vec<(Vec3, f32)> = cx
        .memory
        .tracks()
        .iter()
        .filter_map(|t| t.own)
        .filter_map(|(at, time)| {
            let age = cx.now.saturating_sub(time) as f32;
            (age < known_ms).then(|| (at, 1.0 - age / known_ms))
        })
        .collect();
    let keep = crate::v026g::bots::know::LOSS_KEEP_MS as f32;
    let deaths: Vec<(Vec3, f32)> = cx
        .team
        .combat.losses
        .iter()
        .filter(|l| l.time <= cx.now)
        .map(|l| (l.at, (1.0 - (cx.now - l.time) as f32 / keep).max(0.0)))
        .collect();
    let lanes: Vec<(Vec3, f32)> =
        cx.team.enemies.humans.humans.iter().flat_map(|h| h.cells.iter().map(|c| (c.at, c.count_at(cx.now).min(1.0)))).collect();
    let near = |p: Vec3, sources: &[(Vec3, f32)], reach: f32| -> f32 {
        sources.iter().map(|&(at, w)| w * (1.0 - at.distance_xz(p) / reach).max(0.0)).sum::<f32>().min(1.0)
    };
    let mut risk = 0.0;
    for leg in way.windows(2) {
        let (a, b) = (leg[0], leg[1]);
        let steps = (a.distance_xz(b) / rule.sample_m).ceil().max(1.0) as usize;
        for k in 1..=steps {
            let p = a + (b - a) * (k as f32 / steps as f32);
            risk += (near(p, &enemies, rule.enemy_m) + near(p, &deaths, rule.death_m) + near(p, &lanes, rule.lane_m)) * rule.sample_m;
        }
    }
    risk
}

/// [fix-team `mods.raid_approach`] The approach to the container at `container` that the team's knowledge covers least (the
/// owner's "the less protected flank, or a path the enemies weren't using"), as the points to walk before the container, the
/// last the gather point: among the side's human routes that pass within `route_near_m` of the container (a real lane, from
/// the route's point nearest the bot to its point nearest the container) where there are any, else among `bearings` points
/// round the container at `stage_m` (the regroup's ring) on a floor the bot can go to. Each priced as its length plus
/// `risk_m` times its risk ([`way_risk`]) over the whole way, the last leg to the container included. None: no approach.
fn role_danger_weight(cx: &Ctx) -> f32 {
    let p = cx.bot.personality;
    if p.name == "rusher" || p.push >= 1.3 {
        0.40
    } else if p.name == "flanker" || p.sneak >= 1.2 {
        1.65
    } else if p.name == "support" || p.support >= 1.2 {
        1.35
    } else {
        1.0
    }
}

/// Role-weighted decayed per-region `enemy_danger` cost along approach waypoints.
fn route_danger_cost(cx: &Ctx, points: &[Vec3], rule: &crate::v026g::bots::tuning::RaidApproach) -> f32 {
    if cx.team.combat.region_field.enemy_danger.is_empty() || points.is_empty() {
        return 0.0;
    }
    let grid = &cx.tactics.world.grid;
    let regions = cx.tactics.regions();
    let mut sum = 0.0_f32;
    let mut peak = 0.0_f32;
    let mut count = 0u32;
    let mut last: Option<u32> = None;
    for &p in points {
        let Some(node) = grid.locate(p, 3.0) else {
            continue;
        };
        let r = regions.of(node);
        if last == Some(r) {
            continue;
        }
        last = Some(r);
        let d = cx.team.region_danger(r);
        sum += d;
        peak = peak.max(d);
        count += 1;
    }
    if count == 0 {
        return 0.0;
    }
    let combined = 0.5 * (sum / count as f32) + 0.5 * peak;
    rule.risk_m * 4.0 * role_danger_weight(cx) * combined
}

fn entry_point(points: &[Vec3], container: Vec3) -> Option<Vec3> {
    points
        .iter()
        .rev()
        .find(|p| p.distance_xz(container) >= 5.0)
        .copied()
        .or_else(|| points.last().copied())
        .filter(|p| p.distance_xz(container) >= 5.0)
}

fn teammate_raider_entries(cx: &Ctx, container: Vec3, rule: &crate::v026g::bots::tuning::RaidApproach) -> Vec<Vec3> {
    let mut entries: Vec<Vec3> = cx
        .team
        .running.raiders
        .iter()
        .filter(|&&(who, pt)| who != cx.me.place && pt.distance_xz(container) >= 5.0)
        .map(|&(_, pt)| pt)
        .collect();
    for claim in cx.team.claims_of_others(cx.me.place, cx.now) {
        if Some(claim.who) != cx.bot.partner
            && claim.at.distance_xz(container) >= 5.0
            && claim.at.distance_xz(container) <= rule.route_near_m.max(rule.stage_m)
        {
            entries.push(claim.at);
        }
    }
    if let Some(side) = cx.bot.map_side {
        for (route_idx, route) in cx.tactics.routes_of(side).enumerate() {
            let claimed = cx
                .team
                .route_claims_of_others(cx.me.place, side, route_idx, cx.now, 15_000)
                .any(|c| Some(c.who) != cx.bot.partner && cx.view.mates_of(cx.me.scope()).any(|p| p.place == c.who && p.alive));
            if !claimed {
                continue;
            }
            if let Some(gather) = (0..route.points.len())
                .min_by(|&a, &b| route.points[a].distance_xz(container).total_cmp(&route.points[b].distance_xz(container)))
                .filter(|&i| route.points[i].distance_xz(container) <= rule.route_near_m)
                && let Some(pt) = entry_point(&route.points[..=gather], container)
            {
                entries.push(pt);
            }
        }
    }
    entries
}

struct ChosenApproach {
    cost: f32,
    route: Option<usize>,
    points: Vec<Vec3>,
    kind: raid_counts::Count,
}

fn approach(cx: &Ctx, container: Vec3, rule: &crate::v026g::bots::tuning::RaidApproach, rng: &mut Rng) -> Option<(Option<usize>, Vec<Vec3>)> {
    let best = choose_approach(cx, container, rule, Some(rng))?;
    raid_counts::count(best.kind);
    Some((best.route, best.points))
}

/// [fix-team `mods.raid_approach`] The price of walking `points` (an approach's points, the last its gather point) from the bot
/// to the container: the bot's path distance to the first point (as `Input::PathDist`), the approach's own legs and the last
/// leg to the container, `risk_m` times the whole way's risk ([`way_risk`]), plus the role-weighted `RegionField` danger along
/// waypoints. One price for an approach chosen at the start and for one priced again on the way ([`replan`]).
fn price(cx: &Ctx, container: Vec3, rule: &crate::v026g::bots::tuning::RaidApproach, points: &[Vec3]) -> f32 {
    let way: Vec<Vec3> = std::iter::once(cx.me.feet).chain(points.iter().copied()).chain(std::iter::once(container)).collect();
    let length = cx.path_dist(points[0]) + way[1..].windows(2).map(|w| w[0].distance_xz(w[1])).sum::<f32>();
    length + rule.risk_m * way_risk(cx, &way, rule) + route_danger_cost(cx, points, rule)
}

/// [fix-team `mods.raid_approach`] The cheapest approach from where the bot is ([`approach`]'s candidates, [`price`]).
fn cheapest(cx: &Ctx, container: Vec3, rule: &crate::v026g::bots::tuning::RaidApproach) -> Option<ChosenApproach> {
    choose_approach(cx, container, rule, None)
}

/// Choose a raid approach from where the bot stands: when `rng` is `Some`, performs a
/// deterministic-seeded weighted pick across up to [`RAID_DIVERSIFY_TOP_K`] low-risk route
/// candidates (favoring `Steal | Flank | Sneak` routes, 3.0x penalizing teammate-claimed lanes,
/// and 2.0x penalizing entry bearings within 45 deg of teammate raiders); when `rng` is `None`
/// (`replan`), returns the strictly lowest-priced candidate.
fn choose_approach(
    cx: &Ctx,
    container: Vec3,
    rule: &crate::v026g::bots::tuning::RaidApproach,
    rng: Option<&mut Rng>,
) -> Option<ChosenApproach> {
    let feet = cx.me.feet;
    let mate_entries = teammate_raider_entries(cx, container, rule);
    let bearing_penalty = |pts: &[Vec3]| -> f32 {
        let Some(my_entry) = entry_point(pts, container) else {
            return 1.0;
        };
        let my_b = super::super::pincer::bearing_in(my_entry, container);
        let overlap = mate_entries.iter().any(|&me| {
            super::super::pincer::apart_deg(my_b, super::super::pincer::bearing_in(me, container)) < 45.0
        });
        if overlap { RAID_BEARING_OVERLAP_PENALTY } else { 1.0 }
    };
    let mut route_candidates: Vec<(f32, f32, usize, bool, Vec<Vec3>)> = cx
        .bot
        .map_side
        .into_iter()
        .flat_map(|side| cx.tactics.routes_of(side).enumerate().map(move |(idx, r)| (side, idx, r)))
        .filter_map(|(side, route_idx, route)| {
            let d = |i: usize| route.points[i].distance_xz(container);
            let gather = (0..route.points.len())
                .min_by(|&a, &b| d(a).total_cmp(&d(b)))
                .filter(|&i| d(i) <= rule.route_near_m)?;
            let is_flank = route.has_any_role(RAID_FLANK_ROLES);
            let points: Vec<Vec3> = if is_flank {
                // Preserve outward flanking arcs: join at the nearest forward-or-lateral waypoint
                // (like Roam) instead of stripping waypoints farther from the container than `feet`.
                let nearest = (0..=gather).min_by(|&a, &b| {
                    route.points[a]
                        .distance_xz(feet)
                        .total_cmp(&route.points[b].distance_xz(feet))
                })?;
                let floor = cx.tactics.progress_at(feet, side) - RAID_FLANK_BEHIND_TOL;
                let start = (nearest..=gather)
                    .find(|&i| cx.tactics.progress_at(route.points[i], side) >= floor)
                    .unwrap_or(nearest);
                route.points[start..=gather].to_vec()
            } else {
                let from = (0..route.points.len()).min_by(|&a, &b| {
                    route.points[a]
                        .distance_xz(feet)
                        .total_cmp(&route.points[b].distance_xz(feet))
                })?;
                // [review of #2195] Never back first: the route's points farther from the container than the bot are left out.
                let ahead = feet.distance_xz(container);
                (from <= gather).then(|| {
                    route.points[from..=gather]
                        .iter()
                        .copied()
                        .skip_while(|p| p.distance_xz(container) > ahead)
                        .collect()
                })?
            };
            let raw_len = points.len();
            let points: Vec<Vec3> = points
                .into_iter()
                .filter(|&p| {
                    cx.tactics
                        .world
                        .grid
                        .locate(p, 3.0)
                        .is_some_and(|node| {
                            cx.tactics.walkable(node)
                                && cx.tactics.allowed(node, cx.now, Some(side), true)
                        })
                })
                .collect();
            if points.is_empty() || !points.last().is_some_and(|&g| cx.can_go_into_base(g)) {
                return None;
            }
            let raw_cost = price(cx, container, rule, &points);
            let standing: Vec<_> = cx
                .view
                .mates_of(cx.me.scope())
                .filter(|p| {
                    p.alive
                        && p.place != cx.me.place
                        && Some(p.place) != cx.bot.partner
                        && p.feet.distance_xz(feet) > 15.0
                        && points.iter().any(|&wp| wp.distance_xz(p.feet) < 20.0)
                })
                .map(|p| p.place)
                .collect();
            let fresh = cx
                .team
                .route_claims_of_others(cx.me.place, side, route_idx, cx.now, 15_000)
                .filter(|c| {
                    Some(c.who) != cx.bot.partner
                        && !standing.contains(&c.who)
                        && cx.view.mates_of(cx.me.scope()).any(|p| p.place == c.who && p.alive)
                })
                .count();
            let mates = standing.len() + fresh;
            let role_mult = if is_flank { RAID_FLANK_COST_BONUS } else { 1.0 };
            let hazard_mult = if points.len() < raw_len
                || !points.iter().all(|&p| cx.tactics.fine_goal(p, cx.now, Some(side)))
            {
                1.15
            } else {
                1.0
            };
            let claim_mult = if mates > 0 {
                RAID_ROUTE_CLAIM_PENALTY.powi(mates as i32)
            } else {
                1.0
            };
            let eff_cost = raw_cost * role_mult * hazard_mult * claim_mult * bearing_penalty(&points);
            Some((eff_cost, raw_cost, route_idx, is_flank, points))
        })
        .collect();
    if !route_candidates.is_empty() {
        if let Some(rng) = rng {
            route_candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
            let best_eff = route_candidates[0].0.max(1.0);
            let pool: Vec<_> = route_candidates
                .into_iter()
                .take(RAID_DIVERSIFY_TOP_K)
                .filter(|c| c.0 <= best_eff * RAID_DIVERSIFY_BAND)
                .collect();
            let weights: Vec<f32> = pool
                .iter()
                .map(|c| (best_eff / c.0.max(1.0)).powi(2))
                .collect();
            let total: f32 = weights.iter().sum();
            let mut pick_rng = Rng::new(
                rng.next_u64()
                    ^ (cx.me.place as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    ^ u64::from(cx.now / 1_000),
            );
            let mut draw = pick_rng.unit() * total;
            let chosen_idx = weights
                .iter()
                .position(|&w| {
                    draw -= w;
                    w > 0.0 && draw < 0.0
                })
                .unwrap_or(0);
            let (_, raw_cost, route_idx, is_flank, points) = pool.into_iter().nth(chosen_idx)?;
            log::debug!(
                "raid: bot {} picked route {} (flank={}, raw_cost={:.1}, pool={}) at {} ms",
                cx.me.place,
                route_idx,
                is_flank,
                raw_cost,
                weights.len(),
                cx.now
            );
            return Some(ChosenApproach {
                cost: raw_cost,
                route: Some(route_idx),
                points,
                kind: raid_counts::Count::ApproachRoute,
            });
        }
        let (_, raw_cost, route_idx, _, points) = route_candidates
            .into_iter()
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)))?;
        return Some(ChosenApproach {
            cost: raw_cost,
            route: Some(route_idx),
            points,
            kind: raid_counts::Count::ApproachRoute,
        });
    }
    // The ring's points round the container (none where no floor the bot can go to), by bearing; none for a bot already
    // inside the ring (going out to it would be going back).
    let ring = || -> Vec<Vec<Vec3>> {
        if feet.distance_xz(container) <= rule.stage_m {
            return Vec::new();
        }
        let grid = &cx.tactics.world.grid;
        let n = usize::from(rule.bearings);
        let points: Vec<Option<Vec3>> = (0..n)
            .map(|k| {
                let yaw = std::f32::consts::TAU * k as f32 / n as f32;
                let p = container + Vec3::new(yaw.cos() * rule.stage_m, 0.0, yaw.sin() * rule.stage_m);
                let floor = grid.position(grid.locate(p, 3.0)?);
                cx.can_go_into_base(floor).then_some(floor)
            })
            .collect();
        // [review of #2195] The bot comes onto the ring at its point nearest the bot and walks round it to the gather point,
        // the shorter way, never across the container.
        let Some(entry) = (0..n).filter(|&k| points[k].is_some()).min_by(|&a, &b| {
            let d = |k: usize| points[k].map_or(f32::INFINITY, |p| p.distance_xz(feet));
            d(a).total_cmp(&d(b))
        }) else {
            return Vec::new();
        };
        (0..n)
            .filter(|&g| points[g].is_some())
            .map(|g| {
                let forward = (g + n - entry) % n;
                let steps: Vec<usize> =
                    if forward <= n / 2 { (0..=forward).map(|i| (entry + i) % n).collect() } else { (0..=n - forward).map(|i| (entry + n - i) % n).collect() };
                steps.into_iter().filter_map(|k| points[k]).collect()
            })
            .collect()
    };
    let (cost, points) = ring()
        .into_iter()
        .map(|p| (price(cx, container, rule, &p) * bearing_penalty(&p), p))
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(ChosenApproach {
        cost,
        route: None,
        points,
        kind: raid_counts::Count::ApproachRing,
    })
}

/// [fix-team `mods.raid_replan`] Whether the lane of the way `way` turned bad since `since`: an enemy the team's own senses put
/// within `enemy_m` of it, or a team death within `death_m` of it, both after `since` (Killzone 3's influence map counts the
/// enemies and the recent deaths).
fn lane_turned(cx: &Ctx, way: &[Vec3], since: u32, rule: &crate::v026g::bots::tuning::RaidApproach) -> bool {
    let near = |p: Vec3, reach: f32| way.windows(2).any(|w| crate::v026g::bots::team::to_segment(p, w[0], w[1]) <= reach);
    let enemy = cx.memory.tracks().iter().filter_map(|t| t.own).any(|(at, time)| time > since && near(at, rule.enemy_m));
    let death = cx.team.combat.losses.iter().any(|l| l.time > since && l.time <= cx.now && near(l.at, rule.death_m));
    enemy || death
}

/// [fix-team `mods.raid_replan`] The approach on the way: priced again every `every_s` or at once when its lane turned bad
/// ([`lane_turned`]), never within `lock_m` of its gather point; another approach from where the bot is taken when it costs at
/// most `1 - margin` of what is left of this one (any cheaper one when the lane turned bad). True when it switched.
fn replan(cx: &Ctx, container: Vec3, points: &mut Vec<Vec3>, next: &mut usize, priced: &mut u32, route: &mut Option<usize>) -> bool {
    let (Some(rule), Some(again)) = (cx.tuning.mods.raid_approach, cx.tuning.mods.raid_replan) else {
        return false;
    };
    let (Some(rest), Some(&gather)) = (points.get(*next..).filter(|r| !r.is_empty()), points.last()) else {
        return false;
    };
    if cx.me.feet.distance_xz(gather) <= again.lock_m {
        return false;
    }
    let way: Vec<Vec3> = std::iter::once(cx.me.feet).chain(rest.iter().copied()).chain(std::iter::once(container)).collect();
    let turned = lane_turned(cx, &way, *priced, &rule);
    if !turned && cx.now < priced.saturating_add((again.every_s * 1000.0) as u32) {
        return false;
    }
    *priced = cx.now;
    raid_counts::count(raid_counts::Count::Repriced);
    let left = price(cx, container, &rule, rest);
    let Some(best) = cheapest(cx, container, &rule) else {
        return false;
    };
    let margin = if turned { 0.0 } else { again.margin };
    if best.cost < left * (1.0 - margin) && best.points != rest {
        raid_counts::count(if turned { raid_counts::Count::SwitchedLane } else { raid_counts::Count::Switched });
        (*points, *next, *route) = (best.points, 0, best.route);
        return true;
    }
    false
}

fn on_disjoint_prong(cx: &Ctx, at: Vec3, stage_m: f32) -> bool {
    let my_bearing = super::super::pincer::bearing_in(cx.me.feet, at);
    let call_m = cx.tuning.mods.raid_regroup.map_or(50.0, |r| r.call_m);
    let check_pt = |pt: Vec3| {
        pt.distance_xz(at) >= 5.0
            && super::super::pincer::apart_deg(my_bearing, super::super::pincer::bearing_in(pt, at)) >= 45.0
    };
    cx.team.running.raiders.iter().any(|&(who, pt)| who != cx.me.place && check_pt(pt))
        || cx.view.mates_of(cx.me.scope()).any(|p| {
            p.place != cx.me.place
                && p.alive
                && p.feet.distance_xz(cx.me.feet) <= call_m
                && p.feet.distance_xz(at) <= stage_m + 35.0
                && check_pt(p.feet)
        })
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let num = |number| cx.num(number);
    if cx.me.carried.battery().is_some() {
        return Step::Done("took one; home with it");
    }
    if let Some((_, _, started)) = cx.bot.current
        && cx.now > started + (num(n::GIVE_UP_S) * 1000.0) as u32
    {
        return Step::Failed("took too long");
    }
    let Some(at) = cx.point_of(target) else {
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
    if count == 0 {
        return Step::Done("their container is empty");
    }
    let gathering = push_gathering(cx, target);
    let push_committed = is_push_taker(cx, target) && !gathering;
    let stage_m = cx
        .tuning
        .mods
        .raid_regroup
        .map(|r| r.stage_m)
        .or_else(|| cx.tuning.mods.raid_approach.map(|a| a.stage_m))
        .unwrap_or(40.0);
    if matches!(state, State::PushGather) {
        if gathering {
            return Step::Continue(Intent::stay().crouched().looking(Look::At(at)));
        }
        log::debug!(
            "raid: bot {} advances from push gather toward {:?} at {} ms",
            cx.me.place,
            target,
            cx.now
        );
        *state = State::GoIn;
    }
    // [fix-team `mods.raid_approach`] Its chosen approach first; at its gather point the push gather, regroup (or in).
    if let State::Via { points, next, priced, route } = state {
        let reach = num(n::REACH_M);
        while *next < points.len() {
            let p = points[*next];
            if cx.me.feet.distance_xz(p) <= reach {
                *next += 1;
            } else if cx
                .tactics
                .world
                .grid
                .locate(p, 3.0)
                .is_some_and(|node| !cx.tactics.allowed(node, cx.now, cx.bot.map_side, true))
            {
                log::debug!(
                    "raid: bot {} skipping hazard waypoint {}/{} ({:.1}, {:.1}, {:.1}) at {} ms",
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
        replan(cx, at, points, next, priced, route);
        if let Some(&p) = points.get(*next) {
            return Step::Continue(Intent::to(p, cx.pace_toward(p)).within(reach * 0.7).into_base());
        }
        if gathering {
            log::debug!(
                "raid: bot {} stages at approach gather point for push on {:?} at {} ms",
                cx.me.place,
                target,
                cx.now
            );
            *state = State::PushGather;
            return Step::Continue(Intent::stay().crouched().looking(Look::At(at)));
        }
        if push_committed {
            *state = State::GoIn;
        } else {
            let mate_by = |m: f32| {
                cx.view
                    .mates_of(cx.me.scope())
                    .any(|p| p.place != cx.me.place && p.alive && p.feet.distance_xz(cx.me.feet) <= m)
            };
            *state = match cx.tuning.mods.raid_regroup {
                Some(rule)
                    if mate_by(rule.call_m)
                        && !mate_by(rule.mate_m)
                        && !on_disjoint_prong(cx, at, stage_m) =>
                {
                    raid_counts::count(raid_counts::Count::RegroupStop);
                    State::Regroup { until: cx.now + (rule.wait_s * 1000.0) as u32 }
                }
                _ => State::GoIn,
            };
        }
    }
    // Active Push taker stages at the gather ring while `Push::Gather` waits for escorts.
    if gathering && matches!(state, State::Approach | State::GoIn) {
        let d = cx.me.feet.distance_xz(at);
        if d <= stage_m {
            log::debug!(
                "raid: bot {} stages {:.1} m from {:?} for push gather at {} ms",
                cx.me.place,
                d,
                target,
                cx.now
            );
            *state = State::PushGather;
            return Step::Continue(Intent::stay().crouched().looking(Look::At(at)));
        }
    }
    // [A296 item 5] First within the stage ring with a teammate coming: wait for him there.
    if !gathering
        && !push_committed
        && let Some(rule) = cx.tuning.mods.raid_regroup
    {
        let d = cx.me.feet.distance_xz(at);
        let mate_by = |m: f32| {
            cx.view
                .mates_of(cx.me.scope())
                .any(|p| p.place != cx.me.place && p.alive && p.feet.distance_xz(cx.me.feet) <= m)
        };
        match *state {
            State::Approach if d <= rule.stage_m => {
                *state = if mate_by(rule.call_m)
                    && !mate_by(rule.mate_m)
                    && !on_disjoint_prong(cx, at, stage_m)
                {
                    #[cfg(test)]
                    raid_counts::count(raid_counts::Count::RegroupStop);
                    State::Regroup { until: cx.now + (rule.wait_s * 1000.0) as u32 }
                } else {
                    State::GoIn
                };
            }
            State::Regroup { until }
                if cx.now >= until || mate_by(rule.mate_m) || on_disjoint_prong(cx, at, stage_m) =>
            {
                #[cfg(test)]
                raid_counts::count(if mate_by(rule.mate_m) { raid_counts::Count::RegroupMate } else { raid_counts::Count::RegroupTimedOut });
                *state = State::GoIn;
            }
            _ => {}
        }
        if matches!(state, State::Regroup { .. }) {
            return Step::Continue(Intent::stay().crouched().looking(Look::At(at)));
        }
    }
    match state {
        State::Approach | State::GoIn => {
            let d = cx.me.feet.distance_xz(at);
            if d <= num(n::REACH_M) {
                *state = State::Take {
                    tries: 0,
                    last_use: 0,
                    arrived: None,
                };
                return Step::Continue(Intent::stay().crouched().looking(Look::use_box(at)).into_base());
            }
            let pace = if !push_committed && d < num(n::SNEAK_M) {
                Pace::Sneak
            } else {
                cx.pace_toward(at)
            };
            Step::Continue(
                Intent::to(at, pace)
                    .within(num(n::REACH_M) * 0.7)
                    .into_base(),
            )
        }
        State::PushGather | State::Regroup { .. } | State::Via { .. } => {
            Step::Continue(Intent::stay().crouched().looking(Look::At(at)))
        }
        State::Take { tries, last_use, arrived } => {
            if *tries >= num(n::TRIES) as u8 {
                return Step::Failed("took nothing: blocked");
            }
            let (mut intent, ready) =
                container_steal_intent(cx, target, at, num(n::USE_NEAR_M), arrived);
            if ready && cx.now >= *last_use + (num(n::USE_EVERY_S) * 1000.0) as u32 {
                *tries += 1;
                *last_use = cx.now;
                intent = intent.pressing(key::USE);
            }
            Step::Continue(intent)
        }
    }
}

/// Settle timeout (ms) before pressing `key::USE` if the bot's view has not yet finished
/// turning onto `Look::Use(aim)` (mirrors `Collect::PutIn`).
const USE_SETTLE_MS: u32 = 350;

/// Build the positioning and aim intent for taking a battery out of an enemy container and
/// report whether the bot is in valid `key::USE` reach and aimed/settled (mirroring
/// `Collect::PutIn`).
///
/// On real maps where the container has `use_shapes`, checks `use_press` from the bot's live
/// `cx.me.eye()` first, stands up in place if crouched and standing eye reaches, and otherwise
/// walks briskly (`Pace::Walk`, `within(0.25)`) to the nearest valid standing (or crouched)
/// `UseStand`. On synthetic test maps without `use_shapes`, falls back to the `use_near_m`
/// distance check from `cx.me.eye()` against the box center.
pub(super) fn container_steal_intent(
    cx: &Ctx,
    target: TargetRef,
    at: Vec3,
    use_near_m: f32,
    arrived: &mut Option<u32>,
) -> (Intent, bool) {
    let container_id = match target {
        TargetRef::Container(id) => Some(id),
        _ => None,
    };
    let has_use_shapes = container_id.is_some_and(|id| {
        cx.tactics
            .world
            .map
            .containers
            .iter()
            .any(|c| c.id == i32::from(id) && !c.use_shapes.is_empty())
    });
    if has_use_shapes
        && let Some(id) = container_id
    {
        if let Some(aim) = cx.use_press(cx.me.eye(), id) {
            let keep_crouched = cx.me.crouched()
                && cx.use_press(view::still_eye(cx.me.feet, true), id).is_some();
            let mut intent = Intent::stay().looking(Look::Use(aim)).into_base();
            if keep_crouched {
                intent = intent.crouched();
            }
            let since = *arrived.get_or_insert(cx.now);
            let ready =
                super::collect::aimed_at(cx, aim) || cx.now >= since.saturating_add(USE_SETTLE_MS);
            return (intent, ready);
        }
        if cx.me.crouched()
            && let Some(aim) = cx.use_press(view::still_eye(cx.me.feet, false), id)
        {
            *arrived = None;
            return (Intent::stay().looking(Look::Use(aim)).into_base(), false);
        }
        *arrived = None;
        let intent = if let Some(stand) = cx.nearest_use_stand(id, UsePose::Standing, &[]) {
            Intent::to(stand.feet, Pace::Walk)
                .within(0.25)
                .looking(Look::Use(stand.aim))
                .into_base()
        } else if let Some(stand) = cx.nearest_use_stand(id, UsePose::Crouched, &[]) {
            Intent::to(stand.feet, Pace::Walk)
                .within(0.25)
                .crouched()
                .looking(Look::Use(stand.aim))
                .into_base()
        } else {
            Intent::to(at, Pace::Walk)
                .within(0.4)
                .looking(Look::use_box(at))
                .into_base()
        };
        return (intent, false);
    }
    let in_reach = (at + Vec3::new(0.0, 1.0, 0.0) - cx.me.eye()).length() <= use_near_m;
    if in_reach {
        arrived.get_or_insert(cx.now);
        (Intent::stay().crouched().looking(Look::use_box(at)).into_base(), true)
    } else {
        *arrived = None;
        (
            Intent::to(at, Pace::Walk)
                .within(0.4)
                .looking(Look::use_box(at))
                .into_base(),
            false,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::objective::{Mode, TeamMode};

    /// Bot 0 at (40, 0, 30); the enemy's container (68, 0, 30) holds 3;
    /// enemies 1 and 3, `dead` of them dead.
    fn raid(dead: usize) -> Scenario {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(40.0, 0.0, 30.0));
        s.enemy(1, 1, Vec3::new(80.0, 0.0, 70.0), None);
        s.enemy(3, 1, Vec3::new(85.0, 0.0, 75.0), None);
        for p in [1, 3].into_iter().take(dead) {
            s.view.places[p].alive = false;
        }
        s.container_count(1, 3);
        s.signals();
        // The straight way (the approach's own test sets it).
        s.tuning.mods.raid_approach = None;
        s
    }

    /// [fix-team `mods.raid_approach`] With no human route, the gather point is the ring point round the container the team's
    /// knowledge covers least: a known enemy east of the container pushes it off the east; it walks there, then goes in.
    #[test]
    fn a_raider_gathers_on_the_approach_its_team_knows_least_covered() {
        use crate::v026g::bots::tuning::RaidApproach;
        let at = Vec3::new(68.0, 0.0, 30.0);
        let target = TargetRef::Container(1);
        let mut rng = Rng::new(1);
        let mut s = raid(2);
        s.tuning.mods.raid_approach = Some(RaidApproach::default());
        s.tuning.mods.raid_regroup = None;
        // A known enemy (heard) 25 m east of their container; the raider 63 m west of it, outside the ring.
        s.enemy(5, 1, Vec3::new(93.0, 0.0, 30.0), Some(Source::Heard));
        s.view.places[0].feet = Vec3::new(5.0, 0.0, 30.0);
        let mut state = start(target, &s.cx(0), &mut rng);
        let State::Via { points, next: 0, .. } = &state else { panic!("{state:?}") };
        let points = points.clone();
        let gather = *points.last().unwrap();
        assert!(points.iter().all(|p| (p.distance_xz(at) - 40.0).abs() < 3.5), "round the ring: {points:?}");
        assert!(gather.x < at.x, "away from the known enemy's side: {gather:?}");
        // It walks its points in turn, never across the container; at the last, it goes in.
        for &p in &points {
            let Step::Continue(intent) = step(&mut state, target, &s.cx(0), &mut rng) else { panic!("{state:?}") };
            assert!(matches!(intent.go, Go::To { at: q, .. } if q == p), "{intent:?}");
            s.view.places[0].feet = p;
        }
        let _ = step(&mut state, target, &s.cx(0), &mut rng);
        assert_eq!(state, State::GoIn);
        // Already inside the ring: no ring approach (it would walk back out), the straight way.
        s.view.places[0].feet = Vec3::new(40.0, 0.0, 30.0);
        assert_eq!(start(target, &s.cx(0), &mut rng), State::Approach);
    }

    /// [fix-team `mods.raid_replan`] On the way the approach is priced again every `every_s`: a much dearer one (a detour) is
    /// left for the cheapest from where the bot is; before `every_s` it is kept. A death on the lane makes the pricing due at once.
    #[test]
    fn a_raider_prices_its_approach_again_on_the_way() {
        use crate::v026g::bots::tuning::{RaidApproach, RaidReplan};
        let target = TargetRef::Container(1);
        let mut rng = Rng::new(1);
        let mut s = raid(2);
        s.tuning.mods.raid_approach = Some(RaidApproach::default());
        s.tuning.mods.raid_replan = Some(RaidReplan::default());
        s.tuning.mods.raid_regroup = None;
        s.view.places[0].feet = Vec3::new(5.0, 0.0, 30.0);
        let t0 = s.view.clock;
        // A detour: far north, then a gather point north of the container, 40 m off it.
        let detour = vec![Vec3::new(5.0, 0.0, 90.0), Vec3::new(68.0, 0.0, 90.0), Vec3::new(68.0, 0.0, 70.0)];
        let mut state = State::Via { points: detour.clone(), next: 0, priced: t0, route: None };
        s.view.clock = t0 + 500;
        let _ = step(&mut state, target, &s.cx(0), &mut rng);
        assert!(matches!(&state, State::Via { points, priced, .. } if *points == detour && *priced == t0), "kept before every_s: {state:?}");
        s.view.clock = t0 + 2_000;
        let _ = step(&mut state, target, &s.cx(0), &mut rng);
        let State::Via { points, next: 0, priced, .. } = &state else { panic!("{state:?}") };
        assert_ne!(*points, detour, "the detour left");
        assert_eq!(*priced, t0 + 2_000);
        // A team death on the lane since: priced at once, before `every_s`.
        let first = points[0];
        s.view.clock = t0 + 2_300;
        s.team.combat.losses.push(crate::v026g::bots::know::Loss { at: first, time: s.view.clock, spawner: None });
        let _ = step(&mut state, target, &s.cx(0), &mut rng);
        assert!(matches!(&state, State::Via { priced, .. } if *priced == t0 + 2_300), "{state:?}");
    }

    /// [fix-team push `mods.push`] Three defenders known by their container: the taker of the team's push on it, with three
    /// members of the push by it, is offered the raid (the guard net of its group is 0); with no push, or its mates not in the
    /// push, or the switch off, it is not.
    #[test]
    fn a_pushing_group_counts_the_guard_net_of_its_own() {
        use crate::v026g::bots::push::{Push, Target};
        let mut s = raid(2);
        s.tuning.mods.push = Some(crate::v026g::bots::tuning::PushRule::default());
        s.time_left(100.0).points(0, 2);
        for (p, x) in [(5, 66.0), (7, 70.0), (9, 68.0)] {
            s.enemy(p, 1, Vec3::new(x, 0.0, 36.0), Some(Source::Heard));
        }
        for (p, z) in [(2, 26.0), (4, 30.0), (6, 34.0)] {
            s.bot(p, 0, Vec3::new(38.0, 0.0, z));
        }
        let raid_offered = |s: &Scenario| raids(s).iter().any(|c| c.kind == PlayKind::Raid);
        assert!(!raid_offered(&s), "no push: the guard of 3 scores it 0");
        let target = Target::Container { id: 1, at: Vec3::new(68.0, 0.0, 30.0), batteries: 1 };
        s.team.orders.push = Push::Commit { target, taker: 0, escorts: vec![2, 4, 6], short_since: None, second: None };
        assert!(raid_offered(&s), "a push of 4: the net guard is 0");
        s.team.orders.push = Push::Commit { target, taker: 0, escorts: vec![], short_since: None, second: None };
        assert!(!raid_offered(&s), "its mates not in the push: the defenders alone");
        s.team.orders.push = Push::Commit { target, taker: 0, escorts: vec![2, 4, 6], short_since: None, second: None };
        s.tuning.mods.push = None;
        assert!(!raid_offered(&s), "off: the defenders alone");
    }

    /// [fix-team push, second taker] The push's taker on their container, holding three, with a second taker on it: both raid
    /// slots are offered (one each); with no second taker, one.
    #[test]
    fn a_push_with_a_second_taker_offers_the_second_raid_slot() {
        use crate::v026g::bots::push::{Push, Second, Target};
        let mut s = raid(2);
        s.tuning.mods.push = Some(crate::v026g::bots::tuning::PushRule::default());
        s.time_left(400.0).points(0, 1);
        s.bot(2, 0, Vec3::new(42.0, 0.0, 30.0));
        let slots = |s: &Scenario| raids(s).iter().filter(|c| c.kind == PlayKind::Raid).count();
        let target = Target::Container { id: 1, at: Vec3::new(68.0, 0.0, 30.0), batteries: 3 };
        s.team.orders.push = Push::Commit { target, taker: 0, escorts: vec![], short_since: None, second: None };
        assert_eq!(slots(&s), 1);
        s.team.orders.push = Push::Commit { target, taker: 0, escorts: vec![], short_since: None, second: Some(Second { place: 2, target }) };
        assert_eq!(slots(&s), 2);
    }

    fn raids(s: &Scenario) -> Vec<Candidate> {
        let mut out = Vec::new();
        candidates(&s.cx(0), &mut out);
        out
    }

    /// Far behind late in the match a second bot raids (a second slot),
    /// whenever their container holds one or more; not when level or empty.
    #[test]
    fn a_team_far_behind_late_sends_two_raiders() {
        let slots = |s: &Scenario| raids(s).iter().map(|c| c.slot).collect::<Vec<_>>();
        let mut s = raid(1);
        s.time_left(100.0).points(0, 3);
        let two = slots(&s);
        assert_eq!(two.len(), 2, "{two:?}");
        assert_ne!(two[0], two[1]);
        s.container_count(1, 1);
        assert_eq!(slots(&s).len(), 2, "paired raid allowed even with one battery in their container");
        s.container_count(1, 0);
        assert!(slots(&s).is_empty(), "empty container offers no raid");
        let mut s = raid(1);
        s.time_left(100.0).points(3, 3);
        assert_eq!(slots(&s).len(), 1);
    }

    /// [mods.raid_regroup.call] A team one point behind with the regroup on offers the raid's second slot (a mate for the
    /// stop); level, one slot.
    #[test]
    fn a_team_behind_calls_a_second_raider_with_the_regroup() {
        use crate::v026g::bots::tuning::RaidRegroup;
        let slots = |ours: u32, theirs: u32| {
            let mut s = raid(1);
            s.points(ours, theirs);
            s.tuning.mods.raid_regroup = Some(RaidRegroup::default());
            raids(&s).len()
        };
        assert_eq!(slots(0, 1), 2, "behind: a mate called");
        assert_eq!(slots(1, 1), 1, "level");
    }

    /// [mods.raid_regroup] Within the stage ring with a teammate 30 m off: it stops, crouched, looking at their container, until
    /// he comes within 12 m (or the wait ends), then goes in; with nobody near it goes in at once; off, no stop.
    #[test]
    fn a_raider_waits_for_a_teammate_short_of_their_container() {
        use crate::v026g::bots::tuning::RaidRegroup;
        let at = Vec3::new(68.0, 0.0, 30.0);
        let staged = |mate: Option<Vec3>, on: bool| {
            let mut s = raid(1);
            s.bot(0, 0, Vec3::new(35.0, 0.0, 30.0));
            if let Some(m) = mate {
                s.bot(2, 0, m);
            }
            s.tuning.mods.raid_regroup = on.then(RaidRegroup::default);
            s
        };
        let target = TargetRef::Container(1);
        let mut rng = Rng::new(1);
        // A mate 30 m behind: a stop.
        let s = staged(Some(Vec3::new(5.0, 0.0, 30.0)), true);
        let mut state = start(target, &s.cx(0), &mut rng);
        let Step::Continue(intent) = step(&mut state, target, &s.cx(0), &mut rng) else { panic!("{state:?}") };
        assert!(matches!(state, State::Regroup { .. }), "{state:?}");
        assert!(matches!(intent.go, Go::Stay) && intent.crouch && matches!(intent.look, Look::At(p) if p == at), "{intent:?}");
        // He comes within 12 m: in.
        let s = staged(Some(Vec3::new(28.0, 0.0, 30.0)), true);
        let _ = step(&mut state, target, &s.cx(0), &mut rng);
        assert_eq!(state, State::GoIn);
        // Alone: in at once; off: no stop.
        for (mate, on) in [(None, true), (Some(Vec3::new(5.0, 0.0, 30.0)), false)] {
            let s = staged(mate, on);
            let mut state = start(target, &s.cx(0), &mut rng);
            let Step::Continue(intent) = step(&mut state, target, &s.cx(0), &mut rng) else { panic!("{state:?}") };
            assert!(!matches!(state, State::Regroup { .. }), "{state:?}");
            assert!(matches!(intent.go, Go::To { .. }), "{intent:?}");
        }
    }

    #[test]
    fn a_raid_wants_batteries_there_the_enemy_thinned_and_their_container_clear() {
        let one_dead = raids(&raid(1));
        assert_eq!(one_dead.len(), 1);
        assert_eq!(one_dead[0].target, TargetRef::Container(1));
        // None of them dead: a raid is a fifth as good (a team behind
        // pushes anyway, `considerations::pushing`).
        let none_dead = raids(&raid(0));
        assert!(
            none_dead[0].score.get() < one_dead[0].score.get() * 0.5,
            "none of them dead"
        );
        // A team behind on points raids more, and holds less.
        let mut even = raid(1);
        even.mods.aggression = 0.5;
        let mut behind = raid(1);
        behind.mods.aggression = 1.0;
        assert!(raids(&behind)[0].score.get() > raids(&even)[0].score.get() * 1.1);
        let holding = crate::v026g::bots::plays::considerations::holding();
        let at = |aggression: f32| holding.eval(aggression).get();
        assert!(at(1.0) < at(0.5) * 0.6 && at(0.5) < at(0.0));
        assert!(raids(&raid(2))[0].score.get() >= one_dead[0].score.get());
        // An enemy known by their container: much less.
        let mut s = raid(1);
        s.enemy(3, 1, Vec3::new(70.0, 0.0, 31.0), Some(Source::Seen));
        let guarded = raids(&s);
        assert!(guarded.is_empty() || guarded[0].score.get() < one_dead[0].score.get() * 0.7);
        // Empty, or too early, or a carrier: none.
        let mut s = raid(1);
        s.container_count(1, 0);
        assert!(raids(&s).is_empty());
        let mut s = raid(1);
        s.view.time_left_s = s.view.total_s - 60.0;
        assert!(raids(&s).is_empty());
        let mut s = raid(1);
        s.view.places[0].carried = Carried::Battery(0);
        assert!(raids(&s).is_empty());
        // Never in Team Deathmatch.
        let mut s = raid(1);
        s.view.mode = Mode::Teams(TeamMode::TeamDeathmatch);
        assert!(raids(&s).is_empty());
    }

    #[test]
    fn it_goes_there_takes_one_and_is_done_once_it_carries() {
        let mut s = raid(1);
        let steps = s.run(0, PlayKind::Raid, TargetRef::Container(1), 30, 250, 5.0);
        let used = steps
            .iter()
            .any(|s| matches!(s, Step::Continue(i) if i.press & key::USE != 0));
        assert!(used, "{steps:?}");
        assert!(matches!(steps.last(), Some(Step::Continue(_))), "{steps:?}");
        s.view.places[0].carried = Carried::Battery(2);
        let steps = s.run(0, PlayKind::Raid, TargetRef::Container(1), 2, 250, 5.0);
        assert_eq!(steps[0], Step::Done("took one; home with it"));
        // A carrier's next play brings it home.
        assert_eq!(s.candidates(0)[0].kind, PlayKind::Collect);
    }

    #[test]
    fn take_step_in_sets_into_base() {
        let mut s = raid(1);
        let box_at = Vec3::new(68.0, 0.0, 30.0);
        // Scenario::field container has half.x = 1.0, so 3.2 m from center is beyond use_ray_m (1.8 m).
        s.view.places[0].feet = box_at - Vec3::new(3.2, 0.0, 0.0);
        let mut rng = Rng::new(1);
        let mut state = State::Take { tries: 0, last_use: 0, arrived: None };
        let Step::Continue(intent) = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert!(
            matches!(intent.go, Go::To { within_m, .. } if (within_m - 0.25).abs() < 1e-4),
            "must walk to stand with tight 0.25 m arrival: {intent:?}"
        );
        assert_eq!(intent.pace, Pace::Walk, "step-in walks briskly instead of crawling: {intent:?}");
        assert!(intent.objective, "step-in to use stand must set into_base: {intent:?}");
        assert_eq!(intent.press & key::USE, 0, "must not press USE while out of reach");
        assert_eq!(
            state,
            State::Take { tries: 0, last_use: 0, arrived: None },
            "must not burn tries while out of reach"
        );
    }

    #[test]
    fn sneak_m_is_five_metres_and_committed_push_skips_sneak() {
        use crate::v026g::bots::push::{Push, Target};
        let box_at = Vec3::new(68.0, 0.0, 30.0);
        let target = TargetRef::Container(1);
        let mut rng = Rng::new(1);

        // Solo raider at 10 m (> sneak_m = 5 m): does not sneak.
        let mut s = raid(1);
        s.view.places[0].feet = box_at - Vec3::new(10.0, 0.0, 0.0);
        let mut state = State::GoIn;
        let Step::Continue(far) = step(&mut state, target, &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_ne!(far.pace, Pace::Sneak, "10 m from container must not sneak: {far:?}");

        // Solo raider at 4 m (< sneak_m = 5 m): sneaks.
        s.view.places[0].feet = box_at - Vec3::new(4.0, 0.0, 0.0);
        let Step::Continue(near) = step(&mut state, target, &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_eq!(near.pace, Pace::Sneak, "4 m from container sneaks when not in committed push: {near:?}");

        // Committed Push taker at 4 m: skips sneak and keeps full push pace.
        s.tuning.mods.push = Some(crate::v026g::bots::tuning::PushRule::default());
        let push_target = Target::Container { id: 1, at: box_at, batteries: 3 };
        s.team.orders.push = Push::Commit {
            target: push_target,
            taker: 0,
            escorts: vec![2],
            short_since: None,
            second: None,
        };
        let Step::Continue(push_near) = step(&mut state, target, &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_ne!(
            push_near.pace,
            Pace::Sneak,
            "committed Push taker must skip sneak even within 5 m: {push_near:?}"
        );
    }

    #[test]
    fn take_guards_use_tries_out_of_reach_for_synthetic_and_use_shapes() {
        let box_at = Vec3::new(68.0, 0.0, 30.0);
        let target = TargetRef::Container(1);
        let mut rng = Rng::new(1);

        // 1. Synthetic map (no use_shapes): repeated ticks out of reach never burn tries or fail.
        let mut s = raid(1);
        s.tactics = crate::v026g::bots::tactics::Tactics::new(
            crate::v026g::bots::tactics::tests::field_with(|_| {}),
            1.0,
        );
        s.view.places[0].feet = box_at - Vec3::new(1.9, 0.0, 0.0);
        let mut state = State::Take { tries: 0, last_use: 0, arrived: None };
        for _ in 0..6 {
            s.view.clock += 2_000;
            let Step::Continue(intent) = step(&mut state, target, &s.cx(0), &mut rng) else {
                panic!("out-of-reach Take must not fail: {state:?}");
            };
            assert_eq!(intent.pace, Pace::Walk);
            assert_eq!(intent.press & key::USE, 0);
            assert_eq!(state, State::Take { tries: 0, last_use: 0, arrived: None });
        }
        // Step inside use_near_m: stays crouched and presses USE.
        s.view.places[0].feet = box_at - Vec3::new(1.2, 0.0, 0.0);
        s.view.clock += 2_000;
        let Step::Continue(in_reach) = step(&mut state, target, &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_eq!(in_reach.go, Go::Stay);
        assert!(in_reach.crouch);
        assert_ne!(in_reach.press & key::USE, 0);
        assert!(matches!(state, State::Take { tries: 1, arrived: Some(_), .. }), "{state:?}");

        // 2. Real map geometry with use_shapes: uses live cx.me.eye(), settle/aimed_at gate,
        //    and Pace::Walk stand walk when out of reach.
        let mut s = raid(1);
        s.tactics = crate::v026g::bots::tactics::Tactics::new(
            crate::v026g::bots::tactics::tests::field_with(|map| {
                map.containers.push(mapdata::Container {
                    position: box_at,
                    team: 1,
                    id: 1,
                    use_shapes: vec![mapdata::Shape {
                        kind: mapdata::ShapeKind::Box,
                        center: box_at + Vec3::new(0.0, 1.0, 0.0),
                        rotation: mapdata::Rotation::IDENTITY,
                        half: Vec3::new(0.4, 0.5, 0.4),
                    }],
                });
            }),
            1.0,
        );
        // Out of use_press reach: walks briskly (Pace::Walk, within 0.25) to a stand with into_base.
        s.view.places[0].feet = box_at - Vec3::new(2.5, 0.0, 0.0);
        let mut state = State::Take { tries: 0, last_use: 0, arrived: None };
        let Step::Continue(approach_stand) = step(&mut state, target, &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert!(
            matches!(approach_stand.go, Go::To { within_m, .. } if (within_m - 0.25).abs() < 1e-4),
            "{approach_stand:?}"
        );
        assert_eq!(approach_stand.pace, Pace::Walk);
        assert!(approach_stand.objective);
        assert_eq!(approach_stand.press & key::USE, 0);
        assert_eq!(state, State::Take { tries: 0, last_use: 0, arrived: None });

        // Inside crouched use_press reach while facing away (yaw = PI): waits for view settle,
        // keeps crouch, does not fire USE on arrival tick, then fires USE after USE_SETTLE_MS.
        s.view.places[0].feet = box_at - Vec3::new(1.0, 0.0, 0.0);
        s.view.places[0].keys |= key::CROUCH;
        s.view.places[0].yaw = std::f32::consts::PI;
        let t_arrive = s.view.clock;
        let Step::Continue(settling) = step(&mut state, target, &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_eq!(settling.go, Go::Stay);
        assert!(settling.crouch, "stays crouched when crouched eye reaches box: {settling:?}");
        assert!(matches!(settling.look, Look::Use(_)), "{settling:?}");
        assert_eq!(settling.press & key::USE, 0, "must wait for view aim/settle before USE");
        assert_eq!(state, State::Take { tries: 0, last_use: 0, arrived: Some(t_arrive) });

        s.view.clock = t_arrive + USE_SETTLE_MS;
        let Step::Continue(settled_use) = step(&mut state, target, &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_eq!(settled_use.go, Go::Stay);
        assert!(settled_use.crouch);
        assert_ne!(settled_use.press & key::USE, 0, "presses USE once USE_SETTLE_MS elapses");
        assert!(matches!(state, State::Take { tries: 1, .. }), "{state:?}");

        // 3. Elevated use_shapes reachable only standing (not crouched):
        //    while crouched, stands up in place WITHOUT pressing USE on that tick; once standing
        //    and aimed, presses USE immediately (no 350 ms wait needed when aimed_at is true).
        let mut s = raid(1);
        s.tactics = crate::v026g::bots::tactics::Tactics::new(
            crate::v026g::bots::tactics::tests::field_with(|map| {
                map.containers.push(mapdata::Container {
                    position: box_at,
                    team: 1,
                    id: 1,
                    use_shapes: vec![mapdata::Shape {
                        kind: mapdata::ShapeKind::Box,
                        center: box_at + Vec3::new(0.0, 3.30, 0.0),
                        rotation: mapdata::Rotation::IDENTITY,
                        half: Vec3::new(0.4, 0.2, 0.4),
                    }],
                });
            }),
            1.0,
        );
        s.view.places[0].feet = box_at - Vec3::new(0.6, 0.0, 0.0);
        s.view.places[0].keys |= key::CROUCH;
        assert!(s.cx(0).use_press(s.cx(0).me.eye(), 1).is_none());
        let aim_standing = s
            .cx(0)
            .use_press(view::still_eye(s.view.places[0].feet, false), 1)
            .expect("standing eye reaches elevated box");
        let mut state = State::Take { tries: 0, last_use: 0, arrived: None };
        let Step::Continue(stand_up) = step(&mut state, target, &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_eq!(stand_up.go, Go::Stay);
        assert!(!stand_up.crouch, "must stand up in place when only standing eye reaches: {stand_up:?}");
        assert!(matches!(stand_up.look, Look::Use(_)), "{stand_up:?}");
        assert_eq!(stand_up.press & key::USE, 0, "must not press USE while still crouched");
        assert_eq!(state, State::Take { tries: 0, last_use: 0, arrived: None });

        // Next tick: bot is now standing and looking at `aim_standing` -> presses USE immediately.
        s.view.places[0].keys &= !key::CROUCH;
        let eye = s.view.places[0].eye();
        let d = aim_standing - eye;
        s.view.places[0].yaw = crate::v026g::bots::kin::yaw_of([d.x, d.z]);
        s.view.places[0].pitch = d.y.atan2(d.x.hypot(d.z));
        let Step::Continue(standing_use) = step(&mut state, target, &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_eq!(standing_use.go, Go::Stay);
        assert!(!standing_use.crouch);
        assert!(matches!(standing_use.look, Look::Use(_)));
        assert_ne!(standing_use.press & key::USE, 0, "presses USE immediately once standing and aimed");
        assert!(matches!(state, State::Take { tries: 1, arrived: Some(_), .. }), "{state:?}");
    }

    #[test]
    fn push_taker_is_exempt_from_after_s_and_enemies_near_target_and_stages_in_gather() {
        use crate::v026g::bots::push::{Push, Target};
        let mut s = raid(0);
        s.tuning.mods.push = Some(crate::v026g::bots::tuning::PushRule::default());
        // Early in the match (< after_s = 120 s) with 3 defenders at their container and escorts still far away.
        s.time_left(s.view.total_s - 60.0).points(0, 2);
        s.bot(2, 0, Vec3::new(5.0, 0.0, 30.0));
        s.bot(4, 0, Vec3::new(8.0, 0.0, 32.0));
        for (p, x) in [(5, 66.0), (7, 70.0), (9, 68.0)] {
            s.enemy(p, 1, Vec3::new(x, 0.0, 34.0), Some(Source::Heard));
        }
        assert!(raids(&s).is_empty(), "without active push: blocked by after_s and 3 defenders");
        let target = Target::Container { id: 1, at: Vec3::new(68.0, 0.0, 30.0), batteries: 1 };
        s.team.orders.push = Push::Gather { target, taker: 0, escorts: vec![2, 4], since: 0 };
        assert!(
            raids(&s).iter().any(|c| c.kind == PlayKind::Raid),
            "push taker in Gather bypasses after_s and EnemiesNearTarget even before escorts arrive"
        );
        // Inside staging ring during Push::Gather: taker stages in PushGather instead of solo-rushing box.
        let mut rng = Rng::new(1);
        let mut state = start(TargetRef::Container(1), &s.cx(0), &mut rng);
        let Step::Continue(staged) = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_eq!(state, State::PushGather);
        assert_eq!(staged.go, Go::Stay, "staged during Push::Gather: {staged:?}");
        // Once Push commits, taker advances toward the enemy container.
        s.team.orders.push = Push::Commit { target, taker: 0, escorts: vec![2, 4], short_since: None, second: None };
        let Step::Continue(go_in) = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_eq!(state, State::GoIn);
        assert!(matches!(go_in.go, Go::To { .. }), "advances on Push::Commit: {go_in:?}");
    }

    #[test]
    fn steal_flank_route_keeps_outward_waypoints_and_diversifies_across_top_safe_routes() {
        use crate::v026g::bots::routes::HumanRoute;
        use crate::v026g::bots::tuning::RaidApproach;
        let target = TargetRef::Container(1);
        let container = Vec3::new(68.0, 0.0, 30.0);

        // 1. Outward flanking arc: bot at (30, 0, 20) (dist to container = 39.3 m).
        // First waypoint (30, 0, 5) is farther from container (45.5 m > 39.3 m) laterally,
        // before curving along z = 5 into (55, 0, 12).
        let make_arc = |roles: Vec<RouteRole>| {
            let mut s = raid(2);
            s.tuning.mods.raid_approach = Some(RaidApproach::default());
            s.tuning.mods.raid_regroup = None;
            s.view.places[0].feet = Vec3::new(30.0, 0.0, 20.0);
            s.tactics.set_routes(vec![HumanRoute {
                team: 0,
                lives: 20,
                reward: 2.0,
                fight: 1.0,
                battery: 0.5,
                points: vec![
                    Vec3::new(30.0, 0.0, 5.0),
                    Vec3::new(45.0, 0.0, 5.0),
                    Vec3::new(50.0, 0.0, 14.0),
                ],
                roles,
                ..Default::default()
            }]);
            s
        };
        assert!(Vec3::new(30.0, 0.0, 5.0).distance_xz(container) > Vec3::new(30.0, 0.0, 20.0).distance_xz(container));
        let s_flank = make_arc(vec![RouteRole::Steal, RouteRole::Flank]);
        let State::Via { points: flank_pts, .. } = start(target, &s_flank.cx(0), &mut Rng::new(7)) else {
            panic!("expected Via state");
        };
        assert!(
            flank_pts[0].distance_xz(Vec3::new(30.0, 0.0, 5.0)) < 1.0,
            "Steal/Flank route must keep outward lateral waypoint: {flank_pts:?}"
        );
        let s_plain = make_arc(vec![]);
        let State::Via { points: plain_pts, .. } = start(target, &s_plain.cx(0), &mut Rng::new(7)) else {
            panic!("expected Via state");
        };
        assert!(
            plain_pts[0].distance_xz(Vec3::new(30.0, 0.0, 5.0)) > 5.0,
            "untagged route keeps monotonic strip: {plain_pts:?}"
        );

        // 2. Diversification across 3 safe routes (center + north flank + south steal) across seeds.
        let mut s = raid(2);
        s.tuning.mods.raid_approach = Some(RaidApproach::default());
        s.tuning.mods.raid_regroup = None;
        s.view.places[0].feet = Vec3::new(10.0, 0.0, 20.0);
        let mk = |roles: Vec<RouteRole>, z: f32| HumanRoute {
            team: 0,
            lives: 20,
            reward: 2.0,
            fight: 1.0,
            battery: 0.5,
            points: vec![
                Vec3::new(25.0, 0.0, z),
                Vec3::new(38.0, 0.0, z),
                Vec3::new(50.0, 0.0, z),
            ],
            roles,
            ..Default::default()
        };
        s.tactics.set_routes(vec![
            mk(vec![], 22.0),
            mk(vec![RouteRole::Flank], 34.0),
            mk(vec![RouteRole::Steal], 6.0),
        ]);
        let (mut north, mut mid, mut south) = (0usize, 0usize, 0usize);
        for seed in 0..120 {
            let State::Via { points, .. } = start(target, &s.cx(0), &mut Rng::new(seed)) else {
                panic!("expected Via state");
            };
            let z = points[0].z;
            if z > 28.0 {
                north += 1;
            } else if z < 12.0 {
                south += 1;
            } else {
                mid += 1;
            }
        }
        assert!(
            north > 15 && south > 15 && mid > 5,
            "raids should diversify across top safe routes: north={north} mid={mid} south={south}"
        );
        assert!(
            north + south > mid,
            "Steal/Flank routes should be preferred over plain center route: north={north} south={south} mid={mid}"
        );
    }

    #[test]
    fn via_skips_waypoint_inside_active_hazard() {
        use crate::v026g::bots::anomalies::Control;
        use crate::v026g::bots::hazards::Activity;
        let target = TargetRef::Container(1);
        let hazard_at = Vec3::new(35.0, 0.0, 30.0);
        let safe_next = Vec3::new(52.0, 0.0, 30.0);
        let mut s = raid(2);
        s.tactics = crate::v026g::bots::tactics::Tactics::new(
            crate::v026g::bots::tactics::tests::field_with(|map| {
                map.zones.push(mapdata::Zone {
                    kind: mapdata::ZoneKind::Damage,
                    name: "raid_zone".into(),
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
        s.view.places[0].feet = Vec3::new(10.0, 0.0, 30.0);
        s.view.clock = 12_000;
        let mut state = State::Via {
            points: vec![hazard_at, safe_next],
            next: 0,
            priced: 12_000,
            route: None,
        };
        let mut rng = Rng::new(1);
        let Step::Continue(intent) = step(&mut state, target, &s.cx(0), &mut rng) else {
            panic!("expected continue");
        };
        assert!(
            matches!(intent.go, Go::To { at, .. } if at.distance_xz(safe_next) < 0.1),
            "active hazard waypoint must be skipped in Raid::Via: {intent:?}"
        );
    }

    #[test]
    fn region_danger_and_route_claims_drive_role_weighted_two_prong_raids() {
        use crate::v026g::bots::know::Loss;
        use crate::v026g::bots::routes::HumanRoute;
        use crate::v026g::bots::tuning::RaidApproach;

        let target = TargetRef::Container(1);
        let box_at = Vec3::new(68.0, 0.0, 30.0);
        let mk_route = |z: f32| HumanRoute {
            team: 0,
            lives: 20,
            reward: 1.0,
            fight: 1.0,
            battery: 0.5,
            points: vec![
                Vec3::new(25.0, 0.0, z),
                Vec3::new(38.0, 0.0, z),
                Vec3::new(50.0, 0.0, z),
            ],
            ..Default::default()
        };
        let setup = |personality: usize| {
            let mut s = raid(2);
            s.personality = personality;
            s.tuning.mods.raid_approach = Some(RaidApproach::default());
            s.tuning.mods.raid_regroup = None;
            s.view.places[0].feet = Vec3::new(15.0, 0.0, 15.0);
            // Distinct north (z=36) and south (z=6) prongs, both ending at x=50 outside enemy spawn area (>20 m).
            s.tactics.set_routes(vec![mk_route(36.0), mk_route(6.0)]);
            s
        };
        let pick_north_share = |s: &Scenario, n: u64| {
            let mut north = 0usize;
            for seed in 0..n {
                let State::Via { points, route, .. } = start(target, &s.cx(0), &mut Rng::new(seed)) else {
                    panic!("expected Via state");
                };
                assert!(route.is_some());
                if points[0].z > 20.0 {
                    north += 1;
                }
            }
            north
        };

        // 1. Expose route claim from Running::Raid::Via.
        let base_s = setup(0);
        let via = start(target, &base_s.cx(0), &mut Rng::new(1));
        assert!(matches!(via, State::Via { route: Some(_), .. }));
        let running = crate::v026g::bots::plays::Running::Raid(via);
        assert!(running.route_claim().is_some());

        // 2. Role-weighted RegionField danger on North route pushes Flanker away while Rusher weights danger lighter.
        let mut flanker_s = setup(0); // personality 0 = flanker
        let mut rusher_s = setup(2); // personality 2 = rusher
        let now = flanker_s.view.clock;
        let north_losses = vec![
            Loss { at: Vec3::new(38.0, 0.0, 36.0), time: now - 500, spawner: None },
            Loss { at: Vec3::new(50.0, 0.0, 36.0), time: now - 400, spawner: None },
        ];
        let north_hits = [
            (Vec3::new(38.0, 0.0, 36.0), now - 300),
            (Vec3::new(50.0, 0.0, 36.0), now - 200),
            (Vec3::new(25.0, 0.0, 36.0), now - 100),
        ];
        flanker_s.team.combat.region_field.update(&flanker_s.tactics, now, &[], &[], &north_losses, &north_hits);
        rusher_s.team.combat.region_field.update(&rusher_s.tactics, now, &[], &[], &north_losses, &north_hits);

        let flanker_north = pick_north_share(&flanker_s, 100);
        let rusher_north = pick_north_share(&rusher_s, 100);
        assert!(flanker_north < 25, "flanker avoids deadly North region_field: {flanker_north}/100");
        assert!(rusher_north > flanker_north, "rusher weights danger lighter ({rusher_north}) vs flanker ({flanker_north})");

        // 3. Teammate route claim + raider entry within 45 deg steers Bot 0 onto alternate route.
        let mut split_s = setup(2);
        split_s.bot(4, 0, Vec3::new(35.0, 0.0, 36.0));
        split_s.team.claim_route(4, 0, 0, now - 500, now);
        split_s.team.running.raiders = vec![(4, Vec3::new(50.0, 0.0, 36.0))];
        let with_mate_north = pick_north_share(&split_s, 100);
        assert!(with_mate_north < 15, "teammate claiming route 0 pushes Bot 0 to route 1: {with_mate_north}/100");

        // 4. Disjoint prong skips raid_regroup while same-side approach triggers Regroup.
        let mut regroup_s = raid(1);
        regroup_s.tuning.mods.raid_regroup = Some(crate::v026g::bots::tuning::RaidRegroup::default());
        regroup_s.view.places[0].feet = Vec3::new(68.0, 0.0, 2.0); // bearing -90 deg into container (68, 30)
        // Mate 2 at (35, 30) -> bearing 0 deg (>= 45 deg apart, distance 43.2 <= call_m 50, > mate_m 12).
        regroup_s.bot(2, 0, Vec3::new(35.0, 0.0, 30.0));
        regroup_s.team.running.raiders = vec![(2, Vec3::new(35.0, 0.0, 30.0))];
        let mut st_disjoint = State::Approach;
        let _ = step(&mut st_disjoint, target, &regroup_s.cx(0), &mut Rng::new(1));
        assert_eq!(st_disjoint, State::GoIn, "disjoint >=45 deg prong skips Regroup");

        // Same prong: Mate 2 directly along South line (68, 2 -> 68, -5? Use container West prong!).
        regroup_s.view.places[0].feet = Vec3::new(40.0, 0.0, 30.0); // bearing 0 deg
        regroup_s.view.places[2].feet = Vec3::new(10.0, 0.0, 30.0); // same bearing 0 deg, 30 m away
        regroup_s.team.running.raiders = vec![(2, Vec3::new(10.0, 0.0, 30.0))];
        let _ = box_at;
        let mut st_same = State::Approach;
        let _ = step(&mut st_same, target, &regroup_s.cx(0), &mut Rng::new(1));
        assert!(matches!(st_same, State::Regroup { .. }), "same-prong mate triggers Regroup: {st_same:?}");
    }
}
