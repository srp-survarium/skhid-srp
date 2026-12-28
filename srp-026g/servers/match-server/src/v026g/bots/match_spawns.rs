//! The spawn points a match plays with ([`MatchSpawns`]): the bots' one reader of the map's list, made with the match's
//! [`Tactics`](super::tactics::Tactics) from the shape of the match.
//!
//! The list alone does not say who spawns where: a team's match uses every point, each its team's; where every player is
//! alone they spawn at the solo points, and a point of a team in the same file (a project copied from a team mode's) is nobody's; in a
//! match of parties no point of the list is anybody's, wherever the match has its bodies come in.
//! So no other file of `bots/` reads the list (`tests/spawn_readers.rs`), but two that have a map and no match's points: the build of
//! a map's base (`tactics/base.rs`), and the real client's jump test (`jump_test.rs`), which runs on the battery maps.

use std::sync::Arc;

use mapdata::{MapData, Spawn, Vec3, World};
use survarium::v026g::maps::{SOLO_TEAM, Sides};

use super::side::MatchShape;
use super::tactics::SPAWN_AREA_M;

/// How near a solo point counts as at it, metres across: bots keep their traps and their goals off it. Not a team's
/// [`SPAWN_AREA_M`]: 28 to 97 discs of that cover most of a map. GUESS: the ground a sprint covers in the points' 0.5 s of
/// protection and a trap's notice time. The default of `TrapTuning::lone_clear_m`, which a match goes by.
pub(super) const LONE_CLEAR_M: f32 = 5.0;

/// The points a match spawns at, by its shape.
pub(crate) enum MatchSpawns {
    /// Two teams: every point of the map, each of the side of the map its `team` names. A third team's points stay in the list
    /// (level_02's Team Deathmatch has one).
    Teams(Arc<World>),
    /// Parties: none.
    Parties,
    /// Every player alone: the solo points, and how near one counts as at it, metres. They are no side's, whatever number their
    /// `team` holds.
    Lone { points: Vec<Spawn>, clear_m: f32 },
}

/// The points of `map` a match of `sides` spawns at, each with its number in the map file's list.
pub(super) fn numbered(map: &MapData, sides: Sides) -> impl Iterator<Item = (usize, &Spawn)> {
    map.spawns.iter().enumerate().filter(move |(_, spawn)| match sides {
        Sides::Teams => true,
        Sides::Own => spawn.team == SOLO_TEAM,
    })
}

impl MatchSpawns {
    pub(super) fn of(world: &Arc<World>, shape: MatchShape) -> Self {
        match shape {
            MatchShape::Teams => Self::Teams(world.clone()),
            MatchShape::Parties => Self::Parties,
            MatchShape::Alone => {
                let points = numbered(&world.map, Sides::Own).map(|(_, spawn)| spawn.clone()).collect();
                Self::Lone { points, clear_m: LONE_CLEAR_M }
            }
        }
    }

    /// Counts a body as at a solo point within `metres` of it, where every player is alone.
    pub(super) fn keep_clear(&mut self, metres: f32) {
        match self {
            Self::Teams(_) | Self::Parties => {}
            Self::Lone { clear_m, .. } => *clear_m = metres,
        }
    }

    /// Every point of the match, in the file's order.
    pub(super) fn points(&self) -> &[Spawn] {
        match self {
            Self::Teams(world) => &world.map.spawns,
            Self::Parties => &[],
            Self::Lone { points, .. } => points,
        }
    }

    /// The points that are a side's.
    fn sided(&self) -> &[Spawn] {
        match self {
            Self::Teams(world) => &world.map.spawns,
            Self::Parties | Self::Lone { .. } => &[],
        }
    }

    /// The points of map side `side`. None for a body with no side.
    pub(super) fn of_side(&self, side: Option<i32>) -> impl Iterator<Item = &Spawn> {
        self.sided().iter().filter(move |spawn| Some(spawn.team) == side)
    }

    /// Where the enemies of a body of map side `side` spawn: the points of every other side; every point for a body with none.
    pub(super) fn of_others(&self, side: Option<i32>) -> impl Iterator<Item = &Spawn> {
        self.points().iter().filter(move |spawn| Some(spawn.team) != side)
    }

    /// The points by who spawns there together: each side's, or all the solo points.
    pub(super) fn groups(&self) -> Vec<Vec<&Spawn>> {
        match self {
            Self::Teams(_) => self.sides().into_iter().map(|side| self.of_side(Some(side)).collect()).collect(),
            Self::Parties => Vec::new(),
            Self::Lone { points, .. } => vec![points.iter().collect()],
        }
    }

    /// The map's sides, each once, in the order the list names them. None in a match without teams.
    pub(super) fn sides(&self) -> Vec<i32> {
        let mut sides = Vec::new();
        for spawn in self.sided() {
            if !sides.contains(&spawn.team) {
                sides.push(spawn.team);
            }
        }
        sides
    }

    /// The other side of the map than `side`: the first in the list.
    pub(super) fn other_side(&self, side: i32) -> Option<i32> {
        self.sided().iter().map(|spawn| spawn.team).find(|team| *team != side)
    }

