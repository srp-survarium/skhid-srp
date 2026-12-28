//! The map as the server's bots know it: the floors that they walk on, the ways between them, what hurts, and what stops a look.

use std::fmt;
use std::path::{Path, PathBuf};

use mapdata::grid::STANDING_JUMP_M;
use mapdata::project::{MapData, Zone};
use mapdata::regions::ShutWalks;
use mapdata::{Body, DistanceMap, Error, NodeId, RayTree, Vec3, WalkGrid};
use mission::map::Position;
use mission::things::TRAP_KEPT_M;
use mission_content::{Floors, Gait};
use on_foot::{links_off_calm, links_off_foot, way_on_foot};

/// A walk grid, with every way that leads from one of its floors, and the zones and the solid things of its map.
pub struct Walked {
    grid: WalkGrid,
    ways: DistanceMap,
    /// The steps that a man on his round does not take, as the server's bots have them.
    off_foot: ShutWalks,
    /// And those that he does not walk calmly.
    off_calm: ShutWalks,
    zones: Vec<Zone>,
    solid: RayTree,
    /// The corners of the solid things.
    triangles: Vec<[Vec3; 3]>,
}

/// Why there is no grid to ask.
#[derive(Debug)]
pub enum NoGrid {
    /// The name of this file is not that of a walk grid.
    Name(PathBuf),
    Unreadable(Error),
    /// The grid in this file has no floor.
    NoFloor(PathBuf),
    /// The map in this file is not the mission's.
    OtherMap { file: PathBuf, holds: String, wanted: String },
}

impl Walked {
    /// The grid in a `file` of the bots' maps, with the ways from the floor that is nearest to `start`, and what else is asked of the map
    /// that it was built of: its file, and the project that has to be in it.
    pub fn read(file: &Path, (map_file, project): (&Path, &str), start: Position) -> Result<Walked, NoGrid> {
        let key = key(file).ok_or_else(|| NoGrid::Name(file.to_owned()))?;
        let grid = WalkGrid::read(file, key, body()).map_err(NoGrid::Unreadable)?;
        let first = nearest(&grid, start, |_| true);
        let first = first.ok_or_else(|| NoGrid::NoFloor(file.to_owned()))?;
        let ways = grid.distances_from(&[first]);
        let map = MapData::read(map_file).map_err(NoGrid::Unreadable)?;
        if map.project != project {
            let (file, wanted) = (map_file.to_owned(), project.to_owned());
            return Err(NoGrid::OtherMap { file, holds: map.project, wanted });
        }
        let bullet = map.bullet_triangles();
        let solid = RayTree::build(&bullet);
        let triangles = bullet.iter().map(|triangle| triangle.v).collect();
        let off_foot = links_off_foot(&grid);
        let off_calm = links_off_calm(&grid);
        Ok(Walked { grid, ways, off_foot, off_calm, zones: map.zones, solid, triangles })
    }

    pub fn solid(&self) -> &RayTree {
        &self.solid
    }

    pub fn triangles(&self) -> &[[Vec3; 3]] {
        &self.triangles
    }

    /// The floors within `near_m` of one of the `places` to which there is a way.
    pub fn floors_near<'a>(&'a self, places: &'a [Vec3], near_m: f32) -> impl Iterator<Item = Vec3> + 'a {
        let floors = (0..self.grid.len() as NodeId).filter(|floor| self.ways.reaches(*floor));
        floors.map(|floor| self.grid.position(floor)).filter(move |floor| places.iter().any(|place| (*place - *floor).length() <= near_m))
    }

    /// Whether a man comes to `feet` and may stay there: a floor with a way to it is there, and nothing hurts.
    pub fn takes_a_man(&self, feet: Vec3) -> bool {
        let at = place(feet);
        let floor = place(self.grid.position(match nearest(&self.grid, at, |floor| self.ways.reaches(floor)) {
            Some(floor) => floor,
            None => return false,
        }));
        (floor.x - at.x).hypot(floor.z - at.z) <= 0.4 && (floor.y - at.y).abs() <= 0.3 && !self.hurts(at)
    }

    fn place(&self, floor: Option<NodeId>) -> Position {
        let floor = floor.unwrap_or_else(|| panic!("a grid without floors was read"));
        place(self.grid.position(floor))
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

    fn meets(&self, from: Position, to: Position) -> Option<Position> {
        let (from, way) = (vector(from), vector(to) - vector(from));
        let far = way.length();
        let ahead = way * far.recip();
        let met = self.solid.ray_cast(from, ahead, far)?;
        Some(place(from + ahead * met))
    }

    fn on_foot(&self, from: Position, to: Position) -> Option<f64> {
        let way = self.way(from, to, Gait::Foot, &[])?;
        Some(way.windows(2).map(|step| step[0].distance(step[1])).sum())
    }

    fn way(&self, from: Position, to: Position, gait: Gait, shut: &[Position]) -> Option<Vec<Position>> {
        let [from, to] = [from, to].map(|place| nearest(&self.grid, place, |floor| self.ways.reaches(floor)));
        let off = match gait {
            Gait::Foot => &self.off_foot,
            Gait::Calm => &self.off_calm,
        };
        let is_shut = |floor| {
            let at = place(self.grid.position(floor));
            shut.iter().any(|trap| (at.x - trap.x).hypot(at.z - trap.z) <= TRAP_KEPT_M && (at.y - trap.y).abs() < 1.0)
        };
        let way = way_on_foot(&self.grid, off, from?, to?, f32::INFINITY, is_shut)?;
        Some(way.into_iter().map(|floor| place(self.grid.position(floor))).collect())
    }
}

fn place(Vec3 { x, y, z }: Vec3) -> Position {
    Position {
        x: x.into(),
        y: y.into(),
        z: z.into(),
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
            NoGrid::OtherMap { file, holds, wanted } => {
                write!(f, "{}: this is the map of {holds}, and the mission is played on {wanted}", file.display())
            }
        }
    }
}
