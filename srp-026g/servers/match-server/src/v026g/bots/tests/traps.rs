use super::*;

use crate::v026g::bots::objective::{Mode, TeamMode};
use crate::v026g::bots::traps::{Habit, TrapKit};

/// One bot of team 0 on the stand-in field, with a human of team 1 far off,
/// for `seconds`. `kit`: the traps it carries. Returns the bot's tick-by-tick
/// actions, the pitch its body had at each, and the bots.
fn run(kit: Option<TrapKit>, tuning: Tuning, seconds: u32) -> (Vec<(u32, u32, f32)>, Bots) {
    run_with(kit, tuning, seconds, None)
}

/// [`run`], with an armed trap at `armed` in every world's objects section.
pub(super) fn run_with(
    kit: Option<TrapKit>,
    tuning: Tuning,
    seconds: u32,
    armed: Option<Vec3>,
) -> (Vec<(u32, u32, f32)>, Bots) {
    run_on(kit, tuning, seconds, |_| armed)
}

/// [`run_with`], the trap's place asked of the bots at each world (a trap
/// put on the bot's own route is found once it has one).
pub(super) fn run_on(
    kit: Option<TrapKit>,
    tuning: Tuning,
    seconds: u32,
    mut armed: impl FnMut(&Bots) -> Option<Vec3>,
) -> (Vec<(u32, u32, f32)>, Bots) {
    let world = soak_world();
    let teams = [0u8, 1];
    let mut bots = Bots::new(
        0x7A95,
        survarium::v026g::maps::RuleMode::TeamDeathmatch,
        0,
        &Side::of_bytes(&teams),
        &[true, false],
        &[None, None],
        Arc::new(tuning),
        Trace::none(0),
    );
    bots.map_ready(world.clone());
    let mut game = Game::new(world.clone(), &teams, 5, Some(30), None);
    game.use_ray_m = bots.match_wide_tuning().sense.use_ray_m;
    for (place, at) in [
        (0, Vec3::new(14.0, 0.0, 12.0)),
        (1, Vec3::new(70.0, 0.0, 12.0)),
    ] {
        game.bodies[place].node = world.grid.locate(at, 1.0);
        game.bodies[place].feet = at;
    }
    bots.entered(0, true, 0);
    // The enemy human (place 1) is in the match: the team's trap lanes are the humans' (`SideState::trap_lanes`).
    bots.entered(1, true, 0);
    if let Some(kit) = kit {
        bots.bots[0].as_mut().unwrap().features.traps.habit = Habit::carry(kit);
    }
    // The team has known enemy humans all over this half of the field for a
    // while (one human a lane cell, so none is throttled).
    let mut who = 100;
    for x in (6..=42).step_by(6) {
        for z in (0..=36).step_by(6) {
            who += 1;
            for k in 0..8 {
                bots.sides.of_mut(Scope::FIRST).knowledge.enemies.humans.knew(
                    who,
                    Vec3::new(x as f32, 0.0, z as f32),
                    k * 1_000,
                );
            }
        }
    }
    let mut sent = Vec::new();
    let (mut clock, mut next_world) = (0, 500);
    while clock < seconds * 1_000 {
        clock += 25;
        while game.tick + TICK_MS <= clock {
            game.step();
        }
        if clock >= next_world {
            next_world += 500;
            if let Some((_, fixes, health, facts)) = game.world_at(clock / TICK_MS * TICK_MS - 300)
            {
                for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
                    bots.fixed(place, fix, Some(health));
                }
                bots.facts(facts);
            }
            if let Some(at) = armed(&bots) {
                bots.traps_from_world(&objects_with(at, 1, 1_000), clock);
            }
        }
        let (made, _) = bots.poll(Clock::running(clock, 600.0, 900.0));
        for made in made {
            let r = made.input.rotation;
            let turn = (
                half_value(u16::from_le_bytes([r[0], r[1]])),
                half_value(u16::from_le_bytes([r[2], r[3]])),
            );
            if made.place == 0 {
                sent.push((made.time, made.input.actions, game.bodies[0].pitch));
            }
            let gun = Arms::fallback().primary.0;
            game.inputs[made.place].push_back((made.time, made.input.actions, turn, None, gun));
        }
    }
    (sent, bots)
}

