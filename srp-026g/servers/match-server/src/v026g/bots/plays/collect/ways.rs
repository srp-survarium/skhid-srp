//! The ways of a collect by the routes humans took: out to a battery or a spawner round the known dangers
//! (`way_out_approach`), and home with the battery (`way_home`).

use super::super::{Ctx, Rng, Vec3};
use super::n;

/// Route roles eligible for outgoing flank/stealth approaches to mid/far or contested batteries.
const APPROACH_ROLES: &[crate::v026g::bots::routes::RouteRole] = &[
    crate::v026g::bots::routes::RouteRole::Flank,
    crate::v026g::bots::routes::RouteRole::Attack,
    crate::v026g::bots::routes::RouteRole::Steal,
    crate::v026g::bots::routes::RouteRole::Sneak,
];
/// Minimum direct distance (m) to consider an outgoing route approach (short grabs stay direct).
pub(in super::super) const APPROACH_MIN_M: f32 = 35.0;
/// Minimum map progress (0..1 from own base) to diversify outgoing approaches even without seen enemies.
const APPROACH_PROGRESS_MIN: f32 = 0.42;
/// Max distance (m) from a route waypoint to the battery/spawner to qualify as an approach.
pub(in super::super) const APPROACH_GOAL_M: f32 = 30.0;
/// Maximum total path detour ratio for outgoing approach routes.
pub(super) const APPROACH_DETOUR: f32 = 1.45;
/// Maximum number of intermediate waypoints walked before closing onto the battery/spawner.
pub(in super::super) const APPROACH_MAX_WP: usize = 3;
/// Distance (m) from the battery/spawner at which `State::Approach` hands off directly to `Fetch`/`Search`.
pub(in super::super) const APPROACH_CLOSE_M: f32 = 18.0;
/// Minimum cosine of the XZ angle between `me -> wp` and `me -> goal` (~75.5 deg) for an
/// outgoing `Collect` approach waypoint so collectors never U-turn backward or hard-sideways.
const APPROACH_MIN_COS: f32 = 0.25;

/// Whether `wp` lies cleanly forward of `me` toward `goal` on the XZ plane (`dot > 0` and
/// `cos(angle) >= APPROACH_MIN_COS`).
pub(in super::super) fn is_forward_approach(me: Vec3, goal: Vec3, direct: f32, wp: Vec3) -> bool {
    let (vx, vz) = (wp.x - me.x, wp.z - me.z);
    let d_me = vx.hypot(vz);
    if d_me <= 1e-4 || direct <= 1e-4 {
        return false;
    }
    let dot = vx * (goal.x - me.x) + vz * (goal.z - me.z);
    dot > 0.0 && dot / (d_me * direct) >= APPROACH_MIN_COS
}

/// Route roles eligible for widened stealth/flank escape routes when bringing a battery home.
const ESCAPE_ROLES: &[crate::v026g::bots::routes::RouteRole] = &[
    crate::v026g::bots::routes::RouteRole::Steal,
    crate::v026g::bots::routes::RouteRole::Flank,
    crate::v026g::bots::routes::RouteRole::Sneak,
];
/// Widened route-entry reach (m) for `Steal | Flank | Sneak` escape routes.
const ESCAPE_ROUTE_M: f32 = 32.0;
/// Widened detour allowance for stealth escape routes or carriers deep in enemy territory.
const ESCAPE_DETOUR: f32 = 1.55;
/// Vertical storey band (m) for 3D danger separation along approach and escape legs.
const ESCAPE_FLOOR_BAND_M: f32 = 2.6;

