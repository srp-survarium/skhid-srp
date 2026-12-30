//! A match where every player is alone, as the stand-in plays its rules (`docs/notes/ffa.md`):
//!
//! - **Where a player spawns** ([`LoneRule::choose`]): the free-for-all patch's own choice, `ffa_spawn::plan`, called as the patch
//!   calls it (`client-patches/rust/patches/src/free_for_all.rs`, `on_select`): the map's solo points in map order, the living, the
//!   match's places and the tick's due players, with each player's last two points. The one thing that is not the game's is the
//!   test whether a point is clear, native code in the game: `ffa_spawn::clear_of`, "no living player within the point's enemy
//!   radius", stands for it (**model**).
//! - **What wins** ([`Goal`]): the first to the map's `kills_to_win`, and the kill that reaches it is the last one counted (the patch's
//!   `counts_a_death`); or the rule of one of the two modes that have their own, Catch the Artifact ([`super::standin_catch`]) and Arms
//!   Race ([`super::standin_race`]).

use mapdata::{MapData, Vec3};
use srp_validate::world::SpawnHistory;
use survarium::v026g::maps::SOLO_TEAM;
use survarium::v026g::match_msgs::TICK_MS;

use super::super::view::{LoneShown, Place};
use super::standin::KillWith;
use super::standin_catch::CatchRule;
use super::standin_race::RaceRule;

/// How far every enemy must be from a solo point for it to be clear, m: `enemy_check_radius` of every solo point of every map
/// (`docs/notes/ffa.md`, "Choice"). The dumped map does not hold it.
pub(crate) const ENEMY_RADIUS_M: f32 = 20.0;

/// The kills that win on every shipped map (`kills_to_win`), for a match that does not read the map's own.
pub(crate) const KILLS_TO_WIN: u32 = 30;

/// Where a player spawns and which way he looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Start {
    pub(crate) at: Vec3,
    pub(crate) yaw: f32,
}

/// The rules of a match of lone players: its points, and what wins it.
#[derive(Clone, Debug)]
pub(crate) struct LoneRule {
    points: Vec<ffa_spawn::Point>,
    starts: Vec<Start>,
    /// Each player's last two points.
    spawned: SpawnHistory,
    /// The match's clock at the stand-in's tick 0, ms: the choice mixes the clock in, so another seed's match begins at another
    /// time and its first spawns are others (**model**: a live match's play begins after its countdown and its late loaders).
    start_ms: u32,
    pub(crate) goal: Goal,
    /// Who won it, and the tick he did.
    pub(crate) won: Option<(Place, u32)>,
    /// By place: the spawns with no clear point left, chosen among the best-separated.
    pub(crate) crowded: Vec<u32>,
}

impl LoneRule {
    /// The rule of a match of `places` players on `map`, won by `goal`. `seed` draws when its play begins.
    pub(crate) fn new(map: &MapData, places: usize, goal: Goal, seed: u64) -> Self {
        let solo: Vec<_> = map.spawns.iter().filter(|spawn| spawn.team == SOLO_TEAM).collect();
        assert!(!solo.is_empty(), "{}: a map with no solo points has no match of lone players", map.project);
        assert!(solo.len() <= ffa_spawn::MAX_POINTS, "{}: {} solo points", map.project, solo.len());
        let start_ticks = super::super::rng::Rng::new(0xFFA0_57A7 ^ seed).below(60_000 / TICK_MS as usize) as u32;
        Self {
            points: solo
                .iter()
                .map(|spawn| ffa_spawn::Point {
                    position: [spawn.position.x, spawn.position.y, spawn.position.z],
                    enemy_radius: ENEMY_RADIUS_M,
                })
                .collect(),
            starts: solo
                .iter()
                .map(|spawn| Start { at: spawn.position, yaw: mapdata::math::heading(mapdata::math::forward(spawn.rotation)) })
                .collect(),
            spawned: SpawnHistory::EMPTY,
            start_ms: start_ticks * TICK_MS,
            goal,
            won: None,
            crowded: vec![0; places],
        }
    }

    /// Where each of the players `due` at `tick` spawns, in their order, with the `living` where they stand.
    pub(crate) fn choose(&mut self, due: &[Place], living: &[Vec3], tick: u32) -> Vec<Start> {
        let living: Vec<[f32; 3]> = living.iter().map(|at| [at.x, at.y, at.z]).collect();
        let players: Vec<ffa_spawn::Due<()>> = due.iter().map(|&place| ffa_spawn::Due { place: place as u8, side: () }).collect();
        let mut chosen = [0; ffa_spawn::MAX_DUE];
        let places = self.crowded.len();
        let clear = ffa_spawn::clear_of(&self.points, &living);
        let time = self.start_ms + tick;
        let count = ffa_spawn::plan(&players, &self.points, &living, places, time, clear, &mut self.spawned, &mut chosen);
        assert_eq!(count, due.len(), "every due player has a point on a map with points");
        let clear = ffa_spawn::clear_of(&self.points, &living);
        for (&place, &point) in due.iter().zip(&chosen) {
            self.crowded[place] += u32::from(!clear(point, ()));
        }
        chosen[..count].iter().map(|&point| self.starts[point]).collect()
    }
}

impl LoneRule {
    /// How far the nearest solo point is from `at`, along the ground, m.
    pub(crate) fn nearest_start(&self, at: Vec3) -> f32 {
        self.starts.iter().map(|start| start.at.distance_xz(at)).fold(f32::INFINITY, f32::min)
    }