/// A bot that carries traps, on a field the team knows an enemy human walks,
/// looks down and puts one down: the trap's key is down for one input and up
/// the next, the view steep enough for the head ray, one a life; the team
/// counts it. A bot with none, or with the habit off, never presses it.
#[test]
pub(crate) fn a_bot_that_carries_traps_puts_one_down_with_one_pulse_of_the_key() {
    let key = key::QUICK[1];
    let kit = TrapKit { count: 2, key };
    let (sent, bots) = run(Some(kit), Tuning::all_off(), 40);
    let down: Vec<usize> = (0..sent.len()).filter(|&i| sent[i].1 & key != 0).collect();
    eprintln!("key down at inputs {down:?}");
    assert_eq!(down.len(), 1, "one pulse: {down:?}");
    let i = down[0];
    assert!(
        i + 1 < sent.len() && sent[i + 1].1 & key == 0,
        "let go the next input"
    );
    // The view was steep near the press (the body's pitch as an elevation, radians; a look down is negative, and the
    // stand-in's body is a few inputs behind the bot's).
    let steepest = sent[i.saturating_sub(12)..=(i + 4).min(sent.len() - 1)]
        .iter()
        .map(|s| crate::v026g::bots::pitch::Pitch::new(s.2).elevation())
        .fold(0.0_f32, f32::min);
    assert!(steepest <= -0.6, "elevation {steepest}");
    let bot = bots.bots[0].as_ref().unwrap();
    assert_eq!(bot.features.traps.habit.placed_this_life(), 1);
    assert_eq!(bots.place_counts().placed, 1);
    assert_eq!(bots.place_counts().died_placing, 0);
    assert!(bots.react_counts().line().starts_with("trap react: rolls "));
    assert_eq!(bots.sides.of(Scope::FIRST).knowledge.trapping.traps.all().len(), 1);
    // None without the kit.
    let (sent, _) = run(None, Tuning::all_off(), 40);
    assert!(sent.iter().all(|s| s.1 & key == 0));
}

/// With the defaults (`press_landing_m` on) the habit looks down at the flatter look its eye allows and still
/// puts its trap down, once a life, and the head ray of the press lands it at least `press_landing_m` from where
/// the feet were at the press (a stand-in body walking on, so the feet move a little between the plan and the
/// press: the check is on the pose at the press).
#[test]
pub(crate) fn with_the_defaults_a_bot_still_places_its_trap_and_it_lands_away_from_its_feet() {
    let key = key::QUICK[1];
    let kit = TrapKit { count: 2, key };
    let (sent, bots) = run(Some(kit), Tuning::default(), 60);
    let down: Vec<usize> = (0..sent.len()).filter(|&i| sent[i].1 & key != 0).collect();
    assert!(!down.is_empty(), "no press in 60 s");
    // The pitch at each press is the aimed one (never the steepest look, which lands 0.85 m out at best).
    for &i in &down {
        // The view holds the aim through the release: the input that lets go of the key looks no steeper.
        assert!((sent[i + 1].2 - sent[i].2).abs() < 0.03, "pitch {} then {}", sent[i].2, sent[i + 1].2);
        assert!(sent[i].2 > -0.99, "pitch {} at the press", sent[i].2);
    }
    let bot = bots.bots[0].as_ref().unwrap();
    assert!(bot.features.traps.habit.placed_this_life() >= 1);
    assert!(bots.place_counts().placed >= 1);
}

/// A one-sided run (`SRP_BENCH_ONE_SIDE`) plays team 1 by the side-1 tuning, so `press_landing_m` is read per team:
/// the habit's think and its drive tick both take the tuning of the bot's own team (`Bots::tuning_of`, `think.rs`).
#[test]
pub(crate) fn the_landing_rule_is_read_from_the_bots_own_teams_tuning() {
    let mut other = Tuning::default();
    other.traps.press_landing_m = 0.5;
    let mut tunings = crate::v026g::bots::tuning::CrewTunings::new(Arc::new(Tuning::default()));
    tunings.give_second(Arc::new(other));
    let bots = Bots::new_with(
        0x7A96,
        Mode::Teams(TeamMode::TeamDeathmatch),
        0,
        &[Side::FIRST, Side::SECOND],
        &[true, true],
        &[None, None],
        tunings,
        Trace::none(0),
    );
    assert_eq!(bots.tuning_of(Scope::FIRST).traps.press_landing_m, 1.0);
    assert_eq!(bots.tuning_of(Scope::SECOND).traps.press_landing_m, 0.5);
}