/// Known dangers within `near` (and on the same storey) of any leg along `way`.
fn way_danger_count(way: &[Vec3], dangers: &[Vec3], near: f32) -> usize {
    dangers
        .iter()
        .filter(|&&d| {
            way.windows(2).any(|leg| {
                let (a, b) = (leg[0], leg[1]);
                let (dx, dz) = (b.x - a.x, b.z - a.z);
                let l = dx * dx + dz * dz;
                let t = if l > 0.0 {
                    (((d.x - a.x) * dx + (d.z - a.z) * dz) / l).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let leg_y = a.y + (b.y - a.y) * t;
                if d.y.is_finite()
                    && leg_y.is_finite()
                    && (d.y - leg_y).abs() > ESCAPE_FLOOR_BAND_M
                {
                    return false;
                }
                d.distance_xz(Vec3::new(a.x + dx * t, d.y, a.z + dz * t)) < near
            })
        })
        .count()
}

/// Outgoing flank/route approach waypoints to a battery or spawner at `goal`: used when `goal`
/// is at least [`APPROACH_MIN_M`] away and either has known enemy/recent-danger along the direct
/// line or lies in mid/enemy half (`progress_at >= 0.42`). Picks up to 3 clean `fine_goal`
/// waypoints from an own-side `Flank | Attack | Steal | Sneak` route passing within 30 m of
/// `goal`, within 1.45x detour and with 3D same-floor danger clearance.
pub(super) fn way_out_approach(cx: &Ctx, goal: Vec3, rng: &mut Rng) -> Vec<Vec3> {
    let Some(side) = cx.bot.map_side else {
        return Vec::new();
    };
    let me = cx.me.feet;
    let direct = me.distance_xz(goal);
    if direct < APPROACH_MIN_M {
        return Vec::new();
    }
    let near = cx.num(n::HOME_DANGER_M);
    let dangers: Vec<Vec3> = cx
        .memory
        .tracks()
        .iter()
        .map(|t| t.at)
        .chain(cx.team.danger_within(cx.now, 20_000).map(|d| d.at))
        .collect();
    let direct_danger = way_danger_count(&[me, goal], &dangers, near);
    let mid_or_enemy = cx.tactics.progress_at(goal, side) >= APPROACH_PROGRESS_MIN;
    if direct_danger == 0 && !mid_or_enemy {
        return Vec::new();
    }
    let length = |way: &[Vec3]| {
        way.windows(2)
            .map(|leg| leg[0].distance_xz(leg[1]))
            .sum::<f32>()
    };
    let max_len = direct * APPROACH_DETOUR;
    let mut candidates: Vec<(usize, f32, usize, Vec<Vec3>)> = cx
        .tactics
        .routes_of(side)
        .enumerate()
        .filter_map(|(route_idx, route)| {
            if !route.has_any_role(APPROACH_ROLES) || route.points.is_empty() {
                return None;
            }
            let points = &route.points;
            let mut valid_ends: Vec<(usize, usize)> = Vec::new();
            let mut start_i = 0usize;
            let mut start_d = points[0].distance_xz(me);
            for (end_i, &pt) in points.iter().enumerate() {
                if end_i > 0 {
                    let d_me = pt.distance_xz(me);
                    if d_me.total_cmp(&start_d).is_lt() {
                        start_i = end_i;
                        start_d = d_me;
                    }
                }
                let d_end = pt.distance_xz(goal);
                if d_end <= APPROACH_GOAL_M && d_end < direct {
                    valid_ends.push((end_i, start_i));
                }
            }
            if valid_ends.is_empty() {
                return None;
            }
            let min_start = valid_ends[0].1;
            let max_end = valid_ends[valid_ends.len() - 1].0;
            let mut valid_pts: Vec<(usize, Vec3)> = Vec::new();
            for (j, &p) in points.iter().enumerate().take(max_end + 1).skip(min_start) {
                if p.distance_xz(me) >= 8.0
                    && p.distance_xz(goal) < direct
                    && p.distance_xz(goal) >= 6.0
                    && is_forward_approach(me, goal, direct, p)
                    && cx.tactics.fine_goal(p, cx.now, Some(side))
                    && !cx.tactics.in_spawn_area(p, None)
                    && cx.can_go(p)
                {
                    valid_pts.push((j, p));
                }
            }
            if valid_pts.is_empty() {
                return None;
            }
            let mut lo = 0usize;
            let mut hi = 0usize;
            let mut best_for_route: Option<(usize, f32, Vec<Vec3>)> = None;
            for (end_i, start_i) in valid_ends {
                while lo < valid_pts.len() && valid_pts[lo].0 < start_i {
                    lo += 1;
                }
                while hi < valid_pts.len() && valid_pts[hi].0 <= end_i {
                    hi += 1;
                }
                if lo >= hi {
                    continue;
                }
                let window = &valid_pts[lo..hi];
                // Keep at most `APPROACH_MAX_WP` evenly spaced waypoints including the final approach point.
                let forward: Vec<Vec3> = if window.len() > APPROACH_MAX_WP {
                    let n = window.len();
                    (0..APPROACH_MAX_WP)
                        .map(|slot| window[slot * (n - 1) / (APPROACH_MAX_WP - 1)].1)
                        .collect()
                } else {
                    window.iter().map(|&(_, p)| p).collect()
                };
                let way: Vec<Vec3> = std::iter::once(me)
                    .chain(forward.iter().copied())
                    .chain(std::iter::once(goal))
                    .collect();
                let long = length(&way);
                if long > max_len {
                    continue;
                }
                let danger = way_danger_count(&way, &dangers, near);
                let clear = if direct_danger > 0 {
                    danger < direct_danger
                } else {
                    danger == 0
                };
                if !clear {
                    continue;
                }
                let replace = match &best_for_route {
                    None => true,
                    Some((bd, bl, _)) => (danger, long.to_bits()) < (*bd, bl.to_bits()),
                };
                if replace {
                    best_for_route = Some((danger, long, forward));
                }
            }
            best_for_route.map(|(danger, long, forward)| (danger, long, route_idx, forward))
        })
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let min_danger = candidates.iter().map(|c| c.0).min().unwrap_or(0);
    candidates.retain(|c| c.0 == min_danger);
    candidates.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)));
    let shortest = candidates[0].1.max(1.0);
    let pool: Vec<_> = candidates
        .into_iter()
        .take(3)
        .filter(|c| c.1 <= shortest * 1.25)
        .collect();
    let chosen_idx = if pool.len() > 1 {
        let weights: Vec<f32> = pool.iter().map(|c| (shortest / c.1.max(1.0)).powi(2)).collect();
        let total: f32 = weights.iter().sum();
        let mut pick_rng = Rng::new(
            rng.next_u64()
                ^ (cx.me.place as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ u64::from(cx.now / 1_000),
        );
        let mut draw = pick_rng.unit() * total;
        weights
            .iter()
            .position(|&w| {
                draw -= w;
                w > 0.0 && draw < 0.0
            })
            .unwrap_or(0)
    } else {
        0
    };
    let pool_len = pool.len();
    let (danger, long, route_idx, forward) = pool.into_iter().nth(chosen_idx).unwrap();
    log::debug!(
        "collect: bot {} chose outgoing approach route {} ({} wps, danger {}/{}, detour {:.2}x, mid={}, pool={}) at {} ms",
        cx.me.place,
        route_idx,
        forward.len(),
        danger,
        direct_danger,
        long / direct.max(1.0),
        mid_or_enemy,
        pool_len,
        cx.now
    );
    forward
}

