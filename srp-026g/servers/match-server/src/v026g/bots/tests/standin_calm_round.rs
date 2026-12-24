//! Two calm men on their round in the stand-in's match: how it looks to whoever watches them.

use mission::Span;
use mission::map::Round as Order;

use super::alert::Kind;
use super::objective::{Mode, TeamMode};
use super::plays::round::{Behind, Leg, Round, Stop};
use super::side::Scope;
use super::tuning::CrewTunings;
use super::*;

const WAIT: Span = Span { low: 4.0, high: 15.0 };
/// The stops, a square on the open side of the field.
const STOPS: [Vec3; 4] = [Vec3::new(12.0, 0.0, 32.0), Vec3::new(30.0, 0.0, 32.0), Vec3::new(30.0, 0.0, 14.0), Vec3::new(12.0, 0.0, 14.0)];
/// Where the two are when the match begins.
const STARTS: [Vec3; 2] = [STOPS[0], Vec3::new(12.0, 0.0, 30.0)];
const MATCH_MS: u32 = 150_000;
/// A tick moves a man who walks more than this, metres: a stop ends in steps too small to see.
const MOVES_M: f32 = 0.005;

/// A man at a tick of the game.
#[derive(Clone, Copy)]
struct Seen {
    feet: Vec3,
    yaw: f32,
}

/// The two men, tick by tick.
fn walked() -> [Vec<Seen>; 2] {
    walked_as([Kind::ANY_MAN; 2])
}

/// The two of these kinds.
fn walked_as(kinds: [Kind; 2]) -> [Vec<Seen>; 2] {
    watched(kinds, |_, _| {})
}

/// The same, with a look at the bots at each time of the match before they go on.
fn watched(kinds: [Kind; 2], mut look: impl FnMut(&Bots, u32)) -> [Vec<Seen>; 2] {
    let looks = vec![Vec3::new(20.0, 0.0, 22.0), Vec3::new(2.0, 0.0, 36.0)];
    let way = STOPS.map(|at| Leg::Stop(Stop { at, wait: Some(WAIT), looks: looks.clone() }));
    let round = |behind| Round { way: way.to_vec(), order: Order::OneWay, behind };
    let scopes = [Scope::whole(Side::FIRST); 2];
    let tunings = CrewTunings::new(Arc::new(Tuning::bench()));
    let seats: Vec<Seat> = scopes.iter().map(|scope| Seat { side: scope.side(), crew: tunings.crew_of(scope.side()) }).collect();
    let world = super::tactics::tests::field();
    let mut bots = Bots::new_with(0xCA1, Mode::Teams(TeamMode::TeamDeathmatch), 0, &scopes, &[true; 2], &[None; 2], tunings, Trace::none(0));
    bots.map_ready(world.clone());
    let mut game = Game::seated(world.clone(), &seats, 5, None, None, None);
    let gap = Span { low: 1.0, high: 3.0 };
    for (place, behind) in [None, Some(Behind { first: 0, gap })].into_iter().enumerate() {
        let body = &mut game.bodies[place];
        (body.feet, body.node) = (STARTS[place], world.grid.locate(STARTS[place], 1.0));
        body.calm.tell(true);
        bots.entered(place, true, 0);
        bots.tell_calm(place, 0, true);
        bots.set_kind(place, kinds[place]);
        bots.give_duty(place, Some(Duty::Round(round(behind))));
    }
    let mut seen = [Vec::new(), Vec::new()];
    let mut next_world = 1_000;
    for clock in (25..=MATCH_MS).step_by(25) {
        while game.tick + TICK_MS <= clock {
            game.step();
            for (body, seen) in game.bodies.iter().zip(&mut seen) {
                seen.push(Seen { feet: body.feet, yaw: body.yaw });
            }
        }
        if clock >= next_world {
            next_world += 1_000;
            if let Some((_, fixes, health, facts)) = game.world_at(clock / TICK_MS * TICK_MS - 300) {
                for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
                    bots.fixed(place, fix, Some(health));
                }
                bots.facts(facts);
            }
        }
        look(&bots, clock);
        let (made, _) = bots.poll(Clock::running(clock, 600.0, 900.0));
        for made in &made {
            game.take_input(&bots, made);
        }
    }
    seen
}

