//! The camper traps of bots that play alone, through their commanders (`commander/lone_traps.rs`): a place a bot was killed from
//! again and again is one it may trap the way into, for itself alone.

use survarium::v026g::maps::SOLO_TEAM;

use super::*;
use crate::v026g::bots::know::CamperTrapState;
use crate::v026g::bots::objective::{LoneMode, Mode};
use crate::v026g::bots::plays::PlayKind;
use crate::v026g::bots::threat::SpotRules;
use crate::v026g::bots::traps::{Habit, TrapKit};
use crate::v026g::bots::tuning::CrewTunings;

/// Where the killer stands: just past the wall of the tests' field (at x = 40, from z = 0 to 25), out of the west's sight.
const HELD: Vec3 = Vec3::new(42.0, 0.0, 10.0);
/// His place, and the one of the bot he killed.
const KILLER: usize = 2;
const KILLED: usize = 0;

/// Three bots, each alone and with a trap, on the tests' field in play, after one poll; the clock of it.
fn room() -> (Bots, u32) {
    let world = super::tactics::tests::field_with(|map| {
        let spawn = |(x, z)| mapdata::Spawn { position: Vec3::new(x, 0.0, z), team: SOLO_TEAM, ..map.spawns[0].clone() };
        map.spawns = [(5.0, 6.0), (12.0, 34.0), (75.0, 10.0)].map(spawn).to_vec();
    });
    let tunings = CrewTunings::new(Arc::new(Tuning::default()));
    let mut bots =
        Bots::new_with(0x10E5, Mode::Lone(LoneMode::FreeForAll), 0, &[0, 1, 2].map(Side::Lone), &[true; 3], &[None; 3], tunings, Trace::none(0));
    bots.map_ready(world);
    for (place, at) in [(KILLED, Vec3::new(24.0, 0.0, 14.0)), (1, Vec3::new(70.0, 0.0, 30.0)), (KILLER, HELD)] {
        bots.entered(place, true, 0);
        let fix = Fix {
            fall: None, controller: None, gates: None, jump: None, carried: None, time: 1_000, alive: true, inserted: 100,
            feet: Some(at), yaw: 0.0, pitch: 0.0, keys: 0, speed: Some(0.0),
        };
        bots.fixed(place, fix, Some(1.0));
        bots.bots[place].as_mut().unwrap().features.traps.habit = Habit::carry(TrapKit { count: 1, key: 1 });
    }
    let now = 1_100;
    bots.poll(Clock { clock: now, time_left_s: 600.0, total_s: 900.0, match_runs: true });
    (bots, now)
}

/// `deaths` of the killed bot by the killer from his place, as its side remembers them.
fn killed(bots: &mut Bots, deaths: usize, now: u32) {
    let scope = Scope::whole(Side::Lone(KILLED));
    let rules = SpotRules::of(&bots.tuning_of(scope).threat);
    for (i, victim) in [Vec3::new(30.0, 0.0, 30.0), Vec3::new(34.0, 0.0, 32.0)].into_iter().take(deaths).enumerate() {
        bots.sides.of_mut(scope).features.threat.spots.died(victim, KILLER, HELD, now, now + i as u32, rules);
    }
}

/// Polls for `ms`, and says whether the killed bot was sent to trap his way in, and whether it took the play.
fn polled(bots: &mut Bots, from: u32, ms: u32) -> (bool, bool) {
    let (mut sent, mut going) = (false, false);
    for clock in (from + 100..=from + ms).step_by(100) {
        bots.poll(Clock { clock, time_left_s: 600.0, total_s: 900.0, match_runs: true });
        let points = &bots.sides.of(Scope::whole(Side::Lone(KILLED))).knowledge.trapping.camper_traps;
        sent |= points.iter().any(|c| c.shooter == KILLER && matches!(c.state, CamperTrapState::Sent { placer: KILLED, .. }));
        going |= bots.bots[KILLED].as_ref().unwrap().playing.assignment.as_ref().is_some_and(|a| a.kind == PlayKind::TrapSpot);
    }
    (sent, going)
}

/// Killed twice from one place by one player, a lone bot goes to trap the way there itself. It opens no job of a team's on the
/// place, and nobody else is told of it.
#[test]
fn a_player_alone_goes_to_trap_the_way_to_a_place_it_was_killed_from_twice() {
    let (mut bots, now) = room();
    killed(&mut bots, 2, now);
    assert_eq!(polled(&mut bots, now, 3_000), (true, true), "sent, and on its way");
    let own = bots.sides.of(Scope::whole(Side::Lone(KILLED)));
    let point = own.knowledge.trapping.camper_traps.first().expect("the way in");
    let tactics = bots.tactics.as_ref().unwrap();
    assert!(!tactics.in_spawn_area(point.at, None), "{:?}", point.at);
    assert!(own.features.threat.jobs.is_empty() && own.features.threat.breaches.is_empty());
    for other in [1, KILLER] {
        assert!(bots.sides.of(Scope::whole(Side::Lone(other))).knowledge.trapping.camper_traps.is_empty(), "place {other} is told nothing");
    }
}

/// `n` traps of another bot, far off.
fn others_traps(bots: &mut Bots, n: usize, now: u32) {
    for k in 0..n {
        bots.sides.of_mut(Scope::whole(Side::Lone(1))).knowledge.trapping.traps.promise(1, Vec3::new(60.0 + 3.0 * k as f32, 0.0, 36.0), now);
    }
}

/// With the room's limit of traps full nobody is sent to lay one, and one on its way when it fills is let go.
#[test]
fn a_player_alone_goes_to_no_way_in_while_the_room_has_all_its_traps() {
    let limit = usize::from(Tuning::default().traps.cap_crew);
    let (mut bots, now) = room();
    others_traps(&mut bots, limit, now);
    killed(&mut bots, 2, now);
    assert_eq!(polled(&mut bots, now, 3_000), (false, false));
    let point = |bots: &Bots| bots.sides.of(Scope::whole(Side::Lone(KILLED))).knowledge.trapping.camper_traps.first().map(|c| c.state);
    assert_eq!(point(&bots), Some(CamperTrapState::Open), "the way in is known");

    let (mut bots, now) = room();
    others_traps(&mut bots, limit - 1, now);
    killed(&mut bots, 2, now);
    assert_eq!(polled(&mut bots, now, 1_500), (true, true), "one is left");
    others_traps(&mut bots, 1, now + 1_500);
    polled(&mut bots, now + 1_500, 1_000);
    assert_eq!(point(&bots), Some(CamperTrapState::Open), "let go");
    assert_eq!(polled(&mut bots, now + 2_500, 1_000), (false, false));
}

/// One death is no place held: no trap is asked for.
#[test]
fn a_player_alone_killed_once_from_a_place_traps_no_way_to_it() {
    let (mut bots, now) = room();
    killed(&mut bots, 1, now);
    assert_eq!(polled(&mut bots, now, 2_000), (false, false));
    assert!(bots.sides.of(Scope::whole(Side::Lone(KILLED))).knowledge.trapping.camper_traps.is_empty());
}
