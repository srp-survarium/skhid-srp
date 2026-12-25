//! The map as the server's bots know it: the floors that they walk on, the ways between them, and what hurts.

use std::fmt;
use std::path::{Path, PathBuf};

use mapdata::grid::STANDING_JUMP_M;
use mapdata::project::{MapData, Zone};
use mapdata::{Body, DistanceMap, Error, NodeId, Vec3, WalkGrid};
use mission::map::Position;
use mission_content::Floors;

/// A walk grid, with every way that leads from one of its floors, and the zones of its map.
pub struct Walked {
    grid: WalkGrid,
    ways: DistanceMap,
    zones: Vec<Zone>,
}

/// Why there is no grid to ask.
#[derive(Debug)]
pub enum NoGrid {
    /// The name of this file is not that of a walk grid.
    Name(PathBuf),
    Unreadable(Error),
    /// The grid in this file has no floor.
    NoFloor(PathBuf),
}

impl Walked {
    /// The grid in a `file` of the bots' maps, with the ways from the floor that is nearest to `start`, and the zones of the `map` that it was
    /// built of.
    pub fn read(file: &Path, map: &Path, start: Position) -> Result<Walked, NoGrid> {
        let key = key(file).ok_or_else(|| NoGrid::Name(file.to_owned()))?;
        let grid = WalkGrid::read(file, key, body()).map_err(NoGrid::Unreadable)?;
        let first = nearest(&grid, start, |_| true);
        let first = first.ok_or_else(|| NoGrid::NoFloor(file.to_owned()))?;
        let ways = grid.distances_from(&[first]);
        let zones = MapData::read(map).map_err(NoGrid::Unreadable)?.zones;
        Ok(Walked { grid, ways, zones })
    }

    fn place(&self, floor: Option<NodeId>) -> Position {
        let floor = floor.unwrap_or_else(|| panic!("a grid without floors was read"));
        let Vec3 { x, y, z } = self.grid.position(floor);
        Position {
            x: x.into(),
            y: y.into(),
            z: z.into(),
        }
    }
}

impl Floors for Walked {
    fn nearest(&self, place: Position) -> Position {
        self.place(nearest(&self.grid, place, |_| true))
    }

    fn nearest_with_a_way(&self, place: Position) -> Position {
        self.place(nearest(&self.grid, place, |floor| self.ways.reaches(floor)))
    }

    fn is_any_with_a_way(&self, holds: &dyn Fn(Position) -> bool) -> bool {
        let floors = 0..self.grid.len() as NodeId;
        let mut with_a_way = floors.filter(|floor| self.ways.reaches(*floor));
        with_a_way.any(|floor| holds(self.place(Some(floor))))
    }

    fn hurts(&self, place: Position) -> bool {
        let touches = |zone: &Zone| zone.shapes.iter().any(|shape| shape.distance(vector(place)) <= body().radius);
        self.zones.iter().any(|zone| zone.damage.is_some() && touches(zone))
    }
}

fn vector(place: Position) -> Vec3 {
    Vec3::new(place.x as f32, place.y as f32, place.z as f32)
}

/// Whom the server builds its grids for (`GridTuning::body` of the match server, as it stands without a tuning
/// file). A grid that was built for another body does not read.
fn body() -> Body {
    Body {
        max_jump: STANDING_JUMP_M,
        ..Body::client()
    }
}

/// The key of the map that the grid was built of, which its file is named by: `grid-<key>.bin`.
fn key(file: &Path) -> Option<u64> {
    let name = file.file_name()?.to_str()?;
    let key = name.strip_prefix("grid-")?.strip_suffix(".bin")?;
    u64::from_str_radix(key, 16).ok()
}

/// The floor nearest to a `place` among those that are `asked` for.
fn nearest(grid: &WalkGrid, place: Position, asked: impl Fn(NodeId) -> bool) -> Option<NodeId> {
    let place = vector(place);
    let floors = (0..grid.len() as NodeId).filter(|floor| asked(*floor));
    let away = |floor: &NodeId| (grid.position(*floor) - place).length();
    floors.min_by(|one, other| away(one).total_cmp(&away(other)))
}

impl fmt::Display for NoGrid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoGrid::Name(file) => write!(
                f,
                "{}: a walk grid is called grid-<key>.bin",
                file.display()
            ),
            NoGrid::Unreadable(why) => why.fmt(f),
            NoGrid::NoFloor(file) => write!(f, "{}: this grid has no floor", file.display()),
        }
    }
}