/// A world's objects section with one placed trap in it (the record
/// `survarium::v026g::match_msgs::traps` reads) among other bytes.
pub(super) fn objects_with(at: Vec3, state: u8, placed_ms: u32) -> Vec<u8> {
    let mut b = vec![0u8; 12];
    b.push(state);
    b.extend_from_slice(&u32::MAX.to_le_bytes());
    let rows: [f32; 16] = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, at.x, at.y, at.z, 1.0,
    ];
    for f in rows {
        b.extend_from_slice(&f.to_le_bytes());
    }
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&placed_ms.to_le_bytes());
    b.extend_from_slice(&[0u8; 9]);
    b
}

/// The trap a bot promised is confirmed by the world that shows it, its
/// exact place replaces the bot's, the team's field shuts the floors round
/// it, and a world without it takes it away.
#[test]
pub(crate) fn a_world_confirms_the_promise_and_a_world_without_it_takes_it_away() {
    use crate::v026g::bots::trap_know::Phase;
    let kit = TrapKit {
        count: 2,
        key: key::QUICK[1],
    };
    let (_, mut bots) = run(Some(kit), Tuning::all_off(), 40);
    let promised = bots.sides.of(Scope::FIRST).knowledge.trapping.traps.all()[0];
    let Phase::Promised { released } = promised.phase else {
        panic!("{promised:?}");
    };
    // A world a second later shows it a hand's breadth off.
    let exact = promised.at + Vec3::new(0.1, 0.0, 0.05);
    let shown = bots.traps_from_world(&objects_with(exact, 1, released + 200), 41_000);
    assert_eq!(shown, 1);
    let trap = bots.sides.of(Scope::FIRST).knowledge.trapping.traps.all()[0];
    assert_eq!((trap.phase, trap.at), (Phase::Armed, exact));
    assert_eq!(bots.sides.of(Scope::FIRST).knowledge.trapping.traps.confirmed, 1);
    assert!(!bots.sides.of(Scope::FIRST).features.traps.field.is_empty());
    // The other team's list stays empty: it is not their trap.
    assert!(bots.sides.of(Scope::SECOND).knowledge.trapping.traps.all().is_empty());
    // Fired: spent, the floors are open again; the team's trap went off,
    // and nobody with a broken leg is near it.
    bots.traps_from_world(&objects_with(exact, 2, released + 200), 45_000);
    assert!(bots.sides.of(Scope::FIRST).features.traps.field.is_empty());
    assert_eq!(bots.own_trap_counts().fired, 1);
    assert_eq!(bots.own_trap_counts().own_team_caught, 0);
    // [A302] The match log has it once, whose it was and when it was placed.
    let went_off = bots.take_traps_went_off();
    assert_eq!(went_off.len(), 1, "{went_off:?}");
    assert_eq!((went_off[0].time, went_off[0].at, went_off[0].placed_ms, went_off[0].by), (45_000, exact, released + 200, Some((Side::FIRST, promised.by))));
    assert!(bots.take_traps_went_off().is_empty());
    // A world without it: gone.
    bots.traps_from_world(&[0u8; 20], 60_000);
    assert!(bots.sides.of(Scope::FIRST).knowledge.trapping.traps.all().is_empty());
}

/// [A302] A trap no team of bots knows (a human's) is logged when it goes off too, whatever the tuning: armed in one world,
/// fired in the next; a trap first seen fired is not (it went off before the server saw it armed).
#[test]
fn a_trap_that_went_off_is_logged_whoever_put_it() {
    let (_, mut bots) = run(None, Tuning::all_off(), 4);
    let at = Vec3::new(25.0, 0.0, 10.0);
    bots.traps_from_world(&objects_with(at, 2, 1_000), 5_000);
    assert!(bots.take_traps_went_off().is_empty(), "first seen fired");
    bots.traps_from_world(&objects_with(at, 1, 1_000), 5_500);
    assert!(bots.take_traps_went_off().is_empty());
    bots.traps_from_world(&objects_with(at, 2, 1_000), 6_000);
    let went_off = bots.take_traps_went_off();
    assert_eq!(went_off.len(), 1, "{went_off:?}");
    assert_eq!((went_off[0].time, went_off[0].placed_ms, went_off[0].by), (6_000, 1_000, None));
}

