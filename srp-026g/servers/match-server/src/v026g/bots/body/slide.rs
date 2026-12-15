//! A step along the walk grid's floors ([`slide`]): kept at a wall, held at an edge within its support, let down a drop.

use mapdata::{LinkKind, NodeId, Vec3, WalkGrid};

/// The reckoned body's slide: held to [`SUPPORT_M`] past its floor's centre (the kept controller leaves the ground in `advance`).
pub(super) fn slide_edge(grid: &WalkGrid, node: NodeId, from: Vec3, to: Vec3, offs: WalkOffs) -> (NodeId, Vec3, bool) {
    slide_supported_by(grid, node, from, to, f32::INFINITY, SUPPORT_M, offs, Bridges::Walked)
}

/// A move from `from` (on `node`) toward `to` over the grid, in steps of
/// at most half a cell: each step goes to a floor linked to the one it is
/// on, or along one axis only (a body slides along a wall), or not at all.
/// Returns the floor, the feet, and whether the move was stopped before
/// it got anywhere.
#[cfg(test)]
pub(crate) fn slide(grid: &WalkGrid, node: NodeId, from: Vec3, to: Vec3) -> (NodeId, Vec3, bool) {
    slide_up_to(grid, node, from, to, f32::INFINITY, Bridges::Leap)
}

/// [`slide`] with no step up a walk link higher than `max_rise`: the
/// tests' stand-in game walks a body at the client's step
/// (`Body::step`), not up the grid's "forced" stair links of up to
/// 0.75 m, which the client does not climb (owner-test analysis,
/// Mamayev Kurgan). The bots' reckoning keeps [`slide`].
#[cfg(test)]
pub(crate) fn slide_capped(
    grid: &WalkGrid,
    node: NodeId,
    from: Vec3,
    to: Vec3,
    max_rise: f32,
) -> (NodeId, Vec3, bool) {
    slide_up_to(grid, node, from, to, max_rise, Bridges::Leap)
}

/// How far past a floor's centre the client's capsule stays held at a ledge, metres: the lattice drops a body at its last cell's
/// boundary (0.125 m past the centre), the client's capsule (r 0.38) stays grounded until the hemisphere no longer reaches the edge
/// and the slope slide takes it from about 0.31 m (`bullet_character_controller::step_down` 0x7E1B0 with `impassable_slope`
/// 0x7DE10, which refuses a hit only for a climb); the last cell's centre lies up to 0.25 m inside the edge. The value is the
/// support the live players show at lip floors: of 62,000 on-ground samples of Vector Laboratory, those whose nearest floor is a
/// lip floor stand 0.18-0.32 m past its centre in 20 % of the cases (2.5-2.7 % at floors with no lip near), and the samples
/// beyond 0.4 m are the drops themselves.
pub(crate) const SUPPORT_M: f32 = 0.435;

/// [`slide_capped`] for the stand-in's body at a ledge: a step off a ledge ([`dropped_to`]) is not the fall until the feet are
/// [`SUPPORT_M`] past the centre of the floor they are held by (that floor or one it walks to). The bots' reckoning and the lip
/// guard hold the body so too ([`slide_supported_by`]): the lattice's picture of a body falls at the cell boundary, the
/// client's body later. `max_rise` is the step up a walk link (infinite for the reckoning, which climbs the grid's forced stairs); what
/// counts as a fall is a floor lower than the grid body's step.
#[cfg(test)]
pub(crate) fn slide_supported(grid: &WalkGrid, node: NodeId, from: Vec3, to: Vec3, max_rise: f32, support_m: f32) -> (NodeId, Vec3, bool) {
    slide_supported_by(grid, node, from, to, max_rise, support_m, WalkOffs::Landings, Bridges::Leap)
}

/// [POCKETS (b)] Which landings a step off a ledge comes down on ([`slide_supported_by`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WalkOffs {
    /// Every walk-off drop of the floor, an off-mesh walk-off's landing included, at any speed.
    Landings,
    /// The body is slower than an off-mesh walk-off is flown for: over such a walk-off it comes down on the highest floor under
    /// it ([`under_edge`]), else it is held at the edge; a drop link's landing as with [`Self::Landings`].
    Under,
}

impl WalkOffs {
    /// The rule for the reckoned body at `speed` (m/s): slower than the slowest of the speeds
    /// an off-mesh walk-off is kept for (`gap::WALK_OFF_SPEEDS`, the walk's 3.0 m/s) does not come down on its landing.
    pub(super) fn of(speed: f32) -> Self {
        if speed < mapdata::grid::gap::WALK_OFF_SPEEDS[0] { Self::Under } else { Self::Landings }
    }
}