/// The ticks in which he stands for a second at the least, first and last, each time.
fn stays(seen: &[Seen]) -> Vec<(usize, usize)> {
    let moves = seen.windows(2).map(|two| two[0].feet.distance_xz(two[1].feet) > MOVES_M);
    let mut stays: Vec<(usize, usize)> = Vec::new();
    for (tick, moves) in moves.enumerate() {
        match stays.last_mut() {
            _ if moves => {}
            Some((_, last)) if *last + 1 == tick => *last = tick,
            _ => stays.push((tick, tick)),
        }
    }
    stays.retain(|(first, last)| last - first >= 20);
    stays
}

#[test]
fn two_calm_men_walk_slowly_turn_slowly_and_never_stop_or_set_off_together() {
    let seen = walked();
    for (man, seen) in seen.iter().enumerate() {
        for (tick, two) in seen.windows(2).enumerate() {
            let metres = two[0].feet.distance_xz(two[1].feet);
            assert!(metres < 1.8 * 0.05, "man {man} goes {metres} m in the tick {tick}");
            let turn = kin::wrap(two[1].yaw - two[0].yaw).abs();
            assert!(turn < 0.5, "man {man} turns by {turn} in the tick {tick}");
        }
        let stays = stays(seen);
        assert!(stays.len() > 4, "man {man} stands {} times", stays.len());
        for &(first, last) in &stays {
            let feet = seen[first].feet;
            let beside = STOPS.iter().map(|stop| stop.distance_xz(feet)).fold(f32::INFINITY, f32::min);
            assert!(beside < 3.0, "man {man} stands {beside} m from the nearest stop, at {feet:?}");
            // The match may end while he stands. He turns to his way before he goes.
            let seconds = (last - first) as f32 * 0.05;
            assert!(last + 2 == seen.len() || (3.5..=20.0).contains(&seconds), "man {man} stands for {seconds} s");
        }
    }
    let [one, other] = [0, 1].map(|man| stays(&seen[man]));
    // They are put into the match together.
    for (tick, what) in one[1..].iter().flat_map(|&(stops, goes)| [(stops, "stop"), (goes, "set off")]) {
        let together = other[1..].iter().any(|&(stops, goes)| [stops, goes].iter().any(|at| at.abs_diff(tick) < 2 && tick + 2 < seen[0].len()));
        assert!(!together, "both {what} at the tick {tick}");
    }
}

/// Every 5 s it is reckoned where the two will be and look in the next 20 s. Whoever asks allows for a second sooner or later.
#[test]
fn what_is_reckoned_of_two_men_ahead_is_what_they_then_do() {
    use foresight::men::{STEP_MS, Stand};

    const AHEAD_MS: u32 = 20_000;
    let mut reckoned: Vec<(u32, Place, Vec<Stand>)> = Vec::new();
    let seen = watched([Kind::ANY_MAN; 2], |bots, clock| {
        if clock % 5_000 == 0 && (10_000..MATCH_MS - AHEAD_MS).contains(&clock) {
            let view = bots.view(&Clock::running(clock, 600.0, 900.0));
            let ahead = bots.on_duty_ahead(&view, Scope::whole(Side::FIRST), (AHEAD_MS / STEP_MS) as usize);
            assert_eq!(ahead.len(), 2, "at {clock}");
            reckoned.extend(ahead.into_iter().map(|(man, stands)| (clock, man, stands)));
        }
    });
    let is_like = |did: Seen, stand: &Stand| {
        did.feet.distance_xz(stand.feet) < 1.0 && kin::wrap(did.yaw - stand.yaw).abs() < 20.0_f32.to_radians()
    };
    let (mut asked, mut off) = (0, 0);
    for (from, man, stands) in &reckoned {
        let slack = (1_000 / STEP_MS) as usize;
        for step in 0..stands.len() {
            let tick = (from + step as u32 * STEP_MS) / TICK_MS;
            let about = &stands[step.saturating_sub(slack)..(step + slack + 1).min(stands.len())];
            asked += 1;
            off += usize::from(!about.iter().any(|stand| is_like(seen[*man][tick as usize - 1], stand)));
        }
    }
    assert!(asked > 3_000 && off * 20 < asked, "{off} of {asked} moments were otherwise");
}

/// The first turns three times as slowly as any man, the second three times as fast.
#[test]
fn a_man_turns_as_slowly_as_his_kind_does() {
    let kinds = [3.0, 1.0 / 3.0].map(|seconds| Kind::ANY_MAN.turning_in(Some(seconds)).expect("a turn"));
    let fastest = walked_as(kinds)
        .map(|seen| seen.windows(2).map(|two| kin::wrap(two[1].yaw - two[0].yaw).abs()).fold(0.0_f32, f32::max));
    assert!(fastest[0] < fastest[1], "{fastest:?}");
}
