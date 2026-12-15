//! The floors a walk starts and ends on: a goal's ([`goal_floor`]), a rest point's off a lip ([`off_lip`]), and the one under a
//! body that stands on none ([`stranded_floor`]).

use mapdata::{LinkKind, NodeId, Vec3, WalkGrid};

/// How far across a goal's floor may be from it (the drive's search for a
/// goal), as the drive always had it.
pub(super) const GOAL_REACH_M: f32 = 3.0;

/// How far above or below a goal on no floor its nearest floor may be.
/// GUESS: `WalkGrid::locate` looks from 1 m above a point to 2.5 m below it,
/// and a play's goal computed at another body's height (Buddy's, short of a
/// partner up a ramp) can be under the ramp: in 0x5d506a22 bot 14's goal was
/// 1.8-6 m under the floor its partner walked, and it stood 15 s with no
/// route; 6 m found a floor with a way for every second of it
/// (`player_bots_stuck.md` §8).
pub(super) const GOAL_RISE_M: f32 = 6.0;

/// The floor a bot plans to for a goal at `at`: the nearest at its feet
/// ([`WalkGrid::locate`]), else the nearest within [`GOAL_REACH_M`] across
/// and [`GOAL_RISE_M`] above or below (a goal in the air or under a ramp).
pub fn goal_floor(grid: &WalkGrid, at: Vec3) -> Option<NodeId> {
    grid.locate(at, GOAL_REACH_M).or_else(|| {
        if !at.is_finite() {
            return None;
        }
        let r = GOAL_REACH_M;
        grid.floors_in([at.x - r, at.z - r, at.x + r, at.z + r])
            .map(|node| (node, grid.position(node)))
            .filter(|(_, p)| p.distance_xz(at) <= r && (p.y - at.y).abs() <= GOAL_RISE_M)
            .min_by(|a, b| (a.1 - at).length().total_cmp(&(b.1 - at).length()))
            .map(|(node, _)| node)
    })
}

/// How far a rest point is moved at most to leave a lip, metres (walked over the grid's links from its floor).
pub const REST_SHIFT_M: f32 = 1.5;

/// A rest point off the edge (the owner's rule: a body at rest keeps its centre on the floor, 2026-10-26): `at` moved to
/// the nearest floor that is neither a lip (the last floor before a ledge, its centre within a cell of the edge,
/// [`WalkGrid::is_lip`]) nor near one ([`WalkGrid::near_lip`]: within the body's radius and a margin of it), walking the
/// grid's links up to [`REST_SHIFT_M`]. None when `at` is not on such a floor, or there is none near.
pub fn off_lip(grid: &WalkGrid, at: Vec3) -> Option<Vec3> {
    let start = grid.locate(at, 1.0)?;
    let bad = |node: NodeId| grid.is_lip(node) || grid.near_lip(node);
    if !bad(start) {
        return None;
    }
    let mut seen = std::collections::HashSet::from([start]);
    let mut frontier = vec![start];
    let mut best: Option<(f32, NodeId)> = None;
    while !frontier.is_empty() {
        let mut next = Vec::new();
        for node in frontier {
            for (to, kind) in grid.links(node) {
                if kind != LinkKind::Walk || !seen.insert(to) {
                    continue;
                }
                let p = grid.position(to);
                if p.distance_xz(at) > REST_SHIFT_M {
                    continue;
                }
                if !bad(to) {
                    let d = p.distance_xz(at);
                    if best.is_none_or(|(b, _)| d < b) {
                        best = Some((d, to));
                    }
                } else {
                    next.push(to);
                }
            }
        }
        frontier = next;
    }
    best.map(|(_, node)| grid.position(node))
}

/// The rest points moved off a lip ([`off_lip`]) so far, for the bench's count.
#[cfg(test)]
pub(crate) mod rests {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNT: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn count() {
        COUNT.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> u64 {
        COUNT.load(Ordering::Relaxed)
    }
}

/// How far below a body's feet a floor may be for it to plan from there when it stands on no floor
/// ([`stranded_floor`]), metres: the client's `harmless_height` (`docs/notes/fall_damage.md`, PROVEN: no damage up to
/// 5 m; the grid's own `Body::max_drop` is the same), so the drop off the top never hurts.
const STRANDED_DROP_M: f32 = 5.0;

/// The floor a body plans from when it stands on none ([`WalkGrid::locate`] finds the floors up to 2.5 m
/// under the feet): the nearest floor within [`GOAL_REACH_M`] across and [`STRANDED_DROP_M`] below, that is
/// where it lands when it walks off what it stands on (the top of a crate or a ledge the grid has no cells
/// on). None when there is none, or one only higher up.
pub fn stranded_floor(grid: &WalkGrid, feet: Vec3) -> Option<NodeId> {
    if !feet.is_finite() {
        return None;
    }
    let r = GOAL_REACH_M;
    grid.floors_in([feet.x - r, feet.z - r, feet.x + r, feet.z + r])
        .map(|node| (node, grid.position(node)))
        .filter(|(_, p)| p.distance_xz(feet) <= r && (0.0..=STRANDED_DROP_M).contains(&(feet.y - p.y)))
        .min_by(|a, b| a.1.distance_xz(feet).total_cmp(&b.1.distance_xz(feet)))
        .map(|(node, _)| node)
}

/// The bots' plans from a stand on no floor ([`stranded_floor`]), for the bench's count.
#[cfg(test)]
pub(crate) mod stranded {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNT: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn count() {
        COUNT.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> u64 {
        COUNT.load(Ordering::Relaxed)
    }
}

/// The goals on no floor near them (`goal_floor` none) learned as no way from a start floor (`think.goal_off_floor_no_way`), for the
/// bench's count.
#[cfg(test)]
pub(crate) mod off_floor_goals {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNT: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn count() {
        COUNT.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> u64 {
        COUNT.load(Ordering::Relaxed)
    }
}
