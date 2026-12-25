//! The doors of a match's map as its bots know them: where each leaf stands, who may open it, and what that shuts.
//!
//! A leaf where it stands stops their eyes and their shots, as it stops the game's ([`mapdata::MovingWalls`]), and it
//! hears nothing more than a wall does: their hearing has none. Their routes take no step through a leaf that they may not
//! open, nor through an open one. At a shut leaf on their way they stand, and ask for it to be opened if they may. A match
//! with no doors has none of this.

use std::collections::HashMap;
use std::sync::Arc;

use mapdata::regions::ShutWalks;
use mapdata::{MovingWalls, NodeId, Vec3, WalkGrid};
use mission_rule::{DoorRow, Leaf};

/// One leaf of the match's doors at this moment: a double door is two of these, with one row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BotDoor {
    pub row: DoorRow,
    /// Where its leaf stands.
    pub leaf: Leaf,
    pub is_open: bool,
    /// Those who may open it now, a bit for each place of the match.
    pub users: u64,
}

impl BotDoor {
    pub(super) fn may_be_opened_by(&self, place: usize) -> bool {
        u32::try_from(place).ok().and_then(|place| self.users.checked_shr(place)).is_some_and(|bits| bits & 1 != 0)
    }

    fn ends(&self) -> [[f32; 2]; 2] {
        let Leaf { hinge, edge, .. } = self.leaf;
        [[hinge[0], hinge[2]], [edge[0], edge[2]]]
    }

    /// Whether a floor at this height is one that the leaf stands on or over: a man there cannot pass under or over it.
    fn is_level_with(&self, floor: f32) -> bool {
        floor > self.leaf.hinge[1] - Self::UNDER_M && floor < self.leaf.hinge[1] + self.leaf.high
    }

    const UNDER_M: f32 = 1.0;

    /// The leaf's two faces as one, two triangles.
    fn walls(&self) -> [[Vec3; 3]; 2] {
        let Leaf { hinge, edge, high } = self.leaf;
        let [hinge, edge] = [hinge, edge].map(|[x, y, z]| Vec3::new(x, y, z));
        let up = Vec3::new(0.0, high, 0.0);
        [[hinge, edge, edge + up], [hinge, edge + up, hinge + up]]
    }
}

/// So far ahead of his feet a man's next steps are looked at, and so wide is his body, metres.
const AHEAD_M: f32 = 0.9;
const BODY_M: f32 = 0.3;

/// Every place of a match has its bit in [`BotDoor::users`].
const PLACES: usize = u64::BITS as usize;

#[derive(Default)]
pub(super) struct Doors {
    doors: Vec<BotDoor>,
    /// The leaves as walls, in the mesh that the bots' lines are cast against.
    walls: MovingWalls,
    /// By place, the steps that are shut to it; empty in a match with no doors.
    shut: Vec<Option<Arc<ShutWalks>>>,
}

impl Doors {
    pub(super) fn walls(&self) -> MovingWalls {
        self.walls.clone()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.doors.is_empty()
    }

    /// Takes how the leaves of the doors are now.
    pub(super) fn stand(&mut self, grid: &WalkGrid, doors: &[BotDoor]) {
        if self.doors == doors {
            return;
        }
        self.doors = doors.to_vec();
        self.walls.stand(doors.iter().flat_map(|door| door.walls()).collect());
        self.shut = self.shut_by_place(grid);
    }

    /// The steps that are shut to this place: those through a leaf that is open, or that is not his to open.
    pub(super) fn shut_to(&self, place: usize) -> Option<Arc<ShutWalks>> {
        self.shut.get(place).cloned().flatten()
    }

    /// [`Self::shut_to`] of every place. One list is shared by all to whom the same leaves are shut.
    fn shut_by_place(&self, grid: &WalkGrid) -> Vec<Option<Arc<ShutWalks>>> {
        let through: Vec<Vec<(NodeId, NodeId)>> = self.doors.iter().map(|door| steps_through(grid, door)).collect();
        let mut made: HashMap<Vec<bool>, Option<Arc<ShutWalks>>> = HashMap::new();
        let of_place = (0..PLACES).map(|place| {
            let shut: Vec<bool> = self.doors.iter().map(|door| door.is_open || !door.may_be_opened_by(place)).collect();
            let walks = made.entry(shut).or_insert_with_key(|shut| {
                let steps = through.iter().zip(shut).filter(|(_, is_shut)| **is_shut);
                let steps: Vec<_> = steps.flat_map(|(steps, _)| steps.iter().copied()).collect();
                (!steps.is_empty()).then(|| Arc::new(ShutWalks::shut_walks_of(steps)))
            });
            walks.clone()
        });
        of_place.collect()
    }

    /// The shut door whose leaf a man would walk into who goes this way (a unit vector over the ground) from here.
    pub(super) fn in_the_way(&self, feet: Vec3, way: [f32; 2]) -> Option<&BotDoor> {
        let from = [feet.x, feet.z];
        let to = [feet.x + way[0] * AHEAD_M, feet.z + way[1] * AHEAD_M];
        self.doors.iter().filter(|door| !door.is_open && door.is_level_with(feet.y)).find(|door| {
            let [hinge, edge] = door.ends();
            // Away from the leaf is no way into it.
            let comes_nearer = to_segment(to, hinge, edge) < to_segment(from, hinge, edge);
            let is_met = cross(from, to, hinge, edge) || to_segment(to, hinge, edge) < BODY_M;
            comes_nearer && is_met
        })
    }
}

/// The grid's steps that go through the leaf where it stands, both ways.
fn steps_through(grid: &WalkGrid, door: &BotDoor) -> Vec<(NodeId, NodeId)> {
    let [hinge, edge] = door.ends();
    // A step is no longer than this, so one through the leaf starts this near to it.
    const NEAR_M: f32 = 3.0;
    let area = [
        hinge[0].min(edge[0]) - NEAR_M,
        hinge[1].min(edge[1]) - NEAR_M,
        hinge[0].max(edge[0]) + NEAR_M,
        hinge[1].max(edge[1]) + NEAR_M,
    ];
    let mut through = Vec::new();
    for from in grid.floors_in(area) {
        let start = grid.position(from);
        if !door.is_level_with(start.y) {
            continue;
        }
        for (to, _) in grid.links(from) {
            let end = grid.position(to);
            if cross([start.x, start.z], [end.x, end.z], hinge, edge) {
                through.extend([(from, to), (to, from)]);
            }
        }
    }
    through
}

fn side(a: [f32; 2], b: [f32; 2], point: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0])
}

/// Whether the two stretches over the ground cross or touch.
fn cross(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> bool {
    side(a, b, c) * side(a, b, d) <= 0.0 && side(c, d, a) * side(c, d, b) <= 0.0 && (side(a, b, c) != 0.0 || side(a, b, d) != 0.0)
}

/// How far the point is from the stretch, over the ground.
fn to_segment(point: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (along, from) = ([b[0] - a[0], b[1] - a[1]], [point[0] - a[0], point[1] - a[1]]);
    let length = along[0] * along[0] + along[1] * along[1];
    let part = if length > 0.0 { ((from[0] * along[0] + from[1] * along[1]) / length).clamp(0.0, 1.0) } else { 0.0 };
    (from[0] - part * along[0]).hypot(from[1] - part * along[1])
}

#[cfg(test)]
mod tests;