    /// `killer` killed `victim` at `tick` `with` what: his `kills`-th.
    pub(crate) fn kill(&mut self, killer: Place, victim: Place, with: KillWith, kills: u32, tick: u32) {
        let winner = match &mut self.goal {
            Goal::Kills { to_win } => (kills >= *to_win).then_some(killer),
            Goal::Catch(_) => None,
            Goal::Race(rule) => rule.kill(killer, victim, with, tick),
        };
        if self.won.is_none() {
            self.won = winner.map(|winner| (winner, tick));
        }
    }

    /// What the HUD shows everyone of the rule beside each place's kills, as a world tells the bots; none in the kill race.
    pub(crate) fn shown(&self) -> Option<LoneShown> {
        match &self.goal {
            Goal::Kills { .. } => None,
            Goal::Catch(rule) => rule.shown(),
            Goal::Race(rule) => Some(rule.shown()),
        }
    }
}

/// What a match of lone players is won by, and how far it is.
#[derive(Clone, Debug)]
pub(crate) enum Goal {
    /// Free for All and its twists: so many kills.
    Kills { to_win: u32 },
    /// Catch the Artifact.
    Catch(CatchRule),
    /// Arms Race.
    Race(RaceRule),
}

#[cfg(test)]
mod tests {
    use mapdata::project::Spawn;

    use super::*;

    const KILLS: Goal = Goal::Kills { to_win: KILLS_TO_WIN };

    fn map(points: &[(f32, i32)]) -> MapData {
        let spawns = points
            .iter()
            .map(|&(x, team)| Spawn {
                position: Vec3::new(x, 0.0, 0.0),
                rotation: Vec3::ZERO,
                team,
                priority: 0,
                point_id: 0,
                layer: String::new(),
            })
            .collect();
        MapData { project: "field/day_8".into(), spawns, ..MapData::default() }
    }

    fn at(starts: &[Start]) -> Vec<f32> {
        starts.iter().map(|start| start.at.x).collect()
    }

    /// Only the solo points are a lone match's, and a point near someone living is not given while a clear one is left.
    #[test]
    fn a_lone_player_spawns_on_a_clear_solo_point() {
        let mut rule = LoneRule::new(&map(&[(0.0, 0), (100.0, 1), (200.0, 2), (300.0, 2), (400.0, 2)]), 8, KILLS, 1);
        for tick in (0..200).map(|n| n * TICK_MS) {
            let starts = rule.choose(&[3], &[Vec3::new(205.0, 0.0, 0.0)], tick);
            // His last two points are left out: of the two clear ones he has one again only as a crowded choice.
            assert!(at(&starts).iter().all(|x| [200.0, 300.0, 400.0].contains(x)), "{starts:?}");
        }
        let mut rule = LoneRule::new(&map(&[(200.0, 2), (300.0, 2)]), 8, KILLS, 1);
        assert_eq!(at(&rule.choose(&[3], &[Vec3::new(205.0, 0.0, 0.0)], 0)), [300.0]);
        assert_eq!(rule.crowded, [0; 8]);
    }

    /// Players due at one tick never share a point while another is left, and nobody is given his last two.
    #[test]
    fn the_players_of_a_tick_are_spread_and_none_repeats_his_last_points() {
        let points: Vec<(f32, i32)> = (0..30).map(|n| (n as f32 * 25.0, 2)).collect();
        let mut rule = LoneRule::new(&map(&points), 10, KILLS, 7);
        let due: Vec<Place> = (0..10).collect();
        let mut last: Vec<Vec<f32>> = vec![Vec::new(); 10];
        for tick in (0..20).map(|n| n * 8_000) {
            let xs = at(&rule.choose(&due, &[], tick));
            for (place, &x) in xs.iter().enumerate() {
                assert_eq!(xs.iter().filter(|&&other| other == x).count(), 1, "{xs:?}");
                assert!(!last[place].iter().rev().take(2).any(|&was| was == x), "place {place} at {x} again: {:?}", last[place]);
                last[place].push(x);
            }
        }
    }

    /// With everyone standing on every point nothing is clear: the player gets one all the same, and it is counted.
    #[test]
    fn a_spawn_with_no_clear_point_is_counted() {
        let points = [(0.0, 2), (30.0, 2), (60.0, 2), (90.0, 2)];
        let mut rule = LoneRule::new(&map(&points), 8, KILLS, 1);
        let living: Vec<Vec3> = points.iter().map(|&(x, _)| Vec3::new(x + 1.0, 0.0, 0.0)).collect();
        rule.choose(&[5], &living, 0);
        assert_eq!(rule.crowded, [0, 0, 0, 0, 0, 1, 0, 0]);
    }

    /// Another seed is another match from its first spawns on, the same seed the same.
    #[test]
    fn the_seed_draws_the_first_spawns() {
        let points: Vec<(f32, i32)> = (0..40).map(|n| (n as f32 * 25.0, 2)).collect();
        let first = |seed| at(&LoneRule::new(&map(&points), 8, KILLS, seed).choose(&(0..8).collect::<Vec<_>>(), &[], 0));
        assert_eq!(first(1), first(1));
        assert_ne!(first(1), first(2));
    }

    #[test]
    fn the_first_to_the_kills_wins_the_race() {
        let mut rule = LoneRule::new(&map(&[(0.0, 2)]), 8, Goal::Kills { to_win: 3 }, 1);
        rule.kill(4, 1, KillWith::Gun, 2, 100);
        assert_eq!(rule.won, None);
        rule.kill(4, 2, KillWith::Blast, 3, 150);
        rule.kill(2, 4, KillWith::Gun, 3, 200);
        assert_eq!(rule.won, Some((4, 150)));
    }
}