/// A trap the stand-in human put down is in his team's list from that tick, and only his team's; the next world that shows
/// it confirms it, as for a bot's own trap, and the bots' field of the team's traps has it.
#[test]
pub(crate) fn a_trap_of_the_stand_in_human_is_in_his_teams_list() {
    let (_, mut bots) = run(None, Tuning::all_off(), 4);
    let at = Vec3::new(25.0, 0.0, 10.0);
    assert!(bots.sides.of(Scope::FIRST).knowledge.trapping.traps.all().is_empty() && bots.sides.of(Scope::SECOND).knowledge.trapping.traps.all().is_empty());
    bots.bench_team_knows_trap(Scope::FIRST, 0, at, 5_000);
    assert_eq!(bots.sides.of(Scope::FIRST).knowledge.trapping.traps.standing_count(), 1);
    assert!(bots.sides.of(Scope::SECOND).knowledge.trapping.traps.all().is_empty(), "the other team does not know it");
    assert!(!bots.sides.of(Scope::FIRST).features.traps.field.is_empty(), "the team keeps off its floors");
    // The world that shows it (placed at the release) confirms it at its exact place.
    bots.traps_from_world(&objects_with(at + Vec3::new(0.2, 0.0, 0.0), 1, 5_000), 5_500);
    let known = bots.sides.of(Scope::FIRST).knowledge.trapping.traps.all();
    assert_eq!(known.len(), 1);
    assert_eq!((known[0].by, known[0].placed_ms, known[0].phase), (0, 5_000, crate::v026g::bots::trap_know::Phase::Armed));
}

/// A mission's man who was told of a trap keeps off it once, however often he is told: a man who comes back is told again.
#[test]
fn a_man_told_twice_of_a_trap_knows_it_once() {
    let (_, mut bots) = run(None, Tuning::all_off(), 4);
    let at = Vec3::new(25.0, 0.0, 10.0);
    bots.man_knows_trap(0, at, 5_000);
    bots.man_knows_trap(0, at, 5_000);
    let man = bots.bots[0].as_ref().expect("a bot at 0");
    assert_eq!(man.features.traps.mine.standing_count(), 1);
}

/// [G61] A trap the stand-in human put down with his team not told is his alone: in his own field (he keeps off it), not in his
/// team's list nor in a mate's field. The next world that shows it confirms it, and one without it drops it.
#[test]
fn a_trap_only_its_placer_knows_is_in_his_field_alone() {
    let (_, mut bots) = run(None, Tuning::all_off(), 4);
    let at = Vec3::new(25.0, 0.0, 10.0);
    let side = bots.bots[0].as_ref().expect("a bot at 0").side;
    bots.man_knows_trap(0, at, 5_000);
    let placer = bots.bots[0].as_ref().expect("a bot at 0");
    assert_eq!(placer.features.traps.mine.standing_count(), 1);
    assert_eq!(placer.features.traps.field.discs(), &[at][..], "he keeps off it");
    assert!(bots.sides.of(Scope::whole(side)).knowledge.trapping.traps.all().is_empty(), "his team is not told");
    // The team's field is what every other bot of the team is given (`traps::take_fields` with nothing of its own).
    assert!(bots.sides.of(Scope::whole(side)).features.traps.field.is_empty(), "nor does a mate keep off it");
    bots.traps_from_world(&objects_with(at + Vec3::new(0.2, 0.0, 0.0), 1, 5_000), 5_500);
    let mine = bots.bots[0].as_ref().expect("a bot at 0").features.traps.mine.all();
    assert_eq!((mine.len(), mine[0].phase), (1, crate::v026g::bots::trap_know::Phase::Armed));
    bots.traps_from_world(&[0u8; 20], 60_000);
    assert!(bots.bots[0].as_ref().expect("a bot at 0").features.traps.mine.all().is_empty(), "gone from the worlds, gone");
}