    /// The side whose point is nearest `at`.
    pub(super) fn side_at(&self, at: Vec3) -> Option<i32> {
        self.sided()
            .iter()
            .min_by(|a, b| a.position.distance_xz(at).total_cmp(&b.position.distance_xz(at)))
            .map(|spawn| spawn.team)
    }

    /// Whether `at` is in a spawn area: of `side`, of any if `None`. Where every player is alone, whether it is at a solo point
    /// ([`Self::keep_clear`]).
    pub(super) fn area_holds(&self, at: Vec3, side: Option<i32>) -> bool {
        let within = |spawn: &Spawn, radius: f32| spawn.position.distance_xz(at) < radius;
        match self {
            Self::Teams(world) => {
                world.map.spawns.iter().filter(|spawn| side.is_none_or(|side| spawn.team == side)).any(|spawn| within(spawn, SPAWN_AREA_M))
            }
            Self::Parties => false,
            Self::Lone { points, clear_m } => side.is_none() && points.iter().any(|spawn| within(spawn, *clear_m)),
        }
    }

    /// Whether `at` is within `margin` metres of being at a solo point ([`Self::keep_clear`]). None where not every player is alone.
    pub(super) fn solo_point_within(&self, at: Vec3, margin: f32) -> bool {
        match self {
            Self::Teams(_) | Self::Parties => false,
            Self::Lone { points, clear_m } => points.iter().any(|spawn| spawn.position.distance_xz(at) < clear_m + margin),
        }
    }
}

#[cfg(test)]
mod tests {
    use mapdata::{RayTree, WalkGrid};

    use super::*;

    fn spawn(team: i32, x: f32) -> Spawn {
        Spawn { position: Vec3::new(x, 0.0, 0.0), rotation: Vec3::ZERO, team, priority: 0, point_id: x as i32, layer: String::new() }
    }

    /// The points of `map` for a match of `sides`. Its ground is one metre of floor: no rule here reads it.
    fn of_map(map: MapData, shape: impl Into<MatchShape>) -> MatchSpawns {
        let faces = crate::v026g::bots::body::tests::floor(0.0, 0.0, 1.0, 1.0, 0.0);
        let grid = WalkGrid::build(&faces, [0.0, 0.0, 1.0, 1.0], 0.25, mapdata::Body::default());
        MatchSpawns::of(&Arc::new(World::assemble(map, grid.into(), RayTree::build(&[]).into())), shape.into())
    }

    fn of_points(spawns: Vec<Spawn>, shape: impl Into<MatchShape>) -> MatchSpawns {
        of_map(MapData { spawns, ..MapData::default() }, shape)
    }

