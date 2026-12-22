//! Which box of a map its grid covers.
//!
//! A map's models reach far past where anyone walks (backdrops, terrain to the horizon, masts). The grid covers
//! where the placed models are dense: the middle nine tenths of their positions along x and z with every spawn
//! point, widened by a margin; and in height what the faces reach inside that box, no farther under the lowest spawn point and over
//! the highest than `below` and `above`.

use ao_grid::Layout;

use crate::math::Vec3;
use crate::scene::Scene;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box3 {
    pub min: Vec3,
    pub max: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Reach {
    /// Past the placed models' middle along x and z, metres.
    pub margin: f32,
    /// Under the lowest spawn point, metres.
    pub below: f32,
    /// Over the highest spawn point, metres.
    pub above: f32,
}

/// The value below which `share` of `values` lie.
fn quantile(values: &mut [f32], share: f32) -> f32 {
    values.sort_by(f32::total_cmp);
    values[((values.len() - 1) as f32 * share).round() as usize]
}

impl Box3 {
    /// The box of the scene the grid covers; `None` for a scene with no placed face.
    pub fn of_scene(scene: &Scene, reach: Reach) -> Option<Self> {
        if scene.positions.is_empty() {
            return None;
        }
        let axis = |pick: fn(&Vec3) -> f32| {
            let mut values: Vec<f32> = scene.positions.iter().map(pick).collect();
            let (mut low, mut high) = (quantile(&mut values, 0.05), quantile(&mut values, 0.95));
            for spawn in &scene.spawns {
                low = low.min(pick(spawn));
                high = high.max(pick(spawn));
            }
            (low - reach.margin, high + reach.margin)
        };
        let (min_x, max_x) = axis(|point| point.x);
        let (min_z, max_z) = axis(|point| point.z);
        // The heights of the faces' corners inside the x/z box, without the 0.5 % at either end (a mast, a pit).
        let mut heights: Vec<f32> = scene
            .faces
            .iter()
            .flat_map(|face| face.corners)
            .filter(|corner| {
                (min_x..=max_x).contains(&corner.x) && (min_z..=max_z).contains(&corner.z)
            })
            .map(|corner| corner.y)
            .collect();
        if heights.is_empty() {
            return None;
        }
        let (mut low, mut high) = (
            quantile(&mut heights, 0.005) - 1.0,
            quantile(&mut heights, 0.995) + 1.0,
        );
        let spawns = scene.spawns.iter().map(|spawn| spawn.y);
        if let (Some(lowest), Some(highest)) =
            (spawns.clone().reduce(f32::min), spawns.reduce(f32::max))
        {
            low = low.max(lowest - reach.below);
            high = high.min(highest + reach.above);
        }
        Some(Self {
            min: Vec3::new(min_x, low, min_z),
            max: Vec3::new(max_x, high, max_z),
        })
    }

    /// The grid of `cell` metre cells over the box; `None` when a side would pass a 3D texture's.
    pub fn layout(&self, cell: f32) -> Option<Layout> {
        let size = (self.max - self.min).array();
        let cells = size.map(|side| (side / cell).ceil().max(1.0) as u32);
        Layout::new(cells, self.min.array(), cell)
    }
}

/// The share points of `values`, for a report.
pub fn spread_of(values: impl Iterator<Item = f32>) -> Vec<f32> {
    let mut values: Vec<f32> = values.collect();
    if values.is_empty() {
        return Vec::new();
    }
    [0.0, 0.02, 0.05, 0.25, 0.5, 0.75, 0.95, 0.98, 1.0]
        .map(|share| quantile(&mut values, share))
        .to_vec()
}
