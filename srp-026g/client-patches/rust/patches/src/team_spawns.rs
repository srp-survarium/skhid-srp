//! Patch 245: team spawns on a map without sides (docs/notes/team-spawns.md).
//!
//! A map whose two teams' respawn points stand in the same places (Training Camp's Team Deathmatch
//! and Freeze Tag, every one of its 47 places a point of each team) has no sides, and the game's own
//! choice (select_respawn_points 0x3171D0: one of the team's points no living player stands on, by
//! the rule's random) took no account of the enemies: a respawn behind a living enemy, and at a
//! round's start both teams' players on one place (the tick lists the living once, before it
//! chooses for team 0 and then team 1, so neither choice sees the other's). On such a map each
//! due player of a team, in the tick's order, takes a point that:
//!
//! - passes the game's own clear test, and is [`SPACING`] from every point given at this tick
//!   (either team's): never two players on one place;
//! - is safe when it can be: [`SAFE`] from every threat (each living enemy, each point an enemy
//!   was given at this tick) and out of the sight of each (no clear line from its eyes through the
//!   static world); of the safe points, those nearest a teammate (living, or given a point at this
//!   tick): the nearest third, [`NEAR`] at least, so a team spawns on its own side of the fight;
//! - with no safe point, one of the [`FALLBACK`] farthest from the nearest threat.
//!
//! Among those, Free for All's turn of the match time and the place picks one: no unsynchronized
//! randomness, no state of its own past the tick ([`Given`], emptied at the respawn tick's start), so
//! every game, a late joiner, a rollback and a replay choose alike. A map with sides (every other
//! one) keeps the game's choice, byte for byte.

#![forbid(unsafe_code)]

use crate::free_for_all::{distance_squared, turn};
use crate::vostok::{
    Context, Flow, GameCell, Group, NoExit, PointIndex, RespawnSelect, Side, TeamSpawnsOnSelectExit, TwoTeams,
};

/// The tick's vectors hold 20 players (a match's places).
const MAX_DUE: usize = 20;
/// A team's points a choice considers (Training Camp has 47).
const MAX_POINTS: usize = 128;
/// No two points given at one tick nearer than this (metres).
const SPACING: f32 = 2.0;
/// A safe point is this far from every threat (metres), Free for All's clear radius.
const SAFE: f32 = 20.0;
/// Of the safe points, at least this many nearest a teammate are offered.
const NEAR: usize = 3;
/// With no safe point, this many farthest from the nearest threat are offered.
const FALLBACK: usize = 3;

/// One of the team's points, as the choice sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate {
    pub position: [f32; 3],
    /// The game's own clear test for the due player's side.
    pub clear: bool,
}

/// A player the choice measures from: living, or given a point at this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub team: TwoTeams,
    pub position: [f32; 3],
}

/// The points given at this tick, both teams' (the tick chooses team 0's, then team 1's).
#[derive(Clone, Copy, Debug)]
pub struct Given {
    count: usize,
    bodies: [Body; MAX_DUE],
}

impl Given {
    pub const EMPTY: Given = Given { count: 0, bodies: [Body { team: TwoTeams::Zero, position: [0.0; 3] }; MAX_DUE] };

    pub fn bodies(&self) -> &[Body] {
        &self.bodies[..self.count]
    }

    fn push(&mut self, body: Body) {
        if let Some(slot) = self.bodies.get_mut(self.count) {
            *slot = body;
            self.count += 1;
        }
    }
}