    fn xs<'a>(points: impl IntoIterator<Item = &'a Spawn>) -> Vec<f32> {
        points.into_iter().map(|spawn| spawn.position.x).collect()
    }

    /// A Team Deathmatch map with a point of a third team, as level_02's.
    fn three_teams() -> MatchSpawns {
        of_points(vec![spawn(1, 100.0), spawn(0, 0.0), spawn(2, 50.0), spawn(0, 10.0)], Sides::Teams)
    }

    #[test]
    fn a_match_of_two_teams_reads_every_point_by_its_team() {
        let spawns = three_teams();
        assert_eq!(xs(spawns.points()), [100.0, 0.0, 50.0, 10.0], "all of them, in the file's order");
        assert_eq!(xs(spawns.of_side(Some(0))), [0.0, 10.0]);
        assert_eq!(xs(spawns.of_side(None)), [0.0; 0], "a body with no side has no spawn of its own");
        assert_eq!(xs(spawns.of_others(Some(0))), [100.0, 50.0]);
        assert_eq!(xs(spawns.of_others(None)), [100.0, 0.0, 50.0, 10.0]);
        assert_eq!(spawns.sides(), [1, 0, 2], "as the list names them");
        assert_eq!(spawns.groups().into_iter().map(xs).collect::<Vec<_>>(), [vec![100.0], vec![0.0, 10.0], vec![50.0]]);
        assert_eq!((spawns.other_side(0), spawns.other_side(1)), (Some(1), Some(0)), "the first of the list");
        assert_eq!((spawns.side_at(Vec3::new(80.0, 0.0, 0.0)), spawns.side_at(Vec3::new(40.0, 0.0, 0.0))), (Some(1), Some(2)));
    }

    #[test]
    fn a_teams_spawn_area_is_20_m_round_its_points() {
        let spawns = three_teams();
        let at = |x: f32| Vec3::new(x, 0.0, 0.0);
        assert!(spawns.area_holds(at(29.9), Some(0)) && !spawns.area_holds(at(30.0), Some(0)));
        assert!(!spawns.area_holds(at(81.0), Some(0)) && spawns.area_holds(at(81.0), Some(1)) && spawns.area_holds(at(81.0), None));
        assert!(!spawns.area_holds(at(75.0), None));
    }

    /// The team points of the project a free-for-all's was copied from are nobody's, and the solo points are no side's.
    #[test]
    fn a_match_of_lone_players_reads_the_solo_points_alone() {
        let spawns = of_points(vec![spawn(0, 0.0), spawn(SOLO_TEAM, 50.0), spawn(1, 100.0), spawn(SOLO_TEAM, 70.0)], Sides::Own);
        assert_eq!(xs(spawns.points()), [50.0, 70.0]);
        for side in [None, Some(0), Some(1), Some(SOLO_TEAM)] {
            assert_eq!(xs(spawns.of_side(side)), [0.0; 0], "{side:?}");
        }
        assert_eq!(xs(spawns.of_others(None)), [50.0, 70.0], "a lone bot's enemies spawn at all of them");
        assert!(spawns.sides().is_empty());
        assert_eq!(spawns.groups().into_iter().map(xs).collect::<Vec<_>>(), [vec![50.0, 70.0]]);
        assert_eq!((spawns.other_side(0), spawns.side_at(Vec3::new(50.0, 0.0, 0.0))), (None, None));
    }

    /// Whatever points the map's list has.
    #[test]
    fn no_point_of_the_list_is_a_partys() {
        let mut spawns = of_points(vec![spawn(0, 0.0), spawn(1, 50.0), spawn(SOLO_TEAM, 70.0)], MatchShape::Parties);
        spawns.keep_clear(8.0);
        assert!(spawns.points().is_empty() && spawns.groups().is_empty() && spawns.sides().is_empty());
        assert_eq!(xs(spawns.of_others(None)), [0.0; 0], "nobody knows where an enemy comes from");
        for at in [0.0, 50.0, 70.0].map(|x| Vec3::new(x, 0.0, 0.0)) {
            assert!(!spawns.area_holds(at, None) && !spawns.solo_point_within(at, 1.0), "{at:?}");
            assert_eq!(spawns.side_at(at), None);
        }
    }

    #[test]
    fn a_lone_match_keeps_clear_of_a_solo_point_by_its_own_radius() {
        let mut spawns = of_points(vec![spawn(0, 0.0), spawn(SOLO_TEAM, 50.0)], Sides::Own);
        let at = |x: f32| Vec3::new(x, 0.0, 0.0);
        assert!(spawns.area_holds(at(50.0 + LONE_CLEAR_M - 0.1), None));
        assert!(!spawns.area_holds(at(50.0 + LONE_CLEAR_M), None));
        assert!(!spawns.area_holds(at(0.0), None), "a team's point is none of this match's");
        assert!(!spawns.area_holds(at(50.0), Some(SOLO_TEAM)), "no side has an area");
        spawns.keep_clear(8.0);
        assert!(spawns.area_holds(at(57.9), None) && !spawns.area_holds(at(58.0), None), "the tuning's");
        assert!(spawns.solo_point_within(at(58.9), 1.0) && !spawns.solo_point_within(at(59.0), 1.0));
        assert!(!of_points(vec![spawn(0, 0.0)], Sides::Teams).solo_point_within(at(0.0), 1.0), "a team's point is no solo point");
    }

    /// The map files of a folder: a team mode's match reads its file's list whole, whichever teams its points name, and a match
    /// of lone players only solo points, some on every map.
    #[test]
    #[ignore = "needs SRP_MAPDATA_DIR and SRP_GAME_DATA"]
    fn no_map_file_loses_a_point_its_match_spawns_at() {
        let dir = crate::v026g::bots::tests::real_maps::dir().expect("SRP_MAPDATA_DIR");
        let (mut teams, mut lone) = (0, 0);
        let mut projects: Vec<_> = survarium::v026g::maps::playable().map(|map| (map.project, map.mode.sides())).collect();
        projects.sort_unstable_by_key(|(project, _)| *project);
        projects.dedup();
        for (project, sides) in projects {
            let Ok(bytes) = std::fs::read(dir.join(mapdata::format::file_name(project))) else { continue };
            let map = MapData::from_bytes(&bytes).unwrap_or_else(|why| panic!("{project}: {why}"));
            let (listed, numbers) = (map.spawns.clone(), numbered(&map, sides).map(|(n, _)| n).collect::<Vec<_>>());
            let spawns = of_map(map, sides);
            let by_team = listed.iter().fold(std::collections::BTreeMap::new(), |mut by, spawn| {
                *by.entry(spawn.team).or_insert(0) += 1;
                by
            });
            eprintln!("{project}: {} points of {} ({by_team:?} by team), {sides:?}", spawns.points().len(), listed.len());
            assert!(!spawns.points().is_empty(), "{project}");
            assert!(spawns.points().iter().eq(numbers.iter().map(|&n| &listed[n])), "{project}");
            match sides {
                Sides::Teams => {
                    teams += 1;
                    assert_eq!(spawns.points(), listed, "{project}");
                    assert!([0, 1].iter().all(|side| spawns.sides().contains(side)), "{project}");
                }
                Sides::Own => {
                    lone += 1;
                    assert!(spawns.points().iter().all(|spawn| spawn.team == SOLO_TEAM), "{project}");
                }
            }
        }
        eprintln!("{teams} team maps, {lone} of lone players");
        assert!(teams + lone > 0, "no map file in {}", dir.display());
    }
}