/// What a step past a floor's cells comes down on ([`slide_supported_by`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Down {
    /// This floor, the feet there.
    Onto(NodeId, Vec3),
    /// Over a walk-off it is too slow for ([`WalkOffs::Under`]) with no floor found under it: a fall, held at the edge.
    Unseen,
    /// No drop ahead: not a fall.
    None,
}

/// Whether `node`'s link to `next` is an off-mesh walk-off (a `GapDrop` walked off with no key).
fn is_walk_off(grid: &WalkGrid, node: NodeId, next: NodeId) -> bool {
    grid.off_link(node, next).is_some_and(|l| l.kind == LinkKind::GapDrop && l.press.is_walk_off())
}

/// [A313] How a slide takes a walk-off bridge (an off-mesh `GapJump` walked off with no key, two cells on over a cell no floor
/// covers: `mapdata::grid::controlled`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bridges {
    /// As any off-mesh link: not walked (the body stops in the cell between).
    Leap,
    /// Walked as a Walk link within the step: a step that lands in the cell between goes on to the far floor, at its cell's near
    /// edge (the client's capsule crosses the cell in one stride).
    Walked,
}

/// [`slide_supported`] with a bridge rule ([`Bridges`]).
#[cfg(test)]
pub(crate) fn slide_supported_with(
    grid: &WalkGrid,
    node: NodeId,
    from: Vec3,
    to: Vec3,
    max_rise: f32,
    support_m: f32,
    bridges: Bridges,
) -> (NodeId, Vec3, bool) {
    slide_supported_by(grid, node, from, to, max_rise, support_m, WalkOffs::Landings, bridges)
}