/// Which of a team's points a due player of the team at a place takes: an index of
/// `points`, or None when none is open (he waits for the next tick, as in the game). `living` are
/// the players in the world, `given` the points given at this tick (this one is added), `sees`
/// whether the line is clear from a threat's eyes (its index in `living` then `given`, where it
/// stands) to a point's (its index, where it stands): asked once a threat and a point, at most.
#[allow(clippy::too_many_arguments)]
pub fn choose(
    team: TwoTeams,
    place: u8,
    time: u32,
    points: &[Candidate],
    living: &[Body],
    given: &mut Given,
    mut sees: impl FnMut(usize, [f32; 3], usize, [f32; 3]) -> bool,
) -> Option<usize> {
    let points = points.get(..MAX_POINTS).unwrap_or(points);
    let threats = || living.iter().chain(given.bodies()).filter(|body| body.team != team);
    let friends = || living.iter().chain(given.bodies()).filter(|body| body.team == team);
    let open = |j: usize| {
        let point = points[j];
        point.clear
            && given.bodies().iter().all(|body| distance_squared(body.position, point.position) >= SPACING * SPACING)
    };
    let nearest = |from: [f32; 3], bodies: &mut dyn Iterator<Item = &Body>| {
        bodies.fold(f32::INFINITY, |least, body| least.min(distance_squared(from, body.position)))
    };
    // (index, the squared distance that orders it), in map order.
    let mut offer = [(0usize, 0.0f32); MAX_POINTS];
    let mut held = 0;
    for j in (0..points.len()).filter(|&j| open(j)) {
        let at = points[j].position;
        // Far from every threat first: a ray only for a point that is.
        let far = threats().all(|threat| distance_squared(threat.position, at) >= SAFE * SAFE);
        let unseen = far
            && living.iter().chain(given.bodies()).enumerate().all(|(k, body)| {
                body.team == team || !sees(k, body.position, j, at)
            });
        if unseen {
            offer[held] = (j, nearest(at, &mut friends()));
            held += 1;
        }
    }
    let count = if held > 0 {
        let has_friend = friends().next().is_some();
        let near = if has_friend { held.div_ceil(3).max(NEAR).min(held) } else { held };
        if near < held {
            offer[..held].sort_unstable_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        }
        near
    } else {
        for j in (0..points.len()).filter(|&j| open(j)) {
            offer[held] = (j, nearest(points[j].position, &mut threats()));
            held += 1;
        }
        offer[..held].sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        held.min(FALLBACK)
    };
    if count == 0 {
        return None;
    }
    let (j, _) = offer[turn(time, place, count)];
    given.push(Body { team, position: points[j].position });
    Some(j)
}

/// Whether a map's teams share their places: some point of team 1 stands within the enemy radius
/// of a point of team 0, where the game's choice can put both teams' players at once.
pub fn without_sides(zero: &[([f32; 3], f32)], one: &[[f32; 3]]) -> bool {
    one.iter().any(|&b| zero.iter().any(|&(a, radius)| distance_squared(a, b) < radius * radius))
}

static GIVEN: GameCell<Given> = GameCell::new(Given::EMPTY);

/// A threat's sight of a point, once cast.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Seen {
    Unknown,
    Clear,
    Blocked,
}

/// The respawn rule's tick starts: nothing is given at it yet.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    GIVEN.set(ctx.thread(), Given::EMPTY);
    Flow::Continue
}