/// [#2081] A mate who sees the placer keeps off the trap it promised from its own next think on, not from the next commander tick:
/// the placer's think puts the promise in the team's field, and a mate that sees the placer takes it at its next think.
#[test]
fn a_mate_who_sees_the_placer_keeps_off_its_trap_at_its_own_next_think() {
    let world = soak_world();
    let teams = [0u8, 0, 1];
    let tuning = Tuning::default();
    let mut bots = Bots::new(0x7A96, survarium::v026g::maps::RuleMode::TeamDeathmatch, 0, &Side::of_bytes(&teams), &[true, true, false], &[None, None, None], Arc::new(tuning.clone()), Trace::none(0));
    bots.map_ready(world.clone());
    let mut game = Game::new(world.clone(), &teams, 5, Some(30), None);
    game.use_ray_m = bots.match_wide_tuning().sense.use_ray_m;
    for (place, at) in [(0, Vec3::new(14.0, 0.0, 12.0)), (1, Vec3::new(16.0, 0.0, 14.0)), (2, Vec3::new(70.0, 0.0, 12.0))] {
        game.bodies[place].node = world.grid.locate(at, 1.0);
        game.bodies[place].feet = at;
    }
    bots.entered(0, true, 0);
    bots.entered(1, true, 0);
    let mut clock = 0;
    while clock < 2_000 {
        clock += 500;
        while game.tick + TICK_MS <= clock {
            game.step();
        }
        if let Some((_, fixes, health, facts)) = game.world_at(clock / TICK_MS * TICK_MS - 300) {
            for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
                bots.fixed(place, fix, Some(health));
            }
            bots.facts(facts);
        }
    }
    let clock = Clock::running(5_000, 0.0, 0.0);
    let world = bots.tactics.as_ref().map(|t| t.world.clone());
    let view = bots.tracker.view(&clock, &bots.match_wide_tuning().kin, world.as_deref());
    let team = 0u8;
    let mate = 1;
    let at = view.place(0).unwrap().feet + Vec3::new(3.0, 0.0, 0.0);
    let tactics = bots.tactics.take().expect("tactics");
    let mut notes = Vec::new();
    let think = |bots: &mut Bots, place: usize, notes: &mut Vec<_>| {
        let me = view.place(place).unwrap().clone();
        let due = crate::v026g::bots::think::Due { now: 5_000, view: &view, me: &me, tactics: &tactics, tuning: &tuning };
        let state = bots.sides.of_mut(Scope::whole(Side::of_byte(team)));
        crate::v026g::bots::traps::think(bots.bots[place].as_mut().unwrap(), &due, &bots.memo, state, 0, notes);
    };
    assert!(!bots.bots[mate].as_ref().unwrap().features.traps.field.discs().contains(&at));
    bots.bots[0].as_mut().unwrap().features.traps.placed = Some((at, 4_900));
    think(&mut bots, 0, &mut notes);
    assert!(bots.sides.of(Scope::whole(Side::of_byte(team))).features.traps.field.discs().contains(&at), "the team's field has it");
    assert!(!bots.bots[mate].as_ref().unwrap().features.traps.field.discs().contains(&at), "the mate has not thought yet");
    think(&mut bots, mate, &mut notes);
    assert!(bots.bots[mate].as_ref().unwrap().features.traps.field.discs().contains(&at), "the mate keeps off it at its next think");
}

/// [#2081] A trap of the team that goes off with a body of the same team on its sensor (the nearest within 0.6 m of a foot point,
/// `traps::TRIGGER_M`) is an own-team catch; a body 1 m off, or far, is not, whatever its legs; the other team's trap is not ours.
#[test]
pub(crate) fn an_own_trap_that_goes_off_under_a_mate_is_an_own_team_catch() {
    let (_, mut bots) = run(None, Tuning::all_off(), 4);
    let clock = Clock::running(5_000, 0.0, 0.0);
    let world = bots.tactics.as_ref().map(|t| t.world.clone());
    let view = bots.tracker.view(&clock, &bots.match_wide_tuning().kin, world.as_deref());
    let feet = view.place(0).unwrap().feet;
    let side = view.place(0).unwrap().side;
    // A metre off its feet, a broken leg or not: not on the sensor, not caught (the old 8 m proxy counted it).
    bots.bots[0].as_mut().unwrap().hits.hurt.leg_broken = true;
    bots.count_own_traps(5_000, &[(Scope::whole(side), feet + Vec3::new(1.0, 0.0, 0.0))]);
    assert_eq!((bots.own_trap_counts().fired, bots.own_trap_counts().own_team_caught), (1, 0));
    // On its sensor: caught. The other team's trap there is not ours.
    let at = feet + Vec3::new(0.3, 0.0, 0.0);
    bots.count_own_traps(5_000, &[(Scope::whole(side), at)]);
    assert_eq!((bots.own_trap_counts().fired, bots.own_trap_counts().own_team_caught), (2, 1));
    bots.count_own_traps(5_000, &[(Scope::of_team(side.team().unwrap().other()), at)]);
    assert_eq!((bots.own_trap_counts().fired, bots.own_trap_counts().own_team_caught), (3, 1));
    // Far from it: not caught.
    bots.count_own_traps(5_000, &[(Scope::whole(side), at + Vec3::new(30.0, 0.0, 0.0))]);
    assert_eq!((bots.own_trap_counts().fired, bots.own_trap_counts().own_team_caught), (4, 1));
}