/// [`slide_supported`] with the landings a step off a ledge may come down on ([`WalkOffs`]) and a bridge rule ([`Bridges`]).
#[allow(clippy::too_many_arguments, reason = "the slide's own rules, which its wrappers fix and nothing else takes")]
pub(super) fn slide_supported_by(
    grid: &WalkGrid,
    mut node: NodeId,
    from: Vec3,
    to: Vec3,
    max_rise: f32,
    support_m: f32,
    offs: WalkOffs,
    bridges: Bridges,
) -> (NodeId, Vec3, bool) {
    let half = grid.cell_size() * 0.5;
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let steps = ((dx.abs().max(dz.abs()) / half).ceil() as usize).max(1);
    let (sx, sz) = (dx / steps as f32, dz / steps as f32);
    let fall_below = grid.body().step;
    let mut at = from;
    for _ in 0..steps {
        let (p, q) = ((sx + sz) * 0.5, (sx - sz) * 0.5);
        let cell = grid.cell_size();
        let level = grid.position(node).y;
        let stair = |(dx, dz): (f32, f32)| {
            let ahead = Vec3::new(at.x + cell * dx.signum(), at.y, at.z + cell * dz.signum());
            (dx != 0.0 && dz != 0.0)
                && grid.locate(ahead, cell).is_some_and(|n| (grid.position(n).y - level).abs() <= grid.body().step)
        };
        let parts = |d: (f32, f32)| if stair(d) { [(d.0, 0.0), (0.0, d.1)] } else { [(0.0, 0.0); 2] };
        let turned = |deg: f32| {
            let (sin, cos) = deg.to_radians().sin_cos();
            ((sx * cos - sz * sin) * cos, (sx * sin + sz * cos) * cos)
        };
        let ([a, b], [c, d]) = (parts((p, p)), parts((q, -q)));
        let tries: [(f32, f32); 13] = [
            (sx, sz),
            turned(22.5),
            turned(-22.5),
            (sx, 0.0),
            (0.0, sz),
            (p, p),
            (q, -q),
            turned(67.5),
            turned(-67.5),
            a,
            b,
            c,
            d,
        ];
        let moved = tries.iter().find_map(|&(mx, mz)| {
            if mx == 0.0 && mz == 0.0 {
                return None;
            }
            let point = Vec3::new(at.x + mx, at.y, at.z + mz);
            let base = grid.position(node).y;
            // A step down onto a floor lower than a step is a fall, whether the cell is walked to or the drop skips one.
            let walked = walked_to(grid, node, point, max_rise, bridges);
            let fall = match walked {
                Some((next, _)) if grid.position(next).y >= base - fall_below => return walked,
                Some((next, _)) => Down::Onto(next, grid.position(next)),
                None => match dropped_to(grid, node, at, (mx, mz)).or_else(|| dropped_past(grid, node, point, (mx, mz))) {
                    // Too slow for a walk-off's flight: straight down onto the floor under the body, its feet where they went
                    // over; none found there (yet), over the edge all the same.
                    Some(next) if offs == WalkOffs::Under && is_walk_off(grid, node, next) => under_edge(grid, point, base, base - fall_below)
                        .map_or(Down::Unseen, |under| Down::Onto(under, Vec3::new(point.x, grid.position(under).y, point.z))),
                    Some(next) => Down::Onto(next, grid.position(next)),
                    None => Down::None,
                },
            };
            // Held: the nearest floor of this one and those it walks to (not down a drop) within the support; with no drop
            // ahead, only a lip floor holds a body past its cells (a wall is not a ledge), so a body past the edge still walks
            // along it.
            let held = std::iter::once(node)
                .chain(
                    grid.links(node)
                        .filter(|(_, kind)| !kind.is_leap())
                        .map(|(next, _)| next)
                        .filter(|&next| grid.position(next).y >= base - fall_below && grid.position(next).y - base <= max_rise),
                )
                .map(|n| (n, grid.position(n).distance_xz(point)))
                .filter(|&(n, d)| d <= support_m && (fall != Down::None || grid.is_lip(n)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            match (held, fall) {
                (Some((n, _)), _) => Some((n, Vec3::new(point.x, grid.position(n).y, point.z))),
                (None, Down::Onto(n, feet)) => Some((n, feet)),
                // Past the support over a walk-off it is too slow for, with no floor under it: held at the edge until a world
                // shows where it is.
                (None, Down::Unseen | Down::None) => None,
            }
        });
        let Some((next, point)) = moved else {
            break;
        };
        node = next;
        at = point;
    }
    (node, at, at == from)
}

#[cfg(test)]
fn slide_up_to(
    grid: &WalkGrid,
    mut node: NodeId,
    from: Vec3,
    to: Vec3,
    max_rise: f32,
    bridges: Bridges,
) -> (NodeId, Vec3, bool) {
    let half = grid.cell_size() * 0.5;
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let steps = ((dx.abs().max(dz.abs()) / half).ceil() as usize).max(1);
    let (sx, sz) = (dx / steps as f32, dz / steps as f32);
    let mut at = from;
    for _ in 0..steps {
        // The step, else along one axis (a body slides along a wall): each
        // to a floor walked to, else off a ledge to the floor below (its
        // drop skips the cell eroded at the ledge's foot: [`dropped_to`]).
        // A body walking into a ledge's edge at a slant goes over it, not
        // along it.
        let tries = [(sx, sz), (sx, 0.0), (0.0, sz)];
        let moved = tries.iter().find_map(|&(mx, mz)| {
            if mx == 0.0 && mz == 0.0 {
                return None;
            }
            let point = Vec3::new(at.x + mx, at.y, at.z + mz);
            walked_to(grid, node, point, max_rise, bridges)
                .or_else(|| {
                    dropped_to(grid, node, at, (mx, mz)).map(|next| (next, grid.position(next)))
                })
        });
        let Some((next, point)) = moved else {
            break;
        };
        node = next;
        at = point;
    }
    (node, at, at == from)
}

/// The floor below a ledge that a step `(sx, sz)` from `at` (on `node`)
/// walks off: a drop link of `node`'s ahead of the step whose line from
/// `node` passes within half a cell of where the step ends. The grid's
/// drop from the last floor of a sheer ledge lands two cells on, past the
/// cell eroded at the foot of its face, so no floor holds the step between:
/// a body walked to the edge and stood there, the server's reckoning of a
/// bot as well as the tests' stand-in (`player_bots_stuck.md` §8.4).
fn dropped_to(grid: &WalkGrid, node: NodeId, at: Vec3, (sx, sz): (f32, f32)) -> Option<NodeId> {
    let half = grid.cell_size() * 0.5 + 1e-4;
    let from = grid.position(node);
    let (px, pz) = (at.x + sx, at.z + sz);
    walk_off_drops(grid, node)
        .filter(|&next| {
            let to = grid.position(next);
            let (dx, dz) = (to.x - from.x, to.z - from.z);
            let len2 = dx * dx + dz * dz;
            if len2 <= 0.0 || dx * sx + dz * sz <= 0.0 {
                return false;
            }
            let t = (((px - from.x) * dx + (pz - from.z) * dz) / len2).clamp(0.0, 1.0);
            let (ex, ez) = (from.x + dx * t - px, from.z + dz * t - pz);
            ex * ex + ez * ez <= half * half
        })
        .min_by(|&a, &b| {
            let d = |n: NodeId| {
                let p = grid.position(n);
                (p.x - px).powi(2) + (p.z - pz).powi(2)
            };
            d(a).total_cmp(&d(b))
        })
}

/// The floors `node` drops to that a body walks off: a drop link, or a gap drop walked off (no key: the body walks over the
/// edge and comes down on its landing, `mapdata::grid::gap`).
fn walk_off_drops(grid: &WalkGrid, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
    grid.links(node)
        .filter(move |&(next, kind)| {
            kind == LinkKind::Drop
                || (kind == LinkKind::GapDrop
                    && grid
                        .off_link(node, next)
                        .is_some_and(|l| l.press.is_walk_off()))
        })
        .map(|(next, _)| next)
}

/// The floor a body too slow for a walk-off's flight comes down on when it falls straight ([`WalkOffs::Under`]) from the edge
/// of a floor `top` high: the highest floor lower than `below` whose cell overlaps the square of the body's radius and half a
/// cell around `point` and whose free space reaches above `top` ([`WalkGrid::open_to`]: no slab, plate or overhang between it
/// and the edge, A247), a floor of the grid whether a walk reaches it or not; the grid's `slip_landing` with
/// `grid.slip_landings`.
pub(super) fn under_edge(grid: &WalkGrid, point: Vec3, top: f32, below: f32) -> Option<NodeId> {
    let r = grid.body().radius + grid.cell_size() * 0.5;
    grid.floors_in([point.x - r, point.z - r, point.x + r, point.z + r])
        .filter(|&n| grid.position(n).y < below && grid.open_to(n, top))
        .max_by(|&a, &b| grid.position(a).y.total_cmp(&grid.position(b).y))
}

/// The drop of `node` a body that has gone past the support of its floors comes down on: `node`'s drop ahead of the step
/// `(sx, sz)` nearest to `point`. A body held past the edge is further out than [`dropped_to`]'s line reaches.
fn dropped_past(grid: &WalkGrid, node: NodeId, point: Vec3, (sx, sz): (f32, f32)) -> Option<NodeId> {
    let from = grid.position(node);
    walk_off_drops(grid, node)
        .filter(|&next| {
            let to = grid.position(next);
            (to.x - from.x) * sx + (to.z - from.z) * sz > 0.0
        })
        .min_by(|&a, &b| {
            let d = |n: NodeId| grid.position(n).distance_xz(point);
            d(a).total_cmp(&d(b))
        })
}

/// Where a step to `point` from `node` walks: the floor whose cell holds it ([`floor_under`]), its feet at `point`; else with
/// [`Bridges::Walked`], over a walk-off bridge of `node`'s within the step whose cell between holds `point`, its far floor, the
/// feet at the near edge of that floor's cell.
fn walked_to(grid: &WalkGrid, node: NodeId, point: Vec3, max_rise: f32, bridges: Bridges) -> Option<(NodeId, Vec3)> {
    if let Some(next) = floor_under(grid, node, point, max_rise) {
        return Some((next, Vec3::new(point.x, grid.position(next).y, point.z)));
    }
    if bridges == Bridges::Leap {
        return None;
    }
    let half = grid.cell_size() * 0.5;
    let a = grid.position(node);
    let step = grid.body().step;
    grid.links(node)
        .filter(|&(next, kind)| {
            kind == LinkKind::GapJump
                && grid.off_link(node, next).is_some_and(|l| l.press == mapdata::grid::gap::Takeoff::WalkOff)
        })
        .map(|(next, _)| (next, grid.position(next)))
        .find(|&(_, b)| {
            let rise = b.y - a.y;
            let mid = Vec3::new((a.x + b.x) * 0.5, 0.0, (a.z + b.z) * 0.5);
            rise <= max_rise.min(step)
                && rise >= -step
                && (point.x - mid.x).abs() <= half + 1e-4
                && (point.z - mid.z).abs() <= half + 1e-4
                && ((b.x - a.x).abs() > half || (b.z - a.z).abs() > half)
        })
        .map(|(next, b)| {
            let inside = half - 1e-3;
            (next, Vec3::new(point.x.clamp(b.x - inside, b.x + inside), b.y, point.z.clamp(b.z - inside, b.z + inside)))
        })
}

/// The floor whose cell holds `point`: `node` itself or one it walks or
/// drops to.
fn floor_under(grid: &WalkGrid, node: NodeId, point: Vec3, max_rise: f32) -> Option<NodeId> {
    let half = grid.cell_size() * 0.5 + 1e-4;
    let base = grid.position(node).y;
    let holds = |n: NodeId| {
        let p = grid.position(n);
        (p.x - point.x).abs() <= half && (p.z - point.z).abs() <= half
    };
    if holds(node) {
        return Some(node);
    }
    grid.links(node)
        .filter(|(_, kind)| !kind.is_leap())
        .map(|(next, _)| next)
        .find(|&next| holds(next) && grid.position(next).y - base <= max_rise)
}