/// The tick's selection for a team's due players: ours on a map without sides, the game's on any
/// other (and a free-for-all's is patch 142's, before this).
pub fn on_select(ctx: &mut Context<'_>) -> Flow<TeamSpawnsOnSelectExit> {
    let thread = ctx.thread();
    let Some(mut select) = RespawnSelect::at(ctx) else { return Flow::Continue };
    let Some(team) = select.team() else { return Flow::Continue };
    let mut zero = [([0.0f32; 3], 0.0f32); MAX_POINTS];
    let mut zero_count = 0;
    for (slot, (_, point)) in zero.iter_mut().zip(select.points(Group::Team(TwoTeams::Zero))) {
        *slot = (point.position, point.enemy_radius);
        zero_count += 1;
    }
    let mut one = [[0.0f32; 3]; MAX_POINTS];
    let mut one_count = 0;
    for (slot, (_, point)) in one.iter_mut().zip(select.points(Group::Team(TwoTeams::One))) {
        *slot = point.position;
        one_count += 1;
    }
    if !without_sides(&zero[..zero_count], &one[..one_count]) {
        return Flow::Continue;
    }
    let mut living = [Body { team: TwoTeams::Zero, position: [0.0; 3] }; MAX_DUE];
    let mut living_count = 0;
    // A team match has no player of a side of his own.
    for (side, position) in select.living_sides() {
        if let (Side::Team(team), Some(slot)) = (side, living.get_mut(living_count)) {
            *slot = Body { team, position };
            living_count += 1;
        }
    }
    let group = Group::Team(team);
    let mut points = [Candidate { position: [0.0; 3], clear: false }; MAX_POINTS];
    let mut indices = [None::<PointIndex>; MAX_POINTS];
    let mut point_count = 0;
    for ((slot, index), (at, point)) in points.iter_mut().zip(indices.iter_mut()).zip(select.points(group)) {
        *slot = Candidate { position: point.position, clear: select.is_clear(at, Side::Team(team)) };
        *index = Some(at);
        point_count += 1;
    }
    let mut due = [0u8; MAX_DUE];
    let mut due_count = 0;
    for (slot, player) in due.iter_mut().zip(select.due()) {
        *slot = player.place;
        due_count += 1;
    }
    let time = select.time();
    let sight = select.sight();
    // Each threat's sight of each point, cast once for the whole selection (a threat is a living
    // player or a point given at this tick, by its index in the two in turn, which only grow).
    let mut seen = [[Seen::Unknown; MAX_POINTS]; 2 * MAX_DUE];
    let mut sees = |k: usize, from: [f32; 3], j: usize, to: [f32; 3]| {
        let Some(cell) = seen.get_mut(k).and_then(|row| row.get_mut(j)) else { return false };
        if *cell == Seen::Unknown {
            let clear = sight.as_ref().is_some_and(|sight| sight.clear(from, to));
            *cell = if clear { Seen::Clear } else { Seen::Blocked };
        }
        *cell == Seen::Clear
    };
    let mut given = GIVEN.get(thread);
    let mut chosen = [None::<PointIndex>; MAX_DUE];
    for (slot, &place) in chosen.iter_mut().zip(&due[..due_count]) {
        let living = &living[..living_count];
        let Some(j) = choose(team, place, time, &points[..point_count], living, &mut given, &mut sees) else {
            // The rest wait for the next tick, as the game's own choice leaves them.
            break;
        };
        *slot = indices[j];
    }
    // The tick spawns each due player at his chosen point, in order.
    for at in chosen.into_iter().map_while(|at| at) {
        select.choose(at);
    }
    GIVEN.set(thread, given);
    Flow::Exit(TeamSpawnsOnSelectExit::Done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f32, z: f32) -> Candidate {
        Candidate { position: [x, 0.0, z], clear: true }
    }

    fn body(team: TwoTeams, x: f32, z: f32) -> Body {
        Body { team, position: [x, 0.0, z] }
    }

    fn blind(_: usize, _: [f32; 3], _: usize, _: [f32; 3]) -> bool {
        false
    }

    /// Training Camp's case: both teams' groups the same places, everyone due at a round's start.
    fn shared() -> Vec<Candidate> {
        (0..47).map(|i| point((i % 7) as f32 * 9.0, (i / 7) as f32 * 9.0)).collect()
    }

    #[test]
    fn a_round_start_never_puts_two_players_on_one_place() {
        for time in (0..200_000).step_by(997) {
            let mut given = Given::EMPTY;
            let points = shared();
            for (team, places) in [(TwoTeams::Zero, 0..10u8), (TwoTeams::One, 10..20u8)] {
                for place in places {
                    choose(team, place, time, &points, &[], &mut given, blind).expect("a point");
                }
            }
            let bodies = given.bodies();
            assert_eq!(bodies.len(), 20);
            for (i, a) in bodies.iter().enumerate() {
                for b in &bodies[i + 1..] {
                    assert!(distance_squared(a.position, b.position) >= SPACING * SPACING, "{time}: {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn three_a_side_at_a_round_start_spawn_apart_from_the_enemy() {
        for time in (0..200_000).step_by(991) {
            let mut given = Given::EMPTY;
            let points = shared();
            for place in 0..3 {
                choose(TwoTeams::Zero, place, time, &points, &[], &mut given, blind).unwrap();
            }
            for place in 3..6 {
                choose(TwoTeams::One, place, time, &points, &[], &mut given, blind).unwrap();
            }
            let bodies = given.bodies();
            for a in bodies.iter().filter(|b| b.team == TwoTeams::One) {
                for b in bodies.iter().filter(|b| b.team == TwoTeams::Zero) {
                    assert!(distance_squared(a.position, b.position) >= SAFE * SAFE, "{time}: {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn a_respawn_is_safe_from_living_enemies_and_near_his_team() {
        let points = shared();
        let living = [body(TwoTeams::One, 0.0, 0.0), body(TwoTeams::One, 9.0, 0.0), body(TwoTeams::Zero, 45.0, 45.0)];
        for time in (0..100_000).step_by(499) {
            let mut given = Given::EMPTY;
            let j = choose(TwoTeams::Zero, 4, time, &points, &living, &mut given, blind).unwrap();
            let at = points[j].position;
            assert!(living[..2].iter().all(|enemy| distance_squared(enemy.position, at) >= SAFE * SAFE));
            // The nearest third of the safe points to his living teammate: within 30 m of him.
            assert!(distance_squared(living[2].position, at) <= 30.0 * 30.0, "{time}: {at:?}");
        }
    }

    #[test]
    fn a_point_an_enemy_sees_is_not_safe() {
        let points = [point(0.0, 0.0), point(40.0, 0.0), point(0.0, 40.0)];
        let living = [body(TwoTeams::One, 40.0, 40.0)];
        // The enemy sees the two points on the axes' far ends, not the corner.
        let sees = |_: usize, _: [f32; 3], _: usize, to: [f32; 3]| to[0] != 0.0 || to[2] != 0.0;
        for time in 0..500 {
            let mut given = Given::EMPTY;
            assert_eq!(choose(TwoTeams::Zero, 1, time, &points, &living, &mut given, sees), Some(0));
        }
    }

    #[test]
    fn with_no_safe_point_the_farthest_from_the_threats() {
        let points = [point(0.0, 0.0), point(5.0, 0.0), point(10.0, 0.0), point(15.0, 0.0), point(1.0, 0.0)];
        let living = [body(TwoTeams::One, -5.0, 0.0)];
        for time in 0..500 {
            let mut given = Given::EMPTY;
            let j = choose(TwoTeams::Zero, 2, time, &points, &living, &mut given, blind).unwrap();
            assert!([1, 2, 3].contains(&j), "{time}: {j}");
        }
    }

    #[test]
    fn the_games_clear_test_still_holds_and_none_open_waits() {
        let mut points = [point(0.0, 0.0), point(30.0, 0.0)];
        points[1].clear = false;
        let mut given = Given::EMPTY;
        assert_eq!(choose(TwoTeams::One, 0, 7, &points, &[], &mut given, blind), Some(0));
        // The other point is not clear, the first is given: nothing open.
        assert_eq!(choose(TwoTeams::One, 1, 7, &points, &[], &mut given, blind), None);
    }

    #[test]
    fn only_a_map_whose_teams_share_places_is_without_sides() {
        let zero = [([0.0, 0.0, 0.0], 1.2), ([50.0, 0.0, 0.0], 1.2)];
        assert!(without_sides(&zero, &[[50.0, 0.0, 0.5]]));
        assert!(!without_sides(&zero, &[[25.6, 0.0, 0.0], [80.0, 0.0, 0.0]]));
        assert!(!without_sides(&zero, &[]));
    }

    #[test]
    fn the_same_inputs_choose_the_same() {
        let points = shared();
        let living = [body(TwoTeams::One, 20.0, 20.0)];
        let mut a = Given::EMPTY;
        let mut b = Given::EMPTY;
        for place in 0..5 {
            assert_eq!(
                choose(TwoTeams::Zero, place, 12_345, &points, &living, &mut a, blind),
                choose(TwoTeams::Zero, place, 12_345, &points, &living, &mut b, blind)
            );
        }
    }
}
