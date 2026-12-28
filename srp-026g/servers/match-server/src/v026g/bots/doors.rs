//! The doors of a match's map as its bots know them: where each leaf stands, who may open it, and what that shuts.
//!
//! A leaf where it stands stops their eyes and their shots, as it stops the game's ([`mapdata::MovingWalls`]), and it
//! hears nothing more than a wall does: their hearing has none. Their routes take no step through a leaf that they may not
//! open, nor through an open one, and pay the time of opening for a shut one that they may. At a shut leaf on their way
//! they stand, and ask for it to be opened if they may. A match with no doors has none of this.

use std::collections::HashMap;
use std::sync::Arc;

use mapdata::regions::ShutWalks;
use mapdata::{MovingWalls, NodeId, Vec3, WalkGrid};
use mission_rule::{CalmPace, DoorRow, Leaf};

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

/// What a man's hands have to do with a door.
#[derive(Clone, Copy, Debug)]
pub(super) enum DoorWork {
    /// He walks to the place from which they take the leaf, and turns to `yaw` there. `pressed`: when he last pressed
    /// a key of that way.
    Steps { to: Vec3, yaw: f32, pressed: Option<u32> },
    /// They are at it until `until` of the match's clock, while he faces `yaw`.
    Works { yaw: f32, until: u32 },
}

/// Nearer than this to his place at a door, metres, he is there.
pub(super) const AT_PLACE_NEAR_M: f32 = 0.03;

/// Farther than this from his place, metres, a man walks on to it; nearer he comes to it by single presses. A calm man
/// goes by the calm walk as far as here: about one stride of it, and the nearest at which the presses still begin.
pub(super) const AT_PLACE_FAR_M: f32 = 1.0;

/// How a calm man goes who has an exact place to come to, `far_m` off, where he would else go at `pace`. Once he steps
/// to it he does so until he has no such place, wherever he turns. `told`: how the games have him go now.
pub(super) fn to_an_exact_place(pace: CalmPace, told: Option<CalmPace>, far_m: f32) -> CalmPace {
    if told == Some(CalmPace::Exact) || far_m <= AT_PLACE_FAR_M { CalmPace::Exact } else { pace }
}

impl DoorWork {
    /// The place that he has to come to, to take the leaf from it, if he has yet to.
    pub(super) fn steps_to(self) -> Option<Vec3> {
        match self {
            DoorWork::Steps { to, .. } => Some(to),
            DoorWork::Works { .. } => None,
        }
    }
}

/// What opening a shut door costs a route, as metres of walking: about a second and a half of a man's walk (the hand's
/// time at the handle, his stop before it and his start behind it).
const OPENING_M: f32 = 4.0;

/// The floors that a step through a shut leaf leads onto, for one who may open it. A route search weighs floors, not
/// steps, so the opening's cost lies on these: a way through a leaf enters two of them, one on each side.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Tolls {
    /// Sorted, each once.
    floors: Vec<NodeId>,
    /// What a step onto one of them costs, times its length.
    weight: f32,
}

impl Tolls {
    fn of(grid: &WalkGrid, steps: impl Iterator<Item = (NodeId, NodeId)>) -> Option<Tolls> {
        let mut floors: Vec<NodeId> = steps.map(|(_, to)| to).collect();
        floors.sort_unstable();
        floors.dedup();
        let weight = 1.0 + OPENING_M / (2.0 * grid.cell_size());
        (!floors.is_empty()).then_some(Tolls { floors, weight })
    }

    /// What a step onto `floor` costs, times its length: 1 away from every door.
    pub(super) fn weight(&self, floor: NodeId) -> f32 {
        if self.floors.binary_search(&floor).is_ok() { self.weight } else { 1.0 }
    }
}

/// What one leaf is to one man's routes.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Way {
    /// It is open, or it is not his to open.
    Shut,
    /// It is shut, and he may open it.
    Opened,
}

/// The ways of one man: the steps shut to him, and the floors that he pays an opening for.
type Ways = (Option<Arc<ShutWalks>>, Option<Arc<Tolls>>);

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
    /// By place, its ways; empty in a match with no doors.
    ways: Vec<Ways>,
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
        self.ways = self.ways_by_place(grid);
    }

    /// The steps that are shut to this place: those through a leaf that is open, or that is not his to open.
    pub(super) fn shut_to(&self, place: usize) -> Option<Arc<ShutWalks>> {
        self.ways.get(place).and_then(|(shut, _)| shut.clone())
    }

    /// What this place pays for the shut leaves that it may open.
    pub(super) fn tolls_of(&self, place: usize) -> Option<Arc<Tolls>> {
        self.ways.get(place).and_then(|(_, tolls)| tolls.clone())
    }

    /// [`Self::shut_to`] and [`Self::tolls_of`] of every place. One pair of lists is shared by all to whom the leaves
    /// are the same.
    fn ways_by_place(&self, grid: &WalkGrid) -> Vec<Ways> {
        let through: Vec<Vec<(NodeId, NodeId)>> = self.doors.iter().map(|door| steps_through(grid, door)).collect();
        let mut made: HashMap<Vec<Way>, Ways> = HashMap::new();
        let of_place = (0..PLACES).map(|place| {
            let way = |door: &BotDoor| if door.is_open || !door.may_be_opened_by(place) { Way::Shut } else { Way::Opened };
            let ways: Vec<Way> = self.doors.iter().map(way).collect();
            let lists = made.entry(ways).or_insert_with_key(|ways| {
                let steps_of = |which: Way| {
                    let leaves = through.iter().zip(ways).filter(move |(_, way)| **way == which);
                    leaves.flat_map(|(steps, _)| steps.iter().copied())
                };
                let shut: Vec<_> = steps_of(Way::Shut).collect();
                let shut = (!shut.is_empty()).then(|| Arc::new(ShutWalks::shut_walks_of(shut)));
                (shut, Tolls::of(grid, steps_of(Way::Opened)).map(Arc::new))
            });
            lists.clone()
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