/// A carrier's safer way home: the points, nearest the carrier first, of
/// its side's human route (`routes.rs`, walked back toward its base) that
/// passes within `home_route_m` (widened to [`ESCAPE_ROUTE_M`] for
/// `Steal | Flank | Sneak` routes) of it, when the straight way home has
/// known danger near it (enemies the bot knows of, teammates killed in the
/// last 20 s, within `home_danger_m`) or the carrier is deep in enemy
/// territory and a safe stealth escape route exists; at most `home_detour`
/// (up to [`ESCAPE_DETOUR`] for stealth/deep-enemy escapes) times as long.
/// Prefers the lowest danger, then selects with modest variety among equally
/// safe stealth escape routes. None (the straight way) otherwise.
pub(super) fn way_home(cx: &Ctx, home: Vec3, rng: &mut Rng) -> Vec<Vec3> {
    let num = |number| cx.num(number);
    let Some(side) = cx.bot.map_side else {
        return Vec::new();
    };
    let me = cx.me.feet;
    let near = num(n::HOME_DANGER_M);
    let dangers: Vec<Vec3> = cx
        .memory
        .tracks()
        .iter()
        .map(|t| t.at)
        .chain(cx.team.danger_within(cx.now, 20_000).map(|d| d.at))
        .collect();
    // Known dangers within `near` (and on the same storey) of a way through these points.
    let danger_of = |way: &[Vec3]| way_danger_count(way, &dangers, near);
    let length = |way: &[Vec3]| {
        way.windows(2)
            .map(|leg| leg[0].distance_xz(leg[1]))
            .sum::<f32>()
    };
    let direct = danger_of(&[me, home]);
    let deep_in_enemy = cx
        .view
        .containers
        .iter()
        .find(|c| c.team != cx.me.team)
        .is_some_and(|c| me.distance_xz(c.at) <= 35.0)
        || cx.tactics.progress_at(me, side) >= 0.65;
    if direct == 0 && !deep_in_enemy {
        return Vec::new();
    }
    let to_home = me.distance_xz(home);
    let base_route_m = num(n::HOME_ROUTE_M);
    let base_detour = num(n::HOME_DETOUR);
    let mut candidates: Vec<(usize, bool, f32, usize, Vec<Vec3>)> = cx
        .tactics
        .routes_of(side)
        .enumerate()
        .filter_map(|(route_idx, route)| {
            let stealth = route.has_any_role(ESCAPE_ROLES);
            if direct == 0 && !stealth {
                return None;
            }
            let route_m = if stealth {
                base_route_m.max(ESCAPE_ROUTE_M)
            } else {
                base_route_m
            };
            let detour = if stealth || deep_in_enemy {
                base_detour.max(ESCAPE_DETOUR)
            } else {
                base_detour
            };
            let most = detour * to_home;
            let points = &route.points;
            let i = (0..points.len()).min_by(|&a, &b| {
                points[a]
                    .distance_xz(me)
                    .total_cmp(&points[b].distance_xz(me))
            })?;
            if points[i].distance_xz(me) > route_m {
                return None;
            }
            // Back toward the base: the points nearer home than the bot.
            let back: Vec<Vec3> = points[..=i]
                .iter()
                .rev()
                .copied()
                .filter(|&p| p.distance_xz(home) < to_home)
                .filter(|&p| cx.tactics.fine_goal(p, cx.now, Some(side)))
                .filter(|&p| cx.can_go(p))
                .collect();
            if back.is_empty() {
                return None;
            }
            let way: Vec<Vec3> = std::iter::once(me)
                .chain(back.iter().copied())
                .chain(std::iter::once(home))
                .collect();
            let (danger, long) = (danger_of(&way), length(&way));
            let safer = if direct > 0 {
                danger < direct
            } else {
                danger == 0
            };
            (safer && long <= most).then_some((danger, stealth, long, route_idx, back))
        })
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let min_danger = candidates.iter().map(|c| c.0).min().unwrap_or(0);
    candidates.retain(|c| c.0 == min_danger);
    if candidates.iter().any(|c| c.1) {
        candidates.retain(|c| c.1);
        candidates.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.3.cmp(&b.3)));
        let shortest = candidates[0].2.max(1.0);
        let pool: Vec<_> = candidates
            .into_iter()
            .take(3)
            .filter(|c| c.2 <= shortest * 1.25)
            .collect();
        let chosen_idx = if pool.len() > 1 {
            let weights: Vec<f32> = pool.iter().map(|c| (shortest / c.2.max(1.0)).powi(2)).collect();
            let total: f32 = weights.iter().sum();
            let mut pick_rng = Rng::new(
                rng.next_u64()
                    ^ (cx.me.place as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    ^ u64::from(cx.now / 1_000),
            );
            let mut draw = pick_rng.unit() * total;
            weights
                .iter()
                .position(|&w| {
                    draw -= w;
                    w > 0.0 && draw < 0.0
                })
                .unwrap_or(0)
        } else {
            0
        };
        let pool_len = pool.len();
        let (danger, _, long, route_idx, back) = pool.into_iter().nth(chosen_idx).unwrap();
        log::debug!(
            "collect: bot {} chose stealth way_home route {} (danger {}/{}, detour {:.2}x, deep={}, pool={}) at {} ms",
            cx.me.place,
            route_idx,
            danger,
            direct,
            long / to_home.max(1.0),
            deep_in_enemy,
            pool_len,
            cx.now
        );
        return back;
    }
    candidates
        .into_iter()
        .min_by(|a, b| a.2.total_cmp(&b.2).then(a.3.cmp(&b.3)))
        .map(|(_, _, _, _, back)| back)
        .unwrap_or_default()
}