/// A trap lands where the head ray of the release frame meets the floor, not
/// where the habit planned it: the bot goes on walking while it looks down.
#[test]
pub(crate) fn a_trap_lands_where_the_head_ray_meets_the_floor() {
    use crate::v026g::bots::traps::{PLACE_RAY_M, landing};
    let eye = Vec3::new(10.0, 1.6, 4.0);
    let yaw = crate::v026g::bots::kin::yaw_of([1.0, 0.0]);
    // At the press pitch the ray meets the floor 1.12 m out along the yaw.
    let at = landing(eye, yaw, -0.96, 0.0).expect("lands");
    assert!((at.x - (eye.x + 1.6 / 0.96_f32.tan())).abs() < 1e-3, "{at:?}");
    assert!((at.z - eye.z).abs() < 1e-3 && at.y == 0.0);
    assert!((at - Vec3::new(eye.x, 0.0, eye.z)).length() < PLACE_RAY_M);
    // Walking on 1.8 m before the release moves it 1.8 m: the planned spot
    // (1 m from where the bot stood) is no longer the place.
    let walked = landing(eye + Vec3::new(1.8, 0.0, 0.0), yaw, -0.96, 0.0).unwrap();
    assert!((walked.x - at.x - 1.8).abs() < 1e-3);
    // Too shallow a look: the ray ends in the air (the pitch of 1.6 / sin
    // = 2.0 m is the limit), a look up or level, a floor above the eye.
    assert!(landing(eye, yaw, -0.80, 0.0).is_none());
    assert!(landing(eye, yaw, 0.2, 0.0).is_none());
    assert!(landing(eye, yaw, 0.0, 0.0).is_none());
    assert!(landing(eye, yaw, -1.0, 1.7).is_none());
    assert!(landing(eye, yaw, -1.0, 0.0).is_some());
}

/// A bot is told its traps at its spawn from its kit (`Bot::arm_issued`): the flankers and rushers carry the stack of the
/// third pocket with the quick-use key of rank 3, the others none; with the owner's kit off (`SRP_BOT_KIT=0`) the old pockets hold none and no habit is armed. Run it with `SRP_BOT_KIT=1` to see the kit on.
#[test]
pub(crate) fn a_bots_habit_is_armed_from_the_traps_in_its_kit() {
    use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, new_kit};
    let roles = [Some("flanker"), Some("rusher"), Some("support"), Some("camper")];
    let role_of = |name| BotRole::ALL.into_iter().find(|each| Some(each.name()) == name).unwrap();
    let equipment = BotEquipment::of(BotTier::Mid, RusherKits::default());
    let bots = Bots::new(
        0x41C,
        survarium::v026g::maps::RuleMode::Batteries,
        0,
        &[Side::FIRST, Side::FIRST, Side::SECOND, Side::SECOND],
        &[true; 4],
        &roles,
        Arc::new(Tuning::all_off()),
        Trace::none(0),
    );
    let bots = super::kits::in_the_lobbys_kits(bots, &roles.map(|name| BotIdentity { equipment, role: role_of(name) }));
    for (place, role) in roles.into_iter().map(role_of).enumerate() {
        let kit = bots.bots[place].as_ref().unwrap().features.traps.habit.kit();
        let wanted = (new_kit() && role.carries_traps()).then_some(TrapKit { count: 2, key: key::QUICK[2] });
        assert_eq!(kit, wanted, "{role:?} (owner's kit on: {})", new_kit());
    }
}

/// Two flankers with the same kit: one of a mission's group, one of the whole side that he fights.
#[test]
fn a_man_of_a_missions_group_lays_no_traps() {
    use super::side::{Party, Scope};
    use super::tuning::CrewTunings;
    use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, new_kit};
    let role = BotRole::ALL.into_iter().find(|role| role.name() == "flanker").expect("such a role");
    let scopes = [Scope::of_group(Party::numbered(1), 1), Scope::whole(Side::party(0))];
    let (mode, tunings) = (Mode::Teams(TeamMode::TeamDeathmatch), CrewTunings::new(Arc::new(Tuning::all_off())));
    let who = BotIdentity { equipment: BotEquipment::of(BotTier::Mid, RusherKits::default()), role };
    let bots = Bots::new_with(0x41C, mode, 0, &scopes, &[true; 2], &[Some(who); 2], tunings, Trace::none(0));
    let bots = super::kits::in_the_lobbys_kits(bots, &[who; 2]);
    let lays = [0, 1].map(|place: Place| bots.bots[place].as_ref().expect("a bot").features.traps.habit.kit().is_some());
    assert_eq!(lays, [false, new_kit()]);
}
