/// The hold the geometry tests plan their throws with, ms: the longest of the even 500-800 ms draw they were written
/// for (a launch at the press + 1,300).
const HOLD_MS: u32 = 800;

/// The even 500-800 ms draw of the hold that the timing tests were written for (a step or a look between the let-go and
/// the launch needs the let-go well before it; a human's tap launches at the press + 900 whatever the hold).
fn even_hold() -> HoldDraw {
    HoldDraw::new(vec![(0.0, 500), (1.0, 800)]).unwrap()
}

/// [D8] A burst's trigger held is not let go on the bot's own view or aim ray while a part of the target shows; the first
/// shot still waits for both rays, and nothing in sight (hidden, or a spray's point) still stops a held burst.
#[test]
fn a_held_burst_goes_on_through_its_own_ray_while_the_target_shows() {
    use crate::v026g::bots::aimpoint::{Aim, Blocked};
    use super::*;
    let at = Vec3::new(10.0, 1.4, 0.0);
    for ray in [Blocked::View(3.0), Blocked::Aim(9.5)] {
        assert_eq!(ray_stops(Some(ray), true, &Aim::Shows(at)), None, "{ray:?}: held through");
        assert_eq!(ray_stops(Some(ray), false, &Aim::Shows(at)), Some(ray), "{ray:?}: the first shot waits");
        assert_eq!(ray_stops(Some(ray), true, &Aim::Spray(at)), Some(ray), "{ray:?}: a spray's point is no part in sight");
    }
    assert_eq!(ray_stops(Some(Blocked::Hidden), true, &Aim::Hidden(at)), Some(Blocked::Hidden));
    assert_eq!(ray_stops(None, true, &Aim::Shows(at)), None);
}

/// [hold] The bots' hold is drawn as the live humans hold it ([`HUMAN_FRAG_HOLD_MS`]): of 20,000 draws the median is a
/// tap's 150 ms, 86 % are taps of at most 400 ms (the humans' share with the top 1 % left out), none past
/// their P99; a table that is not a distribution's is refused, also as the tuning's JSON.
#[test]
fn the_hold_is_drawn_as_the_live_humans_hold_it() {
    use super::*;
    let draw = HoldDraw::humans();
    assert_eq!(CombatTuning::default().grenade_hold, draw);
    let mut rng = Rng::new(7);
    let mut holds: Vec<u32> = (0..20_000).map(|_| draw.draw(&mut rng)).collect();
    holds.sort_unstable();
    let share = |ms: u32| holds.iter().filter(|&&h| h <= ms).count() as f32 / holds.len() as f32;
    assert_eq!(holds[holds.len() / 2], 150);
    assert!((0.85..0.88).contains(&share(400)), "{}", share(400));
    assert!(holds[0] >= 50 && *holds.last().unwrap() <= 2_621, "{} {}", holds[0], holds[holds.len() - 1]);
    assert!(HoldDraw::new(vec![(0.0, 500)]).is_err(), "one knot");
    assert!(HoldDraw::new(vec![(0.1, 500), (1.0, 800)]).is_err(), "not from 0");
    assert!(HoldDraw::new(vec![(0.0, 500), (1.5, 800)]).is_err(), "past 1");
    assert!(HoldDraw::new(vec![(0.0, 800), (1.0, 500)]).is_err(), "falling");
    assert!(serde_json::from_str::<HoldDraw>("[[0.0, 500], [0.5, 400]]").is_err());
    assert_eq!(serde_json::from_str::<HoldDraw>("[[0.0, 500], [1.0, 800]]").unwrap(), even_hold());
}

/// [fx-grid aim gates] An aim pressed in the sprint's gate counts its aim-in from the gate's end
/// (and from a reload's end).
#[test]
fn the_aim_in_counts_from_the_clients_gate_with_the_switch() {
    use super::*;
    let gate = ClientGate::default();
    let on = CombatTuning { gate_from_client: gate, ..CombatTuning::default() };
    assert_eq!(CombatTuning::default().gate_from_client, gate, "on by default");
    let mut reflex = Reflex::default();
    assert_eq!(reflex.aim_from(1_050, &on), 1_050, "never sprinted");
    reflex.sent(1_000, key::FORWARD | key::SPRINT, 0.0);
    assert_eq!(reflex.aim_open(gate), 1_000 + gate.sprint_out_ms);
    assert_eq!(reflex.aim_from(1_050, &on), 1_000 + gate.sprint_out_ms);
    assert_eq!(reflex.aim_from(2_000, &on), 2_000, "pressed after the gate");
    reflex.gun.busy_until = 3_000;
    assert_eq!(reflex.aim_from(2_000, &on), 3_000, "a reload's end");
    reflex.sent(4_000, key::JUMP, 0.0);
    reflex.sent(4_050, key::JUMP, 0.0);
    assert_eq!(reflex.aim_from(4_100, &on), 4_000 + gate.jump_ms, "a jump's clips, from its press");
}

use super::*;
use survarium::v026g::weapons::Optic;
use super::super::alert::Mark;
use super::super::arc;
use super::super::geom::{step_along, yaw_to};
use super::super::guns::{AutoClass, Gun, GunAt, GunWorld};
use super::super::kin::{wrap, yaw_of};
use super::super::know::Source;
use super::super::plays::heal::Wish as HealWish;
use super::super::recoil::{Repeat, hold_of};
use super::super::signals::LifeSkill;
use super::super::tuning::{CombatTuning, SenseTuning};
use super::super::view::{SoundKind, SparedThing, still_eye};
use super::aim::SIGHTS_CHEST_M;
use super::cover::{Sought, another_angle, hide_wait_range};
use super::grenade::{PlaceSource, Throw, grenade_roll_cooldown_ms};
use super::grenade_arc::{
    ArcPick, Refuse, ThrowFrom, away_arc, grenade_fuse_ms, mate_in_blast, pick_place, pick_place_noting, planned_thrower,
    reachable_away_yaw_rad, throw_view, throw_view_of, weigh_place, weigh_throw, weigh_view,
};
use super::matchup::{HitBy, LatestHit, OUTRANGED_MEMORY_MS, OutrangedFact, outranged_fact, preferred_band};
use super::smoke::{SmokePhase, SmokeThrowing};
use super::stats::GRENADE_SOURCES;
use super::target::Threat;
use crate::v026g::bots::body::Carried;
use crate::v026g::bots::pools::Pools;
use crate::v026g::bots::side::Side;
use crate::v026g::bots::tuning::FireTuning;
use std::sync::Arc;

/// The best players' pause: under 20 m it is the flat draw's business; far, it is drawn through the quartiles.
#[test]
fn the_pause_is_drawn_from_the_best_players_quartiles_far_and_only_when_on() {
    let mut fire = FireTuning::default();
    let mut rng = Rng::new(7);
    fire.burst_pause = BurstPause::players();
    let pause = fire.burst_pause.clone();
    assert_eq!(fire.pause_ms(AutoClass::Rifle, 12.0, &mut rng), None, "near: the flat draw");
    for class in [AutoClass::Rifle, AutoClass::Smg] {
        for distance in [25.0, 60.0] {
            let mut draws: Vec<u32> = (0..4_000).map(|_| fire.pause_ms(class, distance, &mut rng).expect("far")).collect();
            draws.sort_unstable();
            let q = |p: f32| draws[(p * draws.len() as f32) as usize];
            let row = match class {
                AutoClass::Rifle => &pause.rifle,
                AutoClass::Smg => &pause.smg,
            }
            .iter()
            .rev()
            .find(|row| distance >= row.from_m)
            .unwrap();
            assert!(draws[0] >= pause.floor_ms && *draws.last().unwrap() <= pause.top_ms, "inside the floor and the top");
            for (p, want) in [(0.25, row.q[0]), (0.5, row.q[1]), (0.75, row.q[2])] {
                assert!(q(p).abs_diff(want) <= 25, "{class:?} at {distance} m: the {p} quantile {} against {want}", q(p));
            }
        }
    }
}

/// The burst pause defaults to the players' numbers; an empty object in a tuning patch is the same.
#[test]
fn the_burst_pause_is_on_by_default_and_an_empty_patch_is_the_players_numbers() {
    assert_eq!(FireTuning::default().burst_pause, BurstPause::players());
    let fire: FireTuning = serde_json::from_str(r#"{"burst_pause": {}}"#).expect("an empty burst pause");
    assert_eq!(fire.burst_pause, BurstPause::players());
}

use crate::v026g::bots::guns;
use crate::v026g::bots::know::{DangerSpot, Percept};
use crate::v026g::bots::objective::{Mode, TeamMode};
use crate::v026g::bots::view::Sound;

/// The combat tuning with the owner's options off (the bots as they were): what a test of an option's effect starts from.
/// The throw numbers before the habit of the live players (A159): the geometry of the tests below is made for
/// the 12 m floor, the 18 m wall, the 6 m mate rule and the 4 s lead.
fn earlier_habit() -> CombatTuning {
    CombatTuning {
        grenade_chance: 0.15,
        grenade_friend_m: 6.0,
        grenade_lead_s: 4.0,
        grenade_land_m: 12.0,
        grenade_wall_m: 18.0,
        grenade_track_chance: 0.08,
        ..CombatTuning::default()
    }
}

fn combat_off() -> CombatTuning {
    super::super::tuning::Tuning::all_off().aim.combat
}

/// The error angles go with the zoom as the client's look step does: the scope's 0.25 aimed in (halfway
/// up the aim: 0.625), iron sights too.
#[test]
fn the_error_angles_follow_the_zoom_of_the_sights() {
    let scope = Optic::Scope { zoom: 0.25 };
    let iron = Optic::Iron { zoom: 1.0 / 1.2 };
    assert_eq!(zoom_error_factor(scope, 0.0), 1.0);
    assert!((zoom_error_factor(scope, 0.5) - 0.625).abs() < 1e-6);
    assert!((zoom_error_factor(scope, 1.0) - 0.25).abs() < 1e-6);
    assert!((zoom_error_factor(iron, 1.0) - 1.0 / 1.2).abs() < 1e-6);
    assert!((zoom_error_factor(scope, 2.0) - 0.25).abs() < 1e-6, "progress past 1 stays at the full zoom");
}

fn body(place: Place, team: u8, feet: Vec3, yaw: f32) -> PlaceView {
    PlaceView {
        place,
        side: Side::of_byte(team),
        part: crate::v026g::bots::side::Part::Whole,
        bot: true,
        present: true,
        alive: true,
        feet,
        yaw,
        pitch: 0.0,
        velocity: [0.0, 0.0],
        keys: 0,
        health: 1.0,
        spawned: 0,
        kills: 0,
        deaths: 0,
        streak: 0,
        carried: Carried::Nothing,
        seen_at: 0,
        late_ms: 0,
        known_at: 0,
        quiet_steps: 0.0,
        capsule_crouched: false,
        seat_height_m: None,
        fix_feet: None,
        colliding_with_player: false,
        by_night: Default::default(),
    }
}

fn view_of(places: Vec<PlaceView>) -> MatchView {
    MatchView { mode: Mode::Teams(TeamMode::Batteries), ..MatchView::for_test(0, places) }
}

fn percept(who: Place, at: Vec3, time: u32, source: Source) -> Percept {
    Percept {
        who,
        at,
        error_m: 0.0,
        time,
        source,
        busy: false,
    }
}

fn sense(memory: &mut Memory, percepts: &[Percept], now: u32) {
    memory.update(percepts, now, |_| 300, 3_000, 20_000);
}

/// The pitch and yaw that look at `point` from `me`, so the view is on
/// it.
fn facing(me: &mut PlaceView, point: Vec3) {
    let eye = me.eye();
    let (dx, dz) = (point.x - eye.x, point.z - eye.z);
    me.yaw = yaw_of([dx, dz]);
    me.pitch = (point.y - eye.y).atan2(dx.hypot(dz));
}

#[test]
fn it_aims_only_at_a_noticed_enemy_and_fires_once_on_target() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), 0.0);
    let view = view_of(vec![me.clone(), enemy]);
    let aim = AimTuning::default();
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(9);
    let sight = |time| percept(1, Vec3::new(0.0, 0.0, 20.0), time, Source::Seen);
    sense(&mut memory, &[sight(1_000)], 1_000);
    reflex.think(&me, &memory, 1_000, &aim, 1.0, &mut rng);
    assert_eq!(reflex.target(), None, "not noticed yet");
    // Noticed: it aims; facing the enemy squarely, it fires once the
    // error has settled.
    sense(&mut memory, &[sight(1_300)], 1_300);
    reflex.think(&me, &memory, 1_300, &aim, 1.0, &mut rng);
    assert_eq!(reflex.target(), Some(1));
    let mut fired = false;
    for k in 0..20 {
        let now = 1_300 + k * 50;
        sense(&mut memory, &[sight(now)], now);
        let o = reflex.tick(&me, &view, &memory, now, true, &aim, 1.0, &mut rng);
        assert!(o.look_at.is_some());
        fired |= o.fire;
    }
    assert!(fired);
    // The play holds fire: no shot.
    let o = reflex.tick(&me, &view, &memory, 2_400, false, &aim, 1.0, &mut rng);
    assert!(!o.fire);
}

/// [friends] A teammate at arm's length in front holds the fire whatever
/// his angle off the line; tracing, the held shots and the shots fired
/// past a teammate near the line are noted with where the bot had him.
#[test]
fn a_shot_held_or_fired_near_a_teammate_is_noted_with_where_it_had_him() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), 0.0);
    let aim = AimTuning::default();
    let sight = |time| percept(1, Vec3::new(0.0, 0.0, 20.0), time, Source::Seen);
    // (where the teammate stands, fires, held, touching)
    for (mate, fires, touch) in [
        // 1.2 m on, 0.65 m to the side: inside the forward touch cone.
        (Vec3::new(0.65, 0.0, 1.2), false, true),
        // 1.5 m off the line 10 m on: clear by 0.87 m.
        (Vec3::new(1.5, 0.0, 10.0), true, false),
    ] {
        let view = view_of(vec![me.clone(), enemy.clone(), body(2, 0, mate, 0.0)]);
        let mut memory = Memory::default();
        let mut reflex = Reflex {
            notes: ReflexNote { tracing: true, ..ReflexNote::default() },
            ..Reflex::default()
        };
        let mut rng = Rng::new(9);
        sense(&mut memory, &[sight(1_000)], 1_000);
        reflex.think(&me, &memory, 1_000, &aim, 1.0, &mut rng);
        sense(&mut memory, &[sight(1_300)], 1_300);
        reflex.think(&me, &memory, 1_300, &aim, 1.0, &mut rng);
        let (mut fired, mut notes, mut away) = (false, Vec::new(), 0);
        for k in 0..30 {
            let now = 1_300 + k * 50;
            sense(&mut memory, &[sight(now)], now);
            let o = reflex.tick(&me, &view, &memory, now, true, &aim, 1.0, &mut rng);
            fired |= o.fire;
            // A step away from the teammate is marked (the drive never turns it to the other side).
            if o.strafe_away {
                assert_ne!(o.strafe, 0);
                away += 1;
            }
            notes.extend(reflex.take_friend_note());
        }
        assert_eq!(fired, fires, "a teammate at {mate:?}");
        assert_eq!(
            away > 0,
            !fires,
            "a teammate at {mate:?}: {away} steps away"
        );
        assert!(!notes.is_empty(), "a teammate at {mate:?}");
        for note in &notes {
            assert_eq!(note["mate"], 2);
            assert_eq!(note["touch"], touch);
            assert_eq!(note["friend"], if fires { "fired" } else { "held" });
            assert_eq!(note["mate_pos"][0].as_f64().unwrap() as f32, mate.x);
        }
    }
}

/// [measure] The gates of a tick name what held the shot: the reaction
/// first, then a teammate at arm's length, the range, the play's word
/// and a jump held (the bot's); the gate tally tests every gate and
/// changes no shot; tracing, a held view on him is noted with them.
#[test]
fn the_fire_gates_name_what_held_the_shot_and_change_none() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let aim = AimTuning::default();
    // (enemy 20 m or 100 m on, a teammate touching in front, tally)
    let run = |far: bool, mate: bool, tally: bool| {
        let z = if far { 100.0 } else { 20.0 };
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, z), 0.0);
        let mut places = vec![me.clone(), enemy];
        if mate {
            places.push(body(2, 0, Vec3::new(0.65, 0.0, 1.2), 0.0));
        }
        let view = view_of(places);
        let sight = |time| percept(1, Vec3::new(0.0, 0.0, z), time, Source::Seen);
        let mut memory = Memory::default();
        let mut reflex = Reflex {
            notes: ReflexNote { tracing: true, ..ReflexNote::default() },
            gating: ReflexGating { gate_tally: tally, ..ReflexGating::default() },
            ..Reflex::default()
        };
        let mut aim = aim.clone();
        aim.range_m = 150.0;
        let mut rng = Rng::new(9);
        sense(&mut memory, &[sight(1_000)], 1_000);
        reflex.think(&me, &memory, 1_000, &aim, 1.0, &mut rng);
        sense(&mut memory, &[sight(1_300)], 1_300);
        reflex.think(&me, &memory, 1_300, &aim, 1.0, &mut rng);
        aim.range_m = 80.0;
        let (mut fires, mut gates, mut notes) = (Vec::new(), Vec::new(), Vec::new());
        for k in 0..30 {
            let now = 1_300 + k * 50;
            sense(&mut memory, &[sight(now)], now);
            reflex.outer_gates(now, false, false);
            fires.push(reflex.tick(&me, &view, &memory, now, true, &aim, 1.0, &mut rng).fire);
            let g = reflex.gates();
            assert_eq!((g.at, g.target), (now, Some(1)));
            gates.push(g.bits);
            notes.extend(reflex.take_gate_note());
        }
        (fires, gates, notes)
    };
    // Clear: the reaction, then shots.
    let (fires, gates, _) = run(false, false, false);
    assert_ne!(gates[0] & gate::REACTION, 0, "{:?}", gate::names(gates[0]));
    assert!(fires.iter().any(|&f| f));
    for (fired, bits) in fires.iter().zip(&gates) {
        if *fired {
            assert_eq!(bits & !(gate::PAUSE | gate::TRIGGER), 0, "{:?}", gate::names(*bits));
        }
    }
    // The gate tally changes no shot.
    assert_eq!(run(false, false, true).0, fires);
    assert_eq!(run(false, true, true).0, run(false, true, false).0);
    // A teammate at arm's length: held for him, and noted so.
    let (fires, gates, notes) = run(false, true, true);
    assert!(fires.iter().all(|&f| !f));
    assert!(gates[10..].iter().all(|bits| bits & gate::FRIEND != 0));
    let note = notes.first().expect("a held view is noted");
    assert_eq!(note["why"], "no_shot");
    assert!(note["gates"].as_array().unwrap().iter().any(|g| g == "friend"));
    assert_eq!(note["friend"], 2);
    assert!(notes.len() <= 2, "one a second: {notes:?}");
    // 100 m on, the range at 80 m: the range.
    let (fires, gates, _) = run(true, false, true);
    assert!(fires.iter().all(|&f| !f));
    assert!(gates[10..].iter().all(|bits| bits & gate::RANGE != 0));
    // The bot's own gates: the play's word; a jump held, by its source.
    let mut reflex = Reflex::default();
    reflex.outer_gates(5_000, true, false);
    assert_eq!(reflex.gates().bits, gate::PLAY);
    reflex.jumped("hop");
    reflex.outer_gates(5_050, false, true);
    assert_eq!(reflex.gates().bits, gate::JUMP_HOP);
    reflex.skipped_tick(5_100);
    reflex.gate_using(5_100);
    assert_eq!(reflex.gates().bits, gate::UNSTICK | gate::USING);
    assert_eq!(gate::names(gate::UNSTICK | gate::USING), ["unstick", "using"]);
}

/// The players' hit-run p95 by class, metres (`player_bots_weapons.md`),
/// with a weapon of each: the defaults of `range_by_weapon`.
const CLASS_RANGES: [(&str, &str, f32); 5] = [
    ("akmn", "rifle", 65.0),
    ("vityaz", "smg", 40.0),
    ("mp_153", "shotgun", 49.0),
    ("vss", "marksman", 74.0),
    ("mosin_nagant", "bolt", 105.0),
];

/// [PR C] The trigger's range is the players' hit-run p95 of the class, under the ceiling.
#[test]
fn the_fire_range_follows_the_weapon_in_hand() {
    let on = combat_off();
    let gun = |item| guns::gun(item).unwrap();
    for (item, class, range) in CLASS_RANGES {
        assert_eq!(gun(item).class(), class, "{item}");
        let ceiling = if class == "bolt" { 120.0 } else { 80.0 };
        assert_eq!(on.fire_range_m(gun(item), ceiling), range, "{item}");
    }
    // No players' range was measured for the pistols and the machine guns: estimates.
    assert_eq!(on.fire_range_m(gun("tt_33"), 80.0), 35.0);
    assert_eq!(on.fire_range_m(gun("rpd"), 80.0), 65.0);
    // Under a ceiling that is lower, the ceiling.
    assert_eq!(on.fire_range_m(gun("mosin_nagant"), 100.0), 100.0);
    // The shotgun's bench variant is a row.
    let short = CombatTuning {
        range_floor_shotgun_m: 35.0,
        ..on
    };
    assert_eq!(short.fire_range_m(gun("mp_153"), 80.0), 35.0);
    assert_eq!(short.fire_range_m(gun("akmn"), 80.0), 65.0);
}

/// A bot with `item` in hand, an enemy `z` m ahead noticed, the ticks
/// from 1.3 s on every 50 ms for `ticks` of them (the thinks every
/// 250 ms): at tick `hit` its health drops. Per tick: whether it fired,
/// and the gates that failed.
fn fire_at_range(
    item: &'static str,
    z: f32,
    hit: Option<u32>,
    combat: CombatTuning,
    ticks: u32,
) -> Vec<(bool, u32)> {
    let arms: &'static Arms = Box::leak(Box::new(Arms {
        primary: (guns::gun(item).unwrap(), 300),
        pistol: None,
        reserve: 600,
    }));
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let enemy = body(1, 1, Vec3::new(0.0, 0.0, z), 0.0);
    let aim = AimTuning {
        combat,
        ..AimTuning::default()
    };
    // Target choice sees farther than any range (a bolt action's 105 m).
    let choose = AimTuning {
        range_m: 150.0,
        ..aim.clone()
    };
    let mut memory = Memory::default();
    let mut reflex = Reflex::armed(Some(arms));
    let mut rng = Rng::new(9);
    let mut out = Vec::new();
    for k in 0..ticks {
        let now = 1_000 + k * 50;
        if hit == Some(k) {
            me.health = 0.7;
        }
        let view = view_of(vec![me.clone(), enemy.clone()]);
        sense(&mut memory, &[percept(1, enemy.feet, now, Source::Seen)], now);
        if k % 5 == 0 {
            reflex.think_with(&me, &Situation::of(&view), &memory, now, &choose, 1.0, &mut rng);
        }
        reflex.outer_gates(now, false, false);
        let fire = reflex.tick(&me, &view, &memory, now, true, &aim, 1.0, &mut rng).fire;
        out.push((fire, reflex.gates().bits));
    }
    out
}

/// X1: each class fires out to its range and not past it: a target 3 m
/// inside is fired at, one 3 m beyond is held back by the range alone.
#[test]
fn each_class_stops_firing_at_its_range() {
    let on = combat_off();
    for (item, class, range) in CLASS_RANGES {
        let inside = fire_at_range(item, range - 3.0, None, on.clone(), 100);
        assert!(inside.iter().any(|t| t.0), "{class} at {} m", range - 3.0);
        let past = fire_at_range(item, range + 3.0, None, on.clone(), 100);
        assert!(past.iter().all(|t| !t.0), "{class} at {} m", range + 3.0);
        assert!(
            past[30..].iter().all(|t| t.1 & gate::RANGE != 0),
            "{class}: {:?}",
            gate::names(past[60].1)
        );
    }
}

/// X1's switches are named by their path in the tuning (`/aim/combat/<name>`), which is how the bench's
/// `SRP_BENCH_TUNING` patch and `SRP_BENCH_COMBAT` reach them: the names are in the tuning's JSON, and a value
/// set there parses back and passes the limits: the shotgun's 35 m row.
#[test]
fn the_fire_range_switches_are_reached_by_their_tuning_path() {
    use crate::v026g::bots::tuning::Tuning;
    let with = |name: &str, value: serde_json::Value| {
        let mut tuning = serde_json::to_value(Tuning::default()).unwrap();
        let slot = tuning
            .pointer_mut(&format!("/aim/combat/{name}"))
            .unwrap_or_else(|| panic!("{name} is a name of the combat tuning"));
        *slot = value;
        let tuning: Tuning = serde_json::from_value(tuning).expect("the value parses");
        tuning.validate().expect("the value is within the limits");
        tuning
    };
    let short = with("range_floor_shotgun_m", 35.into());
    assert_eq!(short.aim.combat.range_floor_shotgun_m, 35.0);
    assert_eq!(short.aim.combat.range_floor_rifle_m, 65.0);
}

/// X1: a bot hit from beyond its range answers for `hit_shot_ms`, out to
/// the ceiling, and holds its fire again after; hit at the ceiling's
/// edge it is no farther; the same run twice is the same run.
#[test]
fn a_bot_hit_from_beyond_its_range_answers_for_a_while() {
    let on = CombatTuning::default();
    // A rifle at 72 m: 7 m past its 65, 8 m inside the 80 m ceiling.
    let held = fire_at_range("ak_74u", 72.0, None, on.clone(), 160);
    assert!(held.iter().all(|t| !t.0));
    // Hit at tick 40 (3 s: tick 100): answered from then, then not.
    let hit = fire_at_range("ak_74u", 72.0, Some(40), on.clone(), 160);
    assert_eq!(hit[..40], held[..40]);
    let answered: Vec<usize> = (0..160).filter(|&k| hit[k].0).collect();
    assert!(!answered.is_empty(), "{:?}", hit.iter().map(|t| t.1).collect::<Vec<_>>());
    let window = on.hit_shot_ms / 50;
    assert!(answered.iter().all(|&k| (40..=40 + window as usize + 5).contains(&k)), "{answered:?}");
    assert!(hit[40 + window as usize + 10..].iter().all(|t| !t.0));
    // Past the ceiling too (90 m): no answer, the ceiling holds.
    let far = fire_at_range("ak_74u", 90.0, Some(40), on.clone(), 160);
    assert!(far.iter().all(|t| !t.0));
    // Deterministic.
    assert_eq!(hit, fire_at_range("ak_74u", 72.0, Some(40), on, 160));
}

/// [PR B] With `aim_carry`, the aim stays pressed while the target is
/// lost a moment, and its time goes on: seen again, the sights are up
/// at once; without it the aim is let go and starts again (and the
/// gates name that restart).
#[test]
fn the_aim_is_held_through_a_target_lost_a_moment() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let enemy = body(1, 1, Vec3::new(0.0, 0.0, 30.0), 0.0);
    let view = view_of(vec![me.clone(), enemy]);
    let sight = |time| percept(1, Vec3::new(0.0, 0.0, 30.0), time, Source::Seen);
    let aim = AimTuning {
        combat: CombatTuning {
            ads_near_chance: 1.0,
            ..CombatTuning::default()
        },
        ..AimTuning::default()
    };
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(9);
    sense(&mut memory, &[sight(1_000)], 1_000);
    reflex.think(&me, &memory, 1_000, &aim, 1.0, &mut rng);
    sense(&mut memory, &[sight(1_300)], 1_300);
    reflex.think(&me, &memory, 1_300, &aim, 1.0, &mut rng);
    let mut now = 1_300;
    // Seen for a second: the sights come up.
    while now < 2_300 {
        sense(&mut memory, &[sight(now)], now);
        reflex.tick(&me, &view, &memory, now, true, &aim, 1.0, &mut rng);
        now += 50;
    }
    // Out of sight for 500 ms (the track goes stale after 400).
    let mut aimed_while_lost = true;
    let lost_at = now;
    while now < lost_at + 500 {
        sense(&mut memory, &[], now);
        let o = reflex.tick(&me, &view, &memory, now, true, &aim, 1.0, &mut rng);
        if reflex.target().is_none() {
            aimed_while_lost &= o.keys & key::AIM != 0;
        }
        now += 50;
    }
    assert!(aimed_while_lost);
}

#[test]
fn no_aim_and_no_shot_without_a_seen_track() {
    // Heard, told and cheated enemies all about, never seen: never a
    // shot, never an aim with an error, never a spot or a grenade.
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let enemies: Vec<PlaceView> = (1..4)
        .map(|p| body(p, 1, Vec3::new(p as f32 * 4.0, 0.0, 15.0), 0.0))
        .collect();
    let mut places = vec![me.clone()];
    places.extend(enemies.iter().cloned());
    let view = view_of(places);
    let aim = AimTuning {
        combat: CombatTuning {
            grenade_chance: 1.0,
            ..CombatTuning::default()
        },
        ..AimTuning::default()
    };
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(3);
    for k in 0..200u32 {
        let now = 1_000 + k * 50;
        let percepts = [
            percept(1, enemies[0].feet, now, Source::Heard),
            percept(2, enemies[1].feet, now, Source::Told { by: 5 }),
            percept(
                3,
                enemies[2].feet,
                now,
                Source::Cheat(crate::v026g::bots::know::CheatKind::Radar),
            ),
        ];
        sense(&mut memory, &percepts, now);
        if k % 6 == 0 {
            reflex.think_with(
                &me,
                &Situation::of(&view),
                &memory,
                now,
                &aim,
                0.5,
                &mut rng,
            );
        }
        let o = reflex.tick(&me, &view, &memory, now, true, &aim, 0.5, &mut rng);
        assert!(!o.fire, "{o:?}");
        assert_eq!(o.keys & key::SPOT, 0);
        assert!(reflex.target().is_none());
        // An aim with an error is only a grenade's, and only at the
        // place the heard enemy was sensed staying at: never at the
        // told or the cheated one.
        if o.error != (0.0, 0.0) || o.keys & key::GRENADE != 0 {
            let at = o.look_at.unwrap();
            assert!(at.distance_xz(enemies[0].feet) < 0.5, "{o:?}");
        }
    }
}

#[test]
fn no_first_shot_before_noticing_and_the_reaction() {
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let at = Vec3::new(0.0, 0.0, 20.0);
    let enemy = body(1, 1, at, 0.0);
    facing(&mut me, enemy.chest());
    let view = view_of(vec![me.clone(), enemy.clone()]);
    for (skill, seed) in [(0.0, 1), (0.5, 2), (1.0, 3)] {
        let aim = AimTuning {
            fire_within_deg: 180.0,
            ..AimTuning::default()
        };
        let reaction = mix(aim.reaction_ms, skill) * 0.85;
        let mut memory = Memory::default();
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(seed);
        let mut first = None;
        for k in 0..60u32 {
            let now = 1_000 + k * 50;
            sense(&mut memory, &[percept(1, at, now, Source::Seen)], now);
            if k % 5 == 0 {
                reflex.think_with(
                    &me,
                    &Situation::of(&view),
                    &memory,
                    now,
                    &aim,
                    skill,
                    &mut rng,
                );
            }
            let o = reflex.tick(&me, &view, &memory, now, true, &aim, skill, &mut rng);
            if o.fire && first.is_none() {
                first = Some(now);
            }
        }
        // Seen at 1 000, noticed 300 ms on, then the reaction.
        let first = first.expect("it fires in the end");
        assert!(
            first as f32 >= 1_300.0 + reaction,
            "skill {skill}: {first} before {}",
            1_300.0 + reaction
        );
    }
    // A weaker bot reacts slower.
    let aim = AimTuning::default();
    assert!(mix(aim.reaction_ms, 0.0) > mix(aim.reaction_ms, 1.0));
}

#[test]
fn the_aim_error_never_settles_to_zero() {
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let at = Vec3::new(0.0, 0.0, 20.0);
    let enemy = body(1, 1, at, 0.0);
    facing(&mut me, enemy.chest());
    let view = view_of(vec![me.clone(), enemy]);
    let aim = AimTuning::default();
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(4);
    let mut largest: f32 = 0.0;
    for k in 0..400u32 {
        let now = 1_000 + k * 50;
        sense(&mut memory, &[percept(1, at, now, Source::Seen)], now);
        if k % 5 == 0 {
            reflex.think(&me, &memory, now, &aim, 1.0, &mut rng);
        }
        let o = reflex.tick(&me, &view, &memory, now, true, &aim, 1.0, &mut rng);
        if k > 200 {
            largest = largest.max(o.error.0.abs());
        }
    }
    assert!(largest > 0.1_f32.to_radians(), "{largest}");
}

#[test]
fn aim_spread_widens_drawn_aim_error() {
    let run = |spread: Option<f32>| {
        let mut me = body(0, 0, Vec3::ZERO, 0.0);
        let at = Vec3::new(0.0, 0.0, 20.0);
        let enemy = body(1, 1, at, 0.0);
        facing(&mut me, enemy.chest());
        let view = view_of(vec![me.clone(), enemy]);
        let aim = AimTuning::default();
        let mut memory = Memory::default();
        let mut reflex = Reflex::default();
        if let Some(s) = spread {
            reflex.set_aim_spread(super::super::tuning::Positive::of(s));
        }
        let mut rng = Rng::new(4);
        let mut sum = 0.0f32;
        let mut n = 0u32;
        for k in 0..200u32 {
            let now = 1_000 + k * 50;
            sense(&mut memory, &[percept(1, at, now, Source::Seen)], now);
            if k % 5 == 0 {
                reflex.think(&me, &memory, now, &aim, 0.5, &mut rng);
            }
            let o = reflex.tick(&me, &view, &memory, now, true, &aim, 0.5, &mut rng);
            if k > 50 {
                sum += o.error.0.abs();
                n += 1;
            }
        }
        sum / n.max(1) as f32
    };
    let normal = run(None);
    let wider = run(Some(2.0));
    assert!(wider > normal * 1.5, "normal={normal}, wider={wider}");
}

#[test]
fn panic_bloom_applies_only_when_enabled() {
    let mut reflex = Reflex::default();
    reflex.set_aim_spread(super::super::tuning::Positive::of(1.0));
    reflex.hits.hit_at = Some(1_000);
    assert_eq!(reflex.aim_spread_at(1_500), 1.0, "PvP/companion with spread Some(1.0) must not panic bloom");

    reflex.set_aim_spread(super::super::tuning::Positive::of(1.7));
    reflex.set_panic_bloom(true);
    assert!((reflex.aim_spread_at(1_500) - 1.7 * 1.45).abs() < 1e-5, "within 1200 ms of hit");
    assert_eq!(reflex.aim_spread_at(2_201), 1.7, "after 1200 ms window ends");
    assert_eq!(reflex.aim_spread_at(900), 1.7, "before hit timestamp");
}

/// A duel as a match gives it: an enemy comes into sight 20 m ahead at
/// 1 s, strafing 2.5 m/s in runs of 450 ms; the bot thinks every
/// 200-400 ms with the sense's noticing delay, and its motor turns the
/// view. What came out: the time from sight to the first shot, ms; the
/// view's yaw off the enemy's chest at every tick of fire, degrees; and
/// the ticks of fire with AIM held, of all ticks of fire.
fn duel_numbers(aim: &AimTuning, skill: f32, seed: u64) -> (Option<u32>, Vec<f32>, (u32, u32)) {
    use super::super::motor::{Feel, Motor, Pose};
    use super::super::sense::notice_ms;
    use super::super::tuning::SenseTuning;
    let senses = SenseTuning::default();
    let mut rng = Rng::new(seed);
    let mut motor = Motor::new(Feel::default(), &mut rng);
    let mut me = body(0, 0, Vec3::ZERO, rng.range(-0.3, 0.3));
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let appear = 1_000;
    let mut next_think = 800 + rng.range(0.0, 400.0) as u32;
    let (mut first, mut errors, mut aimed) = (None, Vec::new(), (0, 0));
    let (mut x, mut dir, mut turn_at) = (0.0f32, 1.0f32, appear + 450);
    for k in 0..160u32 {
        let now = 800 + k * 50;
        if now >= turn_at {
            dir = -dir;
            turn_at = now + 450;
        }
        if now >= appear {
            x += dir * 2.5 * 0.05;
        }
        let mut enemy = body(1, 1, Vec3::new(x, 0.0, 20.0), 0.0);
        enemy.velocity = [dir * 2.5, 0.0];
        // The view has him as he is at the tick (no lead to make).
        enemy.known_at = now;
        let view = view_of(vec![me.clone(), enemy.clone()]);
        if now >= next_think {
            next_think = now + rng.range(200.0, 400.0) as u32;
            let factor = mix(aim.notice, skill);
            let percepts: Vec<Percept> = if now >= appear {
                vec![Percept {
                    busy: true,
                    ..percept(1, enemy.feet, now, Source::Seen)
                }]
            } else {
                vec![]
            };
            let feet = me.feet;
            memory.update(
                &percepts,
                now,
                |p: &Percept| notice_ms(&senses, p.at.distance_xz(feet), p.busy, factor),
                3_000,
                20_000,
            );
            reflex.think_with(
                &me,
                &Situation::of(&view),
                &memory,
                now,
                aim,
                skill,
                &mut rng,
            );
        }
        let o = reflex.tick(&me, &view, &memory, now, true, aim, skill, &mut rng);
        if let Some(p) = o.look_at {
            let eye = me.eye();
            let (dx, dz) = (p.x - eye.x, p.z - eye.z);
            let want = (
                yaw_of([dx, dz]) + o.error.0,
                (p.y - eye.y).atan2(dx.hypot(dz)) + o.error.1,
            );
            motor.view.turn_time = o.turn_time_s;
            let pose = Pose {
                feet: me.feet,
                yaw: me.yaw,
                pitch: me.pitch,
                speed: 0.0,
                ..Default::default()
            };
            let d = motor.aim_still(&pose, want);
            me.yaw = wrap(me.yaw + d.turn.0);
            me.pitch += d.turn.1;
        }
        if o.fire {
            first.get_or_insert(now - appear);
            let (eye, chest) = (me.eye(), enemy.chest());
            let bearing = yaw_of([chest.x - eye.x, chest.z - eye.z]);
            errors.push(wrap(bearing - me.yaw).abs().to_degrees());
            aimed.1 += 1;
            if o.keys & key::AIM != 0 {
                aimed.0 += 1;
            }
        }
    }
    (first, errors, aimed)
}

/// How far the view trails a target crossing the line of fire at a steady `speed` m/s, `distance` m ahead: the mean over the
/// ticks from 2 s on of the view after the tick's turn against the line to his chest, metres at him (positive: behind him),
/// with the motor following the aim's turn rate (`feed`: `Motor::track`, as `drive.rs` sets it) or not. The aim error and
/// the wander are taken out, the picture is exact, so what is left is the pipeline's own: the reflex's aim point, the
/// feed, the motor's ease.
fn steady_trail_m(speed: f32, distance: f32, feed: bool, skill: f32) -> (f32, f32) {
    use super::super::motor::{Feel, Motor, Pose};
    let aim = AimTuning { error_deg: (0.0, 0.0), wander_deg: (0.0, 0.0), ..AimTuning::default() };
    let mut rng = Rng::new(3);
    let mut motor = Motor::new(Feel::default(), &mut rng);
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let (mut trail, mut n, mut before) = (0.0f32, 0u32, 0.0f32);
    for k in 0..120u32 {
        let now = 1_000 + k * 50;
        let x = speed * (k as f32) * 0.05 - 2.0;
        let mut enemy = body(1, 1, Vec3::new(x, 0.0, distance), 0.0);
        enemy.velocity = [speed, 0.0];
        enemy.known_at = now;
        let view = view_of(vec![me.clone(), enemy.clone()]);
        sense(&mut memory, &[percept(1, enemy.feet, now, Source::Seen)], now);
        if k % 5 == 0 {
            reflex.think_with(&me, &Situation::of(&view), &memory, now, &aim, skill, &mut rng);
        }
        let o = reflex.tick(&me, &view, &memory, now, true, &aim, skill, &mut rng);
        let Some(p) = o.look_at else { continue };
        let eye = me.eye();
        let (dx, dz) = (p.x - eye.x, p.z - eye.z);
        let want = (yaw_of([dx, dz]) + o.error.0, (p.y - eye.y).atan2(dx.hypot(dz)) + o.error.1);
        motor.view.turn_time = o.turn_time_s;
        motor.view.track = o.track.filter(|_| feed);
        let pose = Pose { feet: me.feet, yaw: me.yaw, pitch: me.pitch, speed: 0.0, ..Default::default() };
        let pre = me.yaw;
        let d = motor.aim_still(&pose, want);
        me.yaw = wrap(me.yaw + d.turn.0);
        me.pitch += d.turn.1;
        if k >= 20 {
            let chest = enemy.chest();
            let bearing = yaw_of([chest.x - eye.x, chest.z - eye.z]);
            let hit = |yaw: f32| wrap(yaw - bearing) * distance * speed.signum();
            trail += hit(me.yaw);
            before += hit(pre);
            n += 1;
        }
    }
    (trail / n.max(1) as f32, before / n.max(1) as f32)
}

/// Prints the steady strafer's trail (`cargo test -p match-server steady_strafer_trail -- --ignored --nocapture`): the view after
/// the tick's turn, and the view before it (what a shot released ahead of the turn would go along).
#[test]
#[ignore]
fn steady_strafer_trail() {
    for skill in [0.0, 1.0] {
        for distance in [20.0, 50.0] {
            for feed in [true, false] {
                let (after, before) = steady_trail_m(2.1, distance, feed, skill);
                println!("skill {skill} {distance} m feed {feed}: view trails by {after:+.3} m after the turn, {before:+.3} m before it");
            }
        }
    }
}

/// The mirror of the kick counts the shots the client's weapon fires: none while the weapon is busy (a reload, a switch) or inside the
/// last shot's clip (`mirror_gated`), and every key tick down when it is off.
#[test]
fn the_mirror_counts_only_the_shots_the_weapon_can_fire() {
    let shots_at = |gated: bool, busy_until: u32, ready_at: f32, now: u32| {
        let mut reflex = Reflex::default();
        reflex.gate_mirror(gated);
        // The first tick takes the weapon in hand (and clears the clip), so the state is set after it.
        reflex.sent(now - 50, 0, 0.0);
        reflex.gun.busy_until = busy_until;
        reflex.mirror.ready_at = ready_at;
        reflex.sent(now, key::FIRE, 0.0);
        reflex.seen().1
    };
    // Free: a shot, gated or not.
    assert_eq!(shots_at(true, 0, 0.0, 1_000), 1);
    assert_eq!(shots_at(false, 0, 0.0, 1_000), 1);
    // A reload under way (or the switch): the client starts no shot; the raw key counted one.
    assert_eq!(shots_at(true, 1_200, 0.0, 1_000), 0);
    assert_eq!(shots_at(false, 1_200, 0.0, 1_000), 1);
    // Inside the last shot's clip: none until it is over, and then one.
    assert_eq!(shots_at(true, 0, 1_100.0, 1_050), 0);
    assert_eq!(shots_at(true, 0, 1_100.0, 1_100), 1);
    assert_eq!(shots_at(false, 0, 1_100.0, 1_050), 1);
}

/// A counted shot closes the weapon for its fire clip and the bolt after it, as the client's does.
#[test]
fn a_counted_shot_keeps_the_next_until_its_cycle_is_over() {
    let mut reflex = Reflex::default();
    reflex.gate_mirror(true);
    reflex.sent(950, 0, 0.0);
    reflex.sent(1_000, key::FIRE, 0.0);
    let gun = reflex.hands().held().gun;
    assert_eq!(reflex.seen().1, 1);
    assert!((reflex.mirror.ready_at - (1_000.0 + gun.shot_ms() + gun.chamber_ms as f32)).abs() < 1e-3);
}

/// A standing target `distance` m ahead and a burst on him, the way the bench stand-in runs it (the bot's mirror of the kick in
/// the reflex, the game's kick in `truth`: the middle of every range with `random` false, drawn with it), the view as `drive.rs`
/// builds it and the turn as it sends it (elevation, converted at the view with `turn_for`, the pull a `rise`). Returns the mean
/// height of the view at the tick's shots over the line to his chest, degrees, and over the aim point the reflex gave, and the
/// shots counted. Positive: high.
fn kicked_height_deg(skill: f32, distance: f32, random: bool) -> (f32, f32, u32) {
    let aim = AimTuning { error_deg: (0.0, 0.0), wander_deg: (0.0, 0.0), ..AimTuning::default() };
    let mut rng = Rng::new(7);
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let enemy = body(1, 1, Vec3::new(0.0, 0.0, distance), 0.0);
    let view = view_of(vec![me.clone(), enemy.clone()]);
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut truth = Recoil::in_hand(reflex.hands().held().gun.item);
    let mut cadence = Cadence::default();
    let (interval_ms, repeat) = (truth.kick().interval_s() * 1000.0, Repeat::of(reflex.hands().held().gun));
    let mut draw = Rng::new(11);
    let mut base = 0.0f32;
    let (mut chest_sum, mut aim_sum, mut n) = (0.0f32, 0.0f32, 0u32);
    for k in 0..160u32 {
        let now = 1_000 + k * 50;
        sense(&mut memory, &[percept(1, enemy.feet, now, Source::Seen)], now);
        if k % 5 == 0 {
            reflex.think_with(&me, &Situation::of(&view), &memory, now, &aim, skill, &mut rng);
        }
        truth.update(now);
        let truth_before = truth.y();
        let mirror = reflex.weapon_tick(&me, now);
        let before = Pitch::view(base, mirror);
        me.pitch = before.elevation();
        let o = reflex.tick(&me, &view, &memory, now, true, &aim, skill, &mut rng);
        let Some(p) = o.look_at else { continue };
        let eye = me.eye();
        let (dx, dz) = (p.x - eye.x, p.z - eye.z);
        let want = (p.y - eye.y).atan2(dx.hypot(dz)) + o.error.1;
        let mut turn = want - me.pitch;
        turn += Pitch::of_elevation(me.pitch).rise(o.pull);
        let units = before.turn_for(turn);
        // The game: the update came first (above); the turn takes the downward part off the kick; then the shots.
        let taken = truth.turn(units);
        base += units + taken;
        let keys = if o.fire { key::FIRE } else { 0 };
        if o.fire {
            let view_el = Pitch::view(base, truth.y()).elevation();
            let chest = enemy.chest();
            let to_chest = (chest.y - eye.y).atan2(chest.x.hypot(chest.z - eye.z));
            let to_aim = (p.y - eye.y).atan2(dx.hypot(dz));
            chest_sum += view_el - to_chest;
            aim_sum += view_el - to_aim;
            n += 1;
        }
        reflex.sent(now, keys, units);
        cadence.tick(now, o.fire, repeat, interval_ms, |at| {
            if random {
                let top = truth.kick().top(draw.unit());
                let side = truth.kick().side(draw.unit(), draw.unit());
                truth.shot_with(at, top, side, hold_of(keys));
            } else {
                truth.mean_shot(at, hold_of(keys));
            }
        });
        let _ = truth_before;
    }
    let n_f = n.max(1) as f32;
    ((chest_sum / n_f).to_degrees(), (aim_sum / n_f).to_degrees(), n)
}

/// Prints the burst's height (`cargo test -p match-server kicked_height -- --ignored --nocapture`): the register's #28 residual.
#[test]
#[ignore]
fn kicked_height() {
    for skill in [0.0, 0.75, 1.0] {
        for distance in [20.0, 30.0, 52.0] {
            for random in [false, true] {
                let (chest, aimed, n) = kicked_height_deg(skill, distance, random);
                println!("skill {skill} {distance} m random {random}: {chest:+.3} deg over the chest, {aimed:+.3} over the aim point ({n} shots)");
            }
        }
    }
}

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(f32::NAN)
}

/// Prints the bot's duel numbers by skill (`cargo test -p match-server
/// duel_numbers_by_skill -- --ignored --nocapture`).
#[test]
#[ignore]
fn duel_numbers_by_skill() {
    let aim = AimTuning::default();
    for skill in [0.0, 0.25, 0.5, 0.6, 0.75, 0.85, 1.0] {
        let (mut firsts, mut errors) = (Vec::new(), Vec::new());
        for seed in 0..60 {
            let (first, e, _) = duel_numbers(&aim, skill, seed);
            firsts.extend(first.map(|f| f as f32));
            errors.extend(e);
        }
        let q = |v: &[f32], at: f32| {
            let mut v = v.to_vec();
            v.sort_by(f32::total_cmp);
            v.get(((v.len() as f32 * at) as usize).min(v.len().saturating_sub(1)))
                .copied()
                .unwrap_or(f32::NAN)
        };
        println!(
            "skill {skill}: first shot {:.0} / {:.0} / {:.0} ms (q1 / median / q3, least {:.0}, n={}), \
                 yaw off while firing {:.2} / {:.2} / {:.2} deg (n={})",
            q(&firsts, 0.25),
            median(firsts.clone()),
            q(&firsts, 0.75),
            q(&firsts, 0.0),
            firsts.len(),
            q(&errors, 0.25),
            median(errors.clone()),
            q(&errors, 0.75),
            errors.len()
        );
    }
}

/// The duel against the top players' numbers (`TOP-PLAYERS.md`, 10
/// recorded matches): sight to first shot 400 / 650 / 1050 ms
/// (quartiles), the yaw off the chest while firing about 1.0° once the
/// replay's own error is taken out (1.5° measured). The best bot is
/// their best quarter (the owner, 2026-10-23), still a human's: never
/// a shot within 250 ms of the sighting, never an error of 0; a weaker
/// one is slower and looser.
#[test]
fn the_duel_numbers_are_a_top_players_at_the_best_skill() {
    // The old kit: these rules are those of the kit before the owner's choices, which are the defaults now.
    let _kit = survarium::v026g::loadouts::KitSwitches::OFF.scope();
    let aim = AimTuning::default();
    let numbers = |skill: f32| {
        let (mut firsts, mut errors) = (Vec::new(), Vec::new());
        for seed in 0..60 {
            let (first, e, _) = duel_numbers(&aim, skill, seed);
            firsts.extend(first.map(|f| f as f32));
            errors.extend(e);
        }
        let least = firsts.iter().copied().fold(f32::MAX, f32::min);
        let tightest = errors.iter().copied().fold(f32::MAX, f32::min);
        (
            firsts.len(),
            median(firsts),
            median(errors),
            least,
            tightest,
        )
    };
    let (n, first, error, least, tightest) = numbers(1.0);
    assert_eq!(n, 60, "every duel ends in a shot");
    assert!((400.0..=650.0).contains(&first), "{first}");
    assert!(least >= 250.0, "a human's reaction: {least}");
    assert!((0.2..=1.0).contains(&error), "{error}");
    assert!(tightest > 0.0, "never exact");
    let (_, slow, loose, _, _) = numbers(0.0);
    assert!(slow > first && loose > error, "{slow} {loose}");
}

/// A bot of `role` facing an enemy `distance` ahead from 1 s for
/// `ticks` ticks, at skill 1, with the view kept on the aim: each
/// tick's override.
/// [A241] A bot down the sights with an automatic takes the aim sway back at its shots, by the share of
/// the kick it takes back (all of it at skill 1); where the client does not sway, it takes none.
#[test]
fn with_the_sway_counter_its_aimed_shots_take_the_sway_back() {
    use super::super::recoil::ClientSway;
    let taken = |sway: ClientSway| {
        let aim = AimTuning::default();
        let mut me = body(0, 0, Vec3::ZERO, 0.0);
        let at = Vec3::new(0.0, 0.0, 20.0);
        let enemy = body(1, 1, at, 0.0);
        facing(&mut me, enemy.chest());
        let view = view_of(vec![me.clone(), enemy]);
        let mut memory = Memory::default();
        let mut reflex = Reflex::armed(Arms::of_test_role("support"));
        let mut rng = Rng::new(11);
        for k in 0..200 {
            let now = 1_000 + k * 50;
            sense(&mut memory, &[percept(1, at, now, Source::Seen)], now);
            if k % 5 == 0 {
                reflex.think_with(&me, &Situation::of(&view), &memory, now, &aim, 1.0, &mut rng);
            }
            reflex.set_client_sway(sway);
            reflex.tick(&me, &view, &memory, now, true, &aim, 1.0, &mut rng);
        }
        reflex.sway_taken()
    };
    assert_eq!(taken(ClientSway::Absent), (0, 0.0), "no sway, nothing taken back");
    let (shots, deg) = taken(ClientSway::Live);
    assert!(shots > 0, "shots with the sway taken back: {shots}");
    let mean = deg / shots as f32;
    let (low, high) = super::super::recoil::AIM_SWAY_DEG.iter().fold((f32::MAX, 0.0f32), |(l, h), &(_, d)| (l.min(d), h.max(d)));
    assert!((low..=high).contains(&mean), "mean taken back {mean} deg, the table {low}-{high}");
}

/// [A241] An aimed automatic's shot leaves toward the larger yaw of the view (`recoil::AIM_SWAY_DEG`), so the counter holds the
/// view toward the smaller yaw: with the client's sway the aim's yaw error is less than without it, by up to the table.
#[test]
fn the_sway_counter_holds_the_view_toward_the_smaller_yaw() {
    use super::super::recoil::ClientSway;
    let run = |sway: ClientSway| {
        let aim = AimTuning::default();
        let mut me = body(0, 0, Vec3::ZERO, 0.0);
        let at = Vec3::new(0.0, 0.0, 20.0);
        let enemy = body(1, 1, at, 0.0);
        facing(&mut me, enemy.chest());
        let view = view_of(vec![me.clone(), enemy]);
        let mut memory = Memory::default();
        let mut reflex = Reflex::armed(Arms::of_test_role("support"));
        let mut rng = Rng::new(11);
        let mut out = Vec::new();
        for k in 0..200 {
            let now = 1_000 + k * 50;
            sense(&mut memory, &[percept(1, at, now, Source::Seen)], now);
            if k % 5 == 0 {
                reflex.think_with(&me, &Situation::of(&view), &memory, now, &aim, 1.0, &mut rng);
            }
            reflex.set_client_sway(sway);
            out.push(reflex.tick(&me, &view, &memory, now, true, &aim, 1.0, &mut rng).error.0);
        }
        out
    };
    let without = run(ClientSway::Absent);
    let turned: Vec<f32> =
        run(ClientSway::Live).iter().zip(&without).map(|(a, b)| (a - b).to_degrees()).filter(|d| d.abs() > 1e-4).collect();
    assert!(!turned.is_empty(), "the counter acted");
    let high = super::super::recoil::AIM_SWAY_DEG.iter().fold(0.0f32, |h, &(_, d)| h.max(d));
    for d in &turned {
        assert!((-high - 1e-3..0.0).contains(d), "the view held {d} deg off, toward the smaller yaw by at most {high}");
    }
}

fn facing_fight(
    role: &str,
    distance: f32,
    aim: &AimTuning,
    ticks: u32,
) -> Vec<(u32, Override)> {
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let at = Vec3::new(0.0, 0.0, distance);
    let enemy = body(1, 1, at, 0.0);
    facing(&mut me, enemy.chest());
    let view = view_of(vec![me.clone(), enemy]);
    let mut memory = Memory::default();
    let mut reflex = Reflex::armed(Arms::of_test_role(role));
    let mut rng = Rng::new(11);
    let mut out = Vec::new();
    for k in 0..ticks {
        let now = 1_000 + k * 50;
        sense(&mut memory, &[percept(1, at, now, Source::Seen)], now);
        if k % 5 == 0 {
            reflex.think_with(&me, &Situation::of(&view), &memory, now, aim, 1.0, &mut rng);
        }
        out.push((
            now,
            reflex.tick(&me, &view, &memory, now, true, aim, 1.0, &mut rng),
        ));
    }
    out
}

/// Runs of `on` in the ticks: (start, length ms).
fn spans(ticks: &[(u32, Override)], on: impl Fn(&Override) -> bool) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut start = None;
    for (now, o) in ticks {
        match (on(o), start) {
            (true, None) => start = Some(*now),
            (false, Some(s)) => {
                out.push((s, now - s));
                start = None;
            }
            _ => {}
        }
    }
    out
}

#[test]
fn an_automatic_weapon_fires_in_the_top_players_bursts() {
    // Top players with a rifle within 20 m (6+ matches of 2026-10-16..
    // 22): holds of 400-1200 ms, taps (< 250 ms) 16 %; pauses 150 /
    // 300 / 600 ms.
    let aim = AimTuning {
        fire_within_deg: 180.0,
        ..AimTuning::default()
    };
    // 24 s: the AK-74U's 120 rounds, four magazines (then the pistol).
    let ticks = facing_fight("support", 18.0, &aim, 480);
    let bursts = spans(&ticks, |o| o.fire);
    assert!(bursts.len() >= 5, "{bursts:?}");
    let pauses: Vec<u32> = bursts
        .windows(2)
        .map(|w| w[1].0 - (w[0].0 + w[0].1))
        .filter(|&gap| gap < 1_500)
        .collect();
    assert!(!pauses.is_empty());
    for gap in &pauses {
        assert!(
            (aim.pause_ms.0 - 50..=aim.pause_ms.1 + 100).contains(gap),
            "{pauses:?}"
        );
    }
}

#[test]
fn a_bolt_action_is_pressed_once_a_cycle_and_never_held() {
    // The best players press a bolt action once, then work the bolt and
    // bring the sights back on him: 0.6 / 1.1 / 1.9 s past the config's
    // cycle, never sooner than 0.4 s past it ("you can't just hold FIRE
    // on sniper weapons"). The bot: a press of at most `press_ms`, the
    // next after the cycle, `press_gap_ms` and `bolt_reaim_ms`. The
    // reload between is the whole load: the early cut is another test's.
    let aim = AimTuning {
        fire_within_deg: 180.0,
        ..AimTuning::default()
    };
    let mosin = guns::gun("mosin_nagant").unwrap();
    let ticks = facing_fight("camper", 40.0, &aim, 400);
    let runs = spans(&ticks, |o| o.fire);
    assert!(runs.len() >= 4, "{runs:?}");
    assert!(
        runs.iter().all(|r| r.1 <= aim.combat.press_ms),
        "never held: {runs:?}"
    );
    let cycle = mosin.cycle_ms() + aim.combat.press_gap_ms;
    let reaim = aim.combat.fire.bolt_reaim_ms;
    for w in runs.windows(2) {
        let gap = w[1].0 - w[0].0;
        // After the cycle and the re-aim (a tick late at most), or a
        // reload between.
        assert!(gap >= cycle + reaim.0, "{runs:?}");
        assert!(
            gap <= cycle + reaim.1 + 50 || gap >= cycle + 3_000,
            "{runs:?}"
        );
    }
    // Down the sights at every press, and still for it: no side key
    // from `bolt_still_ms` before the press.
    for (now, o) in &ticks {
        if o.fire {
            assert!(o.keys & key::AIM != 0, "{now}");
            assert_eq!(o.strafe, 0, "{now}");
        }
    }
}

/// A scoped gun whose shot waits for the aim to settle ([`Settle::WanderAndPolicy`]) stands still while it waits, as a player
/// steadies for a long shot; the same bot with the settling off fires at once and side-steps between its shots.
#[test]
fn a_shot_waiting_for_the_aim_to_settle_is_not_a_side_step() {
    let svd_arms: &'static Arms = Box::leak(Box::new(Arms {
        primary: (guns::gun("svd").unwrap(), 50),
        pistol: None,
        reserve: 50,
    }));
    let mut aim = AimTuning {
        fire_within_deg: 180.0,
        // `settle_k` small: the error to expect never fits the body, so the shot waits for the cap.
        combat: CombatTuning { settle_k: 0.1, ..CombatTuning::default() },
        ..AimTuning::default()
    };
    aim.combat.fire.strafe_marksman = 1.0;
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let at = Vec3::new(0.0, 0.0, 30.0);
    let enemy = body(1, 1, at, 0.0);
    facing(&mut me, enemy.chest());
    let view = view_of(vec![me.clone(), enemy]);
    let mut memory = Memory::default();
    let mut reflex = Reflex::armed(Some(svd_arms));
    let mut rng = Rng::new(11);
    let mut waiting = Vec::new();
    for k in 0..60 {
        let now = 1_000 + k * 50;
        sense(&mut memory, &[percept(1, at, now, Source::Seen)], now);
        if k % 5 == 0 {
            reflex.think_with(&me, &Situation::of(&view), &memory, now, &aim, 1.0, &mut rng);
        }
        waiting.push((now, reflex.tick(&me, &view, &memory, now, true, &aim, 1.0, &mut rng)));
    }
    assert!(waiting.iter().all(|(_, o)| !o.fire && o.strafe == 0), "{:?}", waiting.iter().filter(|(_, o)| o.fire || o.strafe != 0).count());
}

/// Every weapon of the game data that the tiers' kits may carry is
/// fired by its kind: a bolt action (the SV-98, the Remington 700, the
/// TOZ-122 of the stock data) is pressed once a cycle and never held, a
/// marksman rifle (the SVD) pressed again later the farther he is, an
/// automatic weapon held.
#[test]
fn each_weapon_is_fired_by_its_kind() {
    let c = CombatTuning::default();
    let mut rng = Rng::new(5);
    for item in ["sv_98", "rem_700", "toz_122", "mosin_nagant"] {
        let gun = guns::gun(item).unwrap();
        assert_eq!(gun.handling, Handling::Bolt, "{item}");
        for _ in 0..50 {
            let wait = c.fire.wait_ms(gun, 70.0, &mut rng);
            assert!((c.fire.bolt_reaim_ms.0..=c.fire.bolt_reaim_ms.1).contains(&wait));
        }
        assert_eq!(c.fire.strafe_chance(gun), c.fire.strafe_bolt);
    }
    let svd = guns::gun("svd").unwrap();
    let mean = |d: f32, rng: &mut Rng| {
        (0..400)
            .map(|_| c.fire.wait_ms(svd, d, rng) as f32)
            .sum::<f32>()
            / 400.0
    };
    let (near, far) = (mean(15.0, &mut rng), mean(80.0, &mut rng));
    assert!(near < 150.0 && far > 3.0 * near, "{near} {far}");
    assert_eq!(c.fire.crouch_chance(svd, 0.0), c.fire.crouch_marksman);
    let rpd = guns::gun("rpd").unwrap();
    assert_eq!(c.fire.crouch_chance(rpd, 0.0), c.fire.crouch_machine_gun);
    assert_eq!(c.fire.strafe_chance(rpd), 1.0);
}

/// The distances the walks below look at: every point of both groups, routes' band edges and either side of them, near
/// and far beyond the points.
fn human_distances(groups: &HeldGroups) -> Vec<f32> {
    let mut at: Vec<f32> = groups.typical.iter().chain(&groups.best).map(|p| p.at_m).collect();
    at.extend([0.0, 5.0, 9.0, 10.0, 11.0, 19.0, 20.0, 21.0, 39.0, 40.0, 41.0, 60.0, 80.0, 120.0]);
    at
}

/// [range-fire] Skill 0.0 to 1.0 in steps of 0.1, for each class, at every point and band edge and five draws: the burst
/// moves one way only (either way: the data says which), each step by a tenth of its whole change at most; the pull against
/// the kick never falls, never passes 1, and each step moves it by a tenth of its range at most.
#[test]
fn a_human_burst_and_the_pull_move_smoothly_one_way_with_the_skill() {
    let human = HumanBursts::humans();
    assert!(human.valid());
    let steps: Vec<f32> = (0..=10).map(|i| i as f32 / 10.0).collect();
    for (class, groups) in [(AutoClass::Smg, &human.smg), (AutoClass::Rifle, &human.rifle)] {
        for d in human_distances(groups) {
            for u in [0.05, 0.25, 0.5, 0.75, 0.95] {
                let len: Vec<f32> = steps.iter().map(|&s| human.held_ms(class, d, s, u)).collect();
                let whole = len[10] - len[0];
                for w in len.windows(2) {
                    let step = w[1] - w[0];
                    assert!(step * whole >= -1e-3, "{class:?} {d} m u {u}: not one way {len:?}");
                    assert!(step.abs() <= whole.abs() / 10.0 + 0.01, "{class:?} {d} m u {u}: a jump {len:?}");
                }
            }
        }
    }
    let c = CombatTuning::default();
    let pull: Vec<f32> = steps.iter().map(|&s| mix((c.recoil_pull_low, c.recoil_pull), s)).collect();
    for w in pull.windows(2) {
        assert!(w[1] >= w[0] && w[1] <= 1.0, "{pull:?}");
        assert!(w[1] - w[0] <= (c.recoil_pull - c.recoil_pull_low) / 10.0 + 1e-6, "{pull:?}");
    }
    assert!(pull[10] <= 1.0 && pull[0] >= 0.0, "{pull:?}");
}

/// [range-fire] Distance 0 to 120 m in steps of 1 m at skill 0, 0.5 and 1 and five draws: no step moves the burst more
/// than the steepest slope of any decile between two neighbouring points (a bot at 39 m and one at 41 m differ by about
/// two metres of slope, no band's step); and the mixed deciles never fall.
#[test]
fn a_human_burst_has_no_step_in_the_distance() {
    let human = HumanBursts::humans();
    for (class, groups) in [(AutoClass::Smg, &human.smg), (AutoClass::Rifle, &human.rifle)] {
        let slope = [&groups.typical, &groups.best]
            .iter()
            .flat_map(|points| points.windows(2))
            .flat_map(|w| (0..13).map(move |k| (w[1].q[k] as f32 - w[0].q[k] as f32).abs() / (w[1].at_m - w[0].at_m)))
            .fold(0.0f32, f32::max);
        for s in [0.0, 0.3, 0.5, 0.6, 1.0] {
            for d in 0..=120 {
                let q = human.deciles(class, d as f32, s);
                assert!(q.windows(2).all(|w| w[0] <= w[1]), "{class:?} {d} m skill {s}: {q:?}");
            }
            for u in [0.05, 0.25, 0.5, 0.75, 0.95] {
                let len: Vec<f32> = (0..=120).map(|d| human.held_ms(class, d as f32, s, u)).collect();
                for (d, w) in len.windows(2).enumerate() {
                    assert!((w[1] - w[0]).abs() <= slope + 0.01, "{class:?} skill {s} u {u}: {d}->{} m {w:?} (slope {slope})", d + 1);
                }
            }
        }
    }
}

/// [range-fire] The numbers read as the table: a rifle's median burst at 40+ m is the typical group's 300 ms at skill 0
/// and the best group's 250 ms at skill 1, shorter than near; a draw of one cycle or less (a tap) comes as often as the
/// mixed deciles give (rifle 40+ m, skill 0, a 700 rpm cycle of 85.7 ms: between the 10 % decile, 50 ms, and the 20 %, 100
/// ms, so 17.1 %).
#[test]
fn a_human_burst_reads_routes_table() {
    let human = HumanBursts::humans();
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    assert!(near(human.held_ms(AutoClass::Rifle, 50.0, 0.0, 0.5), 300.0));
    assert!(near(human.held_ms(AutoClass::Rifle, 51.5, 1.0, 0.5), 250.0));
    assert!(human.held_ms(AutoClass::Rifle, 50.0, 0.0, 0.5) < human.held_ms(AutoClass::Rifle, 6.7, 0.0, 0.5));
    let mut rng = Rng::new(17);
    let cycle = 60_000.0 / 700.0;
    let n = 40_000;
    let taps = (0..n).filter(|_| human.held_ms(AutoClass::Rifle, 50.0, 0.0, rng.unit()) <= cycle).count();
    let share = taps as f32 / n as f32;
    let expected = 0.1 + 0.1 * (cycle - 50.0) / 50.0;
    assert!((share - expected).abs() < 0.01, "{share} against {expected}");
    // The tail is read through the 95 and 99 % points: over the 99 % point's 900 ms (capped at 40+ m for rev-80
    // recoil climb) 1 % of the draws, not a straight line from the 90 % point to the longest burst.
    let mut rng = Rng::new(19);
    let long = (0..n).filter(|_| human.held_ms(AutoClass::Rifle, 50.0, 0.0, rng.unit()) > 900.0).count();
    let share = long as f32 / n as f32;
    assert!((share - 0.01).abs() < 0.003, "{share}");
    assert!(near(human.held_ms(AutoClass::Rifle, 50.0, 0.0, 0.95), 800.0));
}

/// [range-fire] An SMG's and a rifle's burst is drawn from the humans' deciles; a machine gun, an automatic pistol or
/// shotgun (no group in the data) keeps the rows; the note names the band and the pull in effect.
#[test]
fn only_an_smg_or_a_rifle_draws_a_human_burst() {
    let known = Arms::of_test_role("support").expect("a support kit").primary.0;
    assert!(matches!(known.handling, Handling::Burst(_)), "{:?}", known.handling);
    let aim = AimTuning::default();
    let mut rng = Rng::new(3);
    for (class, human) in [
        (WeaponClass::Rifle, true),
        (WeaponClass::Smg, true),
        (WeaponClass::MachineGun, false),
        (WeaponClass::Pistol, false),
        (WeaponClass::Shotgun, false),
    ] {
        let gun = Gun { class, ..*known };
        let mut reflex = Reflex::default();
        assert!(reflex.shot_wanted(&gun, 1_000, 50.0, (&aim, 0.3), &mut rng), "{class:?}");
        let stats = reflex.burst_stats();
        let drawn = (stats.human.iter().flatten().sum::<u32>(), stats.rows.iter().flatten().sum::<u32>());
        assert_eq!(drawn, if human { (1, 0) } else { (0, 1) }, "{class:?}");
        assert_eq!(stats.bursts, 1);
        let note = reflex.take_burst_note().expect("a note");
        assert_eq!(note["band"], 3, "{note}");
        let pull = mix((aim.combat.recoil_pull_low, aim.combat.recoil_pull), 0.3);
        assert_eq!(note["pull"], serde_json::json!((pull * 1000.0).round() / 1000.0), "{note}");
        assert_eq!(note["burst"], if human { "human" } else { "rows" }, "{note}");
    }
}

/// [range-fire] A burst's realised length runs from its first tick to its last press, one tick more; a burst that never
/// fired counts nothing; the burst still open is in the stats read now.
#[test]
fn a_burst_realised_length_is_first_to_last_press() {
    let known = Arms::of_test_role("support").expect("a support kit").primary.0;
    let gun = Gun { class: WeaponClass::Rifle, ..*known };
    let aim = AimTuning::default();
    let mut rng = Rng::new(5);
    let mut reflex = Reflex::default();
    assert!(reflex.shot_wanted(&gun, 1_000, 50.0, (&aim, 0.3), &mut rng));
    for now in [1_000, 1_050, 1_100, 1_200] {
        reflex.burst_fired(now, 0, (1, 50.0, "seen", false), WeaponClass::Rifle);
    }
    let open = reflex.burst_stats();
    assert_eq!((open.realised[1][3], open.realised_ms[1][3]), (1, 250), "the open burst: {open:?}");
    // The next burst closes it; one that never fires counts nothing.
    reflex.bursts.burst_until = 0;
    reflex.bursts.pause_until = 0;
    assert!(reflex.shot_wanted(&gun, 5_000, 50.0, (&aim, 0.3), &mut rng));
    let stats = reflex.burst_stats();
    assert_eq!((stats.realised[1][3], stats.realised_ms[1][3], stats.bursts), (1, 250, 2), "{stats:?}");
}

/// [TR2] With `tracing`, a burst fired at one target is one record when the trigger goes up: its presses, its hold
/// from the first press to the last plus a tick, the rounds the cadence fired, the path and the smoke; a press at
/// another target starts another; one under way at the end of a life is closed and kept through the reset; without
/// `tracing`, none.
#[test]
fn a_fired_burst_is_one_trace_record_when_it_ends() {
    let json = |v: serde_json::Value| v;
    let mut reflex = Reflex { notes: ReflexNote { tracing: true, ..ReflexNote::default() }, ..Reflex::default() };
    let mut rounds = 0u32;
    for now in [1_000, 1_050, 1_100, 1_150] {
        reflex.burst_fired(now, 7, (3, 31.44, "seen", now == 1_100), WeaponClass::Rifle);
        reflex.sent(now, key::FIRE, 0.0);
        rounds += u32::from(reflex.seen().1);
    }
    assert!(rounds > 0, "the cadence fired");
    assert!(reflex.take_fired_notes().is_empty(), "still open");
    reflex.sent(1_200, 0, 0.0);
    assert!(reflex.take_fired_notes().is_empty(), "the trigger up one tick: still open");
    reflex.sent(1_250, 0, 0.0);
    let notes = reflex.take_fired_notes();
    assert_eq!(notes.len(), 1, "{notes:?}");
    let f = &notes[0]["fired"];
    assert_eq!((notes[0]["t"].clone(), notes[0]["bot"].clone()), (json(1_000.into()), json(7.into())));
    assert_eq!((f["target"].clone(), f["distance"].clone()), (json(3.into()), serde_json::json!(31.4)));
    assert_eq!((f["presses"].clone(), f["hold_ms"].clone()), (json(4.into()), json(200.into())));
    assert_eq!(f["rounds"], rounds);
    let path = (f["how"].clone(), f["smoke"].clone(), f["class"].clone());
    assert_eq!(path, (json("seen".into()), json(true.into()), json("Rifle".into())));
    // Another target: the open burst ends and another begins.
    reflex.burst_fired(2_000, 7, (3, 20.0, "seen", false), WeaponClass::Rifle);
    reflex.burst_fired(2_050, 7, (5, 20.0, "seen", false), WeaponClass::Rifle);
    assert_eq!(reflex.take_fired_notes().len(), 1);
    // A burst under way when the life ends is closed into a record that outlives the reflex's reset.
    reflex.sent(2_200, 0, 0.0);
    assert_eq!(reflex.take_fired_notes().len(), 1, "the burst at the other target, with the trigger up");
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    reflex.new_life(&me);
    reflex.burst_fired(3_000, 0, (2, 12.0, "through", false), WeaponClass::Smg);
    me.spawned = 9_000;
    reflex.new_life(&me);
    let carried = reflex.take_fired_notes();
    assert_eq!(carried.len(), 1, "{carried:?}");
    let first = (carried[0]["t"].clone(), carried[0]["fired"]["how"].clone());
    assert_eq!(first, (json(3_000.into()), json("through".into())));
    // No tracing: no record.
    let mut quiet = Reflex::default();
    quiet.burst_fired(1_000, 7, (3, 31.4, "seen", false), WeaponClass::Rifle);
    quiet.sent(1_100, 0, 0.0);
    assert!(quiet.take_fired_notes().is_empty());
}

/// [accuracy] The rounds of each tick's shots go to its last press's target, traced or not, and outlive a new life
/// until taken.
#[test]
fn the_rounds_go_to_the_last_press_target() {
    let mut reflex = Reflex::default();
    let mut rounds = [0u32; 2];
    for (now, target) in [(1_000, 3), (1_050, 3), (1_100, 5), (1_150, 5)] {
        reflex.burst_fired(now, 7, (target, 20.0, "seen", false), WeaponClass::Rifle);
        reflex.sent(now, key::FIRE, 0.0);
        rounds[usize::from(target == 5)] += u32::from(reflex.seen().1);
    }
    assert!(rounds[0] > 0 && rounds[1] > 0, "the cadence fired at both: {rounds:?}");
    let mut me = body(7, 0, Vec3::ZERO, 0.0);
    reflex.new_life(&me);
    me.spawned = 9_000;
    reflex.new_life(&me);
    let first: u32 = reflex.take_rounds_at(1_050).iter().filter(|t| t.0 == 3).map(|t| t.1).sum();
    assert_eq!(first, rounds[0], "the presses up to 1050 ms: all at 3");
    let rest: u32 = reflex.take_rounds_at(u32::MAX).iter().filter(|t| t.0 == 5).map(|t| t.1).sum();
    assert_eq!(rest, rounds[1], "then those at 5");
    assert!(reflex.take_rounds_at(u32::MAX).is_empty(), "taken once");
}

/// [range-fire] The check refuses points out of order, a falling decile, a zero decile and an empty list; the all-off
/// tuning has the switch off.
#[test]
fn human_bursts_out_of_order_or_falling_are_refused() {
    let ok = HumanBursts::humans();
    let mut swapped = ok.clone();
    swapped.rifle.typical.swap(0, 1);
    let mut falling = ok.clone();
    falling.smg.best[2].q[5] = 10;
    let mut zero = ok.clone();
    zero.rifle.best[0].q[0] = 0;
    let mut empty = ok.clone();
    empty.smg.typical.clear();
    for bad in [swapped, falling, zero, empty] {
        assert!(!bad.valid(), "{bad:?}");
    }
}

/// The best players' bursts get shorter with the distance: a rifle is
/// held to 35 m and mostly tapped beyond 60 m; a submachine gun is held
/// longer than a rifle at every distance.
#[test]
fn a_burst_falls_with_the_distance() {
    let c = CombatTuning::default();
    let mut rng = Rng::new(9);
    let mean = |class, d: f32, rng: &mut Rng| {
        (0..2_000)
            .map(|_| c.fire.burst_ms(class, d, (500, 1_000), rng) as f32)
            .sum::<f32>()
            / 2_000.0
    };
    let rifle: Vec<f32> = [10.0, 30.0, 50.0, 80.0]
        .map(|d| mean(AutoClass::Rifle, d, &mut rng))
        .to_vec();
    assert!(rifle.windows(2).all(|w| w[1] <= w[0] + 20.0), "{rifle:?}");
    assert!(rifle[3] < 0.5 * rifle[0], "{rifle:?}");
    let smg: Vec<f32> = [10.0, 50.0, 80.0]
        .map(|d| mean(AutoClass::Smg, d, &mut rng))
        .to_vec();
    // About as long at 50 m as near (more taps, longer holds); much
    // shorter beyond 60 m; longer than a rifle's at range.
    assert!(smg[1] >= smg[0] - 50.0 && smg[2] < smg[1], "{smg:?}");
    assert!(smg[1] > rifle[2] && smg[2] > rifle[3], "{smg:?} {rifle:?}");
}

/// A bot of `role` facing an enemy `distance` ahead from 1 s for
/// `ticks` ticks at skill 1, standing, its view turned by the motor and
/// kicked as the client kicks it ([`super::super::recoil`]: the view is
/// the base pitch and the kick, a downward turn taken off the kick
/// first). The client's kick here is the bot's own model with the
/// ranges' middles. Returns, for each tick it fired, how far the view
/// was over the chest, degrees; and the shots.
fn kicked_fight(role: &str, distance: f32, aim: &AimTuning, ticks: u32) -> (Vec<f32>, u32) {
    let (over, shots) = kicked_fight_with(Arms::of_test_role(role), distance, aim, ticks, 1.0);
    (over.into_iter().map(|(_, o)| o).collect(), shots)
}

/// [`kicked_fight`] with `arms` at `skill`; each tick of fire with the
/// time the trigger had been held, ms.
fn kicked_fight_with(
    arms: Option<&'static Arms>,
    distance: f32,
    aim: &AimTuning,
    ticks: u32,
    skill: f32,
) -> (Vec<(u32, f32)>, u32) {
    let (over, shots, _) = kicked_fight_gaps(arms, distance, aim, ticks, skill);
    (over, shots)
}

/// [`kicked_fight_with`], and for each tick of fire how far the client's view stood from the one the bot reckoned
/// (its base pitch and its mirror's kick), degrees: the client's kick takes the kit's factor (`Gun::recoil_scale`, as the
/// exe does, 0x331C50), the mirror's only with `aim.combat.kit_recoil` (A307).
fn kicked_fight_gaps(
    arms: Option<&'static Arms>,
    distance: f32,
    aim: &AimTuning,
    ticks: u32,
    skill: f32,
) -> (Vec<(u32, f32)>, u32, Vec<f32>) {
    use super::super::motor::{Feel, Motor, Pose};
    let mut rng = Rng::new(11);
    let mut motor = Motor::new(Feel::default(), &mut rng);
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let at = Vec3::new(0.0, 0.0, distance);
    let enemy = body(1, 1, at, 0.0);
    facing(&mut me, enemy.chest());
    let chest = me.pitch;
    let view = view_of(vec![me.clone(), enemy]);
    let mut memory = Memory::default();
    let mut reflex = Reflex::armed(arms);
    // The client's side: the base pitch and the weapon's kick, with the kit's factor.
    let mut base = me.pitch;
    let mut client = Recoil::in_hand(reflex.hands().held().gun.item);
    client.scaled(reflex.hands().held().gun.recoil_scale);
    let mut cadence = Cadence::default();
    let (mut over, mut shots, mut held, mut gaps) = (Vec::new(), 0, 0u32, Vec::new());
    for k in 0..ticks {
        let now = 1_000 + k * 50;
        sense(&mut memory, &[percept(1, at, now, Source::Seen)], now);
        if k % 5 == 0 {
            reflex.think_with(
                &me,
                &Situation::of(&view),
                &memory,
                now,
                aim,
                skill,
                &mut rng,
            );
        }
        // The bot's own reckoning: its base pitch and its kick.
        let kick = reflex.weapon_tick(&me, now);
        let seen = PlaceView {
            pitch: base + kick,
            ..me.clone()
        };
        let o = reflex.tick(&seen, &view, &memory, now, true, aim, skill, &mut rng);
        // Before he is noticed it looks nowhere: the view stays.
        let eye = me.eye();
        let want = o.look_at.map_or(seen.pitch, |p| {
            (p.y - eye.y).atan2((p.z - eye.z).abs()) + o.error.1
        });
        motor.view.turn_time = o.turn_time_s;
        let pose = Pose {
            feet: me.feet,
            yaw: me.yaw,
            pitch: seen.pitch,
            speed: 0.0,
            ..Default::default()
        };
        let turn = motor.aim_still(&pose, (me.yaw, want)).turn.1 + o.pull;
        let keys = o.keys | if o.fire { key::FIRE } else { 0 };
        // The bot's books and the client's, each the same rule; the
        // client's kick is reset by a reload, and starts afresh with the
        // pistol.
        let taken = reflex.sent(now, keys, turn);
        let item = reflex.held_gun().item;
        if item != client.held() {
            client = Recoil::in_hand(item);
            client.scaled(reflex.held_gun().recoil_scale);
            cadence = Cadence::default();
        } else if keys & key::RELOAD != 0 {
            client.reset();
        }
        client.update(now);
        let client_taken = client.turn(turn);
        // The bot's books are the client's when both kick at one scale.
        assert!((taken - client_taken).abs() < 1e-6);
        base += turn + client_taken;
        let repeat = Repeat::of(reflex.hands().held().gun);
        let interval_ms = client.kick().interval_s() * 1000.0;
        cadence.tick(now, o.fire, repeat, interval_ms, |t| {
            client.mean_shot(t, hold_of(keys));
            shots += 1;
        });
        if o.fire {
            over.push((held, (client.view(base) - chest).to_degrees()));
            gaps.push((client.view(base) - (base + reflex.kick())).to_degrees());
            held += 50;
        } else {
            held = 0;
        }
    }
    (over, shots, gaps)
}

/// [A307] The tier 9-10 support's AKM with `ren_gloves_1` (-8 %: the client kicks it 0.92 of the config, 0x331C50 with
/// the modifier of 0x2D5AE0), over a held burst of 16 rounds and more at skill 0.5, with the pull at 0.5 and 0.85: with
/// `kit_recoil` on the bot's mirror is the client's kick, so the view it holds on its aim is the client's; off, the mirror
/// believes in 8 % more kick and the client's view sinks under the bot's by every round (the per-gun table's 0.07
/// degrees a round).
#[test]
fn kit_recoil_keeps_a_gloved_akm_on_its_aim() {
    let gun = guns::gun_with("akmn", &[], guns::Factors { recoil: -0.08, ..guns::Factors::default() }).expect("the AKM");
    assert!((gun.recoil_scale - 0.92).abs() < 1e-6);
    let arms: &'static Arms = Box::leak(Box::new(Arms { primary: (gun, 300), pistol: None, reserve: 300 }));
    // One long hold, aimed: 2 s is 20 rounds at 600 a minute.
    let rounds_16_ms = 15 * 60_000 / gun.rpm.max(1);
    for pull_low in [0.5, 0.85] {
        let long_pt = HeldPoint { at_m: 50.0, q: [rounds_16_ms + 500; 13] };
        let long_tbl = HeldGroups { best: vec![long_pt], typical: vec![long_pt] };
        let mut aim = AimTuning {
            fire_within_deg: 180.0,
            error_deg: (0.01, 0.01),
            wander_deg: (0.0, 0.0),
            ..AimTuning::default()
        };
        aim.combat.recoil_pull_low = pull_low;
        aim.combat.fire.burst_human = HumanBursts { rifle: long_tbl.clone(), smg: long_tbl };
        let (over, shots, gaps) = kicked_fight_gaps(Some(arms), 52.0, &aim, 200, 0.5);
        assert!(shots >= 16, "{shots} shots");
        // The first burst, to its 16th round.
        let first: Vec<f32> =
            over.iter().zip(&gaps).take_while(|((h, _), _)| *h <= rounds_16_ms).map(|(_, g)| *g).collect();
        assert!(first.len() * 50 >= rounds_16_ms as usize, "{first:?}");
        let worst = first.iter().fold(0f32, |m, g| m.max(g.abs()));
        assert!(worst < 0.01, "pull {pull_low}: the view {worst} degrees off the bot's own: {first:?}");
    }
}

/// Prints how far over the chest the view sits while the trigger is
/// held, by the time held, per weapon and skill, with the kick taken
/// back by the skill's pull (`cargo test -p match-server
/// kick_left_by_skill -- --ignored --nocapture`). The top players'
/// base pitch sat under the chest by 1.4 / 3.5 / 5.8 / 5.6° at 0-250 /
/// 250-500 / 500-1000 / 1000+ ms of a burst while their hits rode the
/// kick (`TOP-PLAYERS.md` §3, §8a): they took back about all of it.
#[test]
#[ignore]
fn kick_left_by_skill() {
    let aim = AimTuning {
        fire_within_deg: 180.0,
        error_deg: (0.01, 0.01),
        wander_deg: (0.0, 0.0),
        ..AimTuning::default()
    };
    for item in [
        "ak_74u", "ak_74m", "akmn", "uzi", "pp2000", "vityaz", "sr2m", "rpd",
    ] {
        let Some(gun) = guns::gun(item) else { continue };
        let arms: &'static Arms = Box::leak(Box::new(Arms {
            primary: (gun, 300),
            pistol: None,
            reserve: 300,
        }));
        for skill in [0.0, 0.6, 1.0] {
            let (over, _) = kicked_fight_with(Some(arms), 20.0, &aim, 300, skill);
            let band = |a: u32, b: u32| {
                let v: Vec<f32> = over
                    .iter()
                    .filter(|(h, _)| (a..b).contains(h))
                    .map(|(_, o)| *o)
                    .collect();
                if v.is_empty() { f32::NAN } else { median(v) }
            };
            println!(
                "{item} skill {skill}: view over the chest {:.2} / {:.2} / {:.2} / {:.2} deg at 0-250 / 250-500 / 500-1000 / 1000+ ms held",
                band(0, 250),
                band(250, 500),
                band(500, 1_000),
                band(1_000, 10_000)
            );
        }
    }
}

/// The best bots take back all the kick, the weakest 0.78 of it: the
/// view climbs off the chest in a burst at skill 0 more than at 1.
#[test]
fn the_pull_against_the_kick_grows_with_the_skill() {
    let aim = AimTuning {
        fire_within_deg: 180.0,
        error_deg: (0.01, 0.01),
        wander_deg: (0.0, 0.0),
        ..AimTuning::default()
    };
    let climb = |aim: &AimTuning, skill: f32| {
        let (over, _) = kicked_fight_with(Arms::of_test_role("support"), 20.0, aim, 300, skill);
        let v: Vec<f32> = over
            .iter()
            .filter(|(h, _)| *h >= 250)
            .map(|(_, o)| *o)
            .collect();
        median(v)
    };
    let (weak, best) = (climb(&aim, 0.0), climb(&aim, 1.0));
    assert!(best.abs() < 0.1, "{best}");
    assert!(weak > best, "{weak} {best}");
    // [range-fire] The old low end (0.5) left the weakest bots' view climbing more than the new (0.78).
    let mut old = aim.clone();
    old.combat.recoil_pull_low = 0.5;
    let weak_old = climb(&old, 0.0);
    assert!(weak_old > 0.2 && weak_old > weak + 0.1, "0.5: {weak_old}, 0.78: {weak}");
}

/// [range-fire] The pull against the kick by the skill: 0.78 at skill 0 (the humans' weakest tenth), 0.89 at 0.5 (their
/// median), 1.0 at skill 1, linear between, so each 0.1 of skill adds 0.022 and none takes any away; never over 1.
#[test]
fn the_pull_rises_from_078_to_1_with_the_skill() {
    let c = CombatTuning::default();
    assert_eq!((c.recoil_pull_low, c.recoil_pull), (0.78, 1.0));
    let pull: Vec<f32> = (0..=10).map(|i| mix((c.recoil_pull_low, c.recoil_pull), i as f32 / 10.0)).collect();
    for w in pull.windows(2) {
        assert!(w[1] > w[0] && w[1] <= 1.0 && w[1] - w[0] <= 0.022 + 1e-6, "{pull:?}");
    }
    assert!((pull[0] - 0.78).abs() < 1e-6 && (pull[5] - 0.89).abs() < 1e-6 && (pull[10] - 1.0).abs() < 1e-6, "{pull:?}");
    assert_eq!(super::super::tuning::Tuning::all_off().aim.combat.recoil_pull_low, 0.5);
}

#[test]
fn the_turns_take_back_the_kick_so_the_view_stays_on_the_target() {
    // No wander and next to no floor: the view is on the chest while it
    // fires, kick or no kick, for an automatic weapon, a bolt action and
    // the SMG.
    let aim = AimTuning {
        fire_within_deg: 180.0,
        error_deg: (0.01, 0.01),
        wander_deg: (0.0, 0.0),
        ..AimTuning::default()
    };
    for (role, distance) in [("support", 20.0), ("camper", 40.0), ("flanker", 15.0)] {
        let (over, shots) = kicked_fight(role, distance, &aim, 200);
        assert!(shots >= 3, "{role}: {shots} shots");
        let worst = over.iter().fold(0f32, |m, o| m.max(o.abs()));
        assert!(worst < 0.1, "{role}: {worst}° off the chest");
    }
    // With none of the kick taken back, the view climbs off him while
    // the trigger is held (the turns follow it down a tick late).
    let lifted = AimTuning {
        combat: CombatTuning {
            recoil_pull: 0.0,
            recoil_pull_low: 0.0,
            ..CombatTuning::default()
        },
        ..aim.clone()
    };
    let (over, _) = kicked_fight("support", 20.0, &lifted, 200);
    let highest = over.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    assert!(highest > 0.8, "{highest}");
}

/// A weapon the kick table does not know (A224: main's derived weapons on
/// live) kicks as the AK-74M, said once, and keeps that model from tick to
/// tick: a shot's kick is there at the next tick and pulled back, so the
/// view stays on the chest as with a known weapon. Rebuilt at every tick,
/// the bot had no kick to pull against while the client's climbed.
#[test]
fn a_weapon_with_no_kick_keeps_its_model_between_ticks_and_pulls() {
    use super::super::recoil::{DEFAULT_KICK, weapons_without_kick};
    let known = Arms::of_test_role("support").expect("a support kit").primary.0;
    let gun: &'static Gun = Box::leak(Box::new(Gun {
        item: "no_kick_test",
        ..*known
    }));
    let arms: &'static Arms = Box::leak(Box::new(Arms {
        primary: (gun, 300),
        pistol: None,
        reserve: 300,
    }));
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let mut reflex = Reflex::armed(Some(arms));
    reflex.weapon_tick(&me, 1_000);
    assert_eq!(reflex.mirror.recoil.held(), "no_kick_test");
    assert_eq!(reflex.mirror.recoil.kick().item, DEFAULT_KICK);
    assert!(weapons_without_kick().contains(&"no_kick_test"));
    reflex.sent(1_000, key::FIRE, 0.0);
    reflex.weapon_tick(&me, 1_050);
    assert_eq!(reflex.mirror.recoil.held(), "no_kick_test");
    assert!(reflex.kick() > 0.0 && reflex.mirror.kick_step > 0.0, "kick {} step {}", reflex.kick(), reflex.mirror.kick_step);
    // The bot's books equal the client's at every tick (`kicked_fight_with`),
    // and the pull keeps the view on him; with no pull it climbs off.
    let aim = AimTuning {
        fire_within_deg: 180.0,
        error_deg: (0.01, 0.01),
        wander_deg: (0.0, 0.0),
        ..AimTuning::default()
    };
    let (over, shots) = kicked_fight_with(Some(arms), 20.0, &aim, 200, 1.0);
    assert!(shots >= 3, "{shots} shots");
    let worst = over.iter().fold(0f32, |m, (_, o)| m.max(o.abs()));
    assert!(worst < 0.1, "{worst}° off the chest");
    let lifted = AimTuning {
        combat: CombatTuning {
            recoil_pull: 0.0,
            recoil_pull_low: 0.0,
            ..CombatTuning::default()
        },
        ..aim
    };
    let (over, _) = kicked_fight_with(Some(arms), 20.0, &lifted, 200, 1.0);
    let highest = over.iter().map(|(_, o)| *o).fold(f32::NEG_INFINITY, f32::max);
    assert!(highest > 0.8, "{highest}");
}

/// The trigger let go for a jump in a tick that fired: that tick's
/// rounds are given back, an automatic's burst starts again, and a
/// weapon of a round a press may press again at once.
#[test]
fn a_shot_let_go_for_a_jump_is_given_back() {
    let c = CombatTuning::default();
    let mut rng = Rng::new(5);
    let mut auto = Reflex::armed(Arms::of_test_role("support"));
    auto.moment.tick_ms = 50;
    let mut given_back = false;
    for k in 0..20 {
        let now = 1_000 + 50 * k;
        let before = auto.hands().held().rounds;
        assert!(auto.trigger(true, true, now, &c, 20.0, &mut rng));
        if auto.hands().held().rounds < before {
            auto.hold_fire(now);
            assert_eq!(auto.hands().held().rounds, before);
            assert_eq!(auto.shots.held_ms, 0);
            given_back = true;
            break;
        }
    }
    assert!(given_back);
    let mut bolt = Reflex::armed(Arms::of_test_role("camper"));
    let full = bolt.hands().held().rounds;
    assert!(bolt.trigger(true, true, 1_000, &c, 50.0, &mut rng));
    assert_eq!(bolt.hands().held().rounds, full - 1);
    bolt.hold_fire(1_000);
    assert_eq!(bolt.hands().held().rounds, full);
    assert!(bolt.shots.next_press <= 1_050 && bolt.shots.press_until <= 1_000);
    // A tick later, nothing more to give back.
    bolt.hold_fire(1_050);
    assert_eq!(bolt.hands().held().rounds, full);
}

/// [A277] The shot that empties the weapon by its count, rounds left to load: at the first tick at or after its clip end
/// the count starts the reload and the reload key goes in, the sprint taken off (the client's own reload began at that
/// end; the key covers a client weapon the count took for empty); a jump leaves it to the habit's key; no reload key
/// goes in inside a shot's clip, where the client loses it; off, the habit as before.
#[test]
fn an_emptied_weapon_reloads_at_its_clips_end_with_the_key() {
    // Fires the AK-74U (30 a magazine) until its count is out, then sends `after` as the keys: the reflex, the tick its
    // reload came in or was left to the habit (with the switch off, the first tick out), and the keys sent then.
    fn fire_out(c: &CombatTuning, after: u32) -> (Reflex, u32, u32) {
        let mut rng = Rng::new(5);
        let mut r = Reflex::armed(Arms::of_test_role("support"));
        r.moment.tick_ms = 50;
        let mut now = 1_000;
        for _ in 0..200 {
            let firing = r.hands().held().rounds > 0;
            if firing {
                assert!(r.trigger(true, true, now, c, 20.0, &mut rng));
            }
            let before = r.empty_reloads();
            let sent = r.keys_sent(now, if firing { key::FIRE } else { after });
            if r.empty_reloads() != before || (!firing && r.gun.emptied.is_none()) {
                return (r, now, sent);
            }
            now += 50;
        }
        panic!("never out");
    }
    let on = CombatTuning::default();
    let (mut r, now, sent) = fire_out(&on, 0);
    let gun = r.hands().held().gun;
    assert_eq!(r.empty_reloads(), EmptyReloads { begun: 1, blocked: 0 });
    assert_eq!(sent, key::RELOAD);
    assert!(now >= r.gun.clip_end, "not inside the clip");
    assert_eq!(r.hands().held().rounds, gun.magazine, "the count loads with the client");
    let note = r.reload_note().expect("a reload note");
    assert!(note.at == now && note.until == now + gun.reload_ms(0, gun.magazine), "{note:?}");
    assert_eq!(r.reload(false, now + 50, &on), 0, "the reload runs");
    // A sprint is taken off with the key; a jump leaves the reload to the habit's key.
    let (_, _, sent) = fire_out(&on, key::SPRINT | key::FORWARD);
    assert_eq!(sent, key::RELOAD | key::FORWARD);
    let (mut r, now, sent) = fire_out(&on, key::JUMP);
    assert_eq!((r.empty_reloads(), sent), (EmptyReloads { begun: 0, blocked: 1 }, key::JUMP));
    assert_eq!(r.hands().held().rounds, 0);
    assert_eq!(r.reload(false, now + 50, &on), key::RELOAD);
    // A tactical reload waits for the last shot's clip to end.
    let tactical = |c: &CombatTuning| {
        let mut rng = Rng::new(5);
        let mut r = Reflex::armed(Arms::of_test_role("support"));
        r.moment.tick_ms = 50;
        let mut now = 1_000;
        while r.hands().held().rounds > 15 {
            assert!(r.trigger(true, true, now, c, 20.0, &mut rng));
            now += 50;
        }
        assert!(!r.trigger(false, true, now, c, 20.0, &mut rng));
        let in_clip = r.reload(false, now - 50, c);
        let after = r.reload(false, now + 200, c);
        (in_clip, after)
    };
    assert_eq!(tactical(&on), (0, key::RELOAD), "not inside the clip");
}

/// Walking into its weapon's band (the reflex's legs, a walk: an Uzi at
/// a rifle 46 m off), it still steps side to side (`strafe_walking`);
/// with that off, only standing. The stand (`stand_strafe`) is off: it takes the range walk's place while it fires.
#[test]
fn it_steps_side_to_side_while_it_walks_into_its_band() {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let walk = |aim: &AimTuning| {
        let me = body(0, 0, Vec3::new(24.0, 0.0, 30.0), 0.0);
        let enemy_at = Vec3::new(70.0, 0.0, 30.0);
        let view = view_of(vec![me.clone(), body(1, 1, enemy_at, 0.0)]);
        let weapons = [Some(WeaponKind::Smg), Some(WeaponKind::Rifle)];
        let sit = Situation {
            tactics: Some(&tactics),
            side: Some(0),
            weapon: Some(WeaponKind::Smg),
            weapons: &weapons,
            ..Situation::of(&view)
        };
        let mut memory = Memory::default();
        let mut reflex = Reflex::armed(Arms::of_test_role("flanker"));
        let mut rng = Rng::new(64);
        let mut out = Vec::new();
        for k in 0..120 {
            let now = 1_000 + k * 50;
            sense(&mut memory, &[percept(1, enemy_at, now, Source::Seen)], now);
            if k % 5 == 0 {
                reflex.think_with(&me, &sit, &memory, now, aim, 1.0, &mut rng);
            }
            out.push(reflex.tick(&me, &view, &memory, now, true, aim, 1.0, &mut rng));
        }
        out
    };
    let aim = AimTuning::default();
    let ticks = walk(&aim);
    let walking: Vec<&Override> = ticks
        .iter()
        .filter(|o| o.legs.is_some_and(|l| !l.run && l.why == LegsWhy::Range))
        .collect();
    assert!(walking.len() > 50, "{}", walking.len());
    let stepping = walking.iter().filter(|o| o.strafe != 0).count();
    assert!(stepping * 2 > walking.len(), "{stepping} of {}", walking.len());
}

#[test]
fn it_aims_down_the_sights_and_steps_side_to_side_at_a_seen_target() {
    let aim = AimTuning::default();
    let ticks = facing_fight("support", 20.0, &aim, 200);
    let fighting: Vec<&Override> = ticks
        .iter()
        .map(|(_, o)| o)
        .filter(|o| o.look_at.is_some())
        .collect();
    assert!(fighting.len() > 150);
    // From 10 m on, always down the sights.
    assert!(fighting.iter().all(|o| o.keys & key::AIM != 0));
    // Side to side: both ways, runs in the tuning's range, a still
    // moment now and then; never both keys.
    let c = &aim.combat;
    let left = spans(&ticks, |o| o.strafe == key::LEFT);
    let right = spans(&ticks, |o| o.strafe == key::RIGHT);
    assert!(left.len() >= 3 && right.len() >= 3, "{left:?} {right:?}");
    for (_, ms) in left
        .iter()
        .chain(&right)
        .filter(|(start, _)| *start > 1_200)
    {
        assert!(
            *ms >= c.strafe_run_ms.0 - 50 && *ms <= c.strafe_run_ms.1 + 50,
            "{left:?} {right:?}"
        );
    }
    let moving = fighting.iter().filter(|o| o.strafe != 0).count() as f32;
    let share = moving / fighting.len() as f32;
    // Top players: a side key on 78 % of their automatic fire.
    assert!((0.6..=0.95).contains(&share), "{share}");
    // Very near (3 m), where the hip cone keeps shots on target, ads_near_chance = 0 fires from the hip.
    let never = AimTuning {
        combat: CombatTuning {
            ads_near_chance: 0.0,
            ..CombatTuning::default()
        },
        ..AimTuning::default()
    };
    let near = facing_fight("support", 3.0, &never, 60);
    assert!(near.iter().all(|(_, o)| o.keys & key::AIM == 0));
    // A bolt action: no side step; crouched to fire when drawn.
    let crouching = AimTuning {
        combat: CombatTuning {
            sniper_crouch_chance: 1.0,
            ..CombatTuning::default()
        },
        ..AimTuning::default()
    };
    let sniper = facing_fight("camper", 40.0, &crouching, 100);
    assert!(sniper.iter().all(|(_, o)| o.strafe == 0));
    assert!(
        sniper
            .iter()
            .filter(|(_, o)| o.look_at.is_some())
            .all(|(_, o)| o.keys & (key::CROUCH | key::AIM) == key::CROUCH | key::AIM)
    );
}

#[test]
fn a_hit_turns_the_side_step_at_once() {
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let at = Vec3::new(0.0, 0.0, 20.0);
    let enemy = body(1, 1, at, 0.0);
    facing(&mut me, enemy.chest());
    let aim = AimTuning {
        combat: CombatTuning {
            strafe_run_ms: (5_000, 5_000),
            ..CombatTuning::default()
        },
        ..AimTuning::default()
    };
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(12);
    let mut steps = Vec::new();
    for k in 0..60u32 {
        let now = 1_000 + k * 50;
        if k == 40 {
            me.health = 0.7;
        }
        let view = view_of(vec![me.clone(), enemy.clone()]);
        sense(&mut memory, &[percept(1, at, now, Source::Seen)], now);
        if k % 5 == 0 {
            reflex.think_with(
                &me,
                &Situation::of(&view),
                &memory,
                now,
                &aim,
                1.0,
                &mut rng,
            );
        }
        steps.push(
            reflex
                .tick(&me, &view, &memory, now, true, &aim, 1.0, &mut rng)
                .strafe,
        );
    }
    // One long run until the hit, the other way after it.
    let before = steps[39];
    assert_ne!(before, 0);
    assert!(steps[20..40].iter().all(|&s| s == before));
    assert!(
        steps[40..].iter().all(|&s| s != before && s != 0),
        "{steps:?}"
    );
}

#[test]
fn a_wounded_enemy_is_preferred_among_the_seen() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let near = body(1, 1, Vec3::new(0.0, 0.0, 15.0), 0.0);
    let far = body(2, 1, Vec3::new(3.0, 0.0, 25.0), 0.0);
    let view = view_of(vec![me.clone(), near.clone(), far.clone()]);
    let aim = AimTuning::default();
    let mut team = TeamKnowledge::default();
    team.enemies.wounds.landed(2, 0, 0.9, 0, 1_000);
    let mut memory = Memory::default();
    let mut rng = Rng::new(5);
    for now in [1_000, 1_400] {
        let seen = [
            percept(1, near.feet, now, Source::Seen),
            percept(2, far.feet, now, Source::Seen),
        ];
        sense(&mut memory, &seen, now);
    }
    let mut reflex = Reflex::default();
    let sit = Situation { team: Some(&team), ..Situation::of(&view) };
    reflex.think_with(
        &me,
        &sit,
        &memory,
        1_400,
        &aim,
        0.5,
        &mut rng,
    );
    assert_eq!(reflex.target(), Some(2));
    // Without the team's wound record, the nearest.
    let mut reflex = Reflex::default();
    reflex.think(&me, &memory, 1_400, &aim, 0.5, &mut rng);
    assert_eq!(reflex.target(), Some(1));
}

/// When the spot key goes down, and at whom, of a man who has one enemy in sight, then another; `spots`: whether he presses it at all.
fn spots_of(spots: bool) -> (Vec<(u32, Option<Place>)>, u32) {
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let a = body(1, 1, Vec3::new(0.0, 0.0, 20.0), 0.0);
    let b = body(2, 1, Vec3::new(1.0, 0.0, 20.0), 0.0);
    facing(&mut me, a.chest());
    let mut view = view_of(vec![me.clone(), a.clone(), b.clone()]);
    let aim = AimTuning::default();
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(6);
    reflex.set_spotting(spots);
    let mut pressed = Vec::new();
    for k in 0..200u32 {
        let now = 1_000 + k * 50;
        // A at first; from 1.5 s only B is in sight (A gone behind
        // something), so B is a new enemy within A's cooldown; A back
        // at 6 s.
        let mut seen = Vec::new();
        if !(1_500..6_000).contains(&now) {
            seen.push(percept(1, a.feet, now, Source::Seen));
        }
        if now >= 1_500 {
            seen.push(percept(2, b.feet, now, Source::Seen));
        }
        sense(&mut memory, &seen, now);
        view.clock = now;
        if k % 5 == 0 {
            reflex.think_with(
                &me,
                &Situation::of(&view),
                &memory,
                now,
                &aim,
                0.5,
                &mut rng,
            );
        }
        let target = reflex.target();
        if let Some(t) = target {
            let chest = view.place(t).unwrap().chest();
            facing(&mut me, chest);
        }
        let o = reflex.tick(&me, &view, &memory, now, true, &aim, 0.5, &mut rng);
        if o.keys & key::SPOT != 0 {
            // The tick may take a target it noticed since the think.
            pressed.push((now, reflex.target().or(target)));
        }
    }
    (pressed, aim.combat.spot_cooldown_ms)
}

#[test]
fn spot_is_pressed_once_per_new_enemy_and_keeps_the_cooldown() {
    // A once, B once (after A's cooldown), A not again within
    // `spot_again_ms`.
    let (spots, cooldown) = spots_of(true);
    assert_eq!(spots.len(), 2, "{spots:?}");
    assert_eq!(spots[0].1, Some(1));
    assert_eq!(spots[1].1, Some(2));
    assert!(spots[1].0 >= spots[0].0 + cooldown);
    assert_eq!(spots_of(false).0, [], "a man who presses no spot key");
}

#[test]
fn a_reload_heard_in_a_duel_sends_the_legs_at_him() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let enemy_at = Vec3::new(0.0, 0.0, 15.0);
    let enemy = body(1, 1, enemy_at, 0.0);
    let mut view = view_of(vec![me.clone(), enemy]);
    let aim = AimTuning {
        combat: CombatTuning {
            punish_chance: 1.0,
            ..CombatTuning::default()
        },
        ..AimTuning::default()
    };
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(7);
    for now in [1_000, 1_300] {
        sense(&mut memory, &[percept(1, enemy_at, now, Source::Seen)], now);
        reflex.think_with(
            &me,
            &Situation::of(&view),
            &memory,
            now,
            &aim,
            0.5,
            &mut rng,
        );
    }
    assert_eq!(reflex.target(), Some(1));
    let o = reflex.tick(&me, &view, &memory, 1_350, true, &aim, 0.5, &mut rng);
    assert!(o.legs.is_none());
    // He reloads: within the window the legs go at him.
    view.sounds.push(Sound {
        from: 1,
        kind: SoundKind::Reload,
        at: enemy_at,
        time: 1_400,
        reach_m: None,
    });
    sense(
        &mut memory,
        &[percept(1, enemy_at, 1_500, Source::Seen)],
        1_500,
    );
    reflex.think_with(
        &me,
        &Situation::of(&view),
        &memory,
        1_500,
        &aim,
        0.5,
        &mut rng,
    );
    let o = reflex.tick(&me, &view, &memory, 1_550, true, &aim, 0.5, &mut rng);
    let legs = o.legs.expect("pushes");
    assert_eq!(legs.why, LegsWhy::Punish);
    assert!(legs.at.distance_xz(enemy_at) < 0.1);
    // Over after `punish_ms`, and the same sound is not weighed again.
    reflex.think_with(
        &me,
        &Situation::of(&view),
        &memory,
        1_700,
        &aim,
        0.5,
        &mut rng,
    );
    let o = reflex.tick(&me, &view, &memory, 3_100, true, &aim, 0.5, &mut rng);
    assert!(o.legs.is_none(), "{o:?}");
    // A reload out of the duel and out of hearing: nothing.
    let mut reflex = Reflex::default();
    let far = Vec3::new(0.0, 0.0, 40.0);
    let mut memory = Memory::default();
    sense(&mut memory, &[percept(1, far, 9_000, Source::Heard)], 9_000);
    view.sounds = vec![Sound {
        from: 1,
        kind: SoundKind::Reload,
        at: far,
        time: 9_000,
        reach_m: None,
    }].into();
    reflex.think_with(
        &me,
        &Situation::of(&view),
        &memory,
        9_100,
        &aim,
        0.5,
        &mut rng,
    );
    assert!(
        reflex
            .tick(&me, &view, &memory, 9_150, true, &aim, 0.5, &mut rng)
            .legs
            .is_none()
    );
}

#[test]
fn hit_in_a_duel_it_breaks_sight_waits_and_repeeks_from_another_angle() {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    // The field: a wall across x = 40 from z = 0 to 25. The enemy east
    // of it, the bot west, past the wall's end.
    let enemy_at = Vec3::new(55.0, 0.0, 30.0);
    let mut me = body(0, 0, Vec3::new(32.0, 0.0, 28.0), 0.0);
    let enemy = body(1, 1, enemy_at, 0.0);
    let view = view_of(vec![me.clone(), enemy]);
    let aim = AimTuning::default();
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(8);
    let sit = Situation {
        tactics: Some(&tactics),
        side: Some(0),
        ..Situation::of(&view)
    };
    for now in [1_000, 1_300] {
        sense(&mut memory, &[percept(1, enemy_at, now, Source::Seen)], now);
        reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
    }
    assert_eq!(reflex.target(), Some(1));
    // Hit.
    me.health = 0.7;
    sense(
        &mut memory,
        &[percept(1, enemy_at, 1_600, Source::Seen)],
        1_600,
    );
    reflex.think_with(&me, &sit, &memory, 1_600, &aim, 0.5, &mut rng);
    let o = reflex.tick(&me, &view, &memory, 1_650, true, &aim, 0.5, &mut rng);
    let legs = o.legs.expect("breaks sight");
    assert_eq!(legs.why, LegsWhy::BreakSight);
    let hide = legs.at;
    let eye = |p: Vec3| still_eye(p, false);
    assert!(!tactics.sees(eye(enemy_at), eye(hide)), "{hide:?}");
    let d = hide.distance_xz(Vec3::new(32.0, 0.0, 28.0));
    assert!((2.0..=10.0).contains(&d), "{d}");
    // There: it waits 1-2 s, then comes back at another angle.
    me.feet = hide;
    let mut now = 2_000;
    reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
    let o = reflex.tick(&me, &view, &memory, now, true, &aim, 0.5, &mut rng);
    assert_eq!(o.legs.map(|l| l.why), Some(LegsWhy::BreakSight), "waits");
    let mut peek = None;
    while now < 5_000 {
        now += 250;
        reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
        let o = reflex.tick(&me, &view, &memory, now, true, &aim, 0.5, &mut rng);
        if let Some(legs) = o.legs.filter(|l| l.why == LegsWhy::RePeek) {
            peek = Some((now, legs.at));
            break;
        }
    }
    let (when, at) = peek.expect("re-peeks");
    assert!((3_000..=4_250).contains(&when), "{when}");
    assert!(another_angle(
        enemy_at,
        Vec3::new(32.0, 0.0, 28.0),
        at,
        &aim.combat
    ));
    assert!(tactics.sees(
        at + Vec3::new(0.0, 0.95, 0.0),
        enemy_at + Vec3::new(0.0, 1.0, 0.0)
    ));
}

#[test]
fn a_grenade_goes_only_at_a_sensed_place_and_two_a_life() {
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let camper_at = Vec3::new(0.0, 0.0, 18.0);
    let mut camper = body(1, 1, camper_at, 0.0);
    camper.keys = key::CROUCH | key::AIM;
    // Another enemy holding an angle the bot never sensed.
    let mut unseen = body(2, 1, Vec3::new(-12.0, 0.0, 12.0), 0.0);
    unseen.keys = key::CROUCH | key::AIM;
    let view = view_of(vec![me.clone(), camper, unseen]);
    let aim = AimTuning {
        combat: CombatTuning {
            grenade_chance: 1.0,
            grenade_roll_ms: 500,
            grenade_hold: even_hold(),
            ..CombatTuning::default()
        },
        ..AimTuning::default()
    };
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(10);
    // Seen holding an angle, then gone from sight (no target).
    for now in [1_000, 1_300] {
        sense(
            &mut memory,
            &[percept(1, camper_at, now, Source::Seen)],
            now,
        );
        reflex.think_with(
            &me,
            &Situation::of(&view),
            &memory,
            now,
            &aim,
            0.5,
            &mut rng,
        );
    }
    let mut held_ticks = 0;
    let mut throws = Vec::new();
    let mut now = 1_800;
    while now < 12_000 {
        sense(&mut memory, &[], now);
        if now % 250 == 0 {
            reflex.think_with(
                &me,
                &Situation::of(&view),
                &memory,
                now,
                &aim,
                0.5,
                &mut rng,
            );
        }
        let before = reflex.grenades_thrown();
        let o = reflex.tick(&me, &view, &memory, now, true, &aim, 0.5, &mut rng);
        if let Some(look) = o
            .look_at
            .filter(|_| o.keys & key::GRENADE != 0 || o.error != (0.0, 0.0))
        {
            // Only ever at the place it saw him.
            assert!(look.distance_xz(camper_at) < 0.5, "{look:?}");
            assert!(!o.fire);
            facing(&mut me, look);
        }
        if o.keys & key::GRENADE != 0 {
            held_ticks += 1;
        }
        if reflex.grenades_thrown() > before {
            throws.push(now);
        }
        now += 50;
    }
    // Two throws (the kit's two), each with the key held 0.5-0.8 s.
    assert_eq!(throws.len(), 2, "{throws:?}");
    assert!((20..=34).contains(&held_ticks), "{held_ticks}");
    // A new life: two again.
    me.spawned = 50_000;
    reflex.think_with(
        &me,
        &Situation::of(&view),
        &memory,
        now,
        &aim,
        0.5,
        &mut rng,
    );
    assert_eq!(reflex.grenades_thrown(), 0);
}

/// The kit's frags now known to the reflex (`set_frags_left`), and the rolls it refused for them.
fn kit_run(combat: CombatTuning, frags: Option<u16>) -> (Vec<u32>, GrenadeStats, u32) {
    kit_run_heard(combat, frags, None)
}

/// [`kit_run`] with the camper heard 2 m off his place every 250 ms from `heard_after` (an enemy sensed by the first
/// grenade's place once it is let go).
fn kit_run_heard(combat: CombatTuning, frags: Option<u16>, heard_after: Option<u32>) -> (Vec<u32>, GrenadeStats, u32) {
    let camper_at = Vec3::new(0.0, 0.0, 18.0);
    let mut camper = body(1, 1, camper_at, 0.0);
    camper.keys = key::CROUCH | key::AIM;
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone(), camper]);
    let aim = AimTuning {
        combat,
        ..AimTuning::default()
    };
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    reflex.set_frags_left(frags);
    let mut rng = Rng::new(10);
    for now in [1_000, 1_300] {
        sense(&mut memory, &[percept(1, camper_at, now, Source::Seen)], now);
        reflex.think_with(&me, &Situation::of(&view), &memory, now, &aim, 0.5, &mut rng);
    }
    let mut throws = Vec::new();
    let mut now = 1_800;
    while now < 12_000 {
        let heard = if now % 250 == 0 && heard_after.is_some_and(|t| now >= t) {
            vec![percept(1, camper_at + Vec3::new(2.0, 0.0, 0.0), now, Source::Heard)]
        } else {
            Vec::new()
        };
        sense(&mut memory, &heard, now);
        if now % 250 == 0 {
            reflex.think_with(&me, &Situation::of(&view), &memory, now, &aim, 0.5, &mut rng);
        }
        let before = reflex.grenades_thrown();
        let o = reflex.tick(&me, &view, &memory, now, true, &aim, 0.5, &mut rng);
        if let Some(look) = o
            .look_at
            .filter(|_| o.keys & key::GRENADE != 0 || o.error != (0.0, 0.0))
        {
            facing(&mut me, look);
        }
        if reflex.grenades_thrown() > before {
            throws.push(now);
        }
        now += 50;
    }
    (throws, reflex.grenade_stats(), reflex.refused_no_frag())
}

/// Catch the Artifact: a man every map shows staying is a place the roll weighs as a camp, with the same range and the same throw as
/// one the senses know; one the senses have camping too is one place, the map's. No stay, no place.
#[test]
fn a_man_every_map_shows_staying_is_thrown_at_as_a_camper() {
    use super::super::view::{ArtefactOnMap, LoneShown, Standing, TakeRule};
    const HE: Place = 1;
    let [me, he] = [(0, Vec3::ZERO), (HE, Vec3::new(0.0, 0.0, 18.0))].map(|(place, feet)| PlaceView { side: Side::Lone(place), ..body(place, 0, feet, 0.0) });
    let standing = |artefact| Standing::Lone(LoneShown::catch_for_test(artefact, &[]));
    // The rolls, the camps they weighed, and where it throws, if it does: the map has shown him for `held_s` at `there`, and with
    // `heard` its own ears have him camping 3 m beside.
    let rolls = |there: Vec3, held_s: u32, heard: bool| {
        let he = PlaceView { feet: there, ..he.clone() };
        let view = MatchView { standing: standing(Some(ArtefactOnMap::Carried { by: HE })), ..MatchView::for_test(0, vec![me.clone(), he]) };
        let mut team = TeamKnowledge::default();
        let lies = Some(ArtefactOnMap::Lying { at: there, until: 60_000, take: TakeRule::for_test() });
        for s in 0..=held_s {
            team.mark(me.side, lies, &view, 40_000 - (held_s - s) * 1_000);
        }
        let combat = CombatTuning { grenade_chance: 1.0, grenade_track_chance: 0.0, grenade_roll_ms: 500, ..CombatTuning::default() };
        let aim = AimTuning { combat, ..AimTuning::default() };
        let (mut memory, mut reflex, mut rng) = (Memory::default(), Reflex::default(), Rng::new(10));
        let sit = Situation { team: Some(&team), ..Situation::of(&view) };
        for now in (30_000..=40_000).step_by(250) {
            let sound = percept(HE, there + Vec3::new(3.0, 0.0, 0.0), now, Source::Heard);
            sense(&mut memory, if heard { std::slice::from_ref(&sound) } else { &[] }, now);
            if now >= 39_000 {
                reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
            } else {
                reflex.watch_enemies(&view, &memory, now, &aim.combat);
            }
        }
        let stats = reflex.grenade_stats();
        (stats.rolls, stats.places[PlaceSource::Camp.index()], reflex.grenades.throw.map(|throw| throw.at))
    };
    let there = Vec3::new(0.0, 0.0, 18.0);
    assert_eq!(rolls(there, 9, false), (0, 0, None), "he has not stayed yet");
    assert_eq!(rolls(there, 12, false), (1, 1, Some(there)));
    assert_eq!(rolls(there, 12, true), (1, 1, Some(there)), "one man, one place");
    assert_eq!(rolls(there, 9, true), (1, 1, Some(there + Vec3::new(3.0, 0.0, 0.0))), "the senses' camp alone");
    assert_eq!(rolls(Vec3::new(0.0, 0.0, 40.0), 12, false), (0, 0, None), "out of the roll's range");
}

/// He is heard at one place for ten seconds. A throw that is ordered there (a mission's thrower) spares him as one of its own does.
#[test]
fn no_grenade_goes_where_a_man_is_whom_it_is_not_to_wake() {
    let there = Vec3::new(0.0, 0.0, 18.0);
    let throws_at = |unaware: Vec<Place>, ordered: bool| {
        let (me, he) = (body(0, 0, Vec3::ZERO, 0.0), body(1, 1, there, 0.0));
        let view = MatchView::for_test(0, vec![me.clone(), he]);
        let combat = CombatTuning { grenade_chance: 1.0, grenade_track_chance: 0.0, grenade_roll_ms: 500, ..CombatTuning::default() };
        let aim = AimTuning { combat, ..AimTuning::default() };
        let (mut memory, mut reflex, mut rng) = (Memory::default(), Reflex::default(), Rng::new(10));
        reflex.leaves_alone(unaware);
        if ordered {
            reflex.throw_first_at(there, 45_000);
        }
        for now in (30_000..=40_000).step_by(250) {
            sense(&mut memory, &[percept(1, there, now, Source::Heard)], now);
            if now >= 39_000 {
                reflex.think_with(&me, &Situation::of(&view), &memory, now, &aim, 0.5, &mut rng);
            } else {
                reflex.watch_enemies(&view, &memory, now, &aim.combat);
            }
        }
        reflex.grenades.throw.map(|throw| throw.at)
    };
    for ordered in [false, true] {
        assert_eq!(throws_at(vec![], ordered), Some(there), "ordered: {ordered}");
        assert_eq!(throws_at(vec![1], ordered), None, "ordered: {ordered}");
    }
}

/// A bot whose kit holds no frag (a trap role's) rolls no grenade, and counts the roll it refused;
/// a kit not read (none) and a kit with a frag throw as before.
#[test]
fn a_roll_is_refused_when_the_kit_holds_no_frag_and_only_with_the_cap_on() {
    let combat = CombatTuning {
        grenade_chance: 1.0,
        grenade_roll_ms: 60_000,
        ..CombatTuning::default()
    };
    let (throws, _, refused) = kit_run(combat.clone(), Some(0));
    assert_eq!((throws.len(), refused), (0, 1), "no frag: no throw, one refused roll");
    let (throws, _, refused) = kit_run(combat.clone(), None);
    assert_eq!((throws.len(), refused), (1, 0), "a kit not read goes by `grenades`");
    let (throws, _, refused) = kit_run(combat, Some(2));
    assert_eq!((throws.len(), refused), (1, 0), "a kit with frags throws");
}

/// [close] The close counts are summed over lives and read as a change since the last reading.
#[test]
fn the_close_counts_are_added_and_read_as_a_change() {
    let one = GrenadeStats {
        close: [1, 2, 3, 4, 5, 6, 7],
        ..GrenadeStats::default()
    };
    let mut sum = GrenadeStats::default();
    sum.add(&one);
    sum.add(&one);
    assert_eq!(sum.close, [2, 4, 6, 8, 10, 12, 14]);
    assert_eq!(sum.since(Some(&one)).0.close, [1, 2, 3, 4, 5, 6, 7]);
}

/// Match 0x60aeff4f: 2 of the 5 team kills were the bots' own
/// grenades. A teammate who walks at the place once the key is down
/// (clear of it at the decision) has the key let go and the throw given
/// up; with the re-check off the grenade goes. A throw let go sends the
/// legs in only once it has gone off (the RGD-5's `ttl_ms`).
#[test]
fn a_grenade_is_not_thrown_where_a_thing_of_ones_side_stands() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let place = Vec3::new(0.0, 0.0, 18.0);
    let c = CombatTuning::default();
    let floor = arc::Floor { y: 0.0 };
    let weigh = |of: u8| {
        let relay = SparedThing { of: Side::of_byte(of), foot: place, radius_m: 0.4, height_m: 1.15 };
        let view = MatchView { spared_things: vec![relay], ..view_of(vec![me.clone()]) };
        let from = ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c: &c, hold_ms: HOLD_MS, ground: &floor, grenade: *arc::Grenade::bots() };
        weigh_throw(&from, place, true)
    };
    assert_eq!(weigh(0), Err(Refuse::Thing));
    assert_eq!(weigh(1), Ok(()));
}

#[test]
fn a_grenade_goes_at_the_thing_that_he_is_to_destroy() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let mark = Mark { foot: Vec3::new(0.0, 0.0, 18.0), middle: Vec3::new(0.0, 0.4, 18.0) };
    let aim = AimTuning { combat: CombatTuning { grenade_roll_ms: 500, ..CombatTuning::default() }, ..AimTuning::default() };
    let view = view_of(vec![me.clone()]);
    let mut reflex = Reflex::default();
    reflex.set_mark(Some(mark));
    reflex.think_with(&me, &Situation::of(&view), &Memory::default(), 1_000, &aim, 0.5, &mut Rng::new(10));
    assert_eq!(reflex.grenades.throw.map(|throw| throw.at), Some(mark.foot));
}

#[test]
fn a_grenade_is_held_back_from_a_teammate_walking_into_its_blast() {
    let camper_at = Vec3::new(0.0, 0.0, 18.0);
    let mut camper = body(1, 1, camper_at, 0.0);
    camper.keys = key::CROUCH | key::AIM;
    let fuse = grenade_fuse_ms().expect("the RGD-5's config");
    assert_eq!(fuse, 4_000);
    // (walks in) -> (throws, held back, the legs' push from, the first press, the grenade counts)
    let run = |walks_in: bool| {
        let mut me = body(0, 0, Vec3::ZERO, 0.0);
        let aim = AimTuning {
            combat: CombatTuning {
                grenade_chance: 1.0,
                grenade_roll_ms: 500,
                ..CombatTuning::default()
            },
            ..AimTuning::default()
        };
        // A teammate standing 11 m from the place, beside it.
        let still = body(3, 0, Vec3::new(11.0, 0.0, 18.0), 0.0);
        // ... then 9 m off, walking at it at 3 m/s.
        let mut walking = body(3, 0, Vec3::new(9.0, 0.0, 18.0), 0.0);
        walking.velocity = [-3.0, 0.0];
        let mut memory = Memory::default();
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(10);
        let mut mate = still.clone();
        let view = |me: &PlaceView, mate: &PlaceView| {
            view_of(vec![me.clone(), camper.clone(), mate.clone()])
        };
        for now in [1_000, 1_300] {
            sense(
                &mut memory,
                &[percept(1, camper_at, now, Source::Seen)],
                now,
            );
            reflex.think_with(
                &me,
                &Situation::of(&view(&me, &mate)),
                &memory,
                now,
                &aim,
                0.5,
                &mut rng,
            );
        }
        let (mut throws, mut held_back, mut pushed) = (Vec::new(), 0, None);
        let mut first_press = None;
        let mut now = 1_800;
        while now < 14_000 {
            sense(&mut memory, &[], now);
            let view = view(&me, &mate);
            if now % 250 == 0 {
                reflex.think_with(&me, &Situation::of(&view), &memory, now, &aim, 0.5, &mut rng);
            }
            let before = reflex.grenades_thrown();
            let o = reflex.tick(&me, &view, &memory, now, true, &aim, 0.5, &mut rng);
            if let Some(look) = o.look_at.filter(|_| o.keys & key::GRENADE != 0) {
                facing(&mut me, look);
                first_press.get_or_insert(now);
                if walks_in {
                    mate = walking.clone();
                }
            } else if let Some(look) = o.look_at.filter(|_| o.error != (0.0, 0.0)) {
                facing(&mut me, look);
            }
            if reflex.grenades_thrown() > before {
                throws.push(now);
            }
            if pushed.is_none()
                && o.legs.is_some_and(|l| l.why == LegsWhy::AfterGrenade)
            {
                pushed = Some(now);
            }
            held_back += reflex
                .take_throw_notes()
                .iter()
                .filter(|n| n.starts_with("holds a grenade back") && n.contains(": teammate 3"))
                .count();
            now += 50;
        }
        (throws, held_back, pushed, first_press, reflex.grenade_stats())
    };
    // [A260] Committed: the key went down, so the throw goes; the view is turned away from the teammate instead.
    let (throws, held_back, .., stats) = run(true);
    assert!(!throws.is_empty(), "{throws:?}");
    assert_eq!(held_back, 0);
    assert!(stats.committed[0] >= 1, "{:?}", stats.committed);
    assert!(stats.committed[3] >= 1, "an arc away from the place: {:?}", stats.committed);
    assert_eq!(stats.committed[0] + stats.committed[1], stats.committed[2..].iter().sum::<u32>());
    // Nobody near: thrown, and in only after the blast (the second
    // throw's push replaces the first's: the bounds are the first
    // press's).
    let (throws, held_back, pushed, press, stats) = run(false);
    assert_eq!(stats.committed, [0; 5], "nothing refused");
    assert_eq!((throws.len(), held_back), (2, 0), "{throws:?}");
    let pushed = pushed.expect("the legs go in after the throw");
    let press = press.expect("the key goes down");
    assert!(throws[0] > press);
    assert!(pushed >= press + fuse, "{pushed} after a press at {press}");
}

/// What the roll, the weighing and the throw counted ([`GrenadeStats`]):
/// a camper 20 m ahead on level ground is a held place at every roll, the
/// chance is 1, so every roll weighs it and it passes; each throw is
/// counted as the life's 1st, 2nd.
#[test]
fn the_grenade_counts_follow_the_roll_the_weighing_and_the_throw() {
    let run = throw_run(20.0, &[], CombatTuning::default(), None, 12_000);
    let s = run.stats;
    assert!(s.thinks > 0 && s.rolls > 0, "{s:?}");
    assert_eq!(s.chance_no, 0);
    assert_eq!(s.places, [s.rolls, 0, 0, 0, 0], "one held place a roll, no camp, no track");
    assert_eq!(s.weighed, [s.rolls, 0, 0, 0, 0]);
    let refused: u32 = s.refused[0].iter().sum();
    assert_eq!(s.passed[0][0] + refused, s.weighed[0], "{s:?}");
    assert_eq!(s.nth.iter().sum::<u32>() as usize, run.thrown.len(), "{s:?}");
    assert_eq!(s.nth[0], 1, "{s:?}");
    assert!(run.thrown_ago.is_some_and(|ago| ago < 12_000));
}

/// [G2] A wall 8 m ahead and 3.5 m high: the flat arc to a place 21 m
/// ahead (18 degrees, under the wall's top there) meets it inside the thrower's
/// blast; with the search a lob over it is found, another pitch at the
/// same yaw (21-25 degrees: a lob over cover is a 20 m throw, the pitch
/// is clamped at 57 degrees); one trace is not enough to find it.
#[test]
fn the_search_finds_a_lob_over_a_wall_the_flat_arc_meets() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone()]);
    let wall = |from: Vec3, dir: Vec3, max_t: f32| {
        if dir.z > 0.0 && from.z < 8.0 {
            let t = (8.0 - from.z) / dir.z;
            if t <= max_t && (from.x + dir.x * t).abs() < 8.0 && from.y + dir.y * t < 3.5 {
                return Some(arc::Hit {
                    t,
                    normal: Vec3::new(0.0, 0.0, -1.0),
                });
            }
        }
        arc::Ground::cast(&arc::Floor { y: 0.0 }, from, dir, max_t)
    };
    let place = Vec3::new(0.0, 0.0, 21.0);
    let on = combat_off();
    let Ok(ArcPick::Pitch { pitch }) = weigh_place(&ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c: &on, hold_ms: HOLD_MS, ground: &wall, grenade: *arc::Grenade::bots() }, place)
    else {
        panic!("a lob over the wall is found");
    };
    assert!((19.0..32.0).contains(&pitch.to_degrees()), "{}", pitch.to_degrees());
    let capped = CombatTuning {
        grenade_search_traces: 1,
        ..on
    };
    assert_eq!(
        weigh_place(&ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c: &capped, hold_ms: HOLD_MS, ground: &wall, grenade: *arc::Grenade::bots() }, place),
        Err(Refuse::Thrower)
    );
}

/// [G2] A wall across the yaw of the place but not beside it: another
/// yaw is found; a teammate in the way is no case for the search.
#[test]
fn the_search_turns_the_yaw_when_the_pitch_will_not_do() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone()]);
    // A wall 6 m ahead, 20 m high, between x = -1 and 1; the place is 20 m out.
    let wall = |from: Vec3, dir: Vec3, max_t: f32| {
        if dir.z > 0.0 && from.z < 6.0 {
            let t = (6.0 - from.z) / dir.z;
            if t <= max_t && (from.x + dir.x * t).abs() < 1.0 && from.y + dir.y * t < 20.0 {
                return Some(arc::Hit {
                    t,
                    normal: Vec3::new(0.0, 0.0, -1.0),
                });
            }
        }
        arc::Ground::cast(&arc::Floor { y: 0.0 }, from, dir, max_t)
    };
    let place = Vec3::new(1.0, 0.0, 20.0);
    let on = CombatTuning {
        grenade_search_off_m: 8.0,
        ..combat_off()
    };
    let Ok(pick @ ArcPick::Yawed { dyaw, .. }) =
        weigh_place(&ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c: &on, hold_ms: HOLD_MS, ground: &wall, grenade: *arc::Grenade::bots() }, place)
    else {
        panic!("another yaw is found");
    };
    assert_ne!(dyaw, 0.0);
    assert_eq!(pick.kind(), 2);
}

/// [G1] An enemy seen a moment ago and gone, holding no angle and no
/// camp, is a place (counted as a lost place): thrown at.
#[test]
fn a_target_just_lost_is_a_place_with_grenade_tracks() {
    let at = Vec3::new(0.0, 0.0, 20.0);
    let on = CombatTuning {
        grenade_track_chance: 1.0,
        ..combat_off()
    };
    let run = throw_run_keyed(&[at], &[], on, None, 6_000, None, 0);
    assert!(!run.thrown.is_empty(), "{:?}", run.stats);
    assert_eq!(run.stats.places[0] + run.stats.places[1], 0, "{:?}", run.stats);
    assert!(run.stats.places[2] > 0, "{:?}", run.stats);
}

/// [G1] A teammate's claim within `grenade_claim_m` of the place drops it
/// from the roll (counted); the bot's own claim does not; a decision
/// leaves a claim for the team.
#[test]
fn a_teammates_claim_drops_the_place_and_a_decision_makes_one() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let mut camper = body(1, 1, Vec3::new(0.0, 0.0, 20.0), 0.0);
    camper.keys = key::CROUCH | key::AIM;
    let view = view_of(vec![me.clone(), camper.clone()]);
    let aim = AimTuning {
        combat: CombatTuning {
            grenade_chance: 1.0,
            grenade_roll_ms: 500,
            ..CombatTuning::default()
        },
        ..AimTuning::default()
    };
    let run = |team: &TeamKnowledge| {
        let mut memory = Memory::default();
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(10);
        let sit = Situation {
            team: Some(team),
            ..Situation::of(&view)
        };
        for now in [1_000, 1_300] {
            sense(&mut memory, &[percept(1, camper.feet, now, Source::Seen)], now);
            reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
        }
        for now in [1_800, 2_300, 2_800] {
            sense(&mut memory, &[], now);
            reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
        }
        (reflex.grenade_stats(), reflex.take_throw_claim())
    };
    let mut team = TeamKnowledge::default();
    let (stats, claim) = run(&team);
    assert!(claim.is_some(), "{stats:?}");
    assert_eq!(stats.claimed, 0);
    team.claim_throw(7, Vec3::new(2.0, 0.0, 22.0), 1_500);
    let (stats, claim) = run(&team);
    assert_eq!(claim, None, "{stats:?}");
    assert!(stats.claimed > 0, "{stats:?}");
    let mut own = TeamKnowledge::default();
    own.claim_throw(0, Vec3::new(2.0, 0.0, 22.0), 1_500);
    assert!(run(&own).1.is_some(), "his own volley is not held against him");
}

/// [A170] A grenade at a held threat spot: a bot with a frag outside the shooter's lanes, within `grenade_m` of the spot,
/// whose shooter the team sensed on it in the last 5 s (`SENSED_MS`), and no teammate's claim on the place.
#[test]
fn a_held_spot_whose_shooter_was_sensed_lately_is_thrown_at_from_outside_its_lanes() {
    use super::super::threat::{HeldLine, Picture};
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone()]);
    let spot = Vec3::new(0.0, 0.0, 22.0);
    let aim = |at_held: f32| AimTuning {
        combat: CombatTuning {
            grenade_track_chance: 0.0,
            grenade_chance: 0.0,
            grenade_roll_ms: 500,
            grenade_at_held: at_held,
            ..CombatTuning::default()
        },
        ..AimTuning::default()
    };
    // His victims are down the +x side: the thrower at the origin, 22 m before him, is off his lanes.
    let victims = [Vec3::new(40.0, 0.0, 22.0)];
    let team_with = |seen: Option<u32>, victims: &[Vec3]| {
        let mut team = TeamKnowledge::default();
        team.orders.threat = Arc::new(Picture {
            held: vec![HeldLine::for_test(3, 9, spot, victims, seen)],
            jobs: Vec::new(),
            sniper_regions: Vec::new(),
            snipers: Vec::new(),
            concede: Default::default(),
        });
        team
    };
    let run = |team: &TeamKnowledge, aim: &AimTuning, times: &[u32]| {
        let mut memory = Memory::default();
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(10);
        let sit = Situation {
            team: Some(team),
            ..Situation::of(&view)
        };
        for &now in times {
            sense(&mut memory, &[], now);
            reflex.think_with(&me, &sit, &memory, now, aim, 0.5, &mut rng);
        }
        (reflex.grenade_stats(), reflex.take_throw_claim())
    };
    let times = [1_800, 2_300, 2_800];
    // Sensed 1.5 s ago: thrown at, from the held spot's source.
    let (stats, claim) = run(&team_with(Some(1_500), &victims), &aim(1.0), &times);
    assert!(claim.is_some() && stats.places[PlaceSource::Spot.index()] > 0, "{stats:?}");
    // The funnel counts the furthest a spot got in each think that reached the roll: all the way and a frag (the kit's
    // `frags_left` is unknown: a frag), then the roll's lockout stops the others.
    assert!(stats.held_funnel.iter().all(|&n| n == 1), "{stats:?}");
    assert!(stats.held_busy[3] > 0 || stats.held_busy[0] > 0, "{stats:?}");
    // Zero chance: no throw at all (the chance for the other sources is 0).
    let (stats, claim) = run(&team_with(Some(1_500), &victims), &aim(0.0), &times);
    assert!(claim.is_none(), "{stats:?}");
    // Sensed within 10 s (e.g. 6.5 s ago): still thrown at.
    let mid = [8_000, 8_500, 9_000];
    let (stats, claim) = run(&team_with(Some(1_500), &victims), &aim(1.0), &mid);
    assert!(claim.is_some() && stats.places[PlaceSource::Spot.index()] > 0, "{stats:?}");
    // Sensed more than 10 s ago, or never since his death: not thrown at.
    let late = [12_000, 12_500, 13_000];
    let (stats, claim) = run(&team_with(Some(1_500), &victims), &aim(1.0), &late);
    assert!(claim.is_none() && stats.places == [0; GRENADE_SOURCES], "{stats:?}");
    assert_eq!(stats.held_funnel, [3, 0, 0, 0, 0, 0, 0], "{stats:?}");
    let (stats, _) = run(&team_with(None, &victims), &aim(1.0), &times);
    assert_eq!(stats.places, [0; GRENADE_SOURCES], "{stats:?}");
    // The thrower in one of his lanes: not thrown from there.
    let (stats, claim) = run(&team_with(Some(1_500), &[Vec3::ZERO]), &aim(1.0), &times);
    assert!(claim.is_none() && stats.places == [0; GRENADE_SOURCES], "{stats:?}");
    assert_eq!(stats.held_funnel, [3, 3, 3, 0, 0, 0, 0], "{stats:?}");
    // A teammate's claim on the place within a few seconds: left to him.
    let mut claimed = team_with(Some(1_500), &victims);
    claimed.claim_throw(7, spot, 1_500);
    let (stats, claim) = run(&claimed, &aim(1.0), &times);
    assert!(claim.is_none() && stats.claimed > 0, "{stats:?}");
    assert_eq!(stats.held_funnel[4..], [3, 0, 0], "{stats:?}");
}

/// A held spot upgrades a nearby Lost/Heard track entry within `camp_m` to `PlaceSource::Spot`
/// instead of being shadowed by the lower-chance track entry.
#[test]
fn held_spot_upgrades_nearby_lost_track_to_spot_frag() {
    use super::super::threat::{HeldLine, Picture};
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone()]);
    let spot = Vec3::new(0.0, 0.0, 22.0);
    let near_track = Vec3::new(1.5, 0.0, 22.0);
    let victims = [Vec3::new(40.0, 0.0, 22.0)];
    let mut team = TeamKnowledge::default();
    team.orders.threat = Arc::new(Picture {
        held: vec![HeldLine::for_test(3, 9, spot, &victims, Some(3_000))],
        jobs: Vec::new(),
        sniper_regions: Vec::new(),
        snipers: Vec::new(),
        concede: Default::default(),
    });
    let aim = AimTuning {
        combat: CombatTuning {
            grenade_track_chance: 0.0,
            grenade_chance: 0.0,
            grenade_roll_ms: 500,
            grenade_at_held: 1.0,
            ..CombatTuning::default()
        },
        ..AimTuning::default()
    };
    let mut memory = Memory::default();
    // Enemy 9 was seen at `near_track` (1.5 m from `spot`) at t=1_000, then lost (now=3_500,
    // age=2_500 ms >= grenade_track_gap_ms). Without the upgrade, this Lost track shadows the
    // held spot and drops frag chance to `grenade_track_chance` (0.0).
    memory.update(
        &[Percept {
            who: 9,
            at: near_track,
            error_m: 0.0,
            time: 1_000,
            source: Source::Seen,
            busy: false,
        }],
        1_000,
        |_| 200,
        3_000,
        20_000,
    );
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(10);
    let sit = Situation {
        team: Some(&team),
        ..Situation::of(&view)
    };
    reflex.think_with(&me, &sit, &memory, 3_500, &aim, 0.5, &mut rng);
    let stats = reflex.grenade_stats();
    assert!(
        stats.places[PlaceSource::Spot.index()] > 0 && stats.places[PlaceSource::Lost.index()] == 0,
        "nearby Lost track should be upgraded to Spot: {stats:?}"
    );
    assert!(
        reflex.take_throw_claim().is_some(),
        "upgraded Spot should throw with grenade_at_held=1.0 even when grenade_track_chance=0.0"
    );
}

/// [A170] A held spot is a place out to the frag's real reach (about 30 m from the eye over level ground) with
/// `grenade_held_reach`, 27 m without; beyond the reach, none.
#[test]
fn a_held_spot_is_a_place_out_to_the_frags_real_reach() {
    use super::super::threat::{HeldLine, Picture};
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone()]);
    let reach = planned_thrower(&me, HOLD_MS)
        .max_range(arc::Grenade::bots(), 0.0)
        .expect("a throw reaches the ground");
    assert!(reach > 29.0 && reach < 32.0, "{reach}");
    let places = |distance: f32| {
        let spot = Vec3::new(0.0, 0.0, distance);
        let mut team = TeamKnowledge::default();
        team.orders.threat = Arc::new(Picture {
            held: vec![HeldLine::for_test(3, 9, spot, &[Vec3::new(40.0, 0.0, distance)], Some(1_500))],
            jobs: Vec::new(),
            sniper_regions: Vec::new(),
            snipers: Vec::new(),
            concede: Default::default(),
        });
        let aim = AimTuning {
            combat: CombatTuning {
                grenade_track_chance: 0.0,
                grenade_chance: 0.0,
                ..CombatTuning::default()
            },
            ..AimTuning::default()
        };
        let mut memory = Memory::default();
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(10);
        let sit = Situation {
            team: Some(&team),
            ..Situation::of(&view)
        };
        for now in [1_800, 2_300, 2_800] {
            sense(&mut memory, &[], now);
            reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
        }
        reflex.grenade_stats().places[PlaceSource::Spot.index()]
    };
    assert!(places(25.0) > 0);
    assert!(places(29.0) > 0, "inside the reach");
    assert_eq!(places(reach + 2.0), 0, "beyond the reach");
}

/// [A170] A throw at a held spot the team's picture drops before the key is let go is given up, the frag kept and counted.
#[test]
fn a_throw_at_a_held_spot_the_team_dropped_is_given_up() {
    use super::super::threat::{HeldLine, Picture};
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone()]);
    let spot = Vec3::new(0.0, 0.0, 22.0);
    let team_with = |held: bool| {
        let mut team = TeamKnowledge::default();
        team.orders.threat = Arc::new(Picture {
            held: if held { vec![HeldLine::for_test(3, 9, spot, &[Vec3::new(40.0, 0.0, 22.0)], Some(1_500))] } else { Vec::new() },
            jobs: Vec::new(),
            sniper_regions: Vec::new(),
            snipers: Vec::new(),
            concede: Default::default(),
        });
        team
    };
    let aim = AimTuning {
        combat: CombatTuning {
            grenade_track_chance: 0.0,
            grenade_chance: 0.0,
            ..CombatTuning::default()
        },
        ..AimTuning::default()
    };
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(10);
    let (with, without) = (team_with(true), team_with(false));
    sense(&mut memory, &[], 1_800);
    let sit = Situation {
        team: Some(&with),
        ..Situation::of(&view)
    };
    reflex.think_with(&me, &sit, &memory, 1_800, &aim, 0.5, &mut rng);
    assert_eq!(reflex.grenades.throw.map(|throw| (throw.source, throw.spot)), Some((PlaceSource::Spot, Some(3))));
    let sit = Situation {
        team: Some(&without),
        ..Situation::of(&view)
    };
    sense(&mut memory, &[], 1_850);
    reflex.think_with(&me, &sit, &memory, 1_850, &aim, 0.5, &mut rng);
    assert_eq!((reflex.grenades.throw.is_some(), reflex.grenade_stats().held_dropped, reflex.grenades.thrown), (false, [1, 0], 0));
}

/// The arc searched again at the press: only for what is in the way, counted; the flat arc if it
/// passes from where the thrower stands now.
#[test]
fn a_failed_recheck_is_searched_again_only_when_asked_and_for_what_is_in_the_way() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone()]);
    let throw = Throw {
        at: Vec3::new(0.0, 0.0, 20.0),
        started: 0,
        hold_ms: 500,
        pressed: None,
        error: (0.0, 0.0),
        released: false,
        pitch: None,
        pick: ArcPick::Pitch { pitch: 0.5 },
        source: PlaceSource::Heard,
        spot: None,
        push_safe: true,
        stand: false,
        step: None,
    };
    let on = combat_off();
    let mut reflex = Reflex::default();
    assert_eq!(
        reflex.repick(None, &throw, &me, &view, &on, Refuse::Thrower),
        Some(ArcPick::Flat)
    );
    assert_eq!(reflex.grenade_stats().rechecks, [1, 0]);
    assert_eq!(reflex.repick(None, &throw, &me, &view, &on, Refuse::Mate(3, None)), None);
}

#[test]
fn the_grenade_counts_since_a_reading_and_a_new_life() {
    let mut a = GrenadeStats {
        thinks: 10,
        rolls: 2,
        ..GrenadeStats::default()
    };
    a.places[1] = 3;
    a.nth[0] = 1;
    let mut b = a;
    b.thinks = 14;
    b.rolls = 3;
    b.places[1] = 5;
    b.refused[1][0] = 1;
    b.volley[1] = 2;
    b.near[0] = 1;
    let (change, fresh) = b.since(Some(&a));
    assert!(!fresh);
    assert_eq!((change.thinks, change.rolls, change.places[1]), (4, 1, 2));
    assert_eq!((change.refused[1][0], change.nth[0]), (1, 0));
    assert_eq!((change.volley[1], change.near[0]), (2, 1));
    // A younger reflex is a new life's: its whole counts; so is the first reading.
    let young = GrenadeStats {
        born: 7,
        thinks: 3,
        rolls: 1,
        ..GrenadeStats::default()
    };
    assert_eq!(young.since(Some(&b)), (young, true));
    assert_eq!(young.since(None), (young, true));
    // The same reflex whose counts changed while no think reached the roll (a throw under way: the release, a give-up) is
    // the same life: only the change is added, nothing counted twice.
    let mut held = b;
    held.nth[0] += 1;
    held.thrown_from[3] += 1;
    let (later, new_life) = held.since(Some(&b));
    assert!(!new_life);
    assert_eq!((later.thinks, later.rolls, later.places[1], later.nth[0], later.thrown_from[3]), (0, 0, 0, 1, 1));
    // Every reflex made for a life has its own number.
    assert_ne!(Reflex::armed(None).grenade_stats().born, Reflex::armed(None).grenade_stats().born);
    // Added up, the changes make the last reading.
    let mut sum = GrenadeStats::default();
    sum.add(&a);
    sum.add(&change);
    assert_eq!(sum, b);
}

/// A bot at the origin facing +z, throwing at a camper `distance` m
/// ahead (a level ground at 0 for a reflex never told a map, else
/// `world`'s mesh), with `mates` about; its view turns to the look at
/// once. The ticks from 1.8 s to `until`, and the notes made.
struct ThrowRun {
    ticks: Vec<(u32, Override)>,
    notes: Vec<String>,
    /// The same with the tick each was made at.
    timed: Vec<(u32, String)>,
    /// Whether the view was held for the grenade after each tick.
    held: Vec<(u32, bool)>,
    thrown: Vec<u32>,
    /// The reflex's grenade counts at the end.
    stats: GrenadeStats,
    /// Ms from the last throw to the end of the run.
    thrown_ago: Option<u32>,
}

fn throw_run(
    distance: f32,
    mates: &[PlaceView],
    combat: CombatTuning,
    world: Option<&Arc<mapdata::World>>,
    until: u32,
) -> ThrowRun {
    throw_run_at(
        &[Vec3::new(0.0, 0.0, distance)],
        mates,
        combat,
        world,
        until,
    )
}

/// The same with an enemy holding an angle at each of `campers`.
fn throw_run_at(
    campers: &[Vec3],
    mates: &[PlaceView],
    combat: CombatTuning,
    world: Option<&Arc<mapdata::World>>,
    until: u32,
) -> ThrowRun {
    throw_run_stepping(campers, mates, combat, world, until, None)
}

/// The same, the thrower stepping down `m` metres `ms` after the press.
fn throw_run_stepping(
    campers: &[Vec3],
    mates: &[PlaceView],
    combat: CombatTuning,
    world: Option<&Arc<mapdata::World>>,
    until: u32,
    step_down: Option<(u32, f32)>,
) -> ThrowRun {
    throw_run_keyed(
        campers,
        mates,
        combat,
        world,
        until,
        step_down,
        key::CROUCH | key::AIM,
    )
}

/// The same, the enemies holding `camper_keys` (crouched and aiming
/// hold an angle; none holds nothing).
fn throw_run_keyed(
    campers: &[Vec3],
    mates: &[PlaceView],
    combat: CombatTuning,
    world: Option<&Arc<mapdata::World>>,
    until: u32,
    step_down: Option<(u32, f32)>,
    camper_keys: u32,
) -> ThrowRun {
    let mut pressed_at: Option<u32> = None;
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let campers: Vec<PlaceView> = campers
        .iter()
        .enumerate()
        .map(|(i, at)| {
            let mut camper = body(i as Place + 1, 1, *at, 0.0);
            camper.keys = camper_keys;
            camper
        })
        .collect();
    let aim = AimTuning {
        combat: CombatTuning {
            grenade_chance: 1.0,
            grenade_roll_ms: 500,
            ..combat
        },
        ..AimTuning::default()
    };
    let view = |me: &PlaceView| {
        let mut places = vec![me.clone()];
        places.extend(campers.iter().cloned());
        places.extend_from_slice(mates);
        view_of(places)
    };
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(10);
    for now in [1_000, 1_300] {
        let seen: Vec<_> = campers
            .iter()
            .enumerate()
            .map(|(i, c)| percept(i as Place + 1, c.feet, now, Source::Seen))
            .collect();
        sense(&mut memory, &seen, now);
        reflex.think_with(&me, &Situation::of(&view(&me)), &memory, now, &aim, 0.5, &mut rng);
    }
    let mut run = ThrowRun {
        ticks: Vec::new(),
        notes: Vec::new(),
        timed: Vec::new(),
        held: Vec::new(),
        thrown: Vec::new(),
        stats: GrenadeStats::default(),
        thrown_ago: None,
    };
    let mut now = 1_800;
    while now < until {
        if let (Some((ms, m)), Some(pressed)) = (step_down, pressed_at)
            && now >= pressed + ms
        {
            me.feet.y = -m;
        }
        sense(&mut memory, &[], now);
        let view = view(&me);
        if now % 250 == 0 {
            reflex.think_with(&me, &Situation::of(&view), &memory, now, &aim, 0.5, &mut rng);
        }
        if let Some(world) = world {
            reflex.look(&me, &view, world, &mut memory, &SenseTuning::default(), now);
        }
        let before = reflex.grenades_thrown();
        let o = reflex.tick(&me, &view, &memory, now, true, &aim, 0.5, &mut rng);
        if o.keys & key::GRENADE != 0 {
            pressed_at.get_or_insert(now);
        }
        if let Some(look) = o.look_at {
            facing(&mut me, look);
        }
        if reflex.grenades_thrown() > before {
            run.thrown.push(now);
        }
        for note in reflex.take_throw_notes() {
            run.timed.push((now, note.clone()));
            run.notes.push(note);
        }
        run.held.push((now, reflex.view_held()));
        run.ticks.push((now, o));
        now += 50;
    }
    run.stats = reflex.grenade_stats();
    run.thrown_ago = reflex.thrown_ago(until);
    run
}

/// The first tick with the grenade key down.
fn pressed_at(run: &ThrowRun) -> Option<(u32, Override)> {
    run.ticks
        .iter()
        .copied()
        .find(|(_, o)| o.keys & key::GRENADE != 0)
}

/// Where a throw of the look `look` (plus `error`) from a standing
/// thrower at the origin first touches `ground`.
fn landing_of(look: Vec3, error: (f32, f32), ground: &impl arc::Ground) -> arc::Landing {
    let eye = still_eye(Vec3::ZERO, false);
    let yaw = yaw_of([look.x - eye.x, look.z - eye.z]) + error.0;
    let pitch = (look.y - eye.y).atan2(look.distance_xz(eye)) + error.1;
    let thrower = planned_thrower(&body(0, 0, Vec3::ZERO, 0.0), HOLD_MS);
    arc::Flight::thrown(&thrower, yaw, pitch)
        .landing(ground)
        .expect("it comes down")
}

/// A map of a floor at 0, 200 m a side, and `walls`.
fn floor_and(walls: &[[Vec3; 3]]) -> Arc<mapdata::World> {
    let (a, b) = (Vec3::new(-100.0, 0.0, -100.0), Vec3::new(100.0, 0.0, -100.0));
    let (c, d) = (Vec3::new(100.0, 0.0, 100.0), Vec3::new(-100.0, 0.0, 100.0));
    let mut triangles = vec![[a, b, c], [a, c, d]];
    triangles.extend_from_slice(walls);
    Arc::new(mapdata::World {
        map: mapdata::MapData::default(),
        grid: Arc::new(mapdata::WalkGrid::build(
            &[],
            [0.0, 0.0, 1.0, 1.0],
            0.25,
            mapdata::Body::default(),
        )),
        sight: Arc::new(mapdata::RayTree::from_corners(triangles)),
    })
}

/// A wall across the way in the plane z, 20 m high (too high to lob over).
fn wall_at(z: f32) -> [[Vec3; 3]; 2] {
    let (a, b) = (Vec3::new(-100.0, 0.0, z), Vec3::new(100.0, 0.0, z));
    let (c, d) = (Vec3::new(100.0, 20.0, z), Vec3::new(-100.0, 20.0, z));
    [[a, b, c], [a, c, d]]
}

/// X9: the bots aimed a flat line (the place raised by `1.0 + 0.12 d`,
/// 2.6 to 5.7 degrees) while the client throws along the view at 17 m/s:
/// the first contact was 10.7 to 12.5 m out whatever the distance. The
/// pitch now is the one whose flight comes down at the place.
#[test]
fn a_grenade_is_aimed_to_come_down_at_the_place() {
    for distance in [13.0, 20.0, 25.0, 27.0] {
        let run = throw_run(distance, &[], CombatTuning::default(), None, 6_000);
        let (_, press) = pressed_at(&run).expect("thrown");
        let place = Vec3::new(0.0, 0.0, distance);
        let landing = landing_of(press.look_at.unwrap(), (0.0, 0.0), &arc::Floor { y: 0.0 });
        let miss = landing.contact.point.distance_xz(place);
        assert!(miss < 1.0, "{distance} m: first contact {miss} m off");
        // With the error the skill draws: still within the blast's
        // lethal reach.
        let landing = landing_of(press.look_at.unwrap(), press.error, &arc::Floor { y: 0.0 });
        let miss = landing.contact.point.distance_xz(place);
        assert!(miss < 2.4, "{distance} m with the error: {miss} m off");
    }
}

/// The launch is about 1.1 s after the press, and the view then is the
/// one that counts: the bots let go of the key at 0.5 to 0.8 s and
/// turned back, so the view was level by the launch.
#[test]
fn the_look_and_the_legs_are_held_until_the_grenade_has_left_the_hand() {
    let c = CombatTuning::default();
    let run = throw_run(20.0, &[], c.clone(), None, 8_000);
    let (press, first) = pressed_at(&run).expect("thrown");
    let look = first.look_at.unwrap();
    let end = arc::launch_at(press, run.thrown[0]) + c.grenade_look_after_ms;
    let mut down = 0;
    for (now, o) in run
        .ticks
        .iter()
        .filter(|(now, _)| (press..end).contains(now))
    {
        let held = o.look_at.unwrap_or_else(|| panic!("no look at {now}"));
        assert!((held - look).length() < 1e-3, "{now}: {held:?} for {look:?}");
        assert!(!o.fire, "{now}");
        assert!(
            o.legs.is_some_and(|l| l.why == LegsWhy::Throwing),
            "{now}: {:?}",
            o.legs
        );
        down += u32::from(o.keys & key::GRENADE != 0);
    }
    // The key is down for the hold only (drawn: from the press to the let-go), the look to the launch and after.
    let hold_ticks = (run.thrown[0] - press) / 50;
    assert!(down.abs_diff(hold_ticks) <= 1, "{down} ticks down, the hold {hold_ticks}");
    let (_, after) = run.ticks.iter().find(|(now, _)| *now == end).unwrap();
    assert!(after.look_at.is_none() && after.legs.is_none(), "{after:?}");
    // The throw is counted at the let-go, the fuse from the press.
    assert!(run.thrown[0] > press && run.thrown[0] < end);
    let note = run
        .notes
        .iter()
        .find(|n| n.starts_with("throws a grenade"))
        .expect("noted");
    assert!(note.ends_with(&format!("blast at {}", press + 4_000)), "{note}");
}

/// The push after a throw counts from the blast, the press plus the fuse.
#[test]
fn the_push_after_a_throw_starts_after_the_blast() {
    // One grenade: a second throw's push would replace the first's.
    let c = CombatTuning {
        grenades: 1,
        ..CombatTuning::default()
    };
    let run = throw_run(20.0, &[], c.clone(), None, 9_000);
    let (press, _) = pressed_at(&run).expect("thrown");
    let pushed = run
        .ticks
        .iter()
        .find(|(_, o)| o.legs.is_some_and(|l| l.why == LegsWhy::AfterGrenade))
        .expect("the legs go in")
        .0;
    let from = press + 4_000 + c.grenade_push_after_ms;
    assert!((from..from + 150).contains(&pushed), "{pushed} for {press}");
}

/// A mate beyond the place, on the grenade's line, 8 m past a landing 25
/// m out: more than the old 6 m from the place, but within 6 m of the
/// usual spread's end (3.95 m past the flown rest).
#[test]
fn a_mate_on_the_blast_segment_refuses_the_throw() {
    let c = earlier_habit();
    let mate_at = |x: f32, z: f32| body(3, 0, Vec3::new(x, 0.0, z), 0.0);
    // Alone: thrown.
    let alone = throw_run(25.0, &[], c.clone(), None, 6_000);
    assert!(!alone.thrown.is_empty());
    // 8 m past the place on the line, standing: in the blast's reach.
    let past = throw_run(25.0, &[mate_at(0.0, 33.0)], c.clone(), None, 6_000);
    assert!(past.thrown.is_empty(), "{:?}", past.thrown);
    assert!(
        past.notes
            .iter()
            .any(|n| n.starts_with("holds a grenade back") && n.contains(": teammate 3")),
        "{:?}",
        past.notes
    );
    // 25 m past it, or 8 m to the side: clear of every end of it.
    for (x, z) in [(0.0, 50.0), (8.0, 25.0)] {
        let clear = throw_run(25.0, &[mate_at(x, z)], c.clone(), None, 6_000);
        assert!(!clear.thrown.is_empty(), "{x} {z}: {:?}", clear.notes);
    }
    // A mate walking at the landing from 15 m aside: his four seconds'
    // walk (3 m/s) ends in it.
    let mut walking = mate_at(15.0, 25.0);
    walking.velocity = [-3.0, 0.0];
    let walks = throw_run(25.0, &[walking.clone()], c.clone(), None, 6_000);
    assert!(walks.thrown.is_empty(), "{:?}", walks.notes);
    // ... which the old 1.5 s lead did not reach.
    let short = CombatTuning {
        grenade_lead_s: 1.5,
        ..c.clone()
    };
    assert!(!throw_run(25.0, &[walking], short, None, 6_000).thrown.is_empty());
}

/// [G200] A mate whose feet are within half a body's health of the blast (6.4 m) of its landing zone refuses the
/// throw: the zone the usual spread puts the blast in, out to its end (3.95 m past the rest) and 1.82 m to either
/// side. Farther aside or past the end he is clear. The refusal says how far his feet are from the zone.
#[test]
fn a_mate_near_the_landing_zone_refuses_the_throw() {
    let c = CombatTuning::default();
    assert!((c.grenade_friend_m - 6.4).abs() < 1e-4, "{}", c.grenade_friend_m);
    let contact = arc::Contact {
        point: Vec3::new(0.0, arc::RADIUS_M, 25.0),
        normal: Vec3::Y,
        velocity: Vec3::new(0.0, -5.0, 15.0),
        t: 1.0,
    };
    let landing = arc::Landing::flown(contact, 10.0, Vec3::new(0.0, arc::RADIUS_M, 25.5));
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let with = |x: f32, z: f32| {
        let view = view_of(vec![me.clone(), body(3, 0, Vec3::new(x, 0.0, z), 0.0)]);
        mate_in_blast(&me, &view, &landing, &c)
    };
    let place = |r: Option<(Place, f32)>| r.map(|(p, _)| p);
    // On the line 8 m past the rest (4.05 m past the usual end, 29.45 m); 8 m aside of it (6.4 + 1.82 = 8.22 m
    // reach); 6.35 m past the usual end.
    let (on, zone_m) = with(0.0, 33.5).unwrap();
    assert_eq!(on, 3);
    assert!((zone_m - (33.5 - 29.45)).abs() < 0.01, "{zone_m}");
    assert_eq!(place(with(8.0, 28.0)), Some(3));
    assert_eq!(place(with(0.0, 35.8)), Some(3));
    // 8.5 m aside (6.68 m from the zone's side), or 6.45 m past its square end: clear.
    assert_eq!(place(with(8.5, 28.0)), None);
    assert_eq!(place(with(0.0, 35.9)), None);
}

#[test]
fn fewer_grenades_are_thrown_with_a_mate_near() {
    let c = CombatTuning::default();
    let throws = |mate: bool| -> Vec<usize> {
        (13..=27)
            .map(|d| {
                // A mate 6 m past the place, on the line: the same
                // blast whatever the distance.
                let mates = [body(3, 0, Vec3::new(0.0, 0.0, d as f32 + 6.0), 0.0)];
                let mates = if mate { &mates[..] } else { &[] };
                throw_run(d as f32, mates, c.clone(), None, 8_000).thrown.len()
            })
            .collect()
    };
    let alone = throws(false);
    let with = throws(true);
    assert!(alone.iter().all(|n| *n == 2), "{alone:?}");
    assert!(with.iter().all(|n| *n == 0), "{with:?}");
}

/// Walls: the grenade falls at a wall's foot, and a steep wall near the
/// thrower is not a place to throw at (YaPB refuses a steep wall hit).
#[test]
fn a_throw_into_a_wall_near_the_thrower_is_not_made() {
    let c = combat_off();
    let open = floor_and(&[]);
    let run = throw_run(25.0, &[], c.clone(), Some(&open), 6_000);
    assert!(!run.thrown.is_empty(), "{:?}", run.notes);
    let (_, press) = pressed_at(&run).unwrap();
    let landing = landing_of(press.look_at.unwrap(), (0.0, 0.0), &arc::Mesh(&open.sight));
    let miss = landing.contact.point.distance_xz(Vec3::new(0.0, 0.0, 25.0));
    assert!(miss < 1.0, "{:?}", landing.contact);
    // A wall 15 m out: refused, whatever is behind it.
    let walled = floor_and(&wall_at(15.0));
    let run = throw_run(25.0, &[], c.clone(), Some(&walled), 6_000);
    assert!(run.thrown.is_empty());
    assert!(
        run.notes
            .iter()
            .any(|n| n.ends_with("hits a wall near the thrower")),
        "{:?}",
        run.notes
    );
    // A wall 23 m out, 2 m before the place: the thrower is clear of
    // it and the grenade lies at its foot.
    let far = floor_and(&wall_at(23.0));
    let run = throw_run(25.0, &[], c.clone(), Some(&far), 6_000);
    assert!(!run.thrown.is_empty(), "{:?}", run.notes);
}

/// The thrower steps down in the hold, after the key is let go, and the
/// place, near the longest throw and above him, is out of reach from
/// where he stands now: the grenade still leaves at the launch, and the
/// look is held to it (it was given back, and the grenade came down 1.1 m
/// from the thrower, in a smoke).
#[test]
fn a_throw_let_go_keeps_its_look_when_the_place_goes_out_of_reach() {
    let up = 7.0;
    let thrower = planned_thrower(&body(0, 0, Vec3::ZERO, 0.0), HOLD_MS);
    let d = thrower.max_range(arc::Grenade::bots(), up).unwrap() - 0.3;
    assert!(d > 12.0 && d < 27.0, "{d}");
    let place = Vec3::new(0.0, up, d);
    let c = CombatTuning { grenade_hold: even_hold(), ..CombatTuning::default() };
    let stepped = |step| throw_run_stepping(&[place], &[], c.clone(), None, 6_000, step);
    // Level, it is thrown.
    let level = stepped(None);
    assert!(!level.thrown.is_empty(), "{:?}", level.notes);
    // A step of half a metre 900 ms after the press: no pitch lands it any more.
    let me = body(0, 0, Vec3::new(0.0, -0.5, 0.0), 0.0);
    assert_eq!(throw_view(&me, place, &c, HOLD_MS, arc::Grenade::bots()), None);
    let run = stepped(Some((900, 0.5)));
    assert!(!run.thrown.is_empty(), "{:?}", run.notes);
    let (press, _) = pressed_at(&run).unwrap();
    // Not given up between the press and the launch plus the look held
    // (later rolls, from the new height, are refused as they should be).
    let end = arc::launch_at(press, run.thrown[0]) + c.grenade_look_after_ms;
    assert!(
        run.timed
            .iter()
            .all(|(t, n)| !(press..end).contains(t) || !n.contains("holds a grenade back")),
        "{:?}",
        run.timed
    );
    for (now, o) in &run.ticks {
        if (press..end).contains(now) {
            assert!(o.look_at.is_some() && o.legs.is_some(), "{now}: {o:?}");
        }
    }
    // [A260] Weighed after the let-go: out of reach, which hurts nobody, so the look is kept.
    assert!(run.stats.committed[1] >= 1 && run.stats.committed[4] >= 1, "{:?}", run.stats.committed);
    assert_eq!(run.stats.committed[3], 0);
}

/// [A260] From the let-go to the launch the view is weighed again: a thrower who steps 0.8 m down behind a parapet
/// 1.2 m ahead after the let-go would launch into it at arm's reach. Committed, the view is turned to an arc over it
/// (away from the place, which no arc over it lands near); off, nothing weighs the view after the let-go.
#[test]
fn a_view_stepped_behind_a_parapet_after_the_let_go_is_turned_over_it() {
    let (low, high) = (Vec3::new(-100.0, -1.0, 1.2), Vec3::new(100.0, 1.6, 1.2));
    let parapet = [
        [low, Vec3::new(high.x, low.y, low.z), high],
        [low, high, Vec3::new(low.x, high.y, low.z)],
    ];
    let world = floor_and(&parapet);
    let place = Vec3::new(0.0, 0.0, 20.0);
    let c = CombatTuning {
        grenade_hold: even_hold(),
        ..CombatTuning::default()
    };
    let on = throw_run_stepping(&[place], &[], c, Some(&world), 6_000, Some((900, 0.8)));
    assert!(!on.thrown.is_empty(), "{:?}", on.notes);
    assert!(on.stats.committed[1] >= 1 && on.stats.committed[3] >= 1, "{:?}", on.stats.committed);
    // The pitch of the look in the tick before the launch, from the stepped-down eye: a lob over the parapet.
    let eye = still_eye(Vec3::new(0.0, -0.8, 0.0), false);
    let (press, _) = pressed_at(&on).unwrap();
    let launch = arc::launch_at(press, on.thrown[0]);
    let (_, o) = on.ticks.iter().find(|(t, _)| *t + 50 >= launch).unwrap();
    let look = o.look_at.unwrap();
    let pitch = (look.y - eye.y).atan2(look.distance_xz(eye)).to_degrees();
    assert!(pitch > 15.0, "{pitch}");
}

/// [smoke] A smoke throw: refused with no smoke in the kit, or with a target unless it is the sniper's; begun, the
/// bot stands and turns, holds the smoke's quick-use key the hold's middle, lets go (a note), keeps the look until
/// the launch and the look after, and is over; given up when the view never comes round.
#[test]
fn a_smoke_is_thrown_with_its_quick_use_key_held_then_let_go() {
    use crate::v026g::bots::smoke::{SmokeAim, SmokeLine, SmokePlan, SmokeUse};
    let c = CombatTuning::default();
    let pitch = 0.3;
    let plan = |for_use| SmokePlan {
        at: Vec3::new(0.0, 0.0, 20.0),
        aim: SmokeAim {
            yaw: 0.0,
            pitch,
            rest: Vec3::new(0.0, 0.0, 20.0),
        },
        for_use,
        covers_m: 4.0,
        line: SmokeLine { eye: Vec3::new(40.0, 1.6, 20.0), target: Vec3::new(0.0, 1.3, 20.0), crossing: Vec3::new(0.0, 0.0, 20.0) },
        placed_by: crate::v026g::bots::smoke::PlacedBy::Between,
    };
    let key = key::QUICK[3];
    let mut reflex = Reflex::default();
    assert!(!reflex.start_smoke(plan(SmokeUse::CrossLane), 0, None), "no smoke in the kit");
    reflex.set_smoke_key(Some(key));
    reflex.engage.target = Some(1);
    assert!(!reflex.start_smoke(plan(SmokeUse::CrossLane), 0, None), "fighting");
    assert!(
        !reflex.start_smoke(plan(SmokeUse::AntiSniper), 0, None),
        "must not drop gun for AntiSniper smoke when target is not the outranging sniper"
    );
    reflex.outrange.outranged_by = Some(OutrangedBy { who: 1, at: Vec3::new(0.0, 0.0, 50.0), crouched: false, seen_at: 0 });
    assert!(reflex.start_smoke(plan(SmokeUse::AntiSniper), 0, None), "the sniper it is outranged by, its target");
    reflex.engage.target = None;
    reflex.outrange.outranged_by = None;
    assert_eq!((reflex.lane_smokes(), reflex.sniper_smokes()), (0, 1), "a sniper's smoke is not a lane's");
    assert!(!reflex.can_smoke(), "one at a time");
    // Facing the plan's view: pressed at once, held, let go, the look kept to the launch and after.
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    me.pitch = pitch;
    let view = view_of(vec![me.clone()]);
    let memory = Memory::default();
    let end = arc::launch_after_ms(c.smoke_hold_ms) + c.grenade_look_after_ms;
    let mut held = Vec::new();
    for now in (0..end + 200).step_by(50) {
        match reflex.smoke_throwing(&me, &view, &memory, now, &c, 0.1) {
            Some(o) => {
                assert!(o.legs.is_some() && o.look_at.is_some(), "{now}: {o:?}");
                held.push((now, o.keys == key));
            }
            None => assert!(now >= end, "{now}"),
        }
    }
    assert!(held.iter().all(|&(now, down)| down == (now < c.smoke_hold_ms)), "{held:?}");
    assert!(reflex.take_smoke_notes().iter().any(|n| n.contains("throws a smoke for AntiSniper")));
    assert!(reflex.can_smoke(), "over");
    // Facing away: never pressed, given up.
    assert!(reflex.start_smoke(plan(SmokeUse::CrossLane), 0, None));
    assert_eq!(reflex.lane_smokes(), 1, "a lane's smoke counts for the life");
    let away = body(0, 0, Vec3::ZERO, std::f32::consts::PI);
    for now in (0..=c.grenade_give_up_ms).step_by(50) {
        let o = reflex.smoke_throwing(&away, &view, &memory, now, &c, 0.1);
        assert!(o.is_none_or(|o| o.keys == 0), "{now}");
    }
    assert!(reflex.can_smoke());
    assert!(reflex.take_smoke_notes().iter().any(|n| n.contains("gave up a smoke for CrossLane")));
    // A battery picked up before the press: given up at once, the key never sent.
    assert!(reflex.start_smoke(plan(SmokeUse::CrossLane), 0, None));
    let mut carrier = body(0, 0, Vec3::ZERO, std::f32::consts::PI);
    carrier.carried = Carried::Battery(1);
    assert!(reflex.smoke_throwing(&carrier, &view, &memory, 50, &c, 0.1).is_none());
    assert!(reflex.can_smoke());
    assert!(reflex.take_smoke_notes().iter().any(|n| n.contains("gave up a smoke for CrossLane: carrying")));
}

/// [A208 `smoke.wait_for_cloud`] After the launch the thrower walks on to its hold point (no override), stands
/// there looking at the threat's eye, and walks on when the cloud hides the line; the threat as its target is no
/// fight, another target is, and so are a hit and the cap. Off (no wait), it walks on at the launch.
#[test]
fn a_thrower_holds_short_of_its_crossing_until_its_cloud_hides_the_line() {
    use crate::v026g::bots::smoke::{Cloud, CloudWait, Clouds, MatchMs, Placed, SmokeAim, SmokeGrenade, SmokeLine, SmokePlan, SmokeUse, WaitsFor};
    use crate::v026g::bots::tuning::{CloudWaiters, SmokeTuning, WaitForCloud};
    let c = CombatTuning::default();
    let pitch = 0.3;
    let line = SmokeLine { eye: Vec3::new(40.0, 1.6, 20.0), target: Vec3::new(0.0, 1.3, 20.0), crossing: Vec3::new(0.0, 0.0, 20.0) };
    let plan = SmokePlan {
        at: Vec3::new(20.0, 0.0, 20.0),
        aim: SmokeAim { yaw: 0.0, pitch, rest: Vec3::new(20.0, 0.0, 20.0) },
        for_use: SmokeUse::CrossLane,
        covers_m: 4.0,
        line,
        placed_by: crate::v026g::bots::smoke::PlacedBy::Between,
    };
    let on = SmokeTuning { wait_for_cloud: WaitForCloud::default(), ..SmokeTuning::default() };
    let grenade = SmokeGrenade::RDG_M;
    let hold = Vec3::new(0.0, 0.0, 16.0);
    let wait = CloudWait::of(&on, &grenade, line, Some(7), WaitsFor::Own(plan.for_use), hold).expect("on");
    assert_eq!(CloudWait::of(&on, &grenade, line, Some(7), WaitsFor::Mates, hold), None, "mates only with crossers");
    assert_eq!(wait.cap_ms, 4_000 + 1_240 + 500, "the fuse, the client's forming and the margin");
    let launch = arc::launch_after_ms(c.smoke_hold_ms) + c.grenade_look_after_ms;
    let view = view_of(vec![]);
    let memory = Memory::default();
    let thrown = |reflex: &mut Reflex, me: &PlaceView| {
        assert!(reflex.start_smoke(plan, 0, Some(wait)));
        for now in (0..=launch).step_by(50) {
            reflex.smoke_throwing(me, &view, &memory, now, &c, 0.1);
        }
        assert!(reflex.holds_for_cloud(), "held from the launch");
        assert!(!reflex.can_smoke(), "no second throw in a hold");
    };
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    me.pitch = pitch;
    let mut reflex = Reflex::default();
    reflex.set_smoke_key(Some(key::QUICK[3]));
    thrown(&mut reflex, &me);
    // Walking its route on: no override.
    assert!(reflex.cloud_holding(&me, &view, &memory, launch + 50, 0.1).is_none());
    assert!(reflex.holds_for_cloud());
    // At the hold point: standing, looking at the threat's eye.
    let mut there = body(0, 0, Vec3::new(0.0, 0.0, 15.2), 0.0);
    there.pitch = pitch;
    let o = reflex.cloud_holding(&there, &view, &memory, launch + 100, 0.1).expect("stands");
    assert_eq!(o.look_at, Some(line.eye));
    assert!(o.legs.is_some_and(|l| l.why == LegsWhy::WaitingForCloud && l.at == there.feet), "{o:?}");
    // The threat as its target is no fight.
    reflex.engage.target = Some(7);
    assert!(reflex.cloud_holding(&there, &view, &memory, launch + 150, 0.1).is_some());
    // The cloud hides the line: it walks on.
    let cloud = Cloud {
        by: 0,
        side: Side::FIRST,
        placed: Placed::Arc,
        centre: Vec3::new(20.0, 0.0, 20.0),
        thrown: MatchMs(0),
        pours: MatchMs(4_000),
        shape: grenade.cloud,
    };
    let mut clouded = view_of(vec![]);
    clouded.smoke = Clouds::new(vec![cloud]);
    assert!(reflex.cloud_holding(&there, &clouded, &memory, 4_000 + 300, 0.1).is_some(), "still forming");
    assert!(reflex.cloud_holding(&there, &clouded, &memory, 4_000 + 1_000, 0.1).is_some(), "the client's forming: 1.24 s");
    assert!(reflex.cloud_holding(&there, &clouded, &memory, 4_000 + 1_300, 0.1).is_none());
    assert!(!reflex.holds_for_cloud(), "over");
    assert!(reflex.take_smoke_notes().iter().any(|n| n.contains("Hidden")));
    // Another target ends it; so does a hit; so does the cap.
    for end in ["Fight", "Hit", "Cap"] {
        let mut reflex = Reflex::default();
        reflex.set_smoke_key(Some(key::QUICK[3]));
        thrown(&mut reflex, &me);
        let mut at = launch + 100;
        match end {
            "Fight" => reflex.engage.target = Some(3),
            "Hit" => reflex.hits.hit_at = Some(launch),
            _ => at = wait.cap_ms,
        }
        assert!(reflex.cloud_holding(&there, &view, &memory, at, 0.1).is_none(), "{end}");
        assert!(!reflex.holds_for_cloud(), "{end}");
        assert!(reflex.take_smoke_notes().iter().any(|n| n.contains(end)), "{end}");
    }
    // Off: over at the launch, no hold.
    let mut reflex = Reflex::default();
    reflex.set_smoke_key(Some(key::QUICK[3]));
    assert!(reflex.start_smoke(plan, 0, None));
    for now in (0..=launch).step_by(50) {
        reflex.smoke_throwing(&me, &view, &memory, now, &c, 0.1);
    }
    assert!(!reflex.holds_for_cloud() && reflex.can_smoke());
    // A mate's cloud (crossers): a hold from now, capped from its begin; one ended at a crossing is not begun there
    // again for that cloud.
    let crossers = SmokeTuning { wait_for_cloud: WaitForCloud { who: CloudWaiters::Crossers, ..WaitForCloud::default() }, ..SmokeTuning::default() };
    let mates = CloudWait::of(&crossers, &grenade, line, Some(7), WaitsFor::Mates, hold).expect("crossers");
    let mut reflex = Reflex::default();
    assert!(reflex.hold_for_cloud(mates, &me, 10_000));
    reflex.cloud_holding(&me, &view, &memory, 10_000 + mates.cap_ms - 50, 0.1);
    assert!(reflex.holds_for_cloud());
    reflex.cloud_holding(&me, &view, &memory, 10_000 + mates.cap_ms, 0.1);
    assert!(!reflex.holds_for_cloud(), "the cap from the hold's begin");
    assert!(!reflex.hold_for_cloud(mates, &me, 10_000 + mates.cap_ms + 50), "not twice at one crossing");
    assert!(reflex.hold_for_cloud(mates, &me, 10_000 + 2 * mates.cap_ms + 50), "a later cloud");
}

/// [pincer] A hold at a stage stands there looking at the objective until the drive lets it go (Released), or ends itself at a
/// hit since it began, a target (a fight), or its cap; each end once, with its time held.
#[test]
fn a_pincer_hold_stands_at_its_stage_and_ends_on_a_release_a_hit_a_fight_or_its_cap() {
    let memory = Memory::default();
    let stage = Vec3::new(5.0, 0.0, 5.0);
    let look = Vec3::new(10.0, 1.6, 5.0);
    let me = body(0, 0, stage, 0.0);
    let mut reflex = Reflex::default();
    reflex.hold_for_pincer(stage, look, 1_000, 10_600);
    let o = reflex.pincer_holding(&me, &memory, 1_050, 0.1).expect("stands");
    assert_eq!(o.look_at, Some(look));
    assert!(o.legs.is_some_and(|l| l.why == LegsWhy::PincerHold && l.at == stage), "{o:?}");
    assert!(reflex.holds_for_pincer() && reflex.take_pincer_end().is_none());
    reflex.release_pincer(3_000);
    assert!(!reflex.holds_for_pincer());
    assert_eq!(reflex.take_pincer_end(), Some((PincerEnd::Released, 2_000)));
    assert_eq!(reflex.take_pincer_end(), None, "once");
    assert!(reflex.pincer_holding(&me, &memory, 3_050, 0.1).is_none());
    for (end, at) in [(PincerEnd::Hit, 1_500), (PincerEnd::Fight, 1_500), (PincerEnd::Cap, 11_600)] {
        let mut reflex = Reflex { hits: ReflexHit { hit_at: Some(900), ..ReflexHit::default() }, ..Reflex::default() };
        reflex.hold_for_pincer(stage, look, 1_000, 10_600);
        assert!(reflex.pincer_holding(&me, &memory, 1_050, 0.1).is_some(), "a hit before the hold does not end it");
        match end {
            PincerEnd::Hit => reflex.hits.hit_at = Some(1_400),
            PincerEnd::Fight => reflex.engage.target = Some(3),
            _ => {}
        }
        assert!(reflex.pincer_holding(&me, &memory, at, 0.1).is_none(), "{end:?}");
        assert_eq!(reflex.take_pincer_end(), Some((end, at - 1_000)), "{end:?}");
    }
}

/// The view is held for the grenade from the key's press to the launch and
/// the look time after it, and not before or after.
#[test]
fn the_view_is_held_for_the_grenade_from_the_press_to_the_launch_and_after() {
    let c = CombatTuning::default();
    let run = throw_run(20.0, &[], c.clone(), None, 6_000);
    let (press, _) = pressed_at(&run).expect("thrown");
    let end = arc::launch_at(press, run.thrown[0]) + c.grenade_look_after_ms;
    assert!(run.held.iter().any(|(_, held)| *held));
    // (A second throw of the life may press after the first has ended.)
    for (now, held) in run.held.iter().filter(|(now, _)| *now <= end) {
        // The held flag is read after the tick: the tick of the press sets it.
        let expect = (press..end).contains(now);
        assert_eq!(*held, expect, "{now} (press {press}, end {end})");
    }
}

/// A wall across the throws at x within 6 m of the thrower's line, 15 m
/// out and 20 m high: a place straight ahead is behind it, one 30 degrees aside is not.
fn narrow_wall() -> [[Vec3; 3]; 2] {
    let (a, b) = (Vec3::new(-6.0, 0.0, 15.0), Vec3::new(6.0, 0.0, 15.0));
    let (c, d) = (Vec3::new(6.0, 20.0, 15.0), Vec3::new(-6.0, 20.0, 15.0));
    [[a, b, c], [a, c, d]]
}

/// The nearest place is behind a wall, the next is clear: it is thrown at
/// the next, whatever the first was refused for; with one place weighed
/// (`grenade_places` 1) nothing is thrown, as before.
#[test]
fn the_next_place_is_thrown_at_when_the_nearest_is_behind_a_wall() {
    let walled = floor_and(&narrow_wall());
    let ahead = Vec3::new(0.0, 0.0, 25.0);
    let aside = Vec3::new(13.0, 0.0, 22.0);
    assert!(ahead.distance_xz(Vec3::ZERO) < aside.distance_xz(Vec3::ZERO));
    let one = CombatTuning {
        grenade_places: 1,
        ..combat_off()
    };
    let run = throw_run_at(&[ahead, aside], &[], one, Some(&walled), 6_000);
    assert!(run.thrown.is_empty(), "{:?}", run.notes);
    assert!(
        run.notes
            .iter()
            .any(|n| n.contains("(0.0, 0.0, 25.0)")
                && n.ends_with("hits a wall near the thrower")),
        "{:?}",
        run.notes
    );
    let run = throw_run_at(
        &[ahead, aside],
        &[],
        combat_off(),
        Some(&walled),
        6_000,
    );
    assert!(!run.thrown.is_empty(), "{:?}", run.notes);
    assert!(
        run.notes
            .iter()
            .all(|n| !n.contains("holds a grenade back")),
        "{:?}",
        run.notes
    );
    let (_, press) = pressed_at(&run).unwrap();
    let landing = landing_of(
        press.look_at.unwrap(),
        (0.0, 0.0),
        &arc::Mesh(&walled.sight),
    );
    let miss = landing.contact.point.distance_xz(aside);
    assert!(miss < 1.0, "{:?}", landing.contact);
    // The same run is the same.
    let again = throw_run_at(
        &[ahead, aside],
        &[],
        combat_off(),
        Some(&walled),
        6_000,
    );
    assert_eq!(again.thrown, run.thrown);
    assert_eq!(again.notes, run.notes);
    assert_eq!(again.ticks, run.ticks);
}

/// The places weighed, on grounds made for it: the first that passes
/// every check, at most `grenade_places` of them, nearest first.
#[test]
fn the_places_are_weighed_in_order_up_to_the_cap() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone()]);
    // A wall across the whole line to the north: every place straight
    // ahead (x within 12 m) meets it 15 m out; the ones aside do not.
    let wall = |from: Vec3, dir: Vec3, max_t: f32| {
        if dir.z > 0.0 && from.z < 15.0 {
            let t = (15.0 - from.z) / dir.z;
            if t <= max_t && (from.x + dir.x * t).abs() < 12.0 {
                return Some(arc::Hit {
                    t,
                    normal: Vec3::new(0.0, 0.0, -1.0),
                });
            }
        }
        arc::Ground::cast(&arc::Floor { y: 0.0 }, from, dir, max_t)
    };
    let blocked = [
        Vec3::new(0.0, 0.0, 21.0),
        Vec3::new(1.0, 0.0, 23.0),
        Vec3::new(-2.0, 0.0, 25.0),
    ];
    let clear = Vec3::new(20.0, 0.0, 14.0);
    let c = combat_off();
    assert_eq!(c.grenade_places, 3);
    let pick = |places: &[Vec3], c: &CombatTuning| {
        pick_place(&ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c, hold_ms: HOLD_MS, ground: &wall, grenade: *arc::Grenade::bots() }, places)
    };
    // The second passes when the first is a wall.
    let mut places = vec![blocked[0], clear];
    assert_eq!(pick(&places, &c), Ok(clear));
    // Each place weighed is told with its verdict.
    let mut told = Vec::new();
    let _ = pick_place_noting(&ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c: &c, hold_ms: HOLD_MS, ground: &wall, grenade: *arc::Grenade::bots() }, &places, |i, v| {
        told.push((i, v));
    });
    let told: Vec<_> = told.into_iter().map(|(i, v)| (i, v.map(|_| ()))).collect();
    assert_eq!(told, vec![(0, Err(Refuse::Wall)), (1, Ok(()))]);
    // None passes: no throw, and the nearest is named with its reason.
    places = blocked.to_vec();
    assert_eq!(pick(&places, &c), Err((blocked[0], Refuse::Wall)));
    // The cap: the clear place is the fourth, the cap is three.
    places = vec![blocked[0], blocked[1], blocked[2], clear];
    assert_eq!(pick(&places, &c), Err((blocked[0], Refuse::Wall)));
    let four = CombatTuning {
        grenade_places: 4,
        ..c.clone()
    };
    assert_eq!(pick(&places, &four), Ok(clear));
    // The third is the last weighed.
    places = vec![blocked[0], blocked[1], clear, blocked[2]];
    assert_eq!(pick(&places, &c), Ok(clear));
    // 1 is the nearest only, and 0 is no less than 1.
    for cap in [0, 1] {
        let one = CombatTuning {
            grenade_places: cap,
            ..c.clone()
        };
        assert_eq!(pick(&[clear, blocked[0]], &one), Ok(clear));
        assert_eq!(
            pick(&[blocked[0], clear], &one),
            Err((blocked[0], Refuse::Wall))
        );
    }
    // A place that fails a check other than the wall's is not let through
    // either: out of reach.
    let far = Vec3::new(0.0, 0.0, 35.0);
    assert_eq!(pick(&[far], &c), Err((far, Refuse::Reach)));
    assert_eq!(pick(&[far, clear], &c), Ok(clear));
    // Determinism.
    assert_eq!(pick(&places, &c), pick(&places, &c));
}

/// The weighing, on grounds made for it.
#[test]
fn a_throw_is_weighed_on_the_ground_it_meets() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone()]);
    let c = earlier_habit();
    let at = Vec3::new(0.0, 0.0, 20.0);
    let weigh =
        |ground: &dyn arc::Ground| weigh_throw(&ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c: &c, hold_ms: HOLD_MS, ground, grenade: *arc::Grenade::bots() }, at, true);
    assert_eq!(weigh(&arc::Floor { y: 0.0 }), Ok(()));
    // A ledge 2.8 m high from 8 m on: the grenade comes down on its
    // edge short of 12 m, in the thrower's own blast; not a wall.
    let ledge = |from: Vec3, dir: Vec3, max_t: f32| {
        let floor = arc::Ground::cast(&arc::Floor { y: 0.0 }, from, dir, max_t);
        let top = (dir.y < 0.0 && from.y >= 2.8)
            .then(|| (2.8 - from.y) / dir.y)
            .filter(|t| *t <= max_t && from.z + dir.z * t >= 8.0)
            .map(|t| arc::Hit { t, normal: Vec3::Y });
        match (floor, top) {
            (Some(a), Some(b)) => Some(if a.t < b.t { a } else { b }),
            (a, b) => a.or(b),
        }
    };
    let (yaw, pitch) = throw_view(&me, at, &c, HOLD_MS, arc::Grenade::bots()).unwrap();
    let landing = arc::Flight::thrown(&planned_thrower(&me, HOLD_MS), yaw, pitch)
        .landing(&ledge)
        .unwrap();
    assert!(!landing.contact.is_wall());
    assert!(landing.contact.point.z < c.grenade_land_m, "{:?}", landing.contact);
    assert_eq!(weigh(&ledge), Err(Refuse::Thrower));
    // No ground at all: it comes down nowhere.
    let nothing = |_: Vec3, _: Vec3, _: f32| -> Option<arc::Hit> { None };
    assert_eq!(weigh(&nothing), Err(Refuse::Nowhere));
    // A place out of reach (35 m): no pitch.
    let far = Vec3::new(0.0, 0.0, 35.0);
    assert_eq!(
        weigh_throw(&ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c: &c, hold_ms: HOLD_MS, ground: &arc::Floor { y: 0.0 }, grenade: *arc::Grenade::bots() }, far, true),
        Err(Refuse::Reach)
    );
    // A place 2 m up (the arc comes down on the floor under it): thrown as it was; off the place with a height asked.
    let up = Vec3::new(0.0, 2.0, 20.0);
    let floor = arc::Floor { y: 0.0 };
    assert_eq!(weigh_throw(&ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c: &c, hold_ms: HOLD_MS, ground: &floor, grenade: *arc::Grenade::bots() }, up, true), Ok(()));
    // A first contact on a wall 19 m out (clear of the thrower) for a
    // place at 27 m: off the place.
    let wall = |from: Vec3, dir: Vec3, max_t: f32| {
        if dir.z <= 0.0 || from.z > 19.0 {
            return arc::Ground::cast(&arc::Floor { y: 0.0 }, from, dir, max_t);
        }
        let t = (19.0 - from.z) / dir.z;
        (t <= max_t).then_some(arc::Hit {
            t,
            normal: Vec3::new(0.0, 0.0, -1.0),
        })
    };
    let place = Vec3::new(0.0, 0.0, 27.0);
    let off = weigh_throw(&ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c: &c, hold_ms: HOLD_MS, ground: &wall, grenade: *arc::Grenade::bots() }, place, true);
    assert_eq!(off, Err(Refuse::Off));
    // A wall inside the thrower's blast (8 m out, the place at 17 m) is
    // his blast, not "a wall": a wall 15 m out, with the place 2 m
    // beyond it, is the wall rule's.
    let wall_at = |z: f32| {
        move |from: Vec3, dir: Vec3, max_t: f32| {
            if dir.z <= 0.0 || from.z > z {
                return arc::Ground::cast(&arc::Floor { y: 0.0 }, from, dir, max_t);
            }
            let t = (z - from.z) / dir.z;
            (t <= max_t).then_some(arc::Hit {
                t,
                normal: Vec3::new(0.0, 0.0, -1.0),
            })
        }
    };
    let near = Vec3::new(0.0, 0.0, 17.0);
    let inside = weigh_throw(&ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c: &c, hold_ms: HOLD_MS, ground: &wall_at(8.0), grenade: *arc::Grenade::bots() }, near, true);
    assert_eq!(inside, Err(Refuse::Thrower));
    let beyond = weigh_throw(&ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c: &c, hold_ms: HOLD_MS, ground: &wall_at(15.0), grenade: *arc::Grenade::bots() }, near, true);
    assert_eq!(beyond, Err(Refuse::Wall));
    // The aim's error moves the landing as the trace says: 0.7 rad of
    // yaw sends it 13 m aside.
    let big = weigh_throw(&ThrowFrom { me: &me, view: &view, error: (0.7, 0.0), c: &c, hold_ms: HOLD_MS, ground: &arc::Floor { y: 0.0 }, grenade: *arc::Grenade::bots() }, at, true);
    assert_eq!(big, Err(Refuse::Off));
}

#[test]
fn the_same_throw_is_the_same_every_run() {
    let run = || {
        throw_run(
            23.0,
            &[body(3, 0, Vec3::new(14.0, 0.0, 10.0), 0.0)],
            CombatTuning::default(),
            None,
            9_000,
        )
    };
    let first = run();
    let second = run();
    assert_eq!(first.ticks, second.ticks);
    assert_eq!(first.notes, second.notes);
    assert!(!first.thrown.is_empty());
}

#[test]
fn a_partners_death_spot_is_watched_weapon_up_then_left() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let partner = body(3, 0, Vec3::new(8.0, 0.0, 8.0), 0.0);
    let view = view_of(vec![
        me.clone(),
        body(1, 1, Vec3::ZERO, 0.0),
        body(2, 0, Vec3::ZERO, 0.0),
        partner,
    ]);
    let mut team = TeamKnowledge::default();
    team.combat.danger.push(DangerSpot {
        at: Vec3::new(8.0, 0.0, 8.0),
        time: 1_000,
        victim: 3,
    });
    let aim = AimTuning::default();
    let memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(12);
    let sit = Situation {
        team: Some(&team),
        partner: Some(3),
        ..Situation::of(&view)
    };
    reflex.think_with(&me, &sit, &memory, 1_200, &aim, 0.5, &mut rng);
    let o = reflex.tick(&me, &view, &memory, 1_250, true, &aim, 0.5, &mut rng);
    assert_eq!(
        o.look_at
            .map(|p| p.distance_xz(Vec3::new(8.0, 0.0, 8.0)) < 0.1),
        Some(true)
    );
    assert_ne!(o.keys & key::AIM, 0);
    assert!(!o.fire);
    // Another teammate's death is not a trade; after `trade_ms` it is
    // over.
    let o = reflex.tick(&me, &view, &memory, 4_100, true, &aim, 0.5, &mut rng);
    assert!(o.look_at.is_none() && o.keys == 0, "{o:?}");
    let sit = Situation {
        partner: Some(2),
        ..sit
    };
    let mut reflex = Reflex::default();
    reflex.think_with(&me, &sit, &memory, 1_200, &aim, 0.5, &mut rng);
    assert!(
        reflex
            .tick(&me, &view, &memory, 1_250, true, &aim, 0.5, &mut rng)
            .look_at
            .is_none()
    );
}

/// Ticks a duel of a bot of `role` with the enemy seen until
/// `seen_until` and the view on him; returns per tick (time, fire,
/// keys, legs' why).
#[allow(clippy::too_many_arguments, reason = "a test's case, written out at each call")]
fn duel(
    role: &str,
    sit: &Situation,
    me: &mut PlaceView,
    enemy_at: Vec3,
    aim: &AimTuning,
    from: u32,
    until: u32,
    seen_until: u32,
) -> Vec<(u32, bool, u32, Option<LegsWhy>)> {
    duel_reflex(
        role,
        sit,
        me,
        enemy_at,
        aim,
        from,
        until,
        seen_until,
        |_, _, _| {},
    )
    .0
}

/// A duel's ticks: the time, the trigger, the keys and the legs' why.
type Ticks = Vec<(u32, bool, u32, Option<LegsWhy>)>;

/// [`duel`] with its reflex, and `after` run on it after every tick (its
/// time and what it made).
#[allow(clippy::too_many_arguments, reason = "a test's case, written out at each call")]
fn duel_reflex(
    role: &str,
    sit: &Situation,
    me: &mut PlaceView,
    enemy_at: Vec3,
    aim: &AimTuning,
    from: u32,
    until: u32,
    seen_until: u32,
    mut after: impl FnMut(&mut Reflex, u32, &Override),
) -> (Ticks, Reflex) {
    let mut memory = Memory::default();
    // The role's guns with the test's ammo: a magazine and a little
    // more (the kits carry a life's worth, too long a duel to test).
    let arms = Arms::of_test_role(role).map(|arms| {
        let spare = match arms.primary.0.item {
            "uzi" => 50,
            "mosin_nagant" => 10,
            _ => arms.primary.1,
        };
        // And the TT-33 as weapon 2, for the switch (the bots carry
        // none; a kit with one switches when weapon 1 is dry).
        &*Box::leak(Box::new(Arms {
            primary: (arms.primary.0, spare),
            pistol: crate::v026g::bots::guns::gun("tt_33").map(|gun| (gun, 50)),
            reserve: spare,
        }))
    });
    let mut reflex = Reflex::armed(arms);
    let mut rng = Rng::new(21);
    let mut out = Vec::new();
    let chest = enemy_at + Vec3::new(0.0, 1.3, 0.0);
    let mut now = from;
    while now < until {
        let seen = if now < seen_until {
            vec![percept(1, enemy_at, now, Source::Seen)]
        } else {
            vec![]
        };
        sense(&mut memory, &seen, now);
        if (now - from).is_multiple_of(250) {
            reflex.think_with(me, sit, &memory, now, aim, 0.5, &mut rng);
        }
        facing(me, chest);
        let o = reflex.tick(me, sit.view, &memory, now, true, aim, 0.5, &mut rng);
        out.push((now, o.fire, o.keys, o.legs.map(|l| l.why)));
        after(&mut reflex, now, &o);
        now += 50;
    }
    (out, reflex)
}

/// The trigger's runs in a duel: (first tick, ticks held), and the
/// times of the presses of `keys`.
fn runs(ticks: &[(u32, bool, u32, Option<LegsWhy>)]) -> Vec<(u32, u32)> {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    let mut last = None;
    for &(now, fire, _, _) in ticks {
        if fire {
            match runs.last_mut() {
                Some((_, n)) if last == Some(now - 50) => *n += 1,
                _ => runs.push((now, 1)),
            }
            last = Some(now);
        }
    }
    runs
}

fn pressed(ticks: &[(u32, bool, u32, Option<LegsWhy>)], keys: u32) -> Vec<u32> {
    ticks
        .iter()
        .filter(|t| t.2 & keys != 0)
        .map(|t| t.0)
        .collect()
}

#[test]
fn it_reloads_at_the_clip_counted_in_rounds_then_takes_the_pistol() {
    let enemy_at = Vec3::new(0.0, 0.0, 20.0);
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone(), body(1, 1, enemy_at, 0.0)]);
    let aim = AimTuning {
        fire_within_deg: 180.0,
        ..AimTuning::default()
    };
    let [uzi, tt] = ["uzi", "tt_33"].map(|item| guns::gun(item).unwrap());
    // The flanker: the Uzi, 32 in it and 18 more; the TT-33, 8 and 42.
    // No map: no cover to find, so it reloads where it stands.
    let ticks = duel(
        "flanker",
        &Situation::of(&view),
        &mut me,
        enemy_at,
        &aim,
        1_000,
        40_000,
        40_000,
    );
    let reloads = pressed(&ticks, key::RELOAD);
    let switches = pressed(&ticks, key::WEAPON_2);
    assert_eq!(switches.len(), 1, "{switches:?}");
    let switch = switches[0];
    assert!(reloads.len() >= 2, "{reloads:?}");
    assert!(
        reloads[0] < switch && switch < reloads[1],
        "{reloads:?} {switch}"
    );
    // The Uzi's rounds, by its holds (a shot a 100 ms begun): the
    // magazine, then the 18 the one reload loads, then it is dry.
    let shots = |from: u32, to: u32| -> u32 {
        runs(&ticks)
            .iter()
            .filter(|(at, _)| (from..to).contains(at))
            .map(|(_, n)| uzi.shots_held(n * 50))
            .sum()
    };
    assert_eq!(shots(0, reloads[0]), 32);
    assert_eq!(shots(reloads[0], switch), 18);
    // No shot while reloading or switching.
    let quiet = |at: u32, ms: u32| {
        ticks
            .iter()
            .all(|&(now, fire, _, _)| !(fire && now >= at && now < at + ms))
    };
    assert!(quiet(reloads[0], 2_300) && quiet(switch, 800 + 500));
    // The pistol: one round a press, pressed at most half its 200 ms
    // shot, again after its cycle; reloaded after its 8.
    let presses: Vec<(u32, u32)> = runs(&ticks)
        .into_iter()
        .filter(|(at, _)| *at > switch)
        .collect();
    assert!(presses.iter().all(|(_, n)| *n * 50 <= 100), "{presses:?}");
    assert!(
        presses
            .windows(2)
            .all(|w| w[1].0 - w[0].0 >= tt.cycle_ms() + aim.combat.press_gap_ms)
    );
    let before = presses.iter().filter(|(at, _)| *at < reloads[1]).count();
    assert_eq!(before, 8, "{presses:?} {reloads:?}");
    assert!(quiet(reloads[1], 3_077), "from empty");
}

/// A gun of fixed bursts (the Beretta 93R's three): a press fires them all, the next goes once their clips are over, and the last
/// press fires what is left.
#[test]
fn a_press_of_a_burst_gun_fires_its_burst() {
    let params = survarium::v026g::weapons::weapon_named("tt_33").unwrap();
    let burst: &'static Gun = Box::leak(Box::new(Gun::of(&survarium::v026g::weapons::WeaponParams { first_fire_mode: 3, ..*params })));
    let mut r = Reflex::armed(Some(Box::leak(Box::new(Arms { primary: (burst, 50), pistol: None, reserve: 50 }))));
    let (c, mut rng) = (CombatTuning::default(), Rng::new(7));
    let mut press = |r: &mut Reflex, now: u32| {
        assert!(r.trigger(true, true, now, &c, 10.0, &mut rng));
        r.hands().held().rounds
    };
    assert_eq!(burst.magazine, 8);
    assert_eq!(press(&mut r, 1_000), 5);
    assert_eq!(r.gun.clip_end, 1_000 + 3 * 200);
    assert!(r.shots.next_press >= 1_000 + 3 * 200 + c.press_gap_ms);
    let next = r.shots.next_press;
    assert_eq!(press(&mut r, next), 2);
    let next = r.shots.next_press;
    assert_eq!((press(&mut r, next), r.shots.fired), (0, (next, 2)), "two were left");
    // A press that was not sent (a jump) fired nothing.
    r.hold_fire(next);
    assert_eq!(r.hands().held().rounds, 2);
}

/// The mirror of the client's kick has each shot of a burst, the ones after the trigger is up too: three presses, nine kicks.
#[test]
fn a_burst_guns_kicks_are_all_in_the_mirror() {
    let params = survarium::v026g::weapons::weapon_named("tt_33").unwrap();
    let burst: &'static Gun = Box::leak(Box::new(Gun::of(&survarium::v026g::weapons::WeaponParams { first_fire_mode: 3, ..*params })));
    for gated in [false, true] {
        let mut r = Reflex::armed(Some(Box::leak(Box::new(Arms { primary: (burst, 50), pistol: None, reserve: 50 }))));
        r.gate_mirror(gated);
        let mut shots = Vec::new();
        for now in (1_000..=4_000).step_by(50) {
            let fire = [1_000, 2_000, 3_000].contains(&now);
            r.sent(now, if fire { key::FIRE } else { 0 }, 0.0);
            shots.extend(std::iter::repeat_n(now, usize::from(r.mirror.seen.1)));
        }
        assert_eq!(shots, [1_000, 1_200, 1_400, 2_000, 2_200, 2_400, 3_000, 3_200, 3_400], "gated {gated}");
        // Another kit with the same gun in the middle of a burst: the new gun has none of it to fire.
        let arms = r.gun.arms.unwrap();
        r.sent(5_000, key::FIRE, 0.0);
        r.rearm(arms, 50);
        r.sent(5_200, 0, 0.0);
        assert_eq!(r.mirror.seen.1, 0, "gated {gated}");
    }
}

#[test]
fn a_bolt_fires_once_a_press_and_reloads_round_by_round() {
    let enemy_at = Vec3::new(0.0, 0.0, 40.0);
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone(), body(1, 1, enemy_at, 0.0)]);
    // The whole load of five: the early cut is another test's.
    let aim = AimTuning {
        fire_within_deg: 180.0,
        ..AimTuning::default()
    };
    let mosin = guns::gun("mosin_nagant").unwrap();
    // The camper: the Mosin, 5 in it and 5 more.
    let ticks = duel(
        "camper",
        &Situation::of(&view),
        &mut me,
        enemy_at,
        &aim,
        1_000,
        40_000,
        40_000,
    );
    let reloads = pressed(&ticks, key::RELOAD);
    let switch = pressed(&ticks, key::WEAPON_2);
    assert_eq!(switch.len(), 1);
    let presses: Vec<(u32, u32)> = runs(&ticks)
        .into_iter()
        .filter(|(at, _)| *at < switch[0])
        .collect();
    // Each press shorter than the shot's 375 ms; the next after the
    // shot and the bolt.
    assert!(presses.iter().all(|(_, n)| *n * 50 <= 100), "{presses:?}");
    assert!(
        presses
            .windows(2)
            .all(|w| w[1].0 - w[0].0 >= mosin.cycle_ms() + aim.combat.press_gap_ms),
        "{presses:?}"
    );
    // Five presses, the reload of five (start, 5 x 500, finish), five
    // more, then dry: the pistol.
    let reloads: Vec<u32> = reloads.into_iter().filter(|at| *at < switch[0]).collect();
    assert_eq!(reloads.len(), 1, "{reloads:?}");
    let first = presses.iter().filter(|(at, _)| *at < reloads[0]).count();
    assert_eq!(first, 5);
    let reload_ms = 1_500 + 5 * 500 + 1_500;
    assert!(
        presses
            .iter()
            .all(|(at, _)| !(*at >= reloads[0] && *at < reloads[0] + reload_ms))
    );
    let second = presses
        .iter()
        .filter(|(at, _)| *at > reloads[0] && *at < switch[0])
        .count();
    assert_eq!(second, 5);
}

#[test]
fn it_breaks_sight_before_reloading_and_reloads_tactically_when_quiet() {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let enemy_at = Vec3::new(55.0, 0.0, 30.0);
    let mut me = body(0, 0, Vec3::new(32.0, 0.0, 28.0), 0.0);
    let view = view_of(vec![me.clone(), body(1, 1, enemy_at, 0.0)]);
    let mut aim = AimTuning {
        fire_within_deg: 180.0,
        ..AimTuning::default()
    };
    // Short holds so "a little fire" stays under a magazine (the burst draw is tested apart).
    let short_pt = HeldPoint { at_m: 20.0, q: [400; 13] };
    let short_tbl = HeldGroups { best: vec![short_pt], typical: vec![short_pt] };
    aim.combat.fire.burst_human = HumanBursts { rifle: short_tbl.clone(), smg: short_tbl };
    let sit = Situation {
        tactics: Some(&tactics),
        side: Some(0),
        ..Situation::of(&view)
    };
    // Empty with the target in sight: it heads for cover, and the
    // reload comes once it is breaking sight.
    let ticks = duel(
        "flanker", &sit, &mut me, enemy_at, &aim, 1_000, 12_000, 12_000,
    );
    let first = ticks
        .iter()
        .find(|t| t.2 & key::RELOAD != 0)
        .expect("reloads");
    assert_eq!(first.3, Some(LegsWhy::BreakSight), "{first:?}");
    // A little fire, then nothing seen: a tactical reload after
    // `reload_idle_ms`, once.
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let enemy_at = Vec3::new(0.0, 0.0, 20.0);
    let view = view_of(vec![me.clone(), body(1, 1, enemy_at, 0.0)]);
    let ticks = duel(
        "flanker",
        &Situation::of(&view),
        &mut me,
        enemy_at,
        &aim,
        1_000,
        12_000,
        4_500,
    );
    let uzi = guns::gun("uzi").unwrap();
    let fired: u32 = runs(&ticks)
        .iter()
        .map(|(_, n)| uzi.shots_held(n * 50))
        .sum();
    let some = (uzi.magazine as f32 * aim.combat.reload_some_share).ceil() as u32;
    assert!(fired >= some && fired < uzi.magazine, "{fired}");
    let reloads = pressed(&ticks, key::RELOAD);
    assert_eq!(reloads.len(), 1, "{reloads:?}");
    assert!(
        reloads[0] >= 4_500 + aim.combat.reload_idle_ms - 500,
        "{reloads:?}"
    );
}

/// [reload in cover] A duel on the test field with a body that walks the reflex's legs (5 m/s to a hide spot with no
/// look of the reflex's, the client's sprint; else 2.5 m/s, its side step): the enemy is seen until `seen_until`. For each
/// tick: the time, the keys, the legs' why, whether the reflex held a look of its own, and where the body stood.
#[allow(clippy::type_complexity)]
fn walked_duel(combat: &CombatTuning, carried: Carried, seen_until: u32, until: u32) -> (Vec<(u32, u32, Option<LegsWhy>, bool, Vec3)>, Reflex, Tactics, Vec3) {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let enemy_at = Vec3::new(55.0, 0.0, 30.0);
    let mut me = PlaceView { carried, ..body(0, 0, Vec3::new(32.0, 0.0, 28.0), 0.0) };
    let view = view_of(vec![me.clone(), body(1, 1, enemy_at, 0.0)]);
    let mut aim = AimTuning { fire_within_deg: 180.0, combat: combat.clone(), ..AimTuning::default() };
    let short_pt = HeldPoint { at_m: 20.0, q: [400; 13] };
    let short_tbl = HeldGroups { best: vec![short_pt], typical: vec![short_pt] };
    aim.combat.fire.burst_human = HumanBursts { rifle: short_tbl.clone(), smg: short_tbl };
    let sit = Situation { tactics: Some(&tactics), side: Some(0), ..Situation::of(&view) };
    let mut memory = Memory::default();
    let mut reflex = Reflex::armed(Arms::of_test_role("flanker"));
    let mut rng = Rng::new(21);
    let chest = enemy_at + Vec3::new(0.0, 1.3, 0.0);
    let mut out = Vec::new();
    let mut now = 1_000;
    while now < until {
        let seen = if now < seen_until { vec![percept(1, enemy_at, now, Source::Seen)] } else { vec![] };
        sense(&mut memory, &seen, now);
        if (now - 1_000).is_multiple_of(250) {
            reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
        }
        facing(&mut me, chest);
        let o = reflex.tick(&me, sit.view, &memory, now, true, &aim, 0.5, &mut rng);
        out.push((now, o.keys, o.legs.map(|l| l.why), o.look_at.is_some(), me.feet));
        if let Some(legs) = o.legs.filter(|l| l.why == LegsWhy::BreakSight) {
            let step: f32 = if o.look_at.is_none() { 5.0 } else { 2.5 } * 0.05;
            let to = legs.at - me.feet;
            let d = to.x.hypot(to.z);
            if d > 0.0 {
                let k = step.min(d) / d;
                me.feet = Vec3::new(me.feet.x + to.x * k, me.feet.y, me.feet.z + to.z * k);
            }
        }
        now += 50;
    }
    (out, reflex, tactics, enemy_at)
}

/// Artifact Hunt's carrier fights and reloads as he goes: neither a hit nor a reload sends him to cover.
#[test]
fn the_artefacts_carrier_reloads_where_he_is() {
    let (ticks, reflex, ..) = walked_duel(&CombatTuning::default(), Carried::Artefact, 4_500, 12_000);
    let did = |key: u32| ticks.iter().any(|t| t.1 & key != 0);
    assert!(did(key::RELOAD), "he reloads");
    assert!(ticks.iter().all(|t| t.2 != Some(LegsWhy::BreakSight)), "and seeks no cover for it");
    let stats = reflex.reload_cover_stats();
    assert!(stats.went == 0 && stats.kept_way > 0, "{stats:?}");
}

/// Hit from a side it knows, a body in a duel breaks sight; Artifact Hunt's carrier walks on, and shoots back.
#[test]
fn hit_in_a_duel_the_artefacts_carrier_seeks_no_cover() {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let enemy_at = Vec3::new(55.0, 0.0, 30.0);
    let aim = AimTuning::default();
    let legs = |carried: Carried| {
        let (mut reflex, mut me, view, mut memory, mut rng) = heal_duel(enemy_at, carried);
        let sit = Situation { tactics: Some(&tactics), side: Some(0), ..Situation::of(&view) };
        for (now, health) in [(1_000, 1.0), (1_300, 1.0), (1_600, 0.7)] {
            me.health = health;
            sense(&mut memory, &[percept(1, enemy_at, now, Source::Seen)], now);
            reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
        }
        let o = reflex.tick(&me, &view, &memory, 1_650, true, &aim, 0.5, &mut rng);
        assert_eq!(reflex.target(), Some(1), "{carried:?}");
        o.legs.map(|legs| legs.why)
    };
    assert_eq!(legs(Carried::Nothing), Some(LegsWhy::BreakSight));
    assert_ne!(legs(Carried::Artefact), Some(LegsWhy::BreakSight));
}

/// [reload in cover] A tactical reload due where a known enemy has a line of fire goes to cover first, with no look of
/// the reflex's and no aim key on the way, and begins out of his line.
#[test]
fn a_tactical_reload_in_a_known_enemys_line_goes_to_cover_first() {
    let on = CombatTuning::default();
    let in_line = |tactics: &Tactics, enemy: Vec3, at: Vec3| tactics.shot_reaches(None, still_eye(enemy, false), still_eye(at, false));
    // A little fire, then nothing seen (`it_breaks_sight_before_reloading_and_reloads_tactically_when_quiet`'s second half,
    // on the map).
    let (ticks, mut reflex, tactics, enemy) = walked_duel(&on, Carried::Nothing, 4_500, 12_000);
    let reload = ticks.iter().find(|t| t.1 & key::RELOAD != 0).expect("reloads");
    assert!(!in_line(&tactics, enemy, reload.4), "the reload begins out of his line: {reload:?}");
    assert!(in_line(&tactics, enemy, ticks[0].4), "it stood in his line");
    let way: Vec<_> = ticks.iter().filter(|t| t.2 == Some(LegsWhy::BreakSight) && t.0 < reload.0).collect();
    assert!(!way.is_empty(), "it goes to cover before the reload");
    assert!(way.iter().all(|t| !t.3 && t.1 & key::AIM == 0), "the view on the way, sights down: {way:?}");
    let stats = reflex.reload_cover_stats();
    assert_eq!((stats.went, stats.no_spot, stats.kept_way), (1, 0, 0), "{stats:?}");
    assert!(stats.ran >= 1, "{stats:?}");
    let notes = reflex.take_worth_notes();
    assert!(notes.iter().any(|n| n.starts_with("goes to cover to reload: enemy 1, known ")), "{notes:?}");
    assert!(notes.iter().any(|n| n == "runs for cover looking where it goes, sights down"), "{notes:?}");
}

/// [reload in cover] The magazine out with the enemy in sight: the reload, the hide and the view on him are as they
/// were (the rule is the tactical reload's).
#[test]
fn an_empty_weapons_reload_and_hide_are_as_they_were() {
    let on = CombatTuning::default();
    let (ticks, reflex, ..) = walked_duel(&on, Carried::Nothing, 12_000, 12_000);
    let reload = ticks.iter().find(|t| t.1 & key::RELOAD != 0).expect("reloads").0;
    let to_its_end: Vec<_> = ticks.into_iter().filter(|t| t.0 <= reload + guns::gun("uzi").unwrap().reload_ms(0, 32)).collect();
    assert!(to_its_end.iter().any(|t| t.2 == Some(LegsWhy::BreakSight) && t.0 > reload && t.3), "it heads for cover with the view on him");
    let stats = reflex.reload_cover_stats();
    assert_eq!((stats.went, stats.ran, stats.no_spot), (0, 0, 0), "{stats:?}");
}

/// [reload in cover] A hide's wait does not end while the weapon reloads (the peek's spot is chosen to see the enemy);
/// with the reload over it ends as before; off, it ends at its time.
#[test]
fn a_hide_lasts_for_its_reload() {
    let me = body(0, 0, Vec3::new(32.0, 0.0, 20.0), 0.0);
    let view = view_of(vec![me.clone(), body(1, 1, Vec3::new(55.0, 0.0, 30.0), 0.0)]);
    let sit = Situation::of(&view);
    let hidden = |c: &CombatTuning, now: u32| {
        let mut r = gun_ledger(30, 600);
        r.maneuver.cover = Cover::Hiding { at: me.feet, enemy: Vec3::new(55.0, 0.0, 30.0), started: 0, arrived: Some(1_000), wait_ms: 500, repeek: false };
        r.gun.reload_note = Some(ReloadNote { at: 1_200, until: 3_500, why: ReloadWhy::Tactical, left: 10, magazine: 30 });
        let mut rng = Rng::new(3);
        for t in [now, now + 250] {
            r.cover_steps(&me, &sit, t, c, &mut rng);
        }
        (r.maneuver.cover != Cover::Open, r.reload_cover_stats().held, r.take_worth_notes())
    };
    let on = CombatTuning::default();
    let (hides, held, notes) = hidden(&on, 1_600);
    assert!(hides && held == 1, "the reload runs: {held}");
    assert_eq!(notes, ["its hide lasts for its reload: no peek with the weapon not loaded"], "one note a reload");
    assert!(!hidden(&on, 3_500).0, "the reload is over");
}

/// The first reload key of `ticks` (a duel's), and the reflex of the same
/// duel stopped `ms` after it, with the enemy seen until `seen_until`.
/// The held-through-the-loop rule is off in tests that look at the whole
/// load.
fn first_reload(
    role: &str,
    ms: u32,
    held_at: Option<u32>,
    combat: CombatTuning,
    seen_until: u32,
) -> (Ticks, u32, Reflex) {
    let enemy_at = Vec3::new(0.0, 0.0, 20.0);
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone(), body(1, 1, enemy_at, 0.0)]);
    let aim = AimTuning {
        fire_within_deg: 180.0,
        combat,
        ..AimTuning::default()
    };
    let sit = Situation::of(&view);
    let ticks = duel(
        role, &sit, &mut me, enemy_at, &aim, 1_000, 30_000, seen_until,
    );
    let press = pressed(&ticks, key::RELOAD)[0];
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let (ticks, reflex) = duel_reflex(
        role,
        &sit,
        &mut me,
        enemy_at,
        &aim,
        1_000,
        press + ms,
        seen_until,
        |reflex, now, _| {
            // Something else holds the sights or the trigger at this tick.
            if Some(now) == held_at.map(|after| press + after) {
                reflex.gun.held_keys = true;
            }
        },
    );
    (ticks, press, reflex)
}

#[test]
fn a_round_by_round_reload_is_loaded_with_the_sights_down_to_the_full_magazine() {
    // The SPAS-12: 8 in it, 32 more; 1.0 s, 8 rounds of 0.375 s, 1.0 s.
    let loop_ms = 1_000 + 8 * 375;
    let (ticks, press, mut reflex) = first_reload(
        "shotgunner",
        loop_ms + 100,
        None,
        CombatTuning::default(),
        u32::MAX,
    );
    // It fought down the sights before the reload ...
    assert!(
        ticks.iter().any(|t| t.0 < press && t.2 & key::AIM != 0),
        "{press}"
    );
    // ... and has them down from the key to the last round, whatever the
    // branch (a seen target here) would ask for.
    assert!(
        ticks
            .iter()
            .filter(|t| t.0 >= press && t.0 < press + loop_ms)
            .all(|t| t.2 & key::AIM == 0),
        "{press}"
    );
    // The loop went to the full magazine, the ledger with it.
    let end = reflex.loop_end().expect("the loop ended");
    assert_eq!((end.at, end.loaded, end.target), (press, 8, 8));
    assert!(!end.cut());
    // Counted as a reload and a loop of a plain gun, not cut.
    let counts = reflex.mod_counts();
    assert_eq!((counts.reloads, counts.reloads_modded), (1, 0));
    assert_eq!((counts.loops, counts.loops_cut, counts.loops_modded), (1, 0, 0));
    let load = *reflex.hands().held();
    assert_eq!((load.rounds, load.spare), (8, 24));
    // The sights come back for the finish clip, and the bot waits the
    // whole load for its first shot.
    assert!(
        ticks
            .iter()
            .any(|t| t.0 >= press + loop_ms && t.2 & key::AIM != 0)
    );
    assert!(
        ticks
            .iter()
            .all(|t| !(t.1 && t.0 >= press && t.0 < press + loop_ms + 1_000))
    );
}

#[test]
fn a_loop_cut_by_a_held_key_is_counted_as_the_client_ran_it() {
    // Something other than the reflex holds a key at the loop's first end
    // (0.375 s after the 1.0 s start): the client has one round and goes
    // on to its finish clip; the ledger has the one, the weapon is free
    // when that clip is over, not at the whole load's time.
    let (ticks, press, reflex) = first_reload(
        "shotgunner",
        4_000,
        Some(1_000 + 350),
        CombatTuning::default(),
        u32::MAX,
    );
    let end = reflex.loop_end().expect("the loop ended");
    assert_eq!((end.at, end.loaded, end.target), (press, 1, 8));
    assert!(end.cut());
    assert_eq!(reflex.mod_counts().loops_cut, 1);
    assert_eq!(end.ended, press + 1_000 + 375);
    // The weapon is free at the finish clip's end.
    let ready = press + 1_000 + 375 + 1_000 + guns::CLIENT_LAG_MS;
    assert_eq!(end.ready, ready);
    let fired: Vec<u32> = ticks
        .iter()
        .filter(|t| t.1 && t.0 > press)
        .map(|t| t.0)
        .collect();
    assert!(!fired.is_empty());
    assert!(
        fired[0] >= ready && fired[0] < ready + 1_000,
        "{fired:?} {ready}"
    );
    // One round in it, not eight: one shot, and the next reload press.
    let reloads = pressed(&ticks, key::RELOAD);
    assert!(reloads.len() >= 2, "{reloads:?}");
    let shots = runs(&ticks)
        .into_iter()
        .filter(|(at, _)| *at > press && *at < reloads[1])
        .count();
    assert_eq!(shots, 1, "{reloads:?} {fired:?}");
}

#[test]
fn a_magazine_reload_keeps_the_sights_as_the_branches_ask() {
    // The AK-74U's 30: no key of a bot shortens its reload, so nothing is
    // changed in what it presses, and it has no loop.
    let (ticks, press, mut reflex) =
        first_reload("support", 3_000, None, CombatTuning::default(), u32::MAX);
    assert!(
        ticks
            .iter()
            .any(|t| t.0 >= press && t.0 < press + 3_000 && t.2 & key::AIM != 0),
        "{press}"
    );
    assert!(reflex.loop_end().is_none());
    // Counted in at once, as before.
    assert_eq!(reflex.hands().held().rounds, 30);
}

#[test]
fn the_matchup_keeps_each_weapon_at_its_range() {
    let c = CombatTuning::default();
    assert_eq!(preferred_band(None, Some(WeaponKind::Rifle), &c), None);
    assert_eq!(
        preferred_band(Some(WeaponKind::Shotgun), None, &c),
        Some(c.band_shotgun)
    );
    assert_eq!(
        preferred_band(Some(WeaponKind::Rifle), Some(WeaponKind::Shotgun), &c),
        Some((c.keep_from_shotgun_m, c.band_rifle.1))
    );
    assert_eq!(
        preferred_band(Some(WeaponKind::Rifle), Some(WeaponKind::Sniper), &c),
        Some((c.band_rifle.0, c.close_on_sniper_m))
    );
    // A sniper's gun with iron sights has the rifles' band.
    assert_eq!(preferred_band(Some(WeaponKind::IronSniper), Some(WeaponKind::Smg), &c), Some(c.band_rifle));
    // A shotgun does not keep off another shotgun.
    assert_eq!(
        preferred_band(Some(WeaponKind::Shotgun), Some(WeaponKind::Shotgun), &c),
        Some(c.band_shotgun)
    );
    // Its own weapon wins when the enemy's leaves no band.
    let wide = CombatTuning {
        keep_from_shotgun_m: c.band_smg.1 - 2.0,
        ..CombatTuning::default()
    };
    assert_eq!(
        preferred_band(Some(WeaponKind::Smg), Some(WeaponKind::Shotgun), &wide),
        Some(wide.band_smg)
    );
    assert_eq!(WeaponKind::of_role("rusher"), Some(WeaponKind::Shotgun));
    assert_eq!(WeaponKind::of_role("camper"), Some(WeaponKind::Sniper));
    assert_eq!(
        WeaponKind::of_item("wpn_aslt", 13),
        Some(WeaponKind::Sniper)
    );
    assert_eq!(
        WeaponKind::of_item("wpn_dbrl", 14),
        Some(WeaponKind::Shotgun)
    );
    assert_eq!(WeaponKind::of_item("wpn_smg", 9), Some(WeaponKind::Smg));
    assert_eq!(WeaponKind::of_item("wpn_aslt", 8), Some(WeaponKind::Rifle));

    // A shotgun bot facing a rifle at 30 m steps in; a sniper bot at
    // 10 m steps back.
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let aim = AimTuning::default();
    for (kind, enemy_x, closer) in [
        (WeaponKind::Shotgun, 30.0, true),
        (WeaponKind::Sniper, 10.0, false),
    ] {
        let me = body(0, 0, Vec3::new(20.0, 0.0, 32.0), 0.0);
        let enemy_at = Vec3::new(20.0 + enemy_x, 0.0, 32.0);
        let view = view_of(vec![me.clone(), body(1, 1, enemy_at, 0.0)]);
        let weapons = [Some(kind), Some(WeaponKind::Rifle)];
        let sit = Situation {
            tactics: Some(&tactics),
            side: Some(0),
            weapon: Some(kind),
            weapons: &weapons,
            ..Situation::of(&view)
        };
        let mut memory = Memory::default();
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(13);
        for now in [1_000, 1_300] {
            sense(&mut memory, &[percept(1, enemy_at, now, Source::Seen)], now);
            reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
        }
        let o = reflex.tick(&me, &view, &memory, 1_350, true, &aim, 0.5, &mut rng);
        assert_eq!(o.band_m, Some(c.band(kind)));
        let legs = o.legs.expect("steps");
        assert_eq!(legs.why, LegsWhy::Range);
        let d = legs.at.distance_xz(enemy_at);
        assert_eq!(d < enemy_x, closer, "{kind:?}: {d}");
    }
}

fn shot(from: Place, at: Vec3, time: u32) -> Sound {
    Sound {
        from,
        kind: SoundKind::Shot,
        at,
        time,
        reach_m: None,
    }
}

/// Match 0x5402a730: a bot kept a bot 67 m away as its target with the
/// human 6 m from it. A seen enemy much nearer takes the target; one
/// only somewhat nearer does not.
#[test]
fn a_much_nearer_seen_enemy_takes_the_target() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let (far, middle, near) = (
        Vec3::new(0.0, 0.0, 60.0),
        Vec3::new(5.0, 0.0, 40.0),
        Vec3::new(-3.0, 0.0, 8.0),
    );
    let view = view_of(vec![
        me.clone(),
        body(1, 1, far, 0.0),
        body(2, 1, middle, 0.0),
        body(3, 1, near, 0.0),
    ]);
    let aim = AimTuning::default();
    let mut memory = Memory::default();
    // Use a rifle (`ak_74m`, 65 m fire range) so both 60 m and 40 m are inside shootable range.
    let rifle_arms: &'static Arms = Box::leak(Box::new(Arms {
        primary: (guns::gun("ak_74m").unwrap(), 90),
        pistol: None,
        reserve: 270,
    }));
    let mut reflex = Reflex::armed(Some(rifle_arms));
    let mut rng = Rng::new(30);
    let mut think = |percepts: &[Percept], now: u32, reflex: &mut Reflex| {
        sense(&mut memory, percepts, now);
        reflex.think_with(
            &me,
            &Situation::of(&view),
            &memory,
            now,
            &aim,
            0.5,
            &mut rng,
        );
    };
    for now in [1_000, 1_300] {
        think(&[percept(1, far, now, Source::Seen)], now, &mut reflex);
    }
    assert_eq!(reflex.target(), Some(1));
    // One at 40 m: not under half of 60, the target is kept.
    for now in [1_600, 1_900, 2_200] {
        let seen = [
            percept(1, far, now, Source::Seen),
            percept(2, middle, now, Source::Seen),
        ];
        think(&seen, now, &mut reflex);
    }
    assert_eq!(reflex.target(), Some(1));
    // One at 8.5 m: him, once noticed.
    for now in [2_500, 2_800, 3_100] {
        let seen = [
            percept(1, far, now, Source::Seen),
            percept(2, middle, now, Source::Seen),
            percept(3, near, now, Source::Seen),
        ];
        think(&seen, now, &mut reflex);
    }
    assert_eq!(reflex.target(), Some(3));
    // Under 15 m it needs 5 m less: 10 m against 14 m keeps it, 12 m
    // against 20 m does not.
    for (kept_at, other_at, switches) in [(14.0, 10.0, false), (20.0, 12.0, true)] {
        let kept = Vec3::new(0.0, 0.0, kept_at);
        let other = Vec3::new(-2.0, 0.0, other_at);
        let view = view_of(vec![
            me.clone(),
            body(1, 1, kept, 0.0),
            body(2, 1, other, 0.0),
        ]);
        let mut memory = Memory::default();
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(31);
        for now in [1_000, 1_300, 1_600, 1_900, 2_200] {
            let mut seen = vec![percept(1, kept, now, Source::Seen)];
            if now >= 1_600 {
                seen.push(percept(2, other, now, Source::Seen));
            }
            sense(&mut memory, &seen, now);
            reflex.think_with(
                &me,
                &Situation::of(&view),
                &memory,
                now,
                &aim,
                0.5,
                &mut rng,
            );
        }
        let want = if switches { 2 } else { 1 };
        assert_eq!(reflex.target(), Some(want), "{kept_at} {other_at}");
    }
}

/// Match 0x5402a730: a bot fought two bots 34-36 m away with the human
/// 19 m to its side firing at it and never turned. Hit, it turns for a
/// moment to the nearest enemy it heard firing, the target kept; seen
/// there, he is the target.
#[test]
fn hit_it_turns_to_the_nearest_shooter_it_heard_even_with_a_target() {
    let target_at = Vec3::new(0.0, 0.0, 35.0);
    // To its side: out of the view of a bot facing the target.
    let human_at = Vec3::new(-19.0, 0.0, -2.0);
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let mut view = view_of(vec![
        me.clone(),
        body(1, 1, target_at, 0.0),
        body(2, 1, human_at, 0.0),
    ]);
    let aim = AimTuning {
        fire_within_deg: 180.0,
        ..AimTuning::default()
    };
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(32);
    facing(&mut me, target_at + Vec3::new(0.0, 1.3, 0.0));
    for now in [1_000, 1_300] {
        sense(
            &mut memory,
            &[percept(1, target_at, now, Source::Seen)],
            now,
        );
        reflex.think_with(
            &me,
            &Situation::of(&view),
            &memory,
            now,
            &aim,
            0.5,
            &mut rng,
        );
    }
    assert_eq!(reflex.target(), Some(1));
    // Both fire; the human's shot is heard (with its error), and it is
    // hit.
    view.sounds = vec![shot(2, human_at, 1_500), shot(1, target_at, 1_550)].into();
    let heard = Percept {
        error_m: 2.0,
        ..percept(2, human_at + Vec3::new(1.0, 0.0, 0.5), 1_500, Source::Heard)
    };
    sense(
        &mut memory,
        &[percept(1, target_at, 1_600, Source::Seen), heard],
        1_600,
    );
    me.health = 0.8;
    reflex.think_with(
        &me,
        &Situation::of(&view),
        &memory,
        1_600,
        &aim,
        0.5,
        &mut rng,
    );
    let o = reflex.tick(&me, &view, &memory, 1_650, true, &aim, 0.5, &mut rng);
    let look = o.look_at.expect("looks");
    assert!(look.distance_xz(human_at) < 2.0, "{look:?}");
    assert!(!o.fire);
    assert_eq!(reflex.target(), Some(1), "the target kept meanwhile");
    // Turned, it sees him: him, though 19 m is not under half of 35.
    facing(&mut me, human_at + Vec3::new(0.0, 1.3, 0.0));
    for now in [1_900, 2_250] {
        sense(&mut memory, &[percept(2, human_at, now, Source::Seen)], now);
        reflex.think_with(
            &me,
            &Situation::of(&view),
            &memory,
            now,
            &aim,
            0.5,
            &mut rng,
        );
    }
    assert_eq!(reflex.target(), Some(2));
    let o = reflex.tick(&me, &view, &memory, 2_300, true, &aim, 0.5, &mut rng);
    assert!(o.look_at.is_some_and(|p| p.distance_xz(human_at) < 0.5));

    // Hit with the target the nearest shooter: it stays on him.
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    facing(&mut me, target_at + Vec3::new(0.0, 1.3, 0.0));
    let far_at = Vec3::new(-30.0, 0.0, -30.0);
    let mut view = view_of(vec![
        me.clone(),
        body(1, 1, target_at, 0.0),
        body(2, 1, far_at, 0.0),
    ]);
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    for now in [1_000, 1_300] {
        sense(
            &mut memory,
            &[percept(1, target_at, now, Source::Seen)],
            now,
        );
        reflex.think_with(
            &me,
            &Situation::of(&view),
            &memory,
            now,
            &aim,
            0.5,
            &mut rng,
        );
    }
    view.sounds = vec![shot(2, far_at, 1_500), shot(1, target_at, 1_550)].into();
    sense(
        &mut memory,
        &[
            percept(1, target_at, 1_600, Source::Seen),
            percept(2, far_at, 1_500, Source::Heard),
        ],
        1_600,
    );
    me.health = 0.8;
    reflex.think_with(
        &me,
        &Situation::of(&view),
        &memory,
        1_600,
        &aim,
        0.5,
        &mut rng,
    );
    let o = reflex.tick(&me, &view, &memory, 1_650, true, &aim, 0.5, &mut rng);
    assert!(
        o.look_at.is_some_and(|p| p.distance_xz(target_at) < 1.0),
        "{o:?}"
    );
}

/// Not hit, a shot heard within 25 m from outside the view, nearer than
/// the target, turns it for a moment; a farther one, one in the view,
/// or one farther than the target does not.
#[test]
fn a_near_shot_heard_from_outside_the_view_turns_it_for_a_moment() {
    let target_at = Vec3::new(0.0, 0.0, 30.0);
    let aim = AimTuning::default();
    for (shooter_at, turns) in [
        (Vec3::new(2.0, 0.0, -12.0), true),
        (Vec3::new(2.0, 0.0, -28.0), false),
        (Vec3::new(4.0, 0.0, 15.0), false),
    ] {
        let mut me = body(0, 0, Vec3::ZERO, 0.0);
        facing(&mut me, target_at + Vec3::new(0.0, 1.3, 0.0));
        let mut view = view_of(vec![
            me.clone(),
            body(1, 1, target_at, 0.0),
            body(2, 1, shooter_at, 0.0),
        ]);
        let mut memory = Memory::default();
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(33);
        for now in [1_000, 1_300] {
            sense(
                &mut memory,
                &[percept(1, target_at, now, Source::Seen)],
                now,
            );
            reflex.think_with(
                &me,
                &Situation::of(&view),
                &memory,
                now,
                &aim,
                0.5,
                &mut rng,
            );
        }
        view.sounds = vec![shot(2, shooter_at, 1_500)].into();
        sense(
            &mut memory,
            &[
                percept(1, target_at, 1_600, Source::Seen),
                percept(2, shooter_at, 1_500, Source::Heard),
            ],
            1_600,
        );
        reflex.think_with(
            &me,
            &Situation::of(&view),
            &memory,
            1_600,
            &aim,
            0.5,
            &mut rng,
        );
        let o = reflex.tick(&me, &view, &memory, 1_650, true, &aim, 0.5, &mut rng);
        let looks = o.look_at.is_some_and(|p| p.distance_xz(shooter_at) < 0.5);
        assert_eq!(looks, turns, "{shooter_at:?}");
        if turns {
            // A moment: back on the target after `threat_ms`.
            for now in [1_900, 2_200, 2_500, 2_700] {
                sense(
                    &mut memory,
                    &[percept(1, target_at, now, Source::Seen)],
                    now,
                );
                reflex.think_with(
                    &me,
                    &Situation::of(&view),
                    &memory,
                    now,
                    &aim,
                    0.5,
                    &mut rng,
                );
            }
            let o = reflex.tick(&me, &view, &memory, 2_750, true, &aim, 0.5, &mut rng);
            assert!(
                o.look_at.is_some_and(|p| p.distance_xz(target_at) < 1.0),
                "{o:?}"
            );
        }
    }
}

/// With no target, a shot heard lately is looked at before the
/// partner's death spot (the killer is there, not at the body); with
/// none, the spot is watched if it lies within `trade_m`.
#[test]
fn a_shot_heard_is_looked_at_before_the_partners_death_spot() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let near_spot = Vec3::new(8.0, 0.0, 8.0);
    let far_spot = Vec3::new(45.0, 0.0, 8.0);
    let shooter_at = Vec3::new(-10.0, 0.0, -6.0);
    for (spot, heard, want) in [
        (near_spot, true, Some(shooter_at)),
        (near_spot, false, Some(near_spot)),
        (far_spot, false, None),
    ] {
        let mut view = view_of(vec![
            me.clone(),
            body(1, 1, shooter_at, 0.0),
            body(3, 0, spot, 0.0),
        ]);
        let mut memory = Memory::default();
        if heard {
            view.sounds = vec![shot(1, shooter_at, 1_100)].into();
            sense(
                &mut memory,
                &[percept(1, shooter_at, 1_100, Source::Heard)],
                1_200,
            );
        }
        let mut team = TeamKnowledge::default();
        team.combat.danger.push(DangerSpot {
            at: spot,
            time: 1_000,
            victim: 3,
        });
        let aim = AimTuning::default();
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(34);
        let sit = Situation {
            team: Some(&team),
            partner: Some(3),
            ..Situation::of(&view)
        };
        reflex.think_with(&me, &sit, &memory, 1_200, &aim, 0.5, &mut rng);
        let o = reflex.tick(&me, &view, &memory, 1_250, true, &aim, 0.5, &mut rng);
        match want {
            Some(want) => {
                let look = o.look_at.expect("looks");
                assert!(look.distance_xz(want) < 0.1, "{spot:?} {heard}: {look:?}");
            }
            None => assert!(o.look_at.is_none(), "{o:?}"),
        }
    }
}

/// Play 6 turns to a heard shot (not a step) for `sound_ms`, and not
/// again before `sound_again_ms` more, however long he keeps firing.
#[test]
fn play_6_looks_at_a_shot_a_moment_at_a_time() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let at = Vec3::new(-12.0, 0.0, 30.0);
    let aim = AimTuning::default();
    let c = &aim.combat;
    // A step heard: no turn.
    let mut view = view_of(vec![me.clone(), body(1, 1, at, 0.0)]);
    view.sounds = vec![Sound {
        from: 1,
        kind: SoundKind::Sprint,
        at,
        time: 1_000,
        reach_m: None,
    }].into();
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(36);
    sense(&mut memory, &[percept(1, at, 1_000, Source::Heard)], 1_000);
    reflex.think_with(
        &me,
        &Situation::of(&view),
        &memory,
        1_000,
        &aim,
        0.5,
        &mut rng,
    );
    let o = reflex.tick(&me, &view, &memory, 1_050, true, &aim, 0.5, &mut rng);
    assert!(o.look_at.is_none(), "{o:?}");
    // Shots every think: looked at, then not, then again.
    let mut looked = Vec::new();
    let mut now = 2_000;
    while now < 6_000 {
        view.sounds = vec![shot(1, at, now)].into();
        sense(&mut memory, &[percept(1, at, now, Source::Heard)], now);
        reflex.think_with(
            &me,
            &Situation::of(&view),
            &memory,
            now,
            &aim,
            0.5,
            &mut rng,
        );
        let o = reflex.tick(&me, &view, &memory, now + 50, true, &aim, 0.5, &mut rng);
        looked.push((now, o.look_at.is_some_and(|p| p.distance_xz(at) < 0.1)));
        now += 250;
    }
    let first = looked.iter().find(|l| l.1).map(|l| l.0).expect("looks");
    assert_eq!(first, 2_000);
    let period = c.sound_ms + c.sound_again_ms;
    for &(t, on) in &looked {
        assert_eq!(on, (t - first) % period < c.sound_ms, "{t}: {looked:?}");
    }
}

/// Match 0x5402a730: bots with their kit's ammo spent kept pressing
/// FIRE for nine lives. Dry, it never fires and takes no step at the
/// enemy (play 11); with rounds, the same duel fires and steps.
#[test]
fn a_dry_bot_never_fires_and_steps_at_no_enemy() {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let fallback = Arms::fallback();
    let aim = AimTuning {
        fire_within_deg: 180.0,
        ..AimTuning::default()
    };
    for rounds in [0, 30] {
        let arms: &'static Arms = Box::leak(Box::new(Arms {
            primary: (fallback.primary.0, rounds),
            pistol: None,
            reserve: rounds,
        }));
        let mut me = body(0, 0, Vec3::new(20.0, 0.0, 32.0), 0.0);
        let enemy_at = Vec3::new(50.0, 0.0, 32.0);
        let view = view_of(vec![me.clone(), body(1, 1, enemy_at, 0.0)]);
        let weapons = [Some(WeaponKind::Shotgun), Some(WeaponKind::Rifle)];
        let sit = Situation {
            tactics: Some(&tactics),
            side: Some(0),
            weapon: Some(WeaponKind::Shotgun),
            weapons: &weapons,
            ..Situation::of(&view)
        };
        let mut memory = Memory::default();
        let mut reflex = Reflex::armed_carrying(Some(arms), rounds);
        assert_eq!(reflex.dry(), rounds == 0);
        let mut rng = Rng::new(35);
        let (mut fired, mut stepped) = (false, false);
        let mut now = 1_000;
        while now < 5_000 {
            sense(&mut memory, &[percept(1, enemy_at, now, Source::Seen)], now);
            if now % 250 == 0 {
                reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
            }
            facing(&mut me, enemy_at + Vec3::new(0.0, 1.3, 0.0));
            let o = reflex.tick(&me, &view, &memory, now, true, &aim, 0.5, &mut rng);
            fired |= o.fire;
            stepped |= o.legs.is_some_and(|l| l.why == LegsWhy::Range);
            now += 50;
        }
        assert_eq!(reflex.target(), Some(1));
        assert_eq!((fired, stepped), (rounds > 0, rounds > 0), "{rounds}");
    }
}

/// Match 0x15aa5b99 at 100-107 s: a bot aimed at a bot 80 m away while
/// the owner sprinted up 4-11 m behind it, heard, and it never turned.
/// A step heard near from outside the view turns it for a moment (a
/// glance: it gives way to a use or a carry), even from a far target;
/// one farther than `glance_heard_m`, one in the view, or one not much
/// nearer than the target does not.
#[test]
fn a_step_heard_near_behind_turns_it_even_from_a_far_target() {
    let aim = AimTuning::default();
    for (target_z, heard_at, turns) in [
        (80.0, Vec3::new(1.0, 0.0, -6.0), true),
        (80.0, Vec3::new(1.0, 0.0, -20.0), false),
        (80.0, Vec3::new(3.0, 0.0, 8.0), false),
        (20.0, Vec3::new(1.0, 0.0, -12.0), false),
    ] {
        let target_at = Vec3::new(0.0, 0.0, target_z);
        let mut me = body(0, 0, Vec3::ZERO, 0.0);
        facing(&mut me, target_at + Vec3::new(0.0, 1.3, 0.0));
        let view = view_of(vec![
            me.clone(),
            body(1, 1, target_at, 0.0),
            body(2, 1, heard_at, 0.0),
        ]);
        let mut memory = Memory::default();
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(41);
        for now in [1_000, 1_300] {
            sense(
                &mut memory,
                &[percept(1, target_at, now, Source::Seen)],
                now,
            );
            reflex.think_with(
                &me,
                &Situation::of(&view),
                &memory,
                now,
                &aim,
                0.5,
                &mut rng,
            );
        }
        assert_eq!(reflex.target(), Some(1));
        // A sprint heard (no shot).
        sense(
            &mut memory,
            &[
                percept(1, target_at, 1_600, Source::Seen),
                percept(2, heard_at, 1_550, Source::Heard),
            ],
            1_600,
        );
        reflex.think_with(
            &me,
            &Situation::of(&view),
            &memory,
            1_600,
            &aim,
            0.5,
            &mut rng,
        );
        let o = reflex.tick(&me, &view, &memory, 1_650, true, &aim, 0.5, &mut rng);
        let looks = o.look_at.is_some_and(|p| p.distance_xz(heard_at) < 0.5);
        assert_eq!(looks, turns, "{target_z} {heard_at:?}: {o:?}");
        if turns {
            assert!(o.glance, "a glance gives way to a use or a carry");
            assert!(!o.fire);
            // A moment: back on the target after `glance_ms`.
            for now in [1_900, 2_200, 2_500, 2_700] {
                sense(
                    &mut memory,
                    &[percept(1, target_at, now, Source::Seen)],
                    now,
                );
                reflex.think_with(
                    &me,
                    &Situation::of(&view),
                    &memory,
                    now,
                    &aim,
                    0.5,
                    &mut rng,
                );
            }
            let o = reflex.tick(&me, &view, &memory, 2_750, true, &aim, 0.5, &mut rng);
            assert!(
                o.look_at.is_some_and(|p| p.distance_xz(target_at) < 1.0),
                "{o:?}"
            );
        }
    }
}

/// The far-shooter case behind cover the shooter's bullet goes through (a crate, a car): with `hit_cover_reach` that is not
/// cover, so no spot behind it is taken; with the switch off any surface of the mesh is cover, as it was.
#[test]
fn a_wall_the_shooters_bullet_goes_through_is_no_cover_from_a_hit() {
    use mapdata::{Armor, FaceArmor, RayTree, World};
    let field = crate::v026g::bots::tactics::tests::field();
    // The field's wall across x = 40 from z = 0 to 25, as thin cover (armor 0.05: nearly all the damage passes).
    let (points, triangles) = mapdata::library::PrimitiveShape::Box { half: Vec3::new(0.3, 2.0, 12.5) }.tessellate();
    let tree = RayTree::from_armored_corners(triangles.iter().map(|t| {
        (t.map(|i| points[i as usize] + Vec3::new(40.0, 2.0, 12.5)), FaceArmor::Material(Armor::new(0.05).unwrap()))
    }));
    let tactics = Tactics::new(Arc::new(World::assemble(field.map.clone(), field.grid.clone(), tree.into())), 1.0);
    let rule = super::super::tuning::CoverRule {
        pierce: mapdata::Pierce::new(0.3125).unwrap(),
        max_share: 0.5,
        spot_cost: super::super::tuning::SpotCost::of(0.5),
    };
    let start = Vec3::new(38.0, 0.0, 30.0);
    let shooter_at = Vec3::new(158.0, 0.0, 30.0);
    let truth = yaw_to(start, shooter_at);
    let aim = AimTuning::default();
    let hides = (0..6)
        .filter(|&seed| {
            let me = body(0, 0, start, std::f32::consts::FRAC_PI_2);
            let view = view_of(vec![me.clone(), body(1, 1, shooter_at, yaw_to(shooter_at, start))]);
            let sit = Situation { tactics: Some(&tactics), side: Some(0), cover: Some(rule), ..Situation::of(&view) };
            let memory = Memory::default();
            let mut reflex = Reflex {
                maneuver: ReflexManeuver { duel_until: 5_000, ..ReflexManeuver::default() },
                looks: ReflexLook {
                    threat: Some(Threat {
                        at: step_along(start, truth, aim.combat.hit_look_m),
                        error_m: 0.0,
                        until: 5_000,
                        hit: true,
                        bearing: Some(truth),
                    }),
                    ..ReflexLook::default()
                },
                ..Reflex::default()
            };
            let mut rng = Rng::new(50 + seed);
            reflex.break_sight(ThinkView { me: &me, sit: &sit, memory: &memory, now: 1_600 }, true, true, aim.combat.hide_m, &aim.combat, &mut rng);
            reflex.tick(&me, &view, &memory, 1_650, true, &aim, 0.5, &mut rng).legs.is_some()
        })
        .count();
    assert_eq!(hides, 0, "a wall it shoots through is no cover");
}

/// A teammate's "shot from there" callout near: with no target, a
/// glance along its direction, once.
#[test]
fn a_teammates_shot_from_callout_is_glanced_along_once() {
    // Facing +z (yaw 0); the teammate 10 m west, hit from the east.
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone()]);
    let aim = AimTuning::default();
    let c = &aim.combat;
    let toward = yaw_to(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0));
    let from = Vec3::new(-10.0, 0.0, 0.0);
    for (by, far, glances) in [(3, false, true), (0, false, false), (3, true, false)] {
        let at = if far {
            Vec3::new(-60.0, 0.0, 0.0)
        } else {
            from
        };
        let mut team = TeamKnowledge::default();
        team.call_shot_from(crate::v026g::bots::know::ShotFrom {
            by,
            at,
            bearing: toward,
            time: 1_000,
        });
        let sit = Situation {
            team: Some(&team),
            ..Situation::of(&view)
        };
        let memory = Memory::default();
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(62);
        let mut looks = 0;
        let mut now = 1_000;
        while now < 4_000 {
            if now % 250 == 0 {
                reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
            }
            let o = reflex.tick(&me, &view, &memory, now, true, &aim, 0.5, &mut rng);
            if let Some(look) = o.look_at {
                assert!(o.glance);
                assert!(look.distance_xz(step_along(at, toward, c.hit_look_m)) < 0.1);
                looks += 1;
            }
            now += 50;
        }
        assert_eq!(looks > 0, glances, "{by} {far}");
        assert!(looks as u32 * 50 <= c.glance_ms + 50, "once: {looks}");
    }
}

/// Report section 10 (c): an Uzi, a TOZ-34 or an AK-74U that sees a
/// sniper beyond its own weapon's band does not step in at him; against
/// another weapon it steps in as before; a carrier keeps its way.
#[test]
fn outranged_by_a_seen_sniper_a_short_weapon_hides_instead_of_stepping_in() {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let aim = AimTuning::default();
    // 46 m: past the SMG's and the shotgun's bands, in the rifle's.
    let start = Vec3::new(24.0, 0.0, 30.0);
    let enemy_at = Vec3::new(70.0, 0.0, 30.0);
    for (own, enemy, carrying, want) in [
        (WeaponKind::Smg, WeaponKind::Sniper, false, None),
        (WeaponKind::Shotgun, WeaponKind::Sniper, false, None),
        (WeaponKind::Smg, WeaponKind::Rifle, false, Some(LegsWhy::Range)),
        (WeaponKind::Rifle, WeaponKind::Rifle, false, None),
        (WeaponKind::Sniper, WeaponKind::Sniper, false, None),
        // Its rounds reach him, whatever its sights: it steps into its band.
        (WeaponKind::IronSniper, WeaponKind::Sniper, false, Some(LegsWhy::Range)),
        (WeaponKind::Smg, WeaponKind::Sniper, true, None),
    ] {
        let mut me = body(0, 0, start, 0.0);
        me.carried = carrying.then_some(0).into();
        let view = view_of(vec![me.clone(), body(1, 1, enemy_at, 0.0)]);
        let weapons = [Some(own), Some(enemy)];
        let sit = Situation {
            tactics: Some(&tactics),
            side: Some(0),
            weapon: Some(own),
            weapons: &weapons,
            ..Situation::of(&view)
        };
        let mut memory = Memory::default();
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(63);
        for now in [1_000, 1_300] {
            sense(&mut memory, &[percept(1, enemy_at, now, Source::Seen)], now);
            reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
        }
        let o = reflex.tick(&me, &view, &memory, 1_350, true, &aim, 0.5, &mut rng);
        let why = o.legs.map(|l| l.why);
        assert_eq!(why, want, "{own:?} at {enemy:?}, carrying {carrying}");
    }
}

/// [FT1] `SRP_GAME_DATA=<server-game-data.db> cargo test dump_the_damage_falloff -- --ignored --nocapture`: every
/// weapon of the data with every ammunition that fits it: its pellets, a bullet's damage, its fall (full to, least at,
/// least share), and its whole shot on an unarmoured box at 10 / 45 / 60 / 100 m ([`EnemyShot::full_on`]).
#[test]
#[ignore]
fn dump_the_damage_falloff() {
    use survarium::v026g::{damage, dictionary::Dictionary, weapons};
    survarium::v026g::game_data::init().expect("SRP_GAME_DATA");
    let dictionary = Dictionary::shared();
    println!("weapon\tcategory\tammo\tpellets\tdamage\tfull_to\tleast_at\tleast\tshot10\tshot45\tshot60\tshot100");
    for w in weapons::all() {
        for a in damage::ammo().iter().filter(|a| dictionary.compatible(w.dict_id, a.dict_id)) {
            let shot = EnemyShot { weapon: w, ammo: a };
            println!(
                "{}\t{}\t{}\t{}\t{:.3}\t{:.1}\t{:.1}\t{:.2}\t{:.3}\t{:.3}\t{:.3}\t{:.3}",
                w.name, w.category, a.name, a.buck_shot, w.bullet_damage * a.k_damage,
                w.max_damage_distance * a.k_max_damage_distance, w.min_damage_distance * a.k_min_damage_distance,
                w.min_damage_amount * a.k_min_damage_amount, shot.full_on(10.0, 0.0), shot.full_on(45.0, 0.0),
                shot.full_on(60.0, 0.0), shot.full_on(100.0, 0.0)
            );
        }
    }
}

/// [FT1] Outranged by the fact ([`OutrangedFact`]): beyond the trigger's range with the weapon in hand (40 m
/// here), a man who hit the bot within [`OUTRANGED_MEMORY_MS`], or who stands on a held kill spot of his (within
/// `threat::MERGE_M`) whose longest kill was beyond that range. Nothing else: in range, another's hit, an old hit, off his
/// spot, a kill no longer than the range, another's spot, a spot of no kills. The hit comes first; of two spots the
/// longer kill.
#[test]
fn outranged_by_the_fact_is_his_hit_or_his_long_kill_from_the_spot_he_stands_on() {
    use crate::v026g::bots::threat::{HeldLine, MERGE_M, REACH_PLUS_M};
    let spot = Vec3::new(70.0, 0.0, 30.0);
    // A held kill spot of `shooter`'s at `spot` whose longest kill was `kill_m` (its reach is that plus `REACH_PLUS_M`).
    let line = |shooter: Place, kill_m: f32| {
        let mut line = HeldLine::for_test(7, shooter, spot, &[Vec3::new(24.0, 0.0, 30.0)], Some(1_000));
        line.reach_m = kill_m + REACH_PLUS_M;
        line
    };
    let hit = |who: Place, at: u32| Some(HitBy { who, at, from: Vec3::ZERO, at_m: 46.0, share: None });
    let fact = |at: Vec3, d: f32, hit_by: Option<HitBy>, held: &[HeldLine], now: u32| {
        outranged_fact((1, at, d), (40.0, 40.0), (hit_by, 1.0 / 3.0), held, now)
    };
    let off_spot = |m: f32| Vec3::new(70.0, 0.0, 30.0 + m);
    assert_eq!(fact(spot, 46.0, hit(1, 1_000), &[], 1_400), Some(OutrangedFact::HitMe { ago_ms: 400, share: None, reach_m: 40.0 }));
    assert_eq!(fact(spot, 39.0, hit(1, 1_000), &[line(1, 60.0)], 1_400), None, "within its range");
    assert_eq!(fact(spot, 46.0, hit(2, 1_000), &[], 1_400), None, "another's hit");
    let weighed = |share: f32| Some(HitBy { share: Some(share), ..hit(1, 1_000).unwrap() });
    assert_eq!(fact(spot, 46.0, weighed(0.1), &[], 1_400), None, "a small share of his shot");
    assert_eq!(fact(spot, 46.0, weighed(0.4), &[], 1_400), Some(OutrangedFact::HitMe { ago_ms: 400, share: Some(0.4), reach_m: 40.0 }));
    let last = 1_000 + OUTRANGED_MEMORY_MS;
    let oldest = OutrangedFact::HitMe { ago_ms: OUTRANGED_MEMORY_MS, share: None, reach_m: 40.0 };
    assert_eq!(fact(spot, 46.0, hit(1, 1_000), &[], last), Some(oldest));
    assert_eq!(fact(spot, 46.0, hit(1, 1_000), &[], last + 1), None, "past the memory");
    let long = OutrangedFact::KilledFromThere { kill_m: 60.0 };
    assert_eq!(fact(spot, 46.0, None, &[line(1, 60.0)], 1_400), Some(long));
    assert_eq!(fact(off_spot(MERGE_M - 0.5), 46.0, None, &[line(1, 60.0)], 1_400), Some(long));
    assert_eq!(fact(off_spot(MERGE_M + 0.5), 46.0, None, &[line(1, 60.0)], 1_400), None, "off his spot");
    assert_eq!(fact(spot, 46.0, None, &[line(1, 40.0)], 1_400), None, "a kill within its range");
    assert_eq!(fact(spot, 46.0, None, &[line(2, 60.0)], 1_400), None, "another's spot");
    let mut no_kills = line(1, 60.0);
    no_kills.kills = 0;
    assert_eq!(fact(spot, 46.0, None, &[no_kills], 1_400), None, "a spot of no kills");
    let first = fact(spot, 46.0, hit(1, 1_000), &[line(1, 60.0)], 1_400);
    assert_eq!(first, Some(OutrangedFact::HitMe { ago_ms: 400, share: None, reach_m: 40.0 }), "the hit first");
    let longer = OutrangedFact::KilledFromThere { kill_m: 70.0 };
    assert_eq!(fact(spot, 46.0, None, &[line(1, 50.0), line(1, 70.0)], 1_400), Some(longer));
    // A class whose players land hits to 58 m (an SMG's; its trigger 40 m): a hit from 46 m does not outrange it, one
    // from 60 m does; the held kill spot goes by the trigger's range as before.
    // The reach goes by where the hit came from (`HitBy::at_m`), not where he is seen now.
    let from = |at_m: f32| Some(HitBy { at_m, ..hit(1, 1_000).unwrap() });
    let smg = |d: f32, hit_by: Option<HitBy>, held: &[HeldLine]| outranged_fact((1, spot, d), (40.0, 58.0), (hit_by, 1.0 / 3.0), held, 1_400);
    assert_eq!(smg(46.0, from(46.0), &[]), None, "within its class's reach");
    assert_eq!(smg(58.0, from(58.0), &[]), None, "at its class's reach");
    assert_eq!(smg(60.0, from(60.0), &[]), Some(OutrangedFact::HitMe { ago_ms: 400, share: None, reach_m: 58.0 }));
    assert_eq!(smg(55.0, from(60.0), &[]), Some(OutrangedFact::HitMe { ago_ms: 400, share: None, reach_m: 58.0 }), "seen nearer now");
    assert_eq!(smg(60.0, from(50.0), &[]), None, "the hit from within its reach");
    assert_eq!(smg(46.0, from(46.0), &[line(1, 60.0)]), Some(long), "the held spot by the trigger's range");
}

/// [FT1] The players' hit reach by weapon class ([`players_hit_reach_m`]) is the measured table's: the column "hit
/// runs, p95 (n)" of `player_bots_weapons.md`, read here from the file; the classes with too few runs have none.
#[test]
fn the_players_hit_reach_is_the_measured_tables() {
    use super::super::guns::WeaponClass;
    let doc = include_str!("../../../../../../docs/notes/player_bots_weapons.md");
    let table = doc.split("p95, m. Hit runs in brackets").nth(1).expect("the measured table");
    let row = |name: &str| -> Vec<String> {
        let line = table.lines().find(|l| l.starts_with(&format!("| {name}"))).unwrap_or_else(|| panic!("the row {name}"));
        line.trim().trim_matches('|').split('|').map(|cell| cell.trim().to_owned()).collect()
    };
    let p95 = |name: &str| -> f32 {
        let cells = row(name);
        let cell = cells.last().expect("the hit runs' column");
        cell.split_whitespace().next().and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("{name}: {cell}"))
    };
    for (name, class) in [
        ("rifles", WeaponClass::Rifle),
        ("SMGs", WeaponClass::Smg),
        ("shotguns", WeaponClass::Shotgun),
        ("automatic marksman", WeaponClass::Marksman),
        ("bolt actions", WeaponClass::Bolt),
    ] {
        assert_eq!(players_hit_reach_m(class), Some(p95(name)), "{name}");
    }
    for (name, class) in [("machine guns", WeaponClass::MachineGun), ("pistols", WeaponClass::Pistol)] {
        assert!(row(name).iter().any(|cell| cell == "too few"), "{name}: {:?}", row(name));
        assert_eq!(players_hit_reach_m(class), None, "{name}");
    }
}

/// [FT1] Live 7dac39d8 (Rudnya, TDM): a man on a perch killed 18 bots, 14 of them 57-88 m away, 7 of those with no shot
/// back; the bots out of their trigger's range stepped in at him in the open (play 11), since only a "Sniper" by his
/// kind outranged them. An Uzi bot 46 m from a rifleman (past the Uzi's 40 m) who stands on a held kill spot of his with
/// a 60 m kill breaks his sight and does not step in (by his kind alone, a rifleman, it stepped in: that rule is gone); a
/// kill within its range, a man off his spot: it steps in as before; a carrier keeps its way (no step, no hide), and Artifact Hunt's from
/// whomever he sees.
#[test]
fn outranged_by_a_long_kill_from_his_spot_a_short_weapon_hides_instead_of_stepping_in() {
    use crate::v026g::bots::threat::{HeldLine, Picture, REACH_PLUS_M};
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let start = Vec3::new(24.0, 0.0, 30.0);
    let enemy_at = Vec3::new(70.0, 0.0, 30.0);
    let uzi = Arms::of_test_role("flanker");
    let aim = &AimTuning::default();
    let uzi_range = aim.combat.fire_range_m(guns::gun("uzi").unwrap(), aim.range_m);
    assert!(uzi_range < start.distance_xz(enemy_at), "{uzi_range}");
    let moved = Vec3::new(70.0, 0.0, 42.0);
    // (his spot, its longest kill, what it carries, the legs)
    let cases = [
        (enemy_at, 60.0, Carried::Nothing, Some(LegsWhy::BreakSight)),
        (enemy_at, 38.0, Carried::Nothing, Some(LegsWhy::Range)),
        (moved, 60.0, Carried::Nothing, Some(LegsWhy::Range)),
        (enemy_at, 60.0, Carried::Battery(0), None),
        (enemy_at, 60.0, Carried::Artefact, None),
        (enemy_at, 38.0, Carried::Artefact, None),
        (moved, 60.0, Carried::Artefact, None),
    ];
    for (spot, kill_m, carried, want) in cases {
        let mut me = body(0, 0, start, 0.0);
        me.carried = carried;
        let view = view_of(vec![me.clone(), body(1, 1, enemy_at, 0.0)]);
        let weapons = [Some(WeaponKind::Smg), Some(WeaponKind::Rifle)];
        let mut line = HeldLine::for_test(3, 1, spot, &[Vec3::new(10.0, 0.0, 30.0)], Some(900));
        line.reach_m = kill_m + REACH_PLUS_M;
        let mut team = TeamKnowledge::default();
        team.orders.threat = Arc::new(Picture { held: vec![line], ..Picture::default() });
        let sit = Situation {
            tactics: Some(&tactics),
            side: Some(0),
            weapon: Some(WeaponKind::Smg),
            weapons: &weapons,
            team: Some(&team),
            ..Situation::of(&view)
        };
        let mut memory = Memory::default();
        let mut reflex = Reflex::armed(uzi);
        let mut rng = Rng::new(63);
        for now in [1_000, 1_300] {
            sense(&mut memory, &[percept(1, enemy_at, now, Source::Seen)], now);
            reflex.think_with(&me, &sit, &memory, now, aim, 0.5, &mut rng);
        }
        let o = reflex.tick(&me, &view, &memory, 1_350, true, aim, 0.5, &mut rng);
        let why = o.legs.map(|l| l.why);
        assert_eq!(why, want, "spot {spot:?}, kill {kill_m} m, {carried:?}");
        let stats = reflex.outranged_stats();
        if want == Some(LegsWhy::BreakSight) {
            let eye = |p: Vec3| still_eye(p, false);
            let hide = o.legs.unwrap().at;
            assert!(!tactics.sees(eye(enemy_at), eye(hide)), "{hide:?}");
            assert!(stats.by_fact[0] == 0 && stats.by_fact[1] > 0 && stats.hides == 1, "{stats:?}");
            let rifle = OutrangedStats::kind_index(Some(WeaponKind::Rifle));
            assert_eq!(stats.by_kind[rifle], stats.by_fact[1], "{stats:?}");
            let notes = reflex.take_worth_notes();
            let note = "outranged by player 1 (Rifle, 46 m, killed from there at 60 m): out of his sight";
            assert!(notes.iter().any(|n| n == note), "{notes:?}");
        }
        if carried != Carried::Nothing {
            assert_eq!(stats.hides, 0, "{stats:?}");
            assert_eq!(stats.task_kept > 0, spot == enemy_at && kill_m > uzi_range, "it hides from who outranges it and from nobody else: {stats:?}");
        }
    }
}

/// [FT1] `pools` after a hit on the box `hit_box` that handed it `amount` (after the box's armour): each pool the box
/// feeds takes its coefficient's part, down to 0, by the body data's routing as the game's.
fn hit_on(pools: Pools, hit_box: &str, amount: f32) -> Pools {
    let body = survarium::v026g::damage::human();
    let mut parts = vec![0.0; body.parts.len().max(20)];
    for (index, value) in pools.by_part() {
        parts[index] = value;
    }
    for (pool, c) in &body.part(hit_box).expect("a box of the data").feeds {
        let index = body.parts.iter().position(|part| &part.name == pool).expect("a pool of the data");
        parts[index] = (parts[index] - c * amount).max(0.0);
    }
    Pools::of_world(&parts, crate::v026g::bots::pools::LimbMax::NATIVE).expect("the body table's pools")
}

/// [FT1] An SMG bot (an Uzi, 40 m) at `start` with `armour(box)` on its boxes, hit from `enemy_at` by player 1, known as
/// `kind`, whose weapon is `his` (`None`: not known): each of `hits`, 500 ms apart from 1 600, leaves its pools as given.
/// The share of his shot it records after each, its thinks outranged by his hit (`OutrangedStats::by_fact[0]`), the
/// peeks it dropped, and the legs it took from the first hit until it is forgotten. The world tells it an enemy's hit
/// (`HitSource::EnemyOnly`), so a pellet's small drop is a hit too.
fn hit_from_afar(
    (start, enemy_at): (Vec3, Vec3),
    (kind, his): (WeaponKind, Option<EnemyShot>),
    armour: &dyn Fn(&str) -> f32,
    hits: &[Pools],
) -> (Vec<Option<f32>>, u32, u32, Vec<LegsWhy>, [u32; 5]) {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let aim = &AimTuning::default();
    let mut me = body(0, 0, start, 0.0);
    let mut view = view_of(vec![me.clone(), body(1, 1, enemy_at, 0.0)]);
    let weapons = [Some(WeaponKind::Smg), Some(kind)];
    let shots = [None, his];
    let mut memory = Memory::default();
    let mut reflex = Reflex::armed(Arms::of_test_role("flanker"));
    let mut rng = Rng::new(65);
    let mut pools = Pools::FULL;
    // A think and a tick at `now`, with him seen at it (`seen`) or not, the world's last enemy hit at `hit_ms`.
    let mut think = |me: &PlaceView, view: &MatchView, mem: &mut Memory, now, seen, r: &mut Reflex, pools, hit_ms| {
        if seen {
            sense(mem, &[percept(1, enemy_at, now, Source::Seen)], now);
        }
        let sit = Situation {
            tactics: Some(&tactics),
            side: Some(0),
            weapon: Some(WeaponKind::Smg),
            weapons: &weapons,
            shots: &shots,
            pools: Some(pools),
            armour,
            hit_source: HitSource::EnemyOnly { enemy_hit_ms: hit_ms },
            ..Situation::of(view)
        };
        r.think_with(me, &sit, mem, now, aim, 0.5, &mut rng);
        r.tick(me, view, mem, now + 50, true, aim, 0.5, &mut rng)
    };
    for now in [1_000, 1_300] {
        think(&me, &view, &mut memory, now, true, &mut reflex, pools, None);
    }
    let mut shares = Vec::new();
    let mut legs: Vec<LegsWhy> = Vec::new();
    let mut hit_ms = None;
    let mut now = 1_600;
    let last = 1_600 + 500 * hits.len().saturating_sub(1) as u32;
    assert!(last < 1_600 + OUTRANGED_MEMORY_MS, "the hits within the first one's memory");
    // Until the first hit is forgotten (a later smaller share keeps it, [`HitBy::kept`]).
    while now <= 1_600 + OUTRANGED_MEMORY_MS {
        // A hit at `now`: his shot heard 50 ms before, its pools as given.
        let hit = (now >= 1_600 && (now - 1_600) % 500 == 0)
            .then(|| hits.get(((now - 1_600) / 500) as usize))
            .flatten();
        if let Some(&after) = hit {
            pools = after;
            me.health = after.body;
            view.places[0] = me.clone();
            view.sounds = vec![shot(1, enemy_at, now - 50)].into();
            hit_ms = Some(now - 10);
        }
        // Seen at the first hit, else while it is not hiding; with more hits to come he stays in its sight until the
        // last (he keeps firing at it), so it knows who hit it each time (a sight needs its notice time again).
        let seen = now == 1_600 || now <= last || !matches!(reflex.maneuver.cover, Cover::Hiding { .. });
        let o = think(&me, &view, &mut memory, now, seen, &mut reflex, pools, hit_ms);
        if hit.is_some() {
            shares.push(reflex.hits.hit_by.and_then(|hit| hit.share));
        }
        legs.extend(o.legs.map(|l| l.why));
        // There (a hide's spot), him seen as at the hit.
        if let Some(legs) = o.legs.filter(|l| l.why == LegsWhy::BreakSight) {
            me.feet = legs.at;
            view.places[0] = me.clone();
        }
        now += 250;
    }
    let stats = reflex.outranged_stats();
    (shares, stats.by_fact[0], stats.peeks_dropped, legs, stats.hits[OutrangedStats::kind_index(Some(kind))])
}

/// It comes back at him after its hide: a peek back or a step in.
fn comes_back(legs: &[LegsWhy]) -> bool {
    legs.iter().any(|why| matches!(why, LegsWhy::RePeek | LegsWhy::Range))
}

/// The most `ranged` armour on the torso's front any one item of the data wears: a heavy kit's torso.
fn heaviest_front() -> f32 {
    survarium::v026g::damage::armour().iter().map(|item| item.of("front")).fold(0.0, f32::max)
}

/// No armour on any box.
fn bare(_: &str) -> f32 {
    0.0
}

/// A bot and a shooter [`BEYOND_REACH_M`] apart: past an Uzi's trigger (40 m) and the 58 m players of an SMG land hits at
/// ([`players_hit_reach_m`]), the bot near the field's wall end, as at 46 m before.
const BEYOND_REACH: (Vec3, Vec3) = (Vec3::new(20.0, 0.0, 32.0), Vec3::new(79.0, 0.0, 39.0));
const BEYOND_REACH_M: f32 = 59.4;

/// The AK-74U with its 7N6M (tier 4-5), [`BEYOND_REACH`].
fn rifle_beyond_reach() -> (EnemyShot, (Vec3, Vec3)) {
    let rifle = EnemyShot::named("ak_74u", "ammo_5.45x39_7n6m").expect("the AK-74U and its rounds in the data");
    (rifle, BEYOND_REACH)
}

/// [FT1] Every pool a hit box of the data feeds is one the bot keeps ([`Pools::by_part`]'s indexes name them): a hit
/// on any box shows in its pools.
#[test]
fn every_pool_a_hit_box_feeds_is_a_pool_the_bot_keeps() {
    let body = survarium::v026g::damage::human();
    let kept: Vec<&str> = Pools::FULL.by_part().iter().map(|&(i, _)| body.parts[i].name.as_str()).collect();
    let boxes: Vec<_> = body.parts.iter().filter(|part| part.hit_box).collect();
    assert!(boxes.len() >= 12, "{kept:?}");
    for part in boxes {
        assert!(!part.feeds.is_empty(), "{}", part.name);
        for (pool, _) in &part.feeds {
            assert!(kept.contains(&pool.as_str()), "{} feeds {pool}, not kept: {kept:?}", part.name);
        }
    }
}

/// [FT1] A graze (under the share) of the same shooter within the memory does not replace a hit of his before that
/// counted, its time kept; a new hit that counts replaces it with its own time; another shooter's, a hit after the
/// memory, or a graze after a graze is the new one. A weapon not known is a whole shot.
#[test]
fn a_graze_of_the_same_shooter_does_not_replace_a_hit_that_counted() {
    let hit = |who: Place, at: u32, share: Option<f32>| Some(HitBy { who, at, from: Vec3::ZERO, at_m: 60.0, share });
    let (now, min) = (2_000, 1.0 / 3.0);
    assert_eq!(HitBy::kept(hit(1, 1_000, Some(1.0)), hit(1, now, Some(0.1)), now, min), hit(1, 1_000, Some(1.0)));
    assert_eq!(HitBy::kept(hit(1, 1_000, None), hit(1, now, Some(0.1)), now, min), hit(1, 1_000, None));
    assert_eq!(HitBy::kept(hit(1, 1_000, Some(1.0)), hit(1, now, Some(0.97)), now, min), hit(1, now, Some(0.97)), "a new hit that counts");
    assert_eq!(HitBy::kept(hit(1, 1_000, None), hit(1, now, Some(0.9)), now, min), hit(1, now, Some(0.9)));
    assert_eq!(HitBy::kept(hit(1, 1_000, Some(0.1)), hit(1, now, Some(0.2)), now, min), hit(1, now, Some(0.2)), "a graze after a graze");
    assert_eq!(HitBy::kept(hit(2, 1_000, Some(1.0)), hit(1, now, Some(0.1)), now, min), hit(1, now, Some(0.1)));
    let late = 1_000 + OUTRANGED_MEMORY_MS + 1;
    assert_eq!(HitBy::kept(hit(1, 1_000, Some(1.0)), hit(1, late, Some(0.1)), late, min), hit(1, late, Some(0.1)));
    assert_eq!(HitBy::kept(None, hit(1, now, Some(0.1)), now, min), hit(1, now, Some(0.1)));
}

/// [FT1] Boxes of one pool are not told apart, so a hit on one is weighed through the least armour of them: three
/// pellets of ten on a foot of a bot whose trousers armour its hips only (0.35) are 0.3 of the blast, not more (the hip
/// through its armour would read it over the third).
#[test]
fn a_pool_shared_by_two_boxes_weighs_the_hit_through_the_least_armour_of_them() {
    let buck = EnemyShot::named("spas_12", "ammo_12mm_buck").expect("the SPAS-12 and its buckshot in the data");
    let hips = |hit_box: &str| if hit_box.ends_with("_hip") { 0.35 } else { 0.0 };
    let foot = buck.full_on(BEYOND_REACH_M, 0.0) * 3.0 / 10.0;
    let hit = PoolsHit { before: Pools::FULL, after: hit_on(Pools::FULL, "right_foot", foot) };
    let share = buck.share_of(BEYOND_REACH_M, &hit, &hips);
    assert!((share - 0.3).abs() < 0.01, "{share}");
    assert!(buck.full_on(BEYOND_REACH_M, 0.35) < buck.full_on(BEYOND_REACH_M, 0.0), "the hips' armour cuts his shot");
}

/// [FT1] Hit from beyond its reach by a rifleman 59 m off (an Uzi's trigger 40 m, an SMG's players' 58 m), his weapon
/// not known: the bot neither peeks nor steps in at him while the hit is remembered (before FT1 it peeked back or
/// stepped in: a rifleman did not outrange it by his kind).
#[test]
fn outranged_by_a_hit_from_beyond_its_reach_it_does_not_come_back() {
    let (_, places) = rifle_beyond_reach();
    let (shares, hit_me, _, legs, hits) =
        hit_from_afar(places, (WeaponKind::Rifle, None), &bare, &[hit_on(Pools::FULL, "front", 0.3)]);
    assert_eq!(hits, [0; 5], "his weapon not known: not weighed");
    assert!(shares == [None] && hit_me > 0, "{shares:?} {hit_me}");
    assert!(!comes_back(&legs), "{legs:?}");
}

/// [FT1] Bench trace, TDM map 1 seed 1, bot 12: an SPAS-12 rusher with buckshot hit an SMG bot from 45.3 m, past its
/// 40 m trigger. Players of an SMG land hits to 58 m ([`players_hit_reach_m`]): from 45.3 m his blast does not outrange
/// it, whatever share of it landed (four of ten pellets here, counted as a hit that reached), and it comes back at him
/// (it peeks back or steps in). From 59 m the share decides: by the game data a pellet keeps 70 % of its damage there,
/// as a rifle's bullet does, so the pellets tell a graze from a blast. One pellet is a tenth of his shot
/// ([`CombatTuning::outranged_hit_share`] is a third), and so are three (0.3) too few: it comes back at him. Four (0.4)
/// outrange it: no peek back, no step in. (His whole blast takes more than the body's pool: a kill, nothing to hide.)
#[test]
fn outranged_by_a_shotgun_only_past_its_reach_and_when_his_blast_lands() {
    let buck = EnemyShot::named("spas_12", "ammo_12mm_buck").expect("the SPAS-12 and its buckshot in the data");
    assert_eq!(buck.ammo.buck_shot, 10);
    let near = (Vec3::new(24.0, 0.0, 30.0), Vec3::new(69.3, 0.0, 30.0));
    let far = BEYOND_REACH_M;
    for (places, d, pellets, outranged) in [(near, 45.3, 4, false), (BEYOND_REACH, far, 1, false), (BEYOND_REACH, far, 3, false), (BEYOND_REACH, far, 4, true)] {
        let full = buck.full_on(d, 0.0);
        let after = hit_on(Pools::FULL, "front", full * pellets as f32 / 10.0);
        assert!(after.lethal_share() > 0.0, "{pellets} pellets: {after:?}, the bot lives");
        let (shares, hit_me, _, legs, hits) = hit_from_afar(places, (WeaponKind::Shotgun, Some(buck)), &bare, &[after]);
        // Weighed and counted by its share (by the body pool alone too: the front's), one shot of his heard, nothing kept.
        let n = u32::from(pellets >= 4);
        assert_eq!(hits, [1, n, n, 0, 0], "{d} m, {pellets} pellets");
        let want = pellets as f32 / 10.0;
        assert!(shares[0].is_some_and(|s| (s - want).abs() < 0.01), "{d} m, {pellets} pellets: {shares:?}");
        assert_eq!(
            (hit_me > 0, !comes_back(&legs)),
            (outranged, outranged),
            "{d} m, {pellets} pellets: {hit_me} thinks, {legs:?}"
        );
    }
}

/// [FT1] A bolt's bullet from 62 m (the SV-98 with its 7.62x54 of tier 9-10) on a bot in the data's heaviest torso
/// armour: the share is weighed through that armour on both sides, so the bullet the armour cut is still (near) his
/// whole shot, and it outranges the bot. (A front hit through no armour takes the whole pool: the loss is held under a
/// kill, 0.9 at most, its share no less for it.)
#[test]
fn outranged_by_a_bolt_from_62_m_through_heavy_armour() {
    let bolt = EnemyShot::named("sv_98", "ammo_7.62x54_7n1").expect("the SV-98 and its rounds in the data");
    let heavy = heaviest_front();
    assert!(heavy > 0.0, "an armoured torso in the data");
    let full = bolt.full_on(62.0, heavy);
    let felt = full.min(0.9);
    let (shares, hit_me, _, legs, _) = hit_from_afar(
        (Vec3::new(8.0, 0.0, 30.0), Vec3::new(70.0, 0.0, 30.0)),
        (WeaponKind::Sniper, Some(bolt)),
        &|_| heavy,
        &[hit_on(Pools::FULL, "front", felt)],
    );
    assert!(shares[0].is_some_and(|s| (s - felt / full).abs() < 0.01 && s >= 1.0 / 3.0), "{shares:?} of {full}");
    assert!(hit_me > 0 && !comes_back(&legs), "a bolt from 62 m: {hit_me} thinks, {legs:?}");
}

/// [FT1] A rifle's bullet from past an SMG's reach on a heavy and on an unarmoured bot: each lost what the bullet takes through its
/// own armour, and the share is the same, a whole shot, on both.
#[test]
fn a_rifle_hit_weighs_the_same_share_on_heavy_and_light_armour() {
    let (rifle, places) = rifle_beyond_reach();
    let mut weighed = Vec::new();
    for armour in [0.0, heaviest_front()] {
        let felt = rifle.full_on(BEYOND_REACH_M, armour);
        let after = hit_on(Pools::FULL, "front", felt);
        assert!(after.lethal_share() > 0.0, "armour {armour}: {felt}");
        let (shares, hit_me, _, legs, _) = hit_from_afar(places, (WeaponKind::Rifle, Some(rifle)), &|_| armour, &[after]);
        assert!(hit_me > 0 && !comes_back(&legs), "armour {armour}: {hit_me} thinks, {legs:?}");
        weighed.push(shares[0].expect("weighed"));
    }
    assert!((weighed[0] - weighed[1]).abs() < 0.01 && (weighed[0] - 1.0).abs() < 0.01, "{weighed:?}");
}

/// [FT1] The same rifle's bullet in a thigh (the right hip: its leg's pool at 1, the pain at 0.9) and in the head (the
/// brain: the head's pool and the pain at 1): the body pool loses nothing, and the hit is still his whole shot on the
/// box it met, so it outranges the bot as a torso hit does (before, the share read the body pool alone: 0, and the bot
/// came back at him).
#[test]
fn a_rifle_hit_in_a_leg_or_the_head_weighs_a_whole_shot() {
    let (rifle, places) = rifle_beyond_reach();
    let felt = rifle.full_on(BEYOND_REACH_M, 0.0);
    for hit_box in ["right_hip", "right_foot", "brain", "right_forearm"] {
        let after = hit_on(Pools::FULL, hit_box, felt);
        assert!(after.body == 1.0 && after.lethal_share() > 0.0, "{hit_box}: {after:?}");
        let (shares, hit_me, _, legs, hits) = hit_from_afar(places, (WeaponKind::Rifle, Some(rifle)), &bare, &[after]);
        assert_eq!(hits, [1, 1, 0, 0, 0], "{hit_box}: counted, not by the body pool");
        assert!(shares[0].is_some_and(|s| (s - 1.0).abs() < 0.01), "{hit_box}: {shares:?}");
        assert!(hit_me > 0 && !comes_back(&legs), "{hit_box}: {hit_me} thinks, {legs:?}");
    }
}

/// [FT1] A rifle's bullet in the torso, then 500 ms later his bullet in a leg that kept a tenth of its damage (through
/// a wall): the graze does not put its share over the hit's, and the bot stays outranged for the whole memory of the
/// first hit, with no peek back.
#[test]
fn a_torso_hit_then_a_leg_graze_keeps_the_torso_hits_share() {
    let (rifle, places) = rifle_beyond_reach();
    let felt = rifle.full_on(BEYOND_REACH_M, 0.0);
    let torso = hit_on(Pools::FULL, "front", felt);
    let leg = hit_on(torso, "right_hip", felt / 10.0);
    let (shares, hit_me, _, legs, hits) = hit_from_afar(places, (WeaponKind::Rifle, Some(rifle)), &bare, &[torso, leg]);
    assert_eq!(hits, [2, 1, 1, 0, 1], "the torso hit counted, the graze weighed and kept under it");
    assert!(shares.len() == 2 && shares[0].is_some_and(|s| (s - 1.0).abs() < 0.01) && shares[1] == shares[0], "{shares:?}");
    assert!(hit_me > 0 && !comes_back(&legs), "{hit_me} thinks, {legs:?}");
}

/// Match 0x15aa5b99 at 658-690 s: a Mosin bot backed off a battery
/// carrier at 9-23 m and he walked home. A carrier cannot shoot: no
/// step back from him; one who is not carrying is stepped back from as
/// before. The carrier is the one the team saw carrying (`band_carrier_seen_ms`), not the world's
/// word: a battery the world has in his hands the team has not seen is not held to, and a sighting
/// older than the window is not either.
#[test]
fn a_sniper_holds_its_ground_at_a_battery_carrier() {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let aim = AimTuning::default();
    // (the world's carrying, seen carrying at, steps back)
    let cases = [
        (true, Some(1_300), false),
        (false, None, true),
        (true, None, true),
        (true, Some(1_300 - 600), true),
        (false, Some(1_300), false),
    ];
    for (carrying, saw, steps) in cases {
        let me = body(0, 0, Vec3::new(20.0, 0.0, 32.0), 0.0);
        let enemy_at = Vec3::new(30.0, 0.0, 32.0);
        let mut enemy = body(1, 1, enemy_at, 0.0);
        enemy.carried = carrying.then_some(0).into();
        let view = view_of(vec![me.clone(), enemy]);
        let weapons = [Some(WeaponKind::Sniper), Some(WeaponKind::Rifle)];
        let mut team = TeamKnowledge::default();
        if let Some(time) = saw {
            team.saw_carrying(1, 0, enemy_at, time);
        }
        let sit = Situation {
            tactics: Some(&tactics),
            side: Some(0),
            weapon: Some(WeaponKind::Sniper),
            weapons: &weapons,
            team: Some(&team),
            ..Situation::of(&view)
        };
        let mut memory = Memory::default();
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(64);
        for now in [1_000, 1_300] {
            sense(&mut memory, &[percept(1, enemy_at, now, Source::Seen)], now);
            reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
        }
        let o = reflex.tick(&me, &view, &memory, 1_350, true, &aim, 0.5, &mut rng);
        assert_eq!(
            o.legs.is_some_and(|l| l.why == LegsWhy::Range),
            steps,
            "world {carrying}, saw {saw:?}: {o:?}",
        );
    }
}

/// The target the reflex takes after a few thinks, with `enemies` seen as (place, feet, carrying).
fn target_among(
    enemies: &[(Place, Vec3, Option<usize>)],
    team: Option<&TeamKnowledge>,
    aim: &AimTuning,
) -> Option<Place> {
    reflex_among(enemies, team, aim).target()
}

/// The reflex after those thinks.
fn reflex_among(
    enemies: &[(Place, Vec3, Option<usize>)],
    team: Option<&TeamKnowledge>,
    aim: &AimTuning,
) -> Reflex {
    let enemies: Vec<PlaceView> = enemies
        .iter()
        .map(|&(who, at, carrying)| PlaceView { carried: carrying.into(), ..body(who, 1, at, 0.0) })
        .collect();
    reflex_seeing(&enemies, team, aim, Reflex::default())
}

/// `reflex` after three thinks with the bot at the origin facing +z and `enemies` seen as they stand.
fn reflex_seeing(
    enemies: &[PlaceView],
    team: Option<&TeamKnowledge>,
    aim: &AimTuning,
    mut reflex: Reflex,
) -> Reflex {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let mut places = vec![me.clone()];
    places.extend(enemies.iter().cloned());
    let view = view_of(places);
    let sit = Situation { team, ..Situation::of(&view) };
    let mut memory = Memory::default();
    let mut rng = Rng::new(21);
    for now in [1_000, 1_300, 1_600] {
        let seen: Vec<_> = enemies
            .iter()
            .map(|e| percept(e.place, e.feet, now, Source::Seen))
            .collect();
        sense(&mut memory, &seen, now);
        reflex.think_with(&me, &sit, &memory, now, aim, 0.5, &mut rng);
    }
    reflex
}

/// An enemy the team saw hit to pain (a hand and a leg: the body pool shows nothing) counts nearer;
/// one the team saw nothing land on does not, whatever his true pools are. [FT2] The nearer one looks away (yaw 0
/// faces +z, away from the bot at the origin): the note says which way he looked.
#[test]
fn an_enemy_the_team_saw_hurt_is_taken_before_a_nearer_whole_one() {
    let near = (1, Vec3::new(0.0, 0.0, 12.0), None);
    let hurt = (2, Vec3::new(0.0, 0.0, 18.0), None);
    let mut team = TeamKnowledge::default();
    team.enemies.wounds.landed(2, 0, 0.9, 0, 1_000);
    let aim = AimTuning::default();
    let mut reflex = reflex_among(&[near, hurt], Some(&team), &aim);
    assert_eq!(reflex.target(), Some(2));
    assert_eq!((reflex.worth_stats().hurt, reflex.worth_stats().held_off), (1, 0));
    let notes = reflex.take_worth_notes();
    assert!(
        notes.iter().any(|n| n.starts_with("targets 2 (hurt as the team saw it) over the nearer 1: ")
            && n.ends_with("; he looks 180 deg off me")),
        "{notes:?}"
    );
    assert_eq!(target_among(&[near, hurt], None, &aim), Some(1), "nothing seen of him");
}

/// [FT2] The hurt enemy of the test above is not taken over a nearer one who has the bot in his view (within
/// `threat_off_deg` of the line to it, either side), counted and noted; one who looks just beyond it is passed over
/// as before.
#[test]
fn a_nearer_enemy_who_faces_the_bot_is_taken_before_a_hurt_one() {
    let mut team = TeamKnowledge::default();
    team.enemies.wounds.landed(2, 0, 0.9, 0, 1_000);
    let aim = AimTuning::default();
    let half_view = aim.combat.threat_off_deg.to_radians();
    let near_at = Vec3::new(0.0, 0.0, 12.0);
    // Facing the bot: the yaw of the line from him to the origin.
    let at_me = yaw_to(near_at, Vec3::ZERO);
    let hurt = body(2, 1, Vec3::new(0.0, 0.0, 18.0), 0.0);
    for (off, taken) in [
        (0.0, 1),
        (half_view - 0.02, 1),
        (-(half_view - 0.02), 1),
        (half_view + 0.02, 2),
        (-(half_view + 0.02), 2),
    ] {
        let near = body(1, 1, near_at, wrap(at_me + off));
        let mut reflex = reflex_seeing(&[near, hurt.clone()], Some(&team), &aim, Reflex::default());
        assert_eq!(reflex.target(), Some(taken), "{:.1} deg off", off.to_degrees());
        let stats = reflex.worth_stats();
        assert_eq!((stats.held_off, stats.hurt), if taken == 1 { (1, 0) } else { (0, 1) });
        if taken == 1 {
            let notes = reflex.take_worth_notes();
            let said = format!(
                "targets 1 over 2 (hurt as the team saw it): \
                     the nearer 1 faces me ({0:.0} deg off), 12 m away; \
                     1 faces me ({0:.0} deg off), 12 m away against 18 m",
                off.abs().to_degrees()
            );
            assert!(notes.contains(&said), "{notes:?}");
        }
    }
}

/// [FT2] A nearer enemy who looks away but hit the bot within `threat_ms` ([`Reflex::latest_hit`]) has it in his
/// sights too; a hit older than that does not count.
#[test]
fn a_nearer_enemy_who_hit_the_bot_lately_is_taken_before_a_hurt_one() {
    let mut team = TeamKnowledge::default();
    team.enemies.wounds.landed(2, 0, 0.9, 0, 1_000);
    let near = body(1, 1, Vec3::new(0.0, 0.0, 12.0), 0.0);
    let hurt = body(2, 1, Vec3::new(0.0, 0.0, 18.0), 0.0);
    let run = |threat_ms: u32| {
        let combat = CombatTuning { threat_ms, ..CombatTuning::default() };
        let aim = AimTuning { combat, ..AimTuning::default() };
        // Hit at 0 ms, before the first think.
        let reflex = Reflex { hits: ReflexHit { latest_hit: Some(LatestHit { who: 1, at: 0 }), ..ReflexHit::default() }, ..Reflex::default() };
        reflex_seeing(&[near.clone(), hurt.clone()], Some(&team), &aim, reflex)
    };
    // The think that takes the target (he is noticed some thinks after he is first seen).
    let taken_at = run(u32::MAX).engage.since;
    for (threat_ms, taken) in [(taken_at, 1), (taken_at - 1, 2)] {
        let mut reflex = run(threat_ms);
        assert_eq!((reflex.target(), reflex.engage.since), (Some(taken), taken_at), "threat_ms {threat_ms}");
        if taken == 1 {
            let notes = reflex.take_worth_notes();
            let said = format!(
                "targets 1 over 2 (hurt as the team saw it): \
                     the nearer 1 hit me {0:.1} s ago, 12 m away; 1 hit me {0:.1} s ago, 12 m away against 18 m",
                taken_at as f32 / 1_000.0
            );
            assert!(notes.contains(&said), "{notes:?}");
        }
    }
}

/// [FT2] A shotgunner's blast that reached at 0 ms, then a graze of his (one pellet, under `outranged_hit_share` of
/// his shot) at 900 ms: [FT1] keeps the blast and its time for the outranged rule ([`HitBy::kept`]), but the latest
/// hit is the graze ([`Reflex::keep_hit`]), so at the think that takes the target (1,300 ms, the blast 1.3 s old,
/// past `threat_ms`) he has just hit the bot: the nearer one is taken before the hurt one. Going by the kept hit,
/// the hurt one would be.
#[test]
fn a_graze_after_a_kept_hit_still_counts_as_his_latest_hit() {
    let mut team = TeamKnowledge::default();
    team.enemies.wounds.landed(2, 0, 0.9, 0, 1_000);
    let aim = AimTuning::default();
    let min_share = aim.combat.outranged_hit_share;
    let from = Vec3::new(0.0, 0.0, 12.0);
    let hit = |at: u32, share: f32| HitBy { who: 1, at, from, at_m: 12.0, share: Some(share) };
    let blast = hit(0, 1.0);
    let graze = hit(900, min_share / 2.0);
    let mut reflex = Reflex { hits: ReflexHit { hit_by: Some(blast), ..ReflexHit::default() }, ..Reflex::default() };
    assert_eq!(reflex.keep_hit(None, 0, min_share), Some(blast));
    reflex.hits.hit_by = Some(graze);
    assert_eq!(reflex.keep_hit(Some(blast), 900, min_share), Some(graze));
    assert_eq!(reflex.hits.hit_by, Some(blast), "FT1 keeps the blast that reached, its time too");
    assert_eq!(reflex.hits.latest_hit, Some(LatestHit { who: 1, at: 900 }), "the graze is his latest hit");
    assert!(aim.combat.threat_ms < 1_300 && 1_300 - 900 <= aim.combat.threat_ms);
    let near = body(1, 1, Vec3::new(0.0, 0.0, 12.0), 0.0);
    let hurt = body(2, 1, Vec3::new(0.0, 0.0, 18.0), 0.0);
    let seeing = |reflex: Reflex| reflex_seeing(&[near.clone(), hurt.clone()], Some(&team), &aim, reflex);
    let mut taken = seeing(reflex.clone());
    assert_eq!((taken.target(), taken.engage.since), (Some(1), 1_300));
    let notes = taken.take_worth_notes();
    let said = "targets 1 over 2 (hurt as the team saw it): \
                    the nearer 1 hit me 0.4 s ago, 12 m away; 1 hit me 0.4 s ago, 12 m away against 18 m";
    assert!(notes.iter().any(|n| n == said), "{notes:?}");
    // By the kept hit alone (no latest hit), the blast is 1.3 s old at that think: the hurt one is taken.
    assert_eq!(seeing(Reflex { hits: ReflexHit { latest_hit: None, ..reflex.hits }, ..reflex }).target(), Some(2));
}

/// [FT2] The hurt enemy keeps his worth when he has the bot in his own sights: he hit it 0.5 s before the think
/// that takes the target, and the nearer one only faces it (40 degrees off): the hurt one is taken, as before FT2,
/// and nothing is held off. Without his hit the nearer one is taken. A dead man has nobody in his sights, a hit or
/// not.
#[test]
fn a_hurt_enemy_who_hit_the_bot_keeps_his_worth_over_a_nearer_one_who_faces_it() {
    let mut team = TeamKnowledge::default();
    team.enemies.wounds.landed(2, 0, 0.9, 0, 1_000);
    let aim = AimTuning::default();
    let near_at = Vec3::new(0.0, 0.0, 12.0);
    let near = body(1, 1, near_at, wrap(yaw_to(near_at, Vec3::ZERO) + 40f32.to_radians()));
    let hurt = body(2, 1, Vec3::new(0.0, 0.0, 18.0), 0.0);
    let seeing = |reflex: Reflex| reflex_seeing(&[near.clone(), hurt.clone()], Some(&team), &aim, reflex);
    let hit = Reflex { hits: ReflexHit { latest_hit: Some(LatestHit { who: 2, at: 800 }), ..ReflexHit::default() }, ..Reflex::default() };
    let mut reflex = seeing(hit.clone());
    assert_eq!((reflex.target(), reflex.engage.since), (Some(2), 1_300));
    assert_eq!((reflex.worth_stats().held_off, reflex.worth_stats().hurt), (0, 1));
    let notes = reflex.take_worth_notes();
    assert!(!notes.iter().any(|n| n.contains("the nearer 1 faces me")), "{notes:?}");
    assert_eq!(seeing(Reflex::default()).target(), Some(1), "no hit of his: the nearer one who faces the bot");
    // Dead: no sights, whatever his last hit.
    let dead = PlaceView { alive: false, ..hurt.clone() };
    let view = view_of(vec![body(0, 0, Vec3::ZERO, 0.0), near.clone(), dead]);
    let mut memory = Memory::default();
    // Sensed at the same thinks as above: noticed by 1,300 ms.
    for now in [1_000, 1_300] {
        sense(&mut memory, &[percept(2, Vec3::new(0.0, 0.0, 18.0), now, Source::Seen)], now);
    }
    let seen = memory.all_seen(1_300, view.clock);
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let track = seen.iter().find(|t| t.who() == 2).expect("seen");
    let alive = view_of(vec![me.clone(), near.clone(), hurt.clone()]);
    assert!(hit.in_his_sights(&me, Some(&alive), track, 1_300, &aim.combat).is_some(), "alive: his hit counts");
    assert_eq!(hit.in_his_sights(&me, Some(&view), track, 1_300, &aim.combat), None);
}

/// [FT2] The worth's pick passed over for a nearer enemy who faces the bot, but the one taken is a third, nearer
/// still, who does not: noted as not in its sights, and not counted as held off for a man in its sights.
#[test]
fn a_third_enemy_taken_after_a_hold_off_is_noted_and_not_counted() {
    let mut team = TeamKnowledge::default();
    team.enemies.wounds.landed(2, 0, 0.9, 0, 1_000);
    let aim = AimTuning::default();
    let facing_at = Vec3::new(0.0, 0.0, 14.0);
    let facing = body(1, 1, facing_at, yaw_to(facing_at, Vec3::ZERO));
    let hurt = body(2, 1, Vec3::new(0.0, 0.0, 18.0), 0.0);
    let third = body(3, 1, Vec3::new(0.0, 0.0, 12.0), 0.0);
    let mut reflex = reflex_seeing(&[facing, hurt, third], Some(&team), &aim, Reflex::default());
    assert_eq!(reflex.target(), Some(3));
    assert_eq!((reflex.worth_stats().held_off, reflex.worth_stats().hurt), (0, 0));
    let notes = reflex.take_worth_notes();
    let said = "targets 3 over 2 (hurt as the team saw it): \
                    the nearer 1 faces me (0 deg off), 14 m away; 3 not in my sights, 12 m away against 18 m";
    assert!(notes.iter().any(|n| n == said), "{notes:?}");
}

/// Audit issue 4's numbers, explicit (the tests hold whatever the
/// defaults become).
fn issue_4_aim() -> AimTuning {
    AimTuning {
        combat: CombatTuning {
            switch_share: 0.5,
            switch_near_m: 15.0,
            switch_margin_m: 5.0,
            glance_heard_m: 10.0,
            glance_heard_share: 0.5,
            ..CombatTuning::default()
        },
        ..AimTuning::default()
    }
}

/// Audit issue 4 (match 0x4da3b51d at 190-199 s): an enemy steps out 4 m
/// beside a bot holding a target 60 m away. Noticed between two thinks,
/// he is the target at the tick he is noticed, not a think later.
#[test]
fn a_close_enemy_beside_a_bot_with_a_far_target_is_taken_at_once() {
    let (far, near) = (Vec3::new(0.0, 0.0, 60.0), Vec3::new(3.0, 0.0, 2.5));
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    facing(&mut me, far + Vec3::new(0.0, 1.3, 0.0));
    let view = view_of(vec![
        me.clone(),
        body(1, 1, far, 0.0),
        body(2, 1, near, 0.0),
    ]);
    let aim = issue_4_aim();
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(50);
    for now in [1_000, 1_300] {
        sense(&mut memory, &[percept(1, far, now, Source::Seen)], now);
        let sit = Situation::of(&view);
        reflex.think_with(&me, &sit, &memory, now, &aim, 0.6, &mut rng);
    }
    assert_eq!(reflex.target(), Some(1));
    // He shows at 1 400 (noticed 300 ms on); the next think would
    // be at 1 900.
    let mut taken = None;
    for now in (1_350..1_900).step_by(50) {
        let mut seen = vec![percept(1, far, now, Source::Seen)];
        if now >= 1_400 {
            seen.push(percept(2, near, now, Source::Seen));
        }
        sense(&mut memory, &seen, now);
        reflex.tick(&me, &view, &memory, now, true, &aim, 0.6, &mut rng);
        if taken.is_none() && reflex.target() == Some(2) {
            taken = Some(now);
        }
    }
    assert_eq!(taken, Some(1_700), "taken at the tick he is noticed");
}

/// Audit issue 8: no shot at 20 m until the aim
/// has been pressed for the weapon's `aim_time` (and the margin): a strafing Uzi's hip cone (10.3 degrees) would put most
/// shots off him. At 3 m the hip cone keeps them on him: it fires from
/// the hip.
#[test]
fn it_fires_only_once_the_sights_are_up_unless_the_hip_cone_fits() {
    for (at_m, hip) in [(20.0, false), (3.0, true)] {
        let aim = AimTuning {
            combat: CombatTuning {
                ads_near_chance: 0.0,
                ..CombatTuning::default()
            },
            ..AimTuning::default()
        };
        let enemy_at = Vec3::new(0.0, 0.0, at_m);
        let mut me = body(0, 0, Vec3::ZERO, 0.0);
        let enemy = body(1, 1, enemy_at, 0.0);
        facing(&mut me, enemy.chest());
        let view = view_of(vec![me.clone(), enemy]);
        let mut memory = Memory::default();
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(11);
        let sight = |time| percept(1, enemy_at, time, Source::Seen);
        for now in [1_000, 1_300] {
            sense(&mut memory, &[sight(now)], now);
            reflex.think(&me, &memory, now, &aim, 1.0, &mut rng);
        }
        assert_eq!(reflex.target(), Some(1));
        let aim_in = reflex.held_gun().aim_ms + aim.combat.aim_in_margin_ms;
        let (mut pressed, mut fired) = (None, None);
        for k in 0..40 {
            let now = 1_300 + k * 50;
            sense(&mut memory, &[sight(now)], now);
            let o = reflex.tick(&me, &view, &memory, now, true, &aim, 1.0, &mut rng);
            if o.keys & key::AIM != 0 && pressed.is_none() {
                pressed = Some(now);
            }
            if o.fire && fired.is_none() {
                fired = Some(now);
            }
        }
        let fired = fired.expect("it fires");
        if hip {
            assert_eq!(pressed, None, "{at_m} m: from the hip");
        } else {
            let pressed = pressed.expect("aimed");
            assert!(fired >= pressed + aim_in, "{at_m} m: {fired} {pressed}");
        }
    }
}

/// The heal habit: the field of `hit_in_a_duel_it_breaks_sight...`, the
/// bot west of the wall at (32, 28) with a target 23 m off. Returns the
/// reflex, the world and what the walk needs.
fn heal_duel(enemy_at: Vec3, carried: Carried) -> (Reflex, PlaceView, MatchView, Memory, Rng) {
    let mut me = body(0, 0, Vec3::new(32.0, 0.0, 28.0), 0.0);
    me.carried = carried;
    let view = view_of(vec![me.clone(), body(1, 1, enemy_at, 0.0)]);
    (Reflex::default(), me, view, Memory::default(), Rng::new(8))
}

fn wish(reach_m: f32) -> HealWish {
    HealWish {
        key: key::QUICK[0],
        reach_m,
        enemy_m: 10.0,
    }
}

#[test]
fn a_heal_wish_presses_the_key_once_beside_everything_else_the_bot_does() {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let enemy_at = Vec3::new(55.0, 0.0, 30.0);
    let aim = AimTuning::default();
    let run = |wished: bool| {
        let (mut reflex, me, view, mut memory, mut rng) = heal_duel(enemy_at, Carried::Nothing);
        let sit = Situation {
            tactics: Some(&tactics),
            side: Some(0),
            ..Situation::of(&view)
        };
        for now in [1_000, 1_300] {
            sense(&mut memory, &[percept(1, enemy_at, now, Source::Seen)], now);
            reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
        }
        let mut out = Vec::new();
        for now in [1_350, 1_400, 1_450] {
            reflex.set_heal(wished.then(|| wish(7.0)).filter(|_| now == 1_350));
            out.push(reflex.tick(&me, &view, &memory, now, true, &aim, 0.5, &mut rng));
        }
        (out, reflex.heal.heal_presses)
    };
    let (with, presses) = run(true);
    let (without, none) = run(false);
    assert_eq!((presses, none), (1, 0));
    // The key once, in the tick asked, and nothing else differs: the fire, the sights, the legs, the other keys.
    assert_eq!(with[0].keys & key::QUICK[0], key::QUICK[0]);
    assert_eq!(with[1].keys & key::QUICK[0], 0);
    assert_eq!(with[2].keys & key::QUICK[0], 0);
    for (a, b) in with.iter().zip(&without) {
        assert_eq!(a.keys & !key::QUICK[0], b.keys, "no other key changes");
        assert_eq!((a.fire, a.legs, a.look_at), (b.fire, b.legs, b.look_at));
    }
}

/// No carrier walks off to heal. A battery's presses nothing either, for the key does nothing with full hands; the artefact's heals on
/// his way.
#[test]
fn a_carrier_walks_nowhere_to_heal_and_presses_if_its_hands_are_free() {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let enemy_at = Vec3::new(55.0, 0.0, 30.0);
    let aim = AimTuning::default();
    for (carried, presses) in [(Carried::Battery(0), 0), (Carried::Artefact, 1)] {
        let (mut reflex, me, view, mut memory, mut rng) = heal_duel(enemy_at, carried);
        let sit = Situation {
            tactics: Some(&tactics),
            side: Some(0),
            ..Situation::of(&view)
        };
        for now in [1_000, 1_300] {
            sense(&mut memory, &[percept(1, enemy_at, now, Source::Seen)], now);
            reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
        }
        reflex.set_heal(Some(wish(7.0)));
        let o = reflex.tick(&me, &view, &memory, 1_350, true, &aim, 0.5, &mut rng);
        assert_eq!(o.keys & key::QUICK[0] != 0, presses == 1, "{carried:?}");
        assert_eq!(reflex.heal.heal_presses, presses, "{carried:?}");
        reflex.think_with(&me, &sit, &memory, 1_600, &aim, 0.5, &mut rng);
        assert_eq!(reflex.heal.heal_walks, 0, "{carried:?}");
    }
}

#[test]
fn in_a_duel_it_walks_to_cover_within_the_items_delay_and_not_when_it_should_not() {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let enemy_at = Vec3::new(55.0, 0.0, 30.0);
    let aim = AimTuning::default();
    // Press, then the next think: the reflex's own cover search, within the reach, the key not blocked by it.
    let walk = |reach_m: f32, enemy_at: Vec3, think_at: u32| {
        let (mut reflex, mut me, view, mut memory, mut rng) = heal_duel(enemy_at, Carried::Nothing);
        me.feet = Vec3::new(32.0, 0.0, 28.0);
        let sit = Situation {
            tactics: Some(&tactics),
            side: Some(0),
            ..Situation::of(&view)
        };
        for now in [1_000, 1_300] {
            sense(&mut memory, &[percept(1, enemy_at, now, Source::Seen)], now);
            reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
        }
        reflex.set_heal(Some(wish(reach_m)));
        let pressed = reflex.tick(&me, &view, &memory, 1_350, true, &aim, 0.5, &mut rng);
        assert_eq!(pressed.keys & key::QUICK[0], key::QUICK[0]);
        sense(&mut memory, &[percept(1, enemy_at, think_at, Source::Seen)], think_at);
        reflex.think_with(&me, &sit, &memory, think_at, &aim, 0.5, &mut rng);
        let o = reflex.tick(&me, &view, &memory, think_at + 50, true, &aim, 0.5, &mut rng);
        (o.legs, reflex.heal.heal_walks, me.feet, reflex.heal_note())
    };
    let (legs, walks, from, note) = walk(7.0, enemy_at, 1_600);
    let legs = legs.expect("walks to cover");
    assert_eq!((legs.why, walks), (LegsWhy::BreakSight, 1));
    let d = legs.at.distance_xz(from);
    assert!((2.0..=7.5).contains(&d), "{d}");
    // The note: walked, the nearest known enemy 23 m off, the spot's distance.
    let note = note.expect("a note");
    assert_eq!(note.why, HealWhy::Walked);
    assert!((note.enemy_m.unwrap() - 23.4).abs() < 0.5, "{note:?}");
    assert!((note.cover_m.unwrap() - d).abs() < 1e-3, "{note:?}");
    let eye = |p: Vec3| p + Vec3::new(0.0, 1.6, 0.0);
    assert!(!tactics.sees(eye(enemy_at), eye(legs.at)), "{:?}", legs.at);
    // A known enemy within 10 m: no walk (it fights on). The wall's west end is 15 m from him; this one 6 m.
    let near = Vec3::new(38.0, 0.0, 30.0);
    assert!(walk(7.0, near, 1_600).0.is_none_or(|l| l.why != LegsWhy::BreakSight));
    assert_eq!(walk(7.0, near, 1_600).1, 0);
    assert_eq!(walk(7.0, near, 1_600).3.map(|n| n.why), Some(HealWhy::EnemyNear));
    // A delay too short to walk to a spot 2 m off (a reach under the search's near edge), or a think too late.
    assert_eq!(walk(1.0, enemy_at, 1_600).1, 0);
    assert_eq!(walk(1.0, enemy_at, 1_600).3.map(|n| n.why), Some(HealWhy::ShortReach));
    assert_eq!(walk(7.0, enemy_at, 2_300).1, 0);
    assert_eq!(walk(7.0, enemy_at, 2_300).3.map(|n| n.why), Some(HealWhy::Late));
}

/// [fix-move] The sights-up pick: an enemy heard 20 m off whose place the eye sees is picked from the eye; one it does not see
/// is picked from the route's first corner when that corner is within the lead and sees him, never from a corner past the
/// lead or past [`SIGHTS_CORNERS`]; one past the window's `max_m` (or the weapon's reach) is not picked and costs no ray.
#[test]
fn the_sights_go_up_only_at_the_last_corner_of_a_heard_enemy_in_reach() {
    let heard_at = Vec3::new(0.0, 0.0, 20.0);
    let mut memory = Memory::default();
    sense(&mut memory, &[percept(1, heard_at, 5_000, Source::Heard)], 5_000);
    let feet = Vec3::new(0.0, 0.0, 0.0);
    let eye = Vec3::new(0.0, 1.6, 0.0);
    let window = SightsUpWindow::default();
    let lead = window.lead_m();
    assert!((lead - 1.558 * 3.71).abs() < 1e-4, "the lead {lead}");
    let pick = |corners: &[Vec3], seen_from: &dyn Fn(Vec3) -> bool, reach: f32, rays: &mut u32| {
        SightsUp::pick(&memory, eye, feet, corners, (window, reach, 6_000), 6_000, |from, to| {
            *rays += 1;
            assert!((to - (heard_at + Vec3::new(0.0, SIGHTS_CHEST_M, 0.0))).length() < 1e-4);
            seen_from(from)
        })
    };
    let mut rays = 0;
    let eye_sees = pick(&[], &|from| from == eye, 100.0, &mut rays).expect("in sight of the eye");
    assert_eq!((eye_sees.from, eye_sees.sensed, eye_sees.until), (SightsFrom::Eye, 5_000, 11_000));
    assert_eq!(rays, 1);
    // Hidden from the eye; the first corner (3 m on) sees him.
    let corner = Vec3::new(3.0, 0.0, 0.0);
    let corner_eye = corner + Vec3::new(0.0, 1.6, 0.0);
    let sees_corner = |from: Vec3| (from - corner_eye).length() < 1e-4;
    let mut rays = 0;
    let at_corner = pick(&[corner, Vec3::new(3.0, 0.0, 9.0)], &sees_corner, 100.0, &mut rays).expect("from the corner");
    assert_eq!((at_corner.from, rays), (SightsFrom::Corner, 2));
    // The same corner past the lead, or third in line: no sights up.
    let far = Vec3::new(lead + 0.5, 0.0, 0.0);
    let far_eye = far + Vec3::new(0.0, 1.6, 0.0);
    assert!(pick(&[far], &|from| (from - far_eye).length() < 1e-4, 100.0, &mut 0).is_none(), "past the lead");
    let near = |x: f32| Vec3::new(x, 0.0, 0.0);
    let third = near(2.0) + Vec3::new(0.0, 1.6, 0.0);
    assert!(pick(&[near(0.5), near(1.0), near(2.0)], &|from| (from - third).length() < 1e-4, 100.0, &mut 0).is_none(), "the third corner");
    // Past the window's distance (20 m heard, 15 m reach) nothing is cast.
    let mut rays = 0;
    assert!(pick(&[corner], &|_| true, 15.0, &mut rays).is_none() && rays == 0, "past the weapon's reach");
    let mut memory_far = Memory::default();
    sense(&mut memory_far, &[percept(1, Vec3::new(0.0, 0.0, window.max_m + 1.0), 5_000, Source::Heard)], 5_000);
    let mut rays = 0;
    let far_pick = SightsUp::pick(&memory_far, eye, feet, &[], (window, 200.0, 6_000), 6_000, |_, _| {
        rays += 1;
        true
    });
    assert!(far_pick.is_none() && rays == 0, "past max_m");
}

/// [fix-move] The reflex holds the aim key at the picked enemy with no target seen (on, not carrying, within the pick's time),
/// and lets go of every quiet look and of the key while the driver says a riser or a jump is close ahead.
#[test]
fn the_sights_up_aim_yields_to_a_riser_or_a_jump_ahead() {
    let me = body(0, 0, Vec3::new(0.0, 0.0, 0.0), 0.0);
    let heard_at = Vec3::new(0.0, 0.0, 20.0);
    let view = view_of(vec![me.clone(), body(1, 1, heard_at, 0.0)]);
    let aim = AimTuning { combat: CombatTuning { grenades: 0, ..CombatTuning::default() }, ..AimTuning::default() };
    let pick = SightsUp { at: heard_at, sensed: 5_000, until: 11_000, from: SightsFrom::Corner };
    let look = |aim: &AimTuning, why: Option<SightsYield>, now: u32| {
        let mut memory = Memory::default();
        sense(&mut memory, &[percept(1, heard_at, 5_000, Source::Heard)], 5_000);
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(7);
        reflex.think_with(&me, &Situation::of(&view), &memory, now, aim, 0.5, &mut rng);
        reflex.set_sights_up(Some(pick));
        reflex.set_sights_yield(why);
        reflex.tick(&me, &view, &memory, now, true, aim, 0.5, &mut rng)
    };
    let o = look(&aim, None, 7_000);
    assert!(o.keys & key::AIM != 0 && !o.fire, "{o:?}");
    assert_eq!(o.heard_aim, Some((heard_at, 5_000)));
    assert!(o.look_at.is_some_and(|at| at.distance_xz(heard_at) < 0.01), "{o:?}");
    for why in [SightsYield::Riser, SightsYield::Jump] {
        let o = look(&aim, Some(why), 7_000);
        assert!(o.keys & key::AIM == 0 && o.look_at.is_none() && o.heard_aim.is_none(), "{why:?}: {o:?}");
    }
    assert!(look(&aim, None, 11_001).keys & key::AIM == 0, "past the track's time");
}

/// [Gap 3] A support kit's reflex (the AK-74U, 30 a magazine) with `rounds` in the magazine and `spare` to load, its
/// ledger kept at each 50 ms tick from 1,000 to `to`.
fn gun_ledger(rounds: u32, spare: u32) -> Reflex {
    let mut r = Reflex::armed(Arms::of_test_role("support"));
    let load = r.hands().held_mut();
    load.rounds = rounds;
    load.spare = spare;
    r
}

fn keep_ticks(r: &mut Reflex, from: u32, to: u32) {
    let mut now = from;
    while now <= to {
        r.keys_sent(now, 0);
        now += 50;
    }
}

/// [Gap 3] The habit's reload counted at `now` (as [`Reflex::reload`] counts it): its end.
fn count_reload(r: &mut Reflex, now: u32) -> u32 {
    let load = r.hands().held_mut();
    let (left, magazine) = (load.rounds, load.gun.magazine);
    let ms = load.reload(now);
    r.gun.busy_until = now + ms;
    r.gating.busy_why = gate::RELOAD;
    r.gun.reload_note = Some(ReloadNote { at: now, until: now + ms, why: ReloadWhy::Empty, left, magazine });
    now + ms
}

fn gun_at(at: u32, state: GunAt, magazine: u32, spare: Option<u32>) -> GunWorld {
    GunWorld { at, kit: 0, slot: 7, state, rounds: magazine, spare, pressure: None }
}

/// A Saloon kit's reflex: a rifle of `rounds` and `spare`, the pistol beside it whole.
fn with_a_pistol(rounds: u32, spare: u32) -> Reflex {
    let support = Arms::of_test_role("support").unwrap();
    let pistol = super::super::guns::gun("tt_33").unwrap();
    let mut r = Reflex::armed(Some(Box::leak(Box::new(Arms { pistol: Some((pistol, 24)), ..*support }))));
    let load = r.hands().held_mut();
    (load.rounds, load.spare) = (rounds, spare);
    r
}

fn pistol_at(at: u32, state: GunAt, rounds: u32, spare: Option<u32>) -> GunWorld {
    GunWorld { slot: 10, ..gun_at(at, state, rounds, spare) }
}

/// The key of the change to the pistol the client did not take: a world shows weapon 1 idle in its hands, so the ledger has it
/// back in hand, empty, and the habit presses the key again.
#[test]
fn a_change_to_the_pistol_the_client_did_not_take_is_undone() {
    let c = CombatTuning::default();
    let mut r = with_a_pistol(0, 0);
    keep_ticks(&mut r, 1_000, 1_000);
    assert_eq!(r.reload(false, 1_050, &c), key::WEAPON_2);
    keep_ticks(&mut r, 1_050, 1_500);
    assert_eq!(r.held_gun().item, "tt_33");
    r.gun_world(gun_at(1_000, GunAt::Idle, 0, None));
    assert!(r.hands().pistol_out, "a world of before the key says nothing of it");
    r.gun_world(gun_at(1_400, GunAt::Busy, 0, None));
    assert!(r.hands().pistol_out, "a clip under way");
    r.gun_world(gun_at(1_400, GunAt::Idle, 0, None));
    assert_eq!((r.hands().pistol_out, r.held_gun().item), (false, "ak_74u"));
    assert_eq!(r.reload(false, 1_550, &c), key::WEAPON_2, "the habit's key again");
}

/// With the pistol in hand on both sides the worlds put its count right, as weapon 1's; a pistol the ledger had put away is in
/// hand when the world shows it; a bot with no pistol keeps its weapon.
#[test]
fn the_pistol_in_hand_goes_by_the_worlds_count() {
    let mut r = with_a_pistol(0, 0);
    r.hands().pistol_out = true;
    keep_ticks(&mut r, 1_000, 1_200);
    r.gun_world(pistol_at(1_100, GunAt::Idle, 5, Some(9)));
    let held = *r.hands().held();
    assert_eq!((held.gun.item, held.rounds, held.spare), ("tt_33", 5, 9));
    assert_eq!((r.hands().primary.rounds, r.hands().primary.spare), (0, 0), "weapon 1's is its own");

    let mut r = with_a_pistol(12, 30);
    keep_ticks(&mut r, 1_000, 1_200);
    r.gun_world(pistol_at(1_100, GunAt::Idle, 6, Some(8)));
    let held = *r.hands().held();
    assert_eq!((held.gun.item, held.rounds, held.spare), ("tt_33", 6, 8));
    assert_eq!((r.hands().primary.rounds, r.hands().primary.spare), (12, 30));

    let mut r = gun_ledger(12, 30);
    keep_ticks(&mut r, 1_000, 1_200);
    r.gun_world(pistol_at(1_100, GunAt::Idle, 6, Some(8)));
    assert_eq!((r.held_gun().item, r.left()), ("ak_74u", 42));
}

/// [Gap 3] The weapon state's index in the cook's order: idle 2, reload 3, any other a clip under way.
#[test]
fn the_weapon_states_index_is_read_in_the_cooks_order() {
    let states: Vec<GunAt> = (0..8).map(GunAt::of_index).collect();
    assert_eq!(
        states,
        [
            GunAt::Busy,
            GunAt::Busy,
            GunAt::Idle,
            GunAt::Reloading,
            GunAt::Busy,
            GunAt::Busy,
            GunAt::Busy,
            GunAt::Busy
        ]
    );
}

/// [Gap 3, F7] An idle weapon's world puts the ledger right by the difference at its own tick: shots the ledger
/// counted after the world stay counted.
#[test]
fn an_idle_world_puts_the_magazine_right_at_its_tick() {
    let mut r = gun_ledger(30, 60);
    keep_ticks(&mut r, 1_000, 1_000);
    r.hands().held_mut().rounds = 20;
    keep_ticks(&mut r, 1_050, 1_200);
    r.hands().held_mut().rounds = 15;
    keep_ticks(&mut r, 1_250, 1_400);
    // The client had 22 in it at 1,100 (the ledger: 20) and 63 rounds to load (60).
    r.gun_world(gun_at(1_100, GunAt::Idle, 22, Some(63)));
    let held = *r.hands().held();
    assert_eq!((held.rounds, held.spare), (17, 63));
    let reads = r.gun_reads();
    assert_eq!((reads.read, reads.rounds_off, reads.rounds_moved, reads.spare_off), (1, 1, 2, 1));
    // The same world again finds nothing to put right.
    r.gun_world(gun_at(1_100, GunAt::Idle, 22, Some(63)));
    assert_eq!(r.hands().held().rounds, 17);
    // Never past the magazine nor under 0.
    r.gun_world(gun_at(1_200, GunAt::Idle, 30, Some(63)));
    assert_eq!(r.hands().held().rounds, 25);
    r.gun_world(gun_at(1_300, GunAt::Idle, 0, Some(63)));
    assert_eq!(r.hands().held().rounds, 0);
}

/// [Gap 3, F7] A reload whose key the client never took (the world idle, its magazine as before): the rounds and the
/// ammo go back, the weapon is free, and the habit has an empty weapon to reload.
#[test]
fn a_reload_the_client_never_began_is_undone() {
    let mut r = gun_ledger(0, 60);
    keep_ticks(&mut r, 1_000, 1_000);
    let end = count_reload(&mut r, 1_050);
    keep_ticks(&mut r, 1_050, 1_500);
    assert!(end > 1_500, "the table's reload still runs");
    r.gun_world(gun_at(1_300, GunAt::Idle, 0, Some(60)));
    let held = *r.hands().held();
    assert_eq!((held.rounds, held.spare), (0, 60));
    assert!(r.gun.busy_until <= 1_500 && held.needs_reload());
    assert_eq!(r.gun.reload_note.map(|n| n.until), Some(1_050));
    assert_eq!(r.gun_reads().reload_lost, 1);
}

/// [Gap 3] A reload the world shows over with the magazine full, before the table's end: the weapon is free from the
/// world's time.
#[test]
fn a_reload_the_client_ended_sooner_frees_the_weapon() {
    let mut r = gun_ledger(0, 60);
    keep_ticks(&mut r, 1_000, 1_000);
    count_reload(&mut r, 1_050);
    keep_ticks(&mut r, 1_050, 1_500);
    r.gun_world(gun_at(1_400, GunAt::Idle, 30, Some(30)));
    let held = *r.hands().held();
    assert_eq!((held.rounds, held.spare, r.gun.busy_until), (30, 30, 1_400));
    assert_eq!(r.gun_reads().reload_ended, 1);
    // A reload the world shows under way while the ledger counts it: left to the ledger.
    let mut r = gun_ledger(0, 60);
    keep_ticks(&mut r, 1_000, 1_000);
    let end = count_reload(&mut r, 1_050);
    keep_ticks(&mut r, 1_050, 1_500);
    r.gun_world(gun_at(1_300, GunAt::Reloading, 0, Some(60)));
    assert_eq!((r.hands().held().rounds, r.gun.busy_until), (30, end));
}

/// [Gap 3] The client reloading on its own (the ledger counted 2 rounds left): counted from the world's magazine and
/// ammo, begun at the world's time; no shot until its end.
#[test]
fn a_reload_the_ledger_did_not_count_is_counted_from_the_world() {
    let mut r = gun_ledger(2, 60);
    keep_ticks(&mut r, 1_000, 1_200);
    r.gun.emptied = Some(1_250);
    r.gun_world(gun_at(1_100, GunAt::Reloading, 0, Some(60)));
    let held = *r.hands().held();
    let ms = held.gun.reload_ms(0, 30);
    assert_eq!((held.rounds, held.spare, r.gun.busy_until, r.gating.busy_why), (30, 30, 1_100 + ms, gate::RELOAD));
    assert_eq!(r.gun.emptied, None, "no second reload at the clip's end");
    assert_eq!(r.gun_reads().reload_found, 1);
}

/// [Gap 3] A chamber gun holds a magazine and a round on top (capacity + 1, 0x2E39D0): the ledger holds at most a
/// magazine, so a full world is read at a magazine and moves nothing; the round shows once the count falls under it.
#[test]
fn a_round_on_top_of_a_full_magazine_moves_nothing() {
    let mut r = gun_ledger(30, 60);
    keep_ticks(&mut r, 1_000, 1_200);
    r.gun_world(gun_at(1_100, GunAt::Idle, 31, Some(60)));
    assert_eq!((r.hands().held().rounds, r.gun_reads().rounds_off), (30, 0));
    r.hands().held_mut().rounds = 0;
    keep_ticks(&mut r, 1_250, 1_400);
    r.gun_world(gun_at(1_300, GunAt::Idle, 1, Some(60)));
    assert_eq!(r.hands().held().rounds, 1, "the chambered round");
}

/// [Gap 7] Both hands broken: the aim is taken off, the trigger of a two-handed weapon too (its counted rounds given
/// back), and it neither reloads nor throws a smoke; mended, all as before.
#[test]
fn both_hands_broken_refuse_aim_fire_reload_and_throws() {
    use super::super::hands::Hands;
    let c = CombatTuning::default();
    let mut r = gun_ledger(0, 60);
    r.moment.last_tick = Some(1_000);
    r.smoke.smoke_key = Some(key::GRENADE);
    assert!(r.can_smoke());
    r.set_hands(Hands::Broken { until: 5_000 });
    assert!(!r.can_smoke(), "no throw");
    assert_eq!(r.reload(false, 1_000, &c), 0, "the AK-74U does not reload");
    r.hands().held_mut().rounds = 10;
    r.shots.fired = (1_000, 2);
    r.hands().held_mut().rounds = 8;
    let mut over = Override { fire: true, keys: key::AIM | key::FORWARD, ..Override::default() };
    r.hands_gate(&mut over, 1_000);
    assert_eq!((over.fire, over.keys), (false, key::FORWARD));
    assert_eq!((r.hands().held().rounds, r.hands_gated()), (10, 1), "the counted rounds back");
    // Mended at 5 s: nothing taken off; the reload goes.
    let mut over = Override { fire: true, keys: key::AIM, ..Override::default() };
    r.hands_gate(&mut over, 5_000);
    assert_eq!((over.fire, over.keys), (true, key::AIM));
    r.hands().held_mut().rounds = 0;
    assert_eq!(r.reload(false, 5_000, &c), key::RELOAD);
}

/// [Gap 8] A target a hit cannot hurt gets no shot until his protection ends (its counted rounds given back).
#[test]
fn no_shot_goes_at_a_protected_target() {
    let mut r = gun_ledger(10, 60);
    r.engage.target = Some(1);
    r.set_protected(vec![(1, 16_001), (2, 3_000)]);
    r.shots.fired = (16_000, 1);
    r.hands().held_mut().rounds = 9;
    let mut over = Override { fire: true, ..Override::default() };
    r.protection_gate(&mut over, 16_000);
    assert_eq!((over.fire, r.hands().held().rounds, r.protected_held()), (false, 10, 1));
    let mut over = Override { fire: true, ..Override::default() };
    r.protection_gate(&mut over, 16_001);
    assert!(over.fire, "the protection's end");
    assert!(!r.unhurtable(2, 3_000) && r.unhurtable(2, 2_999) && !r.unhurtable(3, 0));
}

/// [Gap 3] A world with a clip under way says nothing; one older than every kept tick is not read.
#[test]
fn a_busy_or_too_old_world_is_not_read() {
    let mut r = gun_ledger(20, 60);
    keep_ticks(&mut r, 1_000, 1_200);
    r.gun_world(gun_at(1_100, GunAt::Busy, 5, Some(5)));
    r.gun_world(gun_at(900, GunAt::Idle, 5, Some(5)));
    let held = *r.hands().held();
    assert_eq!((held.rounds, held.spare), (20, 60));
    assert_eq!((r.gun_reads().read, r.gun_reads().unkept), (0, 1));
}

#[test]
fn heal_press_is_held_off_during_active_smoke_throw() {
    use crate::v026g::bots::plays::heal;
    use crate::v026g::bots::smoke::{PlacedBy, SmokeAim, SmokeLine, SmokePlan, SmokeUse};
    let mut r = Reflex::default();
    let me = body(0, 0, Vec3::ZERO, 0.0);
    r.set_heal(Some(heal::Wish {
        key: key::QUICK[0],
        reach_m: 4.0,
        enemy_m: 12.0,
    }));
    let at = Vec3::new(0.0, 0.0, 10.0);
    r.smoke.smoke_throw = Some(SmokeThrowing {
        plan: SmokePlan {
            at,
            aim: SmokeAim { yaw: 0.0, pitch: 0.0, rest: at },
            for_use: SmokeUse::CrossLane,
            covers_m: 6.0,
            line: SmokeLine { eye: Vec3::new(0.0, 1.5, 20.0), target: Vec3::new(0.0, 1.3, 0.0), crossing: Vec3::ZERO },
            placed_by: PlacedBy::Between,
        },
        key: key::QUICK[2],
        started: 800,
        phase: SmokePhase::Held(900),
        wait: None,
    });
    let mut over = Override { keys: key::QUICK[2], ..Override::default() };
    r.heal_press(&mut over, &me, 1_000);
    assert_eq!(over.keys & key::QUICK[0], 0, "must not OR drug key during smoke throw");
}

#[test]
fn grenade_roll_and_throwing_respect_carrier_smoke_reload_and_broken_hands() {
    use super::super::hands::Hands;
    let aim = AimTuning::default();
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let enemy = body(1, 1, Vec3::new(0.0, 0.0, 15.0), 0.0);
    let view = view_of(vec![me.clone(), enemy]);
    let memory = Memory::default();
    let mut rng = Rng::new(7);
    // Battery carrier: grenade_roll skips.
    let mut r = Reflex::default();
    me.carried = Carried::Battery(0);
    let look = ThinkView { me: &me, sit: &Situation::of(&view), memory: &memory, now: 1_000 };
    r.grenade_roll(look, &aim, &mut rng);
    assert_eq!(r.grenades.grenade_stats.thinks, 0, "carrier skipped before roll");
    // Mid-reload: grenade_roll skips.
    me.carried = Carried::Nothing;
    r.gun.busy_until = 2_000;
    let look = ThinkView { me: &me, sit: &Situation::of(&view), memory: &memory, now: 1_000 };
    r.grenade_roll(look, &aim, &mut rng);
    assert_eq!(r.grenades.grenade_stats.thinks, 0, "reloading skipped before roll");
    // Broken hands while turning before press cancels throwing().
    r.gun.busy_until = 0;
    r.set_hands(Hands::Broken { until: 5_000 });
    let throw = Throw {
        at: Vec3::new(0.0, 0.0, 15.0),
        started: 500,
        hold_ms: 0,
        pressed: None,
        error: (0.0, 0.0),
        released: false,
        pitch: None,
        pick: ArcPick::Flat,
        source: PlaceSource::Spot,
        spot: None,
        push_safe: true,
        stand: false,
        step: None,
    };
    r.grenades.throw = Some(throw);
    assert!(r.throwing(throw, TickView { me: &me, view: &view, memory: &memory, now: 1_000 }, &aim.combat, 0.5, 0.5).is_none());
    assert!(r.grenades.throw.is_none(), "broken hands before press cancels throw");
}

/// A reload is weighed once, when it comes: after a later sound too, for a man's input brings his sound as late as his ping.
#[test]
fn a_reload_that_comes_after_a_later_sound_is_punished_once() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let c = CombatTuning { punish_chance: 1.0, ..CombatTuning::default() };
    let at = Vec3::new(0.0, 0.0, 6.0);
    let mut view = view_of(vec![me.clone(), body(1, 1, at, 0.0), body(2, 0, at, 0.0)]);
    let mut memory = Memory::default();
    sense(&mut memory, &[percept(1, at, 1_400, Source::Heard)], 1_400);
    let mut reflex = Reflex::default();
    reflex.maneuver.duel_until = 3_000;
    let mut pushes = |view: &MatchView, now: u32| {
        reflex.maneuver.push = None;
        reflex.punish(ThinkView { me: &me, sit: &Situation::of(view), memory: &memory, now }, &c, &mut Rng::new(1));
        reflex.maneuver.push.is_some()
    };
    view.sounds.push(Sound { from: 2, kind: SoundKind::Switch, at, time: 1_450, reach_m: None });
    assert!(!pushes(&view, 1_450), "a mate's");
    view.sounds.push(Sound { from: 1, kind: SoundKind::Reload, at, time: 1_400, reach_m: None });
    assert_eq!([1_500, 1_550].map(|now| pushes(&view, now)), [true, false]);
}

#[test]
fn punish_heard_enforces_heard_source_and_3d_reload_cull() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let aim = AimTuning {
        combat: CombatTuning { punish_chance: 1.0, ..CombatTuning::default() },
        ..AimTuning::default()
    };
    // Reload at 11 m (past RELOAD_CULL_M = 9 m, inside old 12.5 m punish_heard_m): no punish.
    let far_at = Vec3::new(0.0, 0.0, 11.0);
    let mut view = view_of(vec![me.clone(), body(1, 1, far_at, 0.0)]);
    view.sounds.push(Sound { from: 1, kind: SoundKind::Reload, at: far_at, time: 1_400, reach_m: None });
    let mut memory = Memory::default();
    sense(&mut memory, &[percept(1, far_at, 1_400, Source::Heard)], 1_400);
    let mut r = Reflex::default();
    r.maneuver.duel_until = 3_000;
    r.punish(ThinkView { me: &me, sit: &Situation::of(&view), memory: &memory, now: 1_450 }, &aim.combat, &mut Rng::new(1));
    assert!(r.maneuver.push.is_none(), "11 m exceeds RELOAD_CULL_M = 9 m");

    // Reload at 6 m with Source::Told (not Heard): no punish.
    let near_at = Vec3::new(0.0, 0.0, 6.0);
    let mut view = view_of(vec![me.clone(), body(1, 1, near_at, 0.0)]);
    view.sounds.push(Sound { from: 1, kind: SoundKind::Reload, at: near_at, time: 1_400, reach_m: None });
    let mut memory = Memory::default();
    sense(&mut memory, &[percept(1, near_at, 1_400, Source::Told { by: 2 })], 1_400);
    let mut r = Reflex::default();
    r.maneuver.duel_until = 3_000;
    r.punish(ThinkView { me: &me, sit: &Situation::of(&view), memory: &memory, now: 1_450 }, &aim.combat, &mut Rng::new(1));
    assert!(r.maneuver.push.is_none(), "Told track must not trigger heard punish");

    // Reload at 6 m with Source::Heard: punishes.
    let mut memory = Memory::default();
    sense(&mut memory, &[percept(1, near_at, 1_400, Source::Heard)], 1_400);
    let mut r = Reflex::default();
    r.maneuver.duel_until = 3_000;
    r.punish(ThinkView { me: &me, sit: &Situation::of(&view), memory: &memory, now: 1_450 }, &aim.combat, &mut Rng::new(1));
    assert!(r.maneuver.push.is_some_and(|p| p.why == LegsWhy::Punish), "6 m Heard reload punishes");
}

#[test]
fn fire_through_skips_while_busy_or_reloading() {
    let mut r = gun_ledger(10, 60);
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone()]);
    let aim = AimTuning::default();
    let mut rng = Rng::new(1);
    r.gun.busy_until = 2_000;
    assert!(r.fire_through((&me, &view), 1_500, true, (&aim, 0.5), (None, 0, false), &mut rng).is_none());
    r.gun.busy_until = 0;
    assert!(r.fire_through((&me, &view), 1_500, true, (&aim, 0.5), (None, key::RELOAD, false), &mut rng).is_none());
}

#[test]
fn cover_hiding_disables_run_and_widens_within_m_after_arrival() {
    let mut r = Reflex::default();
    let at = Vec3::new(10.0, 0.0, 5.0);
    // En route to cover: sprints with 0.8 m arrival threshold.
    r.maneuver.cover = Cover::Hiding {
        at,
        enemy: Vec3::new(25.0, 0.0, 5.0),
        started: 1_000,
        arrived: None,
        wait_ms: 2_000,
        repeek: true,
    };
    let en_route = r.legs(Vec3::ZERO, 1_200).expect("en route legs");
    assert!(en_route.run);
    assert_eq!(en_route.within_m, 0.8);
    assert_eq!(en_route.why, LegsWhy::BreakSight);

    // Arrived in cover: stops running (keeps ADS/return-fire ready) and matches 1.2 m arrival threshold.
    r.maneuver.cover = Cover::Hiding {
        at,
        enemy: Vec3::new(25.0, 0.0, 5.0),
        started: 1_000,
        arrived: Some(1_500),
        wait_ms: 2_000,
        repeek: true,
    };
    let arrived = r.legs(Vec3::ZERO, 1_600).expect("arrived legs");
    assert!(!arrived.run);
    assert_eq!(arrived.within_m, 1.2);
    assert_eq!(arrived.why, LegsWhy::BreakSight);
}

#[test]
fn crouch_fire_roll_vetoed_behind_low_cover_and_clears_immediately_when_hidden() {
    // Low 1.25 m wall at z = 2.0: blocks crouched eye (~1.04 m) to chest (~1.22 m),
    // while standing eye (~1.46 m) sees right over it.
    let low_wall = [
        [Vec3::new(-10.0, 0.0, 2.0), Vec3::new(10.0, 0.0, 2.0), Vec3::new(10.0, 1.25, 2.0)],
        [Vec3::new(-10.0, 0.0, 2.0), Vec3::new(10.0, 1.25, 2.0), Vec3::new(-10.0, 1.25, 2.0)],
    ];
    let world = floor_and(&low_wall);
    let tactics = Tactics::new(world.clone(), 1.0);
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let enemy_at = Vec3::new(0.0, 0.0, 15.0);
    let enemy = body(1, 1, enemy_at, 0.0);
    let view = view_of(vec![me.clone(), enemy]);
    let mut aim = AimTuning::default();
    aim.combat.fire.crouch_auto = 1.0;
    aim.combat.fire.crouch_other = 1.0;
    aim.combat.sniper_crouch_chance = 1.0;
    let sit = Situation {
        tactics: Some(&tactics),
        ..Situation::of(&view)
    };
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(4);
    for now in [1_000, 1_300] {
        sense(&mut memory, &[percept(1, enemy_at, now, Source::Seen)], now);
        reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
    }
    assert_eq!(reflex.target(), Some(1));
    assert!(!reflex.footwork.crouch_fire, "crouched eye blocked by 1.25 m wall must veto crouch_fire roll");

    // Now force crouch_fire = true with the bot crouched behind a 1.8 m wall so Aim::Hidden triggers:
    // must clear crouch_fire immediately on that very tick (no 250 ms blind wait).
    let tall_wall = [
        [Vec3::new(-10.0, 0.0, 2.0), Vec3::new(10.0, 0.0, 2.0), Vec3::new(10.0, 1.8, 2.0)],
        [Vec3::new(-10.0, 0.0, 2.0), Vec3::new(10.0, 1.8, 2.0), Vec3::new(-10.0, 1.8, 2.0)],
    ];
    let tall_world = floor_and(&tall_wall);
    me.keys = key::CROUCH;
    reflex.footwork.crouch_fire = true;
    reflex.look(&me, &view, &tall_world, &mut memory, &SenseTuning::default(), 1_350);
    let o = reflex.tick(&me, &view, &memory, 1_350, true, &aim, 0.5, &mut rng);
    assert!(!reflex.footwork.crouch_fire, "crouch_fire must clear immediately when crouched eye sees no body");
    assert_eq!(o.keys & key::CROUCH, 0, "must not hold CROUCH once crouch_fire cleared");
    if let Some(legs) = o.legs {
        assert!(!legs.crouch, "stand legs must not keep crouch pinned after stand-up");
    }
}

#[test]
fn hit_source_enemy_only_ignores_anomaly_health_drop_and_acts_on_enemy_hit() {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let enemy_at = Vec3::new(55.0, 0.0, 30.0);
    let mut me = body(0, 0, Vec3::new(32.0, 0.0, 28.0), 0.0);
    let view = view_of(vec![me.clone(), body(1, 1, enemy_at, 0.0)]);
    let aim = AimTuning::default();
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(12);
    let sit_none = Situation {
        tactics: Some(&tactics),
        side: Some(0),
        hit_source: HitSource::EnemyOnly { enemy_hit_ms: None },
        ..Situation::of(&view)
    };
    for now in [1_000, 1_300] {
        sense(&mut memory, &[percept(1, enemy_at, now, Source::Seen)], now);
        reflex.think_with(&me, &sit_none, &memory, now, &aim, 0.5, &mut rng);
    }
    // Anomaly/zone health drop with no new enemy hit: must NOT set hit_at or Cover::Hiding.
    me.health = 0.6;
    sense(&mut memory, &[percept(1, enemy_at, 1_600, Source::Seen)], 1_600);
    reflex.think_with(&me, &sit_none, &memory, 1_600, &aim, 0.5, &mut rng);
    assert_eq!(reflex.hits.hit_at, None, "non-enemy health drop must not set hit_at");
    assert_eq!(reflex.cover_state(), "open", "non-enemy health drop must not trigger BreakSight");

    // Now an actual enemy combat hit arrives at 1_850 ms: triggers hit_at and BreakSight.
    let sit_enemy = Situation {
        hit_source: HitSource::EnemyOnly { enemy_hit_ms: Some(1_850) },
        ..sit_none
    };
    sense(&mut memory, &[percept(1, enemy_at, 1_900, Source::Seen)], 1_900);
    reflex.think_with(&me, &sit_enemy, &memory, 1_900, &aim, 0.5, &mut rng);
    assert_eq!(reflex.hits.hit_at, Some(1_900));
    assert_eq!(reflex.cover_state(), "hiding");
}

#[test]
fn bolt_action_acquires_beyond_80m_up_to_bolt_range() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let far_at = Vec3::new(0.0, 0.0, 102.0);
    let view = view_of(vec![me.clone(), body(1, 1, far_at, 0.0)]);
    let aim = AimTuning::default(); // range_m = 80.0, bolt_range_m = 120.0, range_floor_bolt_m = 105.0
    let mosin = guns::gun("mosin_nagant").unwrap();
    let bolt_arms: &'static Arms = Box::leak(Box::new(Arms {
        primary: (mosin, 40),
        pistol: None,
        reserve: 40,
    }));
    let mut memory = Memory::default();
    let mut bolt_reflex = Reflex::armed(Some(bolt_arms));
    let mut rifle_reflex = Reflex::default();
    let mut rng = Rng::new(15);
    for now in [1_000, 1_300] {
        sense(&mut memory, &[percept(1, far_at, now, Source::Seen)], now);
        bolt_reflex.think(&me, &memory, now, &aim, 1.0, &mut rng);
        rifle_reflex.think(&me, &memory, now, &aim, 1.0, &mut rng);
    }
    assert_eq!(bolt_reflex.target(), Some(1), "bolt rifle must acquire target at 102 m (<= 120 m)");
    assert_eq!(rifle_reflex.target(), None, "non-bolt rifle stays capped at 80 m");

    // Tick-level acquisition also honors bolt_range_m.
    let mut tick_bolt = Reflex::armed(Some(bolt_arms));
    let _ = tick_bolt.tick(&me, &view, &memory, 1_350, true, &aim, 1.0, &mut rng);
    assert_eq!(tick_bolt.target(), Some(1), "tick acquisition must also use bolt ceiling");
}

#[test]
fn in_range_enemy_preferred_over_unshootable_out_of_range_target() {
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let shotgun = guns::gun("mp_153").unwrap();
    let shotgun_arms: &'static Arms = Box::leak(Box::new(Arms {
        primary: (shotgun, 32),
        pistol: None,
        reserve: 32,
    }));
    let mut aim = AimTuning::default();
    aim.combat.range_floor_shotgun_m = 35.0;
    let sniper_at = Vec3::new(0.0, 0.0, 70.0); // within 80 m ceiling, outside 35 m shotgun range
    let close_at = Vec3::new(0.0, 0.0, 28.0);  // inside 35 m shotgun range
    let mut carrier_sniper = body(1, 1, sniper_at, 0.0);
    carrier_sniper.carried = Carried::Battery(0);
    let close_enemy = body(2, 1, close_at, 0.0);
    let view = view_of(vec![me.clone(), carrier_sniper, close_enemy]);
    let sit = Situation::of(&view);
    let mut memory = Memory::default();
    let mut reflex = Reflex::armed(Some(shotgun_arms));
    let mut rng = Rng::new(22);

    // Lock onto the 70 m enemy first while alone.
    for now in [1_000, 1_300] {
        sense(&mut memory, &[percept(1, sniper_at, now, Source::Seen)], now);
        reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
    }
    assert_eq!(reflex.target(), Some(1));

    // Now a shootable 28 m enemy appears: once noticed, must switch over the unshootable 70 m target.
    for now in [1_400, 1_700] {
        sense(
            &mut memory,
            &[
                percept(1, sniper_at, now, Source::Seen),
                percept(2, close_at, now, Source::Seen),
            ],
            now,
        );
        reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
    }
    assert_eq!(reflex.target(), Some(2), "shootable 28 m enemy must beat unshootable 70 m target");
    // Verify presses_more prefers in-range over out-of-range.
    let kept_70 = memory.seen(1, 1_700, 1_700).unwrap();
    let near_28 = memory.seen(2, 1_700, 1_700).unwrap();
    assert!(presses_more(&me, &kept_70, &near_28, 35.0, &aim.combat));
    assert!(!presses_more(&me, &near_28, &kept_70, 35.0, &aim.combat));

    // Fresh choose with both visible: picks the shootable 28 m enemy.
    let mut fresh = Reflex::armed(Some(shotgun_arms));
    fresh.think_with(&me, &sit, &memory, 1_700, &aim, 0.5, &mut rng);
    assert_eq!(fresh.target(), Some(2), "choose must prefer in-range enemy over out-of-range carrier");
}

#[test]
fn fire_through_skips_when_target_lost_to_smoke() {
    let mut r = gun_ledger(10, 60);
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone()]);
    let aim = AimTuning::default();
    let mut rng = Rng::new(1);
    r.smoke.smoke_lost = true;
    assert!(
        r.fire_through((&me, &view), 1_500, true, (&aim, 0.5), (None, 0, false), &mut rng).is_none(),
        "fire_through must not fire blindly when sight was lost to smoke"
    );
}

#[test]
fn outranged_by_retains_sensed_posture_for_5s_and_expires_after() {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let me = body(0, 0, Vec3::new(24.0, 0.0, 30.0), 0.0);
    let enemy_at = Vec3::new(70.0, 0.0, 30.0);
    let mut sniper = body(1, 1, enemy_at, 0.0);
    sniper.keys = key::CROUCH;
    let mut view = view_of(vec![me.clone(), sniper]);
    view.clock = 2_000;
    let weapons = [Some(WeaponKind::Smg), Some(WeaponKind::Sniper)];
    let aim = AimTuning::default();
    let mut memory = Memory::default();
    let mut reflex = Reflex::default();
    let mut rng = Rng::new(31);
    let sit = Situation {
        tactics: Some(&tactics),
        side: Some(0),
        weapon: Some(WeaponKind::Smg),
        weapons: &weapons,
        ..Situation::of(&view)
    };
    for now in [1_700, 2_000] {
        sense(&mut memory, &[percept(1, enemy_at, now, Source::Seen)], now);
        reflex.think_with(&me, &sit, &memory, now, &aim, 0.5, &mut rng);
    }
    let first = reflex.outranged_by().expect("outranged sniper recorded");
    assert_eq!(first.who, 1);
    assert!(first.crouched, "captured crouched posture when seen");
    assert_eq!(first.seen_at, 2_000);

    // Sniper stands up out of sight 3 s later: outranged_by must stay retained with the SENSED crouched posture.
    view.places[1].keys = 0;
    view.clock = 5_000;
    let sit_later = Situation {
        tactics: Some(&tactics),
        side: Some(0),
        weapon: Some(WeaponKind::Smg),
        weapons: &weapons,
        ..Situation::of(&view)
    };
    reflex.think_with(&me, &sit_later, &memory, 5_000, &aim, 0.5, &mut rng);
    let kept = reflex.outranged_by().expect("retained within 5 s after losing sight");
    assert!(kept.crouched, "must keep sensed posture instead of reading live view");

    // Past OUTRANGED_MEMORY_MS (5 s): expires cleanly.
    view.clock = 2_000 + OUTRANGED_MEMORY_MS + 1;
    let sit_expired = Situation {
        tactics: Some(&tactics),
        side: Some(0),
        weapon: Some(WeaponKind::Smg),
        weapons: &weapons,
        ..Situation::of(&view)
    };
    reflex.think_with(&me, &sit_expired, &memory, view.clock, &aim, 0.5, &mut rng);
    assert_eq!(reflex.outranged_by(), None, "must expire after OUTRANGED_MEMORY_MS");
}

#[test]
fn break_sight_halves_hide_wait_ms_during_push_commit_or_paired_duel_keeping_repeek_angle() {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let c = CombatTuning::default();
    assert_eq!(c.repeek_min_deg, 15.0);
    assert_eq!(hide_wait_range(&c, CombatTempo::default()), (1_000, 2_000));
    assert_eq!(
        hide_wait_range(&c, CombatTempo { in_push_commit: true, ..Default::default() }),
        (450, 900)
    );
    assert_eq!(
        hide_wait_range(&c, CombatTempo { mate_fighting_same: true, ..Default::default() }),
        (450, 900)
    );

    // Verify break_sight actually draws Cover::Hiding.wait_ms inside [450, 900] when in_push_commit.
    let me = body(0, 0, Vec3::new(34.0, 0.0, 35.0), 0.0);
    let enemy = body(1, 1, Vec3::new(48.0, 0.0, 35.0), 0.0);
    let mut view = view_of(vec![me.clone(), enemy]);
    view.clock = 2_000;
    let mut memory = Memory::default();
    sense(&mut memory, &[percept(1, Vec3::new(48.0, 0.0, 35.0), 2_000, Source::Seen)], 2_000);
    let mut r = Reflex::default();
    r.maneuver.duel_until = 5_000;
    r.engage.target = Some(1);
    let sit = Situation {
        tactics: Some(&tactics),
        side: Some(0),
        tempo: CombatTempo { in_push_commit: true, ..Default::default() },
        ..Situation::of(&view)
    };
    let mut rng = Rng::new(7);
    let sought = r.break_sight(ThinkView { me: &me, sit: &sit, memory: &memory, now: 2_000 }, false, true, c.hide_m, &c, &mut rng);
    if sought == Sought::Began {
        match r.maneuver.cover {
            Cover::Hiding { wait_ms, repeek, .. } => {
                assert!(repeek, "repeek preserved");
                assert!((450..=900).contains(&wait_ms), "urgent wait_ms={wait_ms} must be in 450..=900");
            }
            other => panic!("expected Hiding, got {other:?}"),
        }
    }
}

#[test]
fn paired_urgency_finish_push_triggers_with_mate_and_respects_solo_no_respawn_and_held_line() {
    let c = CombatTuning::default();

    let me = body(0, 0, Vec3::new(30.0, 0.0, 35.0), 0.0);
    let mate_near = body(2, 0, Vec3::new(42.0, 0.0, 35.0), 0.0); // 12 m away (<= 20 m)
    let mate_far = body(2, 0, Vec3::new(65.0, 0.0, 35.0), 0.0); // 35 m away (> 20 m)
    let enemy_at = Vec3::new(45.0, 0.0, 35.0); // 15 m away (<= 18 m)
    let enemy = body(1, 1, enemy_at, 0.0);

    // The bot is the first of `places`.
    let setup = |places: Vec<PlaceView>, can_respawn: bool, tempo: CombatTempo, held_kills: usize| -> Option<(Place, u32)> {
        let me = places[0].clone();
        let mut view = view_of(places);
        view.mode = super::super::view::Mode::Teams(crate::v026g::bots::objective::TeamMode::TeamDeathmatch);
        view.standing.set_can_respawn([can_respawn, true]);
        view.clock = 5_000;
        let mut team = TeamKnowledge::default();
        team.enemies.wounds.landed(1, enemy.spawned, 0.50, 0, 4_500); // hurt=0.50 -> est health 0.50 <= 0.55
        if held_kills > 0 {
            let mut threat = super::super::threat::Picture::default();
            let mut spots = super::super::threat::ThreatSpots::default();
            let rules = super::super::threat::SpotRules::default();
            for k in 0..held_kills {
                let t = 4_000 + k as u32 * 100;
                spots.died(Vec3::new(30.0, 0.0, 35.0 + k as f32), 1, enemy_at, t, t, rules);
            }
            spots.shooter_sensed(1, enemy_at, 4_500, rules);
            threat.held = spots.held_lines(5_000, rules);
            team.orders.threat = std::sync::Arc::new(threat);
        }
        let mut memory = Memory::default();
        // Enemy heard (own sense) after breaking sight (no longer seen).
        sense(&mut memory, &[percept(1, enemy_at, 4_700, Source::Heard)], 4_700);
        let mut r = Reflex::default();
        r.shots.last_fired = Some((1, 4_400));
        let sit = Situation { team: Some(&team), tempo, ..Situation::of(&view) };
        r.finish(ThinkView { me: &me, sit: &sit, memory: &memory, now: 5_000 }, &c);
        r.pushing()
    };

    let urgent = CombatTempo { behind_late: 0.5, ..Default::default() };
    // Paired + trailing + wounded + open: triggers bounded 4_000 ms push (4_500 + 4_000 = 8_500)!
    assert_eq!(setup(vec![me.clone(), enemy.clone(), mate_near.clone()], true, urgent, 0), Some((1, 8_500)));

    // Artifact Hunt's carrier keeps his way: his mate finishes him.
    let carrier = PlaceView { carried: Carried::Artefact, ..me.clone() };
    assert_eq!(setup(vec![carrier, enemy.clone(), mate_near.clone()], true, urgent, 0), None, "a carrier must not push");

    // Solo (no mate within 20 m): NEVER triggers!
    assert_eq!(setup(vec![me.clone(), enemy.clone(), mate_far], true, urgent, 0), None, "solo must not push");

    // !can_respawn in TDM: NEVER triggers!
    assert_eq!(setup(vec![me.clone(), enemy.clone(), mate_near.clone()], false, urgent, 0), None, "!can_respawn must not push");

    // Inside a proven HeldLine (kills >= 2): NEVER triggers!
    assert_eq!(setup(vec![me.clone(), enemy.clone(), mate_near.clone()], true, urgent, 2), None, "kills>=2 held line blocks finish push");

    // Neutral tempo (not behind_late and not in_push_commit): does not trigger while global push_m == 0.
    assert_eq!(setup(vec![me.clone(), enemy.clone(), mate_near.clone()], true, CombatTempo::default(), 0), None);

    // in_push_commit also unlocks paired finish even when behind_late == 0.0.
    let commit_tempo = CombatTempo { in_push_commit: true, ..Default::default() };
    assert_eq!(setup(vec![me.clone(), enemy.clone(), mate_near], true, commit_tempo, 0), Some((1, 8_500)));
}

#[test]
fn target_flushed_trims_hide_wait_and_anti_preaim_crouch_peeks_held_shooter() {
    let mut aim = AimTuning::default();
    aim.combat.fire.crouch_auto = 0.0;
    aim.combat.fire.crouch_machine_gun = 0.0;
    aim.combat.fire.crouch_marksman = 0.0;
    aim.combat.fire.crouch_other = 0.0;
    aim.combat.sniper_crouch_chance = 0.0;
    // Flushed target trims break_sight hide dwell to URGENT_HIDE_WAIT_MS.
    assert_eq!(
        hide_wait_range(&aim.combat, CombatTempo { target_flushed: true, ..Default::default() }),
        (450, 900)
    );
    assert_eq!(hide_wait_range(&aim.combat, CombatTempo::default()), (1_000, 2_000));

    // Open field with an active HeldLine shooter 25 m away (within 12..=45 m): first contact
    // activates a deterministic 450..=700 ms off-head-level crouch-peek, then stands up.
    let tactics = super::super::tactics::Tactics::new(super::super::tactics::tests::field(), 1.0);
    let me = body(0, 0, Vec3::new(10.0, 0.0, 32.0), 0.0);
    let shooter_at = Vec3::new(35.0, 0.0, 32.0);
    let enemy = body(1, 1, shooter_at, std::f32::consts::PI);
    let mut view = view_of(vec![me.clone(), enemy]);
    view.clock = 2_000;
    let mut team = TeamKnowledge::default();
    let mut spots = super::super::threat::ThreatSpots::default();
    let rules = super::super::threat::SpotRules::default();
    spots.died(me.feet, 1, shooter_at, 900, 1_000, rules);
    spots.died(me.feet, 1, shooter_at, 1_500, 1_600, rules);
    team.orders.threat = std::sync::Arc::new(super::super::threat::Picture {
        held: spots.held_lines(2_000, rules),
        ..Default::default()
    });
    let mut memory = Memory::default();
    sense(&mut memory, &[percept(1, shooter_at, 1_600, Source::Seen)], 1_600);
    sense(&mut memory, &[percept(1, shooter_at, 2_000, Source::Seen)], 2_000);
    let sit = Situation { tactics: Some(&tactics), team: Some(&team), ..Situation::of(&view) };
    let mut r = Reflex::default();
    let mut rng = Rng::new(7);
    r.think_with(&me, &sit, &memory, 2_000, &aim, 0.5, &mut rng);
    assert!(!r.footwork.crouch_fire, "base crouch_chance=0 keeps permanent crouch_fire false");
    let until = r.footwork.anti_preaim_until.expect("active HeldLine shooter triggers anti-pre-aim crouch-peek");
    assert!((2_450..=2_700).contains(&until), "duration in 450..=700 ms: {until}");
    let o_during = r.tick(&me, &view, &memory, 2_100, true, &aim, 0.5, &mut rng);
    assert_ne!(o_during.keys & key::CROUCH, 0, "CROUCH held during anti-pre-aim window");
    let o_after = r.tick(&me, &view, &memory, until + 50, true, &aim, 0.5, &mut rng);
    assert_eq!(o_after.keys & key::CROUCH, 0, "CROUCH released once anti-pre-aim window expires");

    // Non-held enemy (no HeldLine) does NOT trigger anti-pre-aim crouch-peek.
    let empty_team = TeamKnowledge::default();
    let sit_plain = Situation { tactics: Some(&tactics), team: Some(&empty_team), ..Situation::of(&view) };
    let mut r_plain = Reflex::default();
    r_plain.think_with(&me, &sit_plain, &memory, 2_000, &aim, 0.5, &mut Rng::new(7));
    assert!(r_plain.footwork.anti_preaim_until.is_none());
}

#[test]
fn smoke_turning_aborts_on_broken_hands_hit_or_close_enemy_and_view_held_tracks_smoke_phase() {
    use super::super::hands::Hands;
    use crate::v026g::bots::smoke::{PlacedBy, SmokeAim, SmokeLine, SmokePlan, SmokeUse};
    let c = CombatTuning::default();
    let plan = SmokePlan {
        at: Vec3::new(0.0, 0.0, 20.0),
        aim: SmokeAim { yaw: 0.0, pitch: 0.25, rest: Vec3::new(0.0, 0.0, 20.0) },
        for_use: SmokeUse::CrossLane,
        covers_m: 4.0,
        line: SmokeLine { eye: Vec3::new(0.0, 1.6, 35.0), target: Vec3::new(0.0, 1.3, 10.0), crossing: Vec3::new(0.0, 0.0, 10.0) },
        placed_by: PlacedBy::Between,
    };
    let me = body(0, 0, Vec3::ZERO, std::f32::consts::PI);
    let mut view = view_of(vec![me.clone(), body(1, 1, Vec3::new(0.0, 0.0, 8.0), 0.0)]);
    view.clock = 1_050;
    let empty_mem = Memory::default();

    // Broken hands during Turning aborts before pin pull.
    let mut r = Reflex::default();
    r.set_smoke_key(Some(key::QUICK[3]));
    assert!(r.start_smoke(plan, 1_000, None));
    assert!(r.throwing_or_smoking());
    assert!(!r.view_held(), "Turning phase has not pulled the pin yet");
    r.set_hands(Hands::Broken { until: 5_000 });
    assert!(r.smoke_throwing(&me, &view, &empty_mem, 1_050, &c, 0.1).is_none());
    assert!(!r.throwing_or_smoking());

    // Fresh damage after throw started aborts before pin pull.
    let mut r = Reflex::default();
    r.set_smoke_key(Some(key::QUICK[3]));
    assert!(r.start_smoke(plan, 1_000, None));
    r.hits.hit_at = Some(1_020);
    assert!(r.smoke_throwing(&me, &view, &empty_mem, 1_050, &c, 0.1).is_none());
    assert!(!r.throwing_or_smoking());

    // Spotted enemy during Turning aborts before pin pull.
    let mut r = Reflex::default();
    r.set_smoke_key(Some(key::QUICK[3]));
    assert!(r.start_smoke(plan, 1_000, None));
    let mut mem = Memory::default();
    sense(&mut mem, &[percept(1, Vec3::new(0.0, 0.0, 8.0), 700, Source::Seen)], 700);
    sense(&mut mem, &[percept(1, Vec3::new(0.0, 0.0, 8.0), 1_050, Source::Seen)], 1_050);
    assert!(r.smoke_throwing(&me, &view, &mem, 1_050, &c, 0.1).is_none());
    assert!(!r.throwing_or_smoking());

    // Once facing the aim and pin pulled (Held), view_held() becomes true.
    let mut r = Reflex::default();
    r.set_smoke_key(Some(key::QUICK[3]));
    assert!(r.start_smoke(plan, 1_000, None));
    let mut facing = body(0, 0, Vec3::ZERO, 0.0);
    facing.pitch = 0.25;
    let o = r.smoke_throwing(&facing, &view, &empty_mem, 1_050, &c, 0.1).expect("pressed");
    assert_eq!(o.keys, key::QUICK[3]);
    assert!(r.view_held(), "view_held must be true after pin pull (Held/Released)");
}

#[test]
fn frag_throwing_aborts_pre_pin_on_hit_or_close_enemy_and_sets_exact_blast_excluding_away() {
    let c = CombatTuning::default();
    let fuse = grenade_fuse_ms().expect("fuse");
    let target = Vec3::new(0.0, 0.0, 18.0);
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let close_enemy = body(1, 1, Vec3::new(0.0, 0.0, 7.0), 0.0);
    let mut view = view_of(vec![me.clone(), close_enemy]);
    view.clock = 1_050;
    let base_throw = Throw {
        at: target,
        started: 1_000,
        hold_ms: 0,
        pressed: None,
        error: (0.0, 0.0),
        released: false,
        pitch: None,
        pick: ArcPick::Flat,
        source: PlaceSource::Spot,
        spot: Some(42),
        push_safe: true,
        stand: false,
        step: None,
    };

    // Fresh damage before press cancels throw.
    let mut r = Reflex::default();
    r.hits.hit_at = Some(1_020);
    r.grenades.throw = Some(base_throw);
    assert!(r.throwing(base_throw, TickView { me: &me, view: &view, memory: &Memory::default(), now: 1_050 }, &c, 0.1, 0.5).is_none());
    assert!(r.grenades.throw.is_none());

    // Close direct-LOS enemy (<= 10 m) before press cancels throw.
    let mut r = Reflex::default();
    let mut mem = Memory::default();
    sense(&mut mem, &[percept(1, Vec3::new(0.0, 0.0, 7.0), 700, Source::Seen)], 700);
    sense(&mut mem, &[percept(1, Vec3::new(0.0, 0.0, 7.0), 1_050, Source::Seen)], 1_050);
    r.grenades.throw = Some(base_throw);
    assert!(r.throwing(base_throw, TickView { me: &me, view: &view, memory: &mem, now: 1_050 }, &c, 0.1, 0.5).is_none());
    assert!(r.grenades.throw.is_none());

    // Cooked throw released at 2_200 (pressed at 1_000, hold 1_200): flushed_frag stores exact blast = pressed + fuse!
    let cooked = Throw {
        hold_ms: 1_200,
        pressed: Some(1_000),
        pitch: Some(0.25),
        ..base_throw
    };
    let mut r = Reflex::default();
    r.grenades.throw = Some(cooked);
    let _ = r.throwing(cooked, TickView { me: &me, view: &view, memory: &Memory::default(), now: 2_200 }, &c, 0.1, 0.5);
    assert_eq!(r.take_flushed_frag(), Some((Some(42), target, 1_000 + fuse)));

    // Quick throw released at 1_050 (pressed at 1_000, hold 0): flushed_frag also stores exact blast = pressed + fuse!
    let quick = Throw {
        hold_ms: 0,
        pressed: Some(1_000),
        pitch: Some(0.25),
        ..base_throw
    };
    let mut r = Reflex::default();
    r.grenades.throw = Some(quick);
    let _ = r.throwing(quick, TickView { me: &me, view: &view, memory: &Memory::default(), now: 1_050 }, &c, 0.1, 0.5);
    assert_eq!(r.take_flushed_frag(), Some((Some(42), target, 1_000 + fuse)));

    // ArcPick::Away redirect must NOT mark the held spot flushed.
    let away_throw = Throw {
        hold_ms: 500,
        pressed: Some(1_000),
        pick: ArcPick::Away { dyaw: std::f32::consts::FRAC_PI_2, pitch: 0.0 },
        ..base_throw
    };
    let mut r = Reflex::default();
    r.grenades.throw = Some(away_throw);
    let _ = r.throwing(away_throw, TickView { me: &me, view: &view, memory: &Memory::default(), now: 1_500 }, &c, 0.1, 0.5);
    assert_eq!(r.take_flushed_frag(), None, "ArcPick::Away redirect must not mark held spot flushed");
}

#[test]
fn away_arc_uses_low_pitch_under_indoor_ceiling() {
    // Low 2.4 m indoor ceiling with a floor at y = 0: high 35/20 deg pitches bounce off ceiling close to thrower,
    // while 10/0 deg flat pitches fly safely clear of the thrower's blast radius.
    let floor = [
        [Vec3::new(-40.0, 0.0, -40.0), Vec3::new(40.0, 0.0, -40.0), Vec3::new(40.0, 0.0, 40.0)],
        [Vec3::new(-40.0, 0.0, -40.0), Vec3::new(40.0, 0.0, 40.0), Vec3::new(-40.0, 0.0, 40.0)],
    ];
    let ceiling = [
        [Vec3::new(-40.0, 2.4, -40.0), Vec3::new(40.0, 2.4, 40.0), Vec3::new(40.0, 2.4, -40.0)],
        [Vec3::new(-40.0, 2.4, -40.0), Vec3::new(-40.0, 2.4, 40.0), Vec3::new(40.0, 2.4, 40.0)],
    ];
    let mesh = mapdata::RayTree::from_corners([floor[0], floor[1], ceiling[0], ceiling[1]]);
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone()]);
    let c = CombatTuning::default();
    let pick = away_arc(&ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c: &c, hold_ms: 0, ground: &arc::Mesh(&mesh), grenade: *arc::Grenade::bots() }, Vec3::new(0.0, 0.0, 15.0), std::f32::consts::PI)
        .expect("flat/low pitch redirect under 2.4 m ceiling");
    assert!(matches!(pick, ArcPick::Away { .. }), "{pick:?}");
}

#[test]
fn fire_through_blocks_live_smoke_veil_and_refuses_buckshot_shotguns() {
    use crate::v026g::bots::smoke::{Cloud, Clouds, MatchMs, Placed, SmokeGrenade};
    use crate::v026g::bots::tuning::{CoverRule, SmokeTuning};
    use mapdata::{Armor, FaceArmor, RayTree, World};
    let open = floor_and(&[]);
    // Thin cover facing the bot (`armor = 0.05`: rifles keep ~97% damage, buckshot refused).
    let wall = [
        [Vec3::new(-10.0, 0.0, 10.0), Vec3::new(10.0, 3.0, 10.0), Vec3::new(10.0, 0.0, 10.0)],
        [Vec3::new(-10.0, 0.0, 10.0), Vec3::new(-10.0, 3.0, 10.0), Vec3::new(10.0, 3.0, 10.0)],
    ];
    let world = std::sync::Arc::new(World {
        map: mapdata::MapData::default(),
        grid: open.grid.clone(),
        sight: std::sync::Arc::new(RayTree::from_armored_corners(
            wall.into_iter().map(|t| (t, FaceArmor::Material(Armor::new(0.05).unwrap()))),
        )),
    });
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), 0.0);
    let mut view = view_of(vec![me.clone(), enemy.clone()]);
    view.clock = 5_000;
    let aim = AimTuning::default();
    let rule = CoverRule { pierce: mapdata::Pierce::new(0.3125).unwrap(), max_share: 0.5, spot_cost: super::super::tuning::SpotCost::of(0.5) };

    // Helper that primes a reflex as having just fired at enemy 1 before losing sight behind cover.
    let prime = |arms: Option<&'static Arms>| {
        let mut r = Reflex::armed(arms);
        r.set_cover_rule(Some(rule));
        r.smoke.smoke_tuning = SmokeTuning::default();
        r.engage.target = Some(1);
        r.shots.last_fire = Some((1, 4_900));
        r.aim.aim_since = Some(4_000);
        let mut mem = Memory::default();
        r.look_through(&me, &view, &open, &mut mem, &SenseTuning::default(), &SmokeTuning::default(), 4_900);
        r.look_through(&me, &view, &world, &mut mem, &SenseTuning::default(), &SmokeTuning::default(), 4_950);
        r.smoke.smoke_lost = false; // Simulate smoke blooming AFTER lose_target
        r
    };

    // 0. Baseline rifle without smoke: fires through thin 0.05 armor cover.
    let mut r_rifle = prime(None);
    let mut rng = Rng::new(3);
    assert!(
        r_rifle.fire_through((&me, &view), 5_000, true, (&aim, 0.5), (None, 0, true), &mut rng).is_some(),
        "rifle should fire through thin 0.05 cover when unsmoked"
    );

    // Lost behind leaves it holds its fire; another man lost there is nothing to it.
    for (lost, fires) in [(2, true), (1, false)] {
        let mut r = prime(None);
        r.lost_to_leaves(lost);
        let fire = r.fire_through((&me, &view), 5_000, true, (&aim, 0.5), (None, 0, true), &mut Rng::new(3));
        assert_eq!(fire.is_some(), fires, "player {lost} lost to leaves");
    }

    // 1. Live smoke cloud bloomed between me and enemy: fire_through must refuse even when smoke_lost == false.
    let mut smoked_view = view.clone();
    smoked_view.smoke = Clouds::new(vec![Cloud {
        by: 2,
        side: Side::SECOND,
        placed: Placed::Arc,
        centre: Vec3::new(0.0, 0.0, 10.0),
        thrown: MatchMs(0),
        pours: MatchMs(1_000),
        shape: SmokeGrenade::RDG_M.cloud,
    }]);
    let mut r = prime(None);
    let mut rng = Rng::new(3);
    assert!(
        r.fire_through((&me, &smoked_view), 5_000, true, (&aim, 0.5), (None, 0, true), &mut rng).is_none(),
        "live smoke veil must block fire_through even when smoke_lost is false"
    );

    // 2. Buckshot shotgun (mp_153): must refuse firing through cover!
    let shotgun = guns::gun("mp_153").expect("mp_153");
    let shotgun_arms: &'static Arms = Box::leak(Box::new(Arms {
        primary: (shotgun, 32),
        pistol: None,
        reserve: 32,
    }));
    let mut r_shotgun = prime(Some(shotgun_arms));
    let mut rng = Rng::new(3);
    assert!(
        r_shotgun.fire_through((&me, &view), 5_000, true, (&aim, 0.5), (None, 0, true), &mut rng).is_none(),
        "buckshot shotgun must refuse fire_through"
    );
}

#[test]
fn empty_reload_sent_defers_during_throw_smoke_carry_or_use_keys() {
    use crate::v026g::bots::smoke::{PlacedBy, SmokeAim, SmokeLine, SmokePlan, SmokeUse};
    let prime_empty = || {
        let mut r = gun_ledger(0, 60);
        r.gun.emptied = Some(1_000);
        r
    };

    // Active frag throw defers empty reload without touching keys or mag ledger.
    let mut r = prime_empty();
    r.grenades.throw = Some(Throw {
        at: Vec3::new(0.0, 0.0, 15.0),
        started: 800,
        hold_ms: 0,
        pressed: Some(900),
        error: (0.0, 0.0),
        released: false,
        pitch: None,
        pick: ArcPick::Flat,
        source: PlaceSource::Spot,
        spot: None,
        push_safe: true,
        stand: false,
        step: None,
    });
    assert_eq!(r.keys_sent(1_000, key::GRENADE), key::GRENADE);
    assert_eq!(r.empty_reloads(), EmptyReloads { begun: 0, blocked: 1 });
    assert_eq!(r.hands().held().rounds, 0);

    // Active smoke throw defers empty reload.
    let mut r = prime_empty();
    r.set_smoke_key(Some(key::QUICK[3]));
    let plan = SmokePlan {
        at: Vec3::new(0.0, 0.0, 20.0),
        aim: SmokeAim { yaw: 0.0, pitch: 0.25, rest: Vec3::new(0.0, 0.0, 20.0) },
        for_use: SmokeUse::CrossLane,
        covers_m: 4.0,
        line: SmokeLine { eye: Vec3::new(0.0, 1.6, 35.0), target: Vec3::new(0.0, 1.3, 10.0), crossing: Vec3::new(0.0, 0.0, 10.0) },
        placed_by: PlacedBy::Between,
    };
    assert!(r.start_smoke(plan, 900, None));
    assert_eq!(r.keys_sent(1_000, 0), 0);
    assert_eq!(r.empty_reloads(), EmptyReloads { begun: 0, blocked: 1 });

    // Full hands defer the empty reload.
    let mut r = prime_empty();
    r.moment.hands_full = true;
    assert_eq!(r.keys_sent(1_000, 0), 0);
    assert_eq!(r.empty_reloads(), EmptyReloads { begun: 0, blocked: 1 });

    // USE key defers empty reload.
    let mut r = prime_empty();
    assert_eq!(r.keys_sent(1_000, key::USE), key::USE);
    assert_eq!(r.empty_reloads(), EmptyReloads { begun: 0, blocked: 1 });
}

#[test]
fn default_grenade_search_traces_is_twelve_and_probes_yaw_within_budget() {
    assert_eq!(CombatTuning::default().grenade_search_traces, 12);
    // Verify both lob-over-wall and yawed-around-wall find picks within the 12-trace default cap.
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone()]);
    let wall = |from: Vec3, dir: Vec3, max_t: f32| {
        if dir.z > 0.0 && from.z < 6.0 {
            let t = (6.0 - from.z) / dir.z;
            if t <= max_t && (from.x + dir.x * t).abs() < 1.0 && from.y + dir.y * t < 20.0 {
                return Some(arc::Hit {
                    t,
                    normal: Vec3::new(0.0, 0.0, -1.0),
                });
            }
        }
        arc::Ground::cast(&arc::Floor { y: 0.0 }, from, dir, max_t)
    };
    let place = Vec3::new(1.0, 0.0, 20.0);
    let tuned = CombatTuning {
        grenade_search_off_m: 8.0,
        grenade_search_traces: 12,
        ..combat_off()
    };
    let pick = weigh_place(&ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c: &tuned, hold_ms: HOLD_MS, ground: &wall, grenade: *arc::Grenade::bots() }, place)
        .expect("12-trace budget must still probe yawed arcs");
    assert!(matches!(pick, ArcPick::Yawed { .. }), "expected Yawed pick, got {pick:?}");
}

#[test]
fn throw_first_at_relaxes_far_combat_block_and_respects_hit_or_close_guards() {
    let mut aim = AimTuning::default();
    aim.combat.grenade_chance = 0.0;
    aim.combat.grenade_track_chance = 0.0;
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let far_at = Vec3::new(0.0, 0.0, 16.0);
    let close_at = Vec3::new(0.0, 0.0, 9.5);
    let far_enemy = body(1, 1, far_at, std::f32::consts::PI);
    let close_enemy = body(1, 1, close_at, std::f32::consts::PI);

    // 1. Live seen enemy >= 12 m away + throw_first_at order + no recent hit -> starts PlaceSource::Order throw!
    let mut r = Reflex { engage: ReflexEngage { target: Some(1), ..Default::default() }, ..Default::default() };
    r.throw_first_at(far_at, 8_000);
    let mut mem_far = Memory::default();
    sense(&mut mem_far, &[percept(1, far_at, 1_400, Source::Seen)], 1_400);
    sense(&mut mem_far, &[percept(1, far_at, 1_800, Source::Seen)], 1_800);
    let mut view_far = view_of(vec![me.clone(), far_enemy]);
    view_far.clock = 1_800;
    let sit_far = Situation::of(&view_far);
    r.think_with(&me, &sit_far, &mem_far, 1_800, &aim, 0.5, &mut Rng::new(7));
    assert_eq!(r.engage.target, Some(1), "far enemy remains active combat target");
    assert_eq!(r.grenades.throw.map(|t| (t.at, t.source)), Some((far_at, PlaceSource::Order)));
    assert!(r.has_active_frag_execute(1_800, aim.combat.grenade_claim_ms));

    // 2. Taking damage within the last 1_000 ms vetoes throwing under fire even with throw_first_at.
    let mut r_hit = Reflex { engage: ReflexEngage { target: Some(1), ..Default::default() }, hits: ReflexHit { hit_at: Some(1_500), ..Default::default() }, ..Default::default() };
    r_hit.throw_first_at(far_at, 8_000);
    r_hit.think_with(&me, &sit_far, &mem_far, 1_800, &aim, 0.5, &mut Rng::new(7));
    assert!(r_hit.grenades.throw.is_none(), "recent damage (< 1 s) must block throw even with throw_first_at");

    // 3. Close target (< 12 m) vetoes throwing during active combat.
    let mut r_close = Reflex { engage: ReflexEngage { target: Some(1), ..Default::default() }, ..Default::default() };
    r_close.throw_first_at(close_at, 8_000);
    let mut mem_close = Memory::default();
    sense(&mut mem_close, &[percept(1, close_at, 1_400, Source::Seen)], 1_400);
    sense(&mut mem_close, &[percept(1, close_at, 1_800, Source::Seen)], 1_800);
    let mut view_close = view_of(vec![me, close_enemy]);
    view_close.clock = 1_800;
    r_close.think_with(&body(0, 0, Vec3::ZERO, 0.0), &Situation::of(&view_close), &mem_close, 1_800, &aim, 0.5, &mut Rng::new(7));
    assert!(r_close.grenades.throw.is_none(), "active fight < 12 m must block throw");
}

#[test]
fn recover_throw_stands_from_crouch_and_steps_out_laterally_plus_wall_bank() {
    let mut aim = AimTuning::default();
    aim.combat.grenade_chance = 0.0;
    let enemy_at = Vec3::new(0.0, 0.0, 18.0);
    let view = view_of(vec![body(0, 0, Vec3::ZERO, 0.0)]);
    let sit = Situation::of(&view);

    // 1. Parapet at z = 0.45 (height 1.68 m): all 12 crouched traces (1.29 m release) clip lip (Refuse::Thrower),
    //    standing release (1.73 m) clears over it -> recover_throw returns stand = true, step = None,
    //    and throwing() emits LegsWhy::Throwing with crouch = false BEFORE key::GRENADE!
    use crate::v026g::bots::tuning::SmokeTuning;
    let low_wall = {
        let (a, b) = (Vec3::new(-3.0, 0.0, 0.45), Vec3::new(3.0, 0.0, 0.45));
        let (c, d) = (Vec3::new(3.0, 1.68, 0.45), Vec3::new(-3.0, 1.68, 0.45));
        floor_and(&[[a, b, c], [a, c, d], [c, b, a], [d, c, a]])
    };
    let crouched = PlaceView { keys: key::CROUCH, ..body(0, 0, Vec3::ZERO, 0.0) };
    assert!(crouched.crouched());
    let mut r = Reflex::default();
    r.throw_first_at(enemy_at, 5_000);
    let mut init_mem = Memory::default();
    r.look_through(&crouched, &view, &low_wall, &mut init_mem, &SenseTuning::default(), &SmokeTuning::default(), 950);
    r.think_with(&crouched, &sit, &Memory::default(), 1_000, &aim, 0.5, &mut Rng::new(7));
    let th = r.grenades.throw.expect("stand-to-throw recovery should begin throw");
    assert!(th.stand && th.step.is_none());
    let ov = r.throwing(th, TickView { me: &crouched, view: &view, memory: &Memory::default(), now: 1_050 }, &aim.combat, 0.1, 0.5).expect("standing override");
    assert_eq!(ov.keys & key::GRENADE, 0, "must stand before pressing GRENADE");
    assert!(ov.legs.is_some_and(|l| l.why == LegsWhy::Throwing && !l.crouch));

    // 2. Cover pillar at x in [27.2, 28.8], z = 30.8, height = 3.5 m on open field Tactics:
    //    all 12 yaw/pitch traces from x = 28.0 hit it, so recover_throw picks a ±1.1 m lateral step-out (<= 2 checks)
    //    and throwing() drives LegsWhy::ThrowStep before aiming/pressing!
    let field = super::super::tactics::tests::field();
    let field_me = body(0, 0, Vec3::new(28.0, 0.0, 30.0), 0.0);
    let field_target = Vec3::new(28.0, 0.0, 48.0);
    let shifted_pillar = {
        let (a, b) = (Vec3::new(27.2, 0.0, 30.8), Vec3::new(28.8, 0.0, 30.8));
        let (c, d) = (Vec3::new(28.8, 3.5, 30.8), Vec3::new(27.2, 3.5, 30.8));
        floor_and(&[[a, b, c], [a, c, d], [c, b, a], [d, c, a]])
    };
    let pillar_world = Arc::new(mapdata::World {
        map: field.map.clone(),
        grid: field.grid.clone(),
        sight: shifted_pillar.sight.clone(),
    });
    let base_tactics = super::super::tactics::Tactics::new(pillar_world.clone(), 1.0);
    let f_view = view_of(vec![field_me.clone()]);
    let f_sit = Situation { tactics: Some(&base_tactics), side: Some(0), ..Situation::of(&f_view) };
    let mut r2 = Reflex::default();
    r2.throw_first_at(field_target, 5_000);
    let mut init_mem2 = Memory::default();
    r2.look_through(&field_me, &f_view, &pillar_world, &mut init_mem2, &SenseTuning::default(), &SmokeTuning::default(), 950);
    r2.think_with(&field_me, &f_sit, &Memory::default(), 1_000, &aim, 0.5, &mut Rng::new(7));
    let th2 = r2.grenades.throw.expect("lateral ±1.1 m step-out should recover past narrow pillar");
    let step = th2.step.expect("ThrowStep must be scheduled");
    assert!((step.at.x - field_me.feet.x).abs() >= 0.8);
    assert_eq!(step.deadline, 1_000 + 1_200);
    let ov2 = r2.throwing(th2, TickView { me: &field_me, view: &f_view, memory: &Memory::default(), now: 1_050 }, &aim.combat, 0.1, 0.5).expect("step override");
    assert!(ov2.legs.is_some_and(|l| l.why == LegsWhy::ThrowStep && !l.crouch));

    // 3. Wall-bank clearance decoupling: glancing wall bank with contact ~8.2 m (< 10 m grenade_land_m, >= 7.0 m)
    //    and final rest >= 8.5 m passes weigh_view, whereas head-on wall blocking rest < 8.5 m refuses with Refuse::Wall!
    let angled_wall = {
        let (a, b) = (Vec3::new(-0.02, 0.0, 7.0), Vec3::new(0.28, 0.0, 10.5));
        let (c, d) = (Vec3::new(0.28, 5.0, 10.5), Vec3::new(-0.02, 5.0, 7.0));
        floor_and(&[[a, b, c], [a, c, d], [c, b, a], [d, c, a]])
    };
    let me_bank = body(0, 0, Vec3::ZERO, 0.0);
    let bank_target = Vec3::new(0.0, 0.0, 14.0);
    let bank_v = throw_view_of(&me_bank, bank_target, &aim.combat, HOLD_MS, ArcPick::Flat, arc::Grenade::bots()).expect("bank view");
    let bank_landing = arc::Flight::thrown(&planned_thrower(&me_bank, HOLD_MS), bank_v.0, bank_v.1)
        .landing(&arc::Mesh(&angled_wall.sight))
        .expect("bank lands");
    assert!(bank_landing.contact.is_wall(), "angled wall must deflect throw: {bank_landing:?}");
    assert!(me_bank.feet.distance_xz(bank_landing.contact.point) >= 7.0, "{bank_landing:?}");
    assert!(me_bank.feet.distance_xz(bank_landing.rest) >= 8.5, "{bank_landing:?}");
    assert!(
        weigh_view(&ThrowFrom { me: &me_bank, view: &view, error: (0.0, 0.0), c: &aim.combat, hold_ms: HOLD_MS, ground: &arc::Mesh(&angled_wall.sight), grenade: *arc::Grenade::bots() }, bank_target, bank_v, false, None).is_ok(),
        "glancing >= 7.0 m contact with >= 8.5 m final rest must pass"
    );
    // Head-on flat wall at z = 7.5: bounces back / stops near wall (rest < 8.5 m) -> Refuse::Thrower.
    let near_headon = floor_and(&wall_at(7.5));
    let straight_target = Vec3::new(0.0, 0.0, 15.0);
    let straight_v = throw_view_of(&body(0, 0, Vec3::ZERO, 0.0), straight_target, &aim.combat, HOLD_MS, ArcPick::Flat, arc::Grenade::bots()).unwrap();
    assert_eq!(
        weigh_view(&ThrowFrom { me: &body(0, 0, Vec3::ZERO, 0.0), view: &view, error: (0.0, 0.0), c: &aim.combat, hold_ms: HOLD_MS, ground: &arc::Mesh(&near_headon.sight), grenade: *arc::Grenade::bots() }, straight_target, straight_v, false, None),
        Err(Refuse::Thrower)
    );
    // Steep wall beyond grenade_land_m (10 m) still refuses with Refuse::Wall when grenade_wall_m > grenade_land_m.
    let steep_wall = floor_and(&wall_at(10.8));
    let c_wall = CombatTuning { grenade_wall_m: 12.0, ..aim.combat };
    assert_eq!(
        weigh_view(&ThrowFrom { me: &body(0, 0, Vec3::ZERO, 0.0), view: &view, error: (0.0, 0.0), c: &c_wall, hold_ms: HOLD_MS, ground: &arc::Mesh(&steep_wall.sight), grenade: *arc::Grenade::bots() }, straight_target, straight_v, false, None),
        Err(Refuse::Wall)
    );
}

#[test]
fn vulnerable_cue_cuts_hide_wait_and_pushes_off_duel_blocking_held_lines() {
    let c = CombatTuning::default();
    // Hide wait drops to (200, 450) when target_vulnerable, keeping safe defaults otherwise.
    assert_eq!(
        hide_wait_range(&c, CombatTempo { target_vulnerable: true, ..Default::default() }),
        (200, 450)
    );
    // Low health (< 0.45) or dry weapon must veto fast vulnerable re-peek inside break_sight.
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let low_hp = PlaceView { health: 0.35, ..body(0, 0, Vec3::new(34.0, 0.0, 35.0), 0.0) };
    let enemy = body(1, 1, Vec3::new(48.0, 0.0, 35.0), 0.0);
    let view = view_of(vec![low_hp.clone(), enemy]);
    let mut memory = Memory::default();
    sense(&mut memory, &[percept(1, Vec3::new(48.0, 0.0, 35.0), 2_000, Source::Seen)], 2_000);
    let sit = Situation {
        tactics: Some(&tactics),
        side: Some(0),
        tempo: CombatTempo { target_vulnerable: true, ..Default::default() },
        ..Situation::of(&view)
    };
    let mut r_low = Reflex { maneuver: ReflexManeuver { duel_until: 5_000, ..Default::default() }, engage: ReflexEngage { target: Some(1), ..Default::default() }, ..Default::default() };
    if r_low.break_sight(ThinkView { me: &low_hp, sit: &sit, memory: &memory, now: 2_000 }, false, true, c.hide_m, &c, &mut Rng::new(7)) == Sought::Began
        && let Cover::Hiding { wait_ms, .. } = r_low.maneuver.cover
    {
        assert!(wait_ms >= 1_000, "low health must keep full hide_wait_ms: {wait_ms}");
    }

    // Off-duel push (`duel_until == 0`) on fresh Heard PinPull <= 9 m sets run: true & LegsWhy::Punish!
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let near_at = Vec3::new(0.0, 0.0, 8.5);
    let mut v_pin = view_of(vec![me.clone(), body(1, 1, near_at, 0.0)]);
    v_pin.sounds.push(Sound { from: 1, kind: SoundKind::PinPull, at: near_at, time: 1_400, reach_m: None });
    let mut mem_pin = Memory::default();
    sense(&mut mem_pin, &[percept(1, near_at, 1_400, Source::Heard)], 1_400);
    let mut r = Reflex::default();
    r.punish(ThinkView { me: &me, sit: &Situation::of(&v_pin), memory: &mem_pin, now: 1_450 }, &c, &mut Rng::new(1));
    assert!(r.maneuver.push.is_some_and(|p| p.why == LegsWhy::Punish && p.run));
    // Artifact Hunt's carrier rushes nobody.
    let carrier = PlaceView { carried: Carried::Artefact, ..me.clone() };
    let mut keeps_way = Reflex::default();
    keeps_way.punish(ThinkView { me: &carrier, sit: &Situation::of(&v_pin), memory: &mem_pin, now: 1_450 }, &c, &mut Rng::new(1));
    assert!(keeps_way.maneuver.push.is_none(), "a carrier keeps his way");
    // Over 8 m away: `legs()` marks run: true; within 8 m slows to Walk (`run: false`).
    assert!(r.legs(Vec3::ZERO, 1_500).is_some_and(|l| l.why == LegsWhy::Punish && l.run));
    assert!(r.legs(Vec3::new(0.0, 0.0, 4.0), 1_500).is_some_and(|l| l.why == LegsWhy::Punish && !l.run));

    // Enemy holding a proven kills >= 2 HeldLine blocks off-duel rush!
    let mut team = TeamKnowledge::default();
    let mut held = super::super::threat::HeldLine::for_test(4, 1, near_at, &[Vec3::ZERO], Some(1_400));
    held.kills = 2;
    team.orders.threat = std::sync::Arc::new(super::super::threat::Picture { held: vec![held], ..Default::default() });
    let sit_held = Situation { team: Some(&team), ..Situation::of(&v_pin) };
    let mut r_held = Reflex::default();
    r_held.punish(ThinkView { me: &me, sit: &sit_held, memory: &mem_pin, now: 1_450 }, &c, &mut Rng::new(1));
    assert!(r_held.maneuver.push.is_none(), "must never blindly rush into kills >= 2 HeldLine");
}

#[test]
fn suppress_edge_fires_two_bounded_bursts_onto_cached_edge_and_enforces_guards() {
    use crate::v026g::bots::tuning::SmokeTuning;
    let open = floor_and(&[]);
    let blocked = floor_and(&wall_at(10.0));
    let mut me = body(0, 0, Vec3::ZERO, 0.0);
    let enemy_at = Vec3::new(0.0, 0.0, 20.0);
    let view = view_of(vec![me.clone(), body(1, 1, enemy_at, 0.0)]);
    let aim = AimTuning::default();
    let mut rng = Rng::new(3);

    // Prime cached `last_seen_edge` via open sight, then step behind solid wall.
    let prime_pin = |arms: Option<&'static Arms>, me_view: &PlaceView| {
        let mut mem = Memory::default();
        let mut r = Reflex::armed(arms);
        r.engage.target = Some(1);
        r.moment.tempo.pinning_target = Some(1);
        r.shots.last_fire = Some((1, 4_900));
        r.aim.aim_since = Some(4_500);
        r.look_through(me_view, &view, &open, &mut mem, &SenseTuning::default(), &SmokeTuning::default(), 4_800);
        r.look_through(me_view, &view, &blocked, &mut mem, &SenseTuning::default(), &SmokeTuning::default(), 4_950);
        (r, mem)
    };

    // 1. Fires at most 2 short bursts (150..=250 ms) spaced 900..=1_150 ms apart while holding key::AIM on cached edge.
    let (mut r, mem) = prime_pin(None, &me);
    let mut burst_ticks = 0u32;
    let mut burst_windows = 0u32;
    let mut prev_firing = false;
    let mut seen_edge = None;
    for t in (5_000..=7_500).step_by(50) {
        let ov = r.tick(&me, &view, &mem, t, true, &aim, 0.5, &mut rng);
        if let Some(look_at) = ov.look_at {
            let expected = r.aim.sight.last_seen_edge(t, 3_500).map(|(_, edge, _)| edge);
            if let Some(exp) = expected {
                seen_edge = Some(exp);
            }
            if ov.fire {
                assert_eq!(ov.look_at, seen_edge, "suppress_edge must aim strictly at cached edge");
                assert_ne!(ov.keys & key::AIM, 0, "must hold key::AIM during suppression");
                burst_ticks += 1;
                if !prev_firing {
                    burst_windows += 1;
                }
                me.pitch = Pitch::of_elevation((look_at.y - me.eye().y).atan2(me.feet.distance_xz(look_at))).units();
            }
        }
        prev_firing = ov.fire;
    }
    assert_eq!(burst_windows, 2, "must fire at most 2 bounded bursts per episode");
    assert!((6..=12).contains(&burst_ticks), "two 150..=250 ms bursts @ 50 ms = ~6..12 ticks, got {burst_ticks}");

    // 2. Guard: smoke Veil between shooter and cached edge vetoes suppression!
    let (mut r_smoked, _) = prime_pin(None, &me);
    let mut smoked_view = view.clone();
    smoked_view.clock = 5_000;
    smoked_view.smoke = super::super::smoke::Clouds::new(vec![super::super::smoke::Cloud {
        by: 2,
        side: Side::FIRST,
        placed: super::super::smoke::Placed::Arc,
        centre: Vec3::new(0.0, 0.0, 10.0),
        thrown: super::super::smoke::MatchMs(0),
        pours: super::super::smoke::MatchMs(1_000),
        shape: super::super::smoke::SmokeGrenade::RDG_M.cloud,
    }]);
    assert!(r_smoked.suppress_edge((&me, &smoked_view), 5_000, true, (&aim, Some(4_500), None, 0), &mut rng).is_none());

    // 3. Guard: teammate in line of fire (friends::blocking) vetoes suppression!
    let (mut r_friend, _) = prime_pin(None, &me);
    let mate_in_line = body(2, 0, Vec3::new(0.0, 0.0, 8.0), 0.0);
    let friend_view = view_of(vec![me.clone(), body(1, 1, enemy_at, 0.0), mate_in_line]);
    assert!(r_friend.suppress_edge((&me, &friend_view), 5_000, true, (&aim, Some(4_500), None, 0), &mut rng).is_none());

    // 4. Guard: low ammo <= (mag / 3).max(4) vetoes suppression!
    let (mut r_low_ammo, _) = prime_pin(None, &me);
    r_low_ammo.hands().held_mut().rounds = 4;
    assert!(r_low_ammo.suppress_edge((&me, &view), 5_000, true, (&aim, Some(4_500), None, 0), &mut rng).is_none());

    // 5. Guard: bolt-action / shotgun / pistol classes veto suppression!
    for item in ["mp_153", "sv_98"] {
        let gun = guns::gun(item).expect("gun exists");
        let arms: &'static Arms = Box::leak(Box::new(Arms { primary: (gun, gun.magazine), pistol: None, reserve: 32 }));
        let (mut r_class, _) = prime_pin(Some(arms), &me);
        assert!(r_class.suppress_edge((&me, &view), 5_000, true, (&aim, Some(4_500), None, 0), &mut rng).is_none(), "{item} must veto suppress_edge");
    }

    // 6. Guard: expired last_fire (> 4_000 ms) or stale last_seen (> 3_500 ms) vetoes suppression!
    let (mut r_stale_seen, _) = prime_pin(None, &me);
    assert!(r_stale_seen.suppress_edge((&me, &view), 8_500, true, (&aim, Some(4_500), None, 0), &mut rng).is_none());
}

#[test]
fn grenade_roll_cooldown_scales_above_060_with_exact_060_identity() {
    use super::super::threat::{HeldLine, Picture};
    let aim = AimTuning::default();
    assert_eq!(aim.combat.grenade_roll_ms, 4_000);
    let cooldown = |skill: f32| grenade_roll_cooldown_ms(4_000, LifeSkill::even(skill).tactics);
    assert_eq!(cooldown(0.3), 4_000);
    assert_eq!(cooldown(0.6), 4_000);
    assert_eq!(cooldown(0.675), 3_500);
    assert_eq!(cooldown(0.75), 3_000);
    assert_eq!(cooldown(0.90), 3_000);

    let me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone()]);
    let spot = Vec3::new(0.0, 0.0, 22.0);
    let mut team = TeamKnowledge::default();
    team.orders.threat = Arc::new(Picture {
        held: vec![HeldLine::for_test(3, 9, spot, &[Vec3::new(40.0, 0.0, 22.0)], Some(900))],
        ..Default::default()
    });
    let memory = Memory::default();
    let roll_at = |skill: f32, frags: Option<u16>| {
        let sit = Situation { team: Some(&team), tactics_skill: LifeSkill::even(skill).tactics, ..Situation::of(&view) };
        let mut r = Reflex::default();
        r.set_frags_left(frags);
        let mut rng = Rng::new(11);
        r.grenade_roll(ThinkView { me: &me, sit: &sit, memory: &memory, now: 1_000 }, &aim, &mut rng);
        r.next_grenade_roll()
    };
    assert_eq!(roll_at(0.6, Some(1)), roll_at(0.3, Some(1)));
    assert_eq!(roll_at(0.6, Some(1)), 5_000, "skill 0.6 keeps exact 4000 ms delay");
    assert_eq!(roll_at(0.75, Some(1)), 4_000, "skill 0.75 cuts delay by 25% to 3000 ms");
    assert_eq!(roll_at(0.6, Some(0)), 5_000, "no_frag roll preserves 4000 ms at 0.6");
    assert_eq!(roll_at(0.75, Some(0)), 4_000, "no_frag roll scales -25% at 0.75");
}

#[test]
fn smoke_throw_waits_for_coasting_settle_and_aborts_on_blocked_or_short_reverify() {
    use super::super::smoke::{PlacedBy, Reach, SmokeGrenade, SmokeLine, SmokePlan, SmokeUse};
    use super::super::tuning::SmokeTuning;

    let open_world = floor_and(&[]);
    let aim = AimTuning::default();
    let c = &aim.combat;
    let target = Vec3::new(0.0, 0.0, 12.0);
    let reach = Reach {
        mesh: &open_world.sight,
        grenade: SmokeGrenade::RDG_M,
        thrower: arc::Thrower { feet: Vec3::ZERO, crouched: false, launch_ms: arc::launch_after_ms(c.smoke_hold_ms) },
        side: Side::FIRST,
    };
    let smoke_aim = reach.aim(target).expect("open smoke aim");
    let plan = SmokePlan {
        at: target,
        aim: smoke_aim,
        for_use: SmokeUse::CrossLane,
        covers_m: 6.0,
        line: SmokeLine {
            eye: Vec3::new(0.0, 1.6, 20.0),
            target: Vec3::new(0.0, 1.3, 12.0),
            crossing: target,
        },
        placed_by: PlacedBy::Between,
    };

    // 1. Coasting speed (> THROW_SETTLE_MPS) holds Turning and does not press smoke key until settled.
    let mut r = Reflex::default();
    r.set_smoke_key(Some(key::QUICK[3]));
    let mut me = PlaceView {
        velocity: [0.0, 2.0],
        ..body(0, 0, Vec3::ZERO, smoke_aim.yaw)
    };
    me.pitch = smoke_aim.pitch;
    let view = view_of(vec![me.clone()]);
    let mut mem = Memory::default();
    r.look_through(&me, &view, &open_world, &mut mem, &SenseTuning::default(), &SmokeTuning::default(), 950);
    assert!(r.start_smoke(plan, 1_000, None));
    let o_moving = r.smoke_throwing(&me, &view, &mem, 1_050, c, 0.1).expect("turning override");
    assert_eq!(o_moving.keys & key::QUICK[3], 0, "must wait for coasting speed to settle before press");
    assert!(o_moving.legs.is_some_and(|l| l.why == LegsWhy::ThrowingSmoke));

    // Once settled on open floor, re-verification succeeds and presses the smoke key.
    me.velocity = [0.0, 0.0];
    let o_settled = r.smoke_throwing(&me, &view, &mem, 1_100, c, 0.1).expect("held override");
    assert_ne!(o_settled.keys & key::QUICK[3], 0, "settled open smoke must press key");

    // 2. Wall right in front of thrower (z = 1.5 m): re-verification rejects blocked/short (< 2.5 m)
    //    landing and aborts cleanly without pressing the smoke key.
    let walled = floor_and(&wall_at(1.5));
    let mut r_wall = Reflex::default();
    r_wall.set_smoke_key(Some(key::QUICK[3]));
    r_wall.look_through(&me, &view, &walled, &mut mem, &SenseTuning::default(), &SmokeTuning::default(), 950);
    assert!(r_wall.start_smoke(plan, 1_000, None));
    let o_aborted = r_wall.smoke_throwing(&me, &view, &mem, 1_050, c, 0.1);
    assert!(o_aborted.is_none(), "blocked/short smoke must abort cleanly");
    assert!(!r_wall.throwing_or_smoking(), "aborted smoke clears state");

    // 3. Deliberate self-feet smoke (target < 2.5 m from thrower): re-verifies and presses key.
    let close_target = Vec3::new(0.0, 0.0, 1.4);
    let close_aim = reach.aim(close_target).expect("close self-feet aim");
    let close_plan = SmokePlan {
        at: close_target,
        aim: close_aim,
        for_use: SmokeUse::ObjectiveActor,
        covers_m: 6.0,
        line: SmokeLine {
            eye: Vec3::new(0.0, 1.6, 10.0),
            target: Vec3::new(0.0, 1.3, 1.4),
            crossing: close_target,
        },
        placed_by: PlacedBy::Between,
    };
    let mut me_close = body(0, 0, Vec3::ZERO, close_aim.yaw);
    me_close.pitch = close_aim.pitch;
    let mut r_close = Reflex::default();
    r_close.set_smoke_key(Some(key::QUICK[3]));
    r_close.look_through(&me_close, &view, &open_world, &mut mem, &SenseTuning::default(), &SmokeTuning::default(), 950);
    assert!(r_close.start_smoke(close_plan, 1_000, None));
    let o_close = r_close.smoke_throwing(&me_close, &view, &mem, 1_050, c, 0.1).expect("close smoke presses");
    assert_ne!(o_close.keys & key::QUICK[3], 0, "deliberate close defensive smoke must not abort");
}

#[test]
fn frag_weigh_view_rejects_wall_bounce_resting_far_from_target_and_away_arc_respects_turn_rate() {
    let c = CombatTuning::default();
    let me = body(0, 0, Vec3::ZERO, 0.0);
    let view = view_of(vec![me.clone()]);

    // Wall at z = 13.0 m, target at z = 20.0 m: first contact is 7.0 m from target (within
    // grenade_off_m = 8.0 m) and >= 10 m from thrower (clear of grenade_land_m/wall_m), yet the
    // wall bounce drops the grenade at z ~ 12.9 m (> 6.0 m off target) -> Refuse::Off!
    let wall13 = floor_and(&wall_at(13.0));
    let target = Vec3::new(0.0, 0.0, 20.0);
    let view_yp = throw_view(&me, target, &c, HOLD_MS, arc::Grenade::bots()).expect("flat view");
    assert_eq!(
        weigh_view(&ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c: &c, hold_ms: HOLD_MS, ground: &arc::Mesh(&wall13.sight), grenade: *arc::Grenade::bots() }, target, view_yp, false, Some(c.grenade_off_m)),
        Err(Refuse::Off)
    );

    // Turn-rate reachability for late ArcPick::Away redirects.
    assert_eq!(reachable_away_yaw_rad(0, 0.5), 0.0);
    assert!(reachable_away_yaw_rad(150, 0.5) < 45.0_f32.to_radians());
    assert!(reachable_away_yaw_rad(800, 0.5) >= 90.0_f32.to_radians());

    // Wall 4 m ahead across x in [-100, 100]: only turning >= 90 deg clears it.
    // With a tight remaining turn budget (25 deg), away_arc refuses unreachable 90/180 deg turns;
    // with full turn budget (PI), it finds a safe away redirect.
    let close_wall = floor_and(&wall_at(4.0));
    assert_eq!(
        away_arc(&ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c: &c, hold_ms: 0, ground: &arc::Mesh(&close_wall.sight), grenade: *arc::Grenade::bots() }, target, 25.0_f32.to_radians()),
        None
    );
    assert!(
        away_arc(&ThrowFrom { me: &me, view: &view, error: (0.0, 0.0), c: &c, hold_ms: 0, ground: &arc::Mesh(&close_wall.sight), grenade: *arc::Grenade::bots() }, target, std::f32::consts::PI).is_some()
    );
}

#[test]
fn frag_pre_pin_brakes_and_capsule_crouch_and_emergency_cancel_work() {
    use super::super::smoke::{PlacedBy, SmokeAim, SmokeLine, SmokePlan, SmokeUse};

    let c = CombatTuning::default();
    let target = Vec3::new(0.0, 0.0, 18.0);
    let (yaw, pitch) = throw_view(&body(0, 0, Vec3::ZERO, 0.0), target, &c, HOLD_MS, arc::Grenade::bots()).expect("flat view");
    let base_throw = Throw {
        at: target,
        started: 1_000,
        hold_ms: HOLD_MS,
        pressed: None,
        error: (0.0, 0.0),
        released: false,
        pitch: Some(pitch),
        pick: ArcPick::Flat,
        source: PlaceSource::Held,
        spot: None,
        push_safe: true,
        stand: false,
        step: None,
    };

    // 1. Pre-pin frag turning does NOT claim LegsWhy::Throwing (which would drop bot.route and
    //    kill sprint before pressing); once GRENADE is pressed, LegsWhy::Throwing brakes to launch.
    let me_turning = PlaceView {
        velocity: [0.0, 2.0],
        pitch,
        ..body(0, 0, Vec3::ZERO, yaw + 1.0)
    };
    let view = view_of(vec![me_turning.clone()]);
    let mut r = Reflex::default();
    r.grenades.throw = Some(base_throw);
    let ov_turning = r.throwing(base_throw, TickView { me: &me_turning, view: &view, memory: &Memory::default(), now: 1_050 }, &c, 0.1, 0.5).expect("turning");
    assert_eq!(ov_turning.keys & key::GRENADE, 0, "still turning toward target");
    assert!(ov_turning.legs.is_none(), "pre-press frag turning must not drop route via LegsWhy::Throwing");

    let me_aligned = PlaceView { yaw, ..me_turning };
    let view_aligned = view_of(vec![me_aligned.clone()]);
    let th_next = r.grenades.throw.expect("throw still active");
    let ov_press = r.throwing(th_next, TickView { me: &me_aligned, view: &view_aligned, memory: &Memory::default(), now: 1_100 }, &c, 0.1, 0.5).expect("press");
    assert_ne!(ov_press.keys & key::GRENADE, 0, "aligned frag throw pulls pin");
    assert!(ov_press.legs.is_some_and(|l| l.why == LegsWhy::Throwing), "pressed frag throw brakes to launch");

    // 1b. Smoke re-verification re-flies the planned (yaw, pitch) directly so a long flat-ground
    //     roll (where plan.at = aim.rest lies metres past first contact) never compounds roll
    //     and aborts a valid smoke.
    let open_world = floor_and(&[]);
    let reach = super::super::smoke::Reach {
        mesh: &open_world.sight,
        grenade: *super::super::smoke::SmokeGrenade::of_game_data(),
        thrower: arc::Thrower {
            feet: Vec3::ZERO,
            crouched: false,
            launch_ms: arc::launch_after_ms(c.smoke_hold_ms),
        },
        side: Side::FIRST,
    };
    let floor_aim = Vec3::new(0.0, 0.0, 14.0);
    let planned_aim = reach.aim(floor_aim).expect("planned open smoke");
    let rolled_plan = SmokePlan {
        at: planned_aim.rest,
        aim: planned_aim,
        for_use: SmokeUse::CrossLane,
        covers_m: 8.0,
        line: SmokeLine {
            eye: Vec3::new(0.0, 1.6, 25.0),
            target: Vec3::new(0.0, 1.3, 14.0),
            crossing: floor_aim,
        },
        placed_by: PlacedBy::MidLine,
    };
    let still_me = body(0, 0, Vec3::ZERO, planned_aim.yaw);
    let reverified = Reflex::reverify_smoke_aim(&open_world.sight, &still_me, &rolled_plan, c.smoke_hold_ms, 0.0)
        .expect("planned (yaw, pitch) must pass reverify directly without roll-compounding");
    assert!((reverified.yaw - planned_aim.yaw).abs() < 1e-5);
    assert!((reverified.pitch - planned_aim.pitch).abs() < 1e-5);

    // 2. Actual capsule crouch height (even with keys == 0) uses crouched 1.29 m release point.
    let capsule_crouched = PlaceView {
        keys: 0,
        capsule_crouched: true,
        seat_height_m: None,
        ..body(0, 0, Vec3::ZERO, 0.0)
    };
    assert!(!capsule_crouched.crouched());
    assert!(capsule_crouched.throw_crouched());
    assert!((planned_thrower(&capsule_crouched, HOLD_MS).release_y() - arc::RELEASE_UP_M.1).abs() < 1e-4);

    // 3. Emergency cancel: cancels Turning frag/smoke throws, never cancels pressed/held throws.
    let mut r_cancel = Reflex::default();
    r_cancel.grenades.throw = Some(base_throw);
    assert!(r_cancel.cancel_unpressed_throw("grenade_threat"));
    assert!(r_cancel.grenades.throw.is_none());

    r_cancel.grenades.throw = Some(Throw { pressed: Some(1_050), ..base_throw });
    assert!(!r_cancel.cancel_unpressed_throw("grenade_threat"));
    assert!(r_cancel.grenades.throw.is_some(), "already-pressed frag throw must not cancel");

    let smoke_plan = SmokePlan {
        at: target,
        aim: SmokeAim { yaw, pitch, rest: target },
        for_use: SmokeUse::CrossLane,
        covers_m: 6.0,
        line: SmokeLine { eye: target, target, crossing: target },
        placed_by: PlacedBy::Between,
    };
    r_cancel.grenades.throw = None;
    r_cancel.set_smoke_key(Some(key::QUICK[3]));
    assert!(r_cancel.start_smoke(smoke_plan, 1_000, None));
    assert!(r_cancel.cancel_unpressed_throw("unstick"));
    assert!(!r_cancel.throwing_or_smoking());
}

/// The stands at `spots` on the test field, each a floor of no zone (`unit_spots::Stand`).
fn stands_at(tactics: &Tactics, spots: &[Vec3]) -> Vec<crate::v026g::bots::unit_spots::Stand> {
    spots
        .iter()
        .map(|&at| {
            let node = tactics.world.grid.locate(at, 1.0).expect("a floor");
            crate::v026g::bots::unit_spots::Stand {
                node,
                at: tactics.world.grid.position(node),
                ground: crate::v026g::bots::unit_spots::Ground::Clear,
                cover: 0,
                from_station_m: 0.0,
            }
        })
        .collect()
}

/// [Research] On a leash the cover is a stand of the unit: the nearest out of the enemy's fire (behind the field's wall);
/// with none in cover, none, and it fights from where it is.
#[test]
fn on_a_leash_the_cover_is_a_stand_of_the_unit_or_none() {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let c = CombatTuning::default();
    let me = body(0, 0, Vec3::new(34.0, 0.0, 35.0), 0.0);
    let mut view = view_of(vec![me.clone(), body(1, 1, Vec3::new(48.0, 0.0, 35.0), 0.0)]);
    view.clock = 2_000;
    let mut memory = Memory::default();
    sense(&mut memory, &[percept(1, Vec3::new(48.0, 0.0, 35.0), 2_000, Source::Seen)], 2_000);
    let think = |stands: &[crate::v026g::bots::unit_spots::Stand]| {
        let mut r = Reflex::default();
        r.maneuver.duel_until = 5_000;
        r.engage.target = Some(1);
        let sit = Situation { tactics: Some(&tactics), side: Some(0), leashed: Some(Leashed::new(stands)), ..Situation::of(&view) };
        let sought =
            r.break_sight(ThinkView { me: &me, sit: &sit, memory: &memory, now: 2_000 }, false, true, c.hide_m, &c, &mut Rng::new(7));
        (sought, r.maneuver.cover)
    };
    let behind = stands_at(&tactics, &[Vec3::new(34.0, 0.0, 35.0), Vec3::new(36.0, 0.0, 35.0), Vec3::new(36.0, 0.0, 18.0)]);
    let (sought, cover) = think(&behind);
    assert_eq!(sought, Sought::Began);
    let Cover::Hiding { at, .. } = cover else { panic!("{cover:?}") };
    assert!(at.distance_xz(Vec3::new(36.0, 0.0, 18.0)) < 1.0, "{at:?}");
    let open = stands_at(&tactics, &[Vec3::new(34.0, 0.0, 35.0), Vec3::new(36.0, 0.0, 35.0)]);
    let (sought, cover) = think(&open);
    assert_eq!(sought, Sought::NoSpot);
    assert!(matches!(cover, Cover::Open), "{cover:?}");
}

/// [Research] The end of a think on a leash: a push, a range step and a hide off the unit's stands end, a hide on one
/// stays, and the side step is off.
#[test]
fn a_leash_ends_what_would_take_the_legs_off_the_units_stands() {
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let stands = stands_at(&tactics, &[Vec3::new(34.0, 0.0, 35.0), Vec3::new(36.0, 0.0, 18.0)]);
    let leashed = Leashed::new(&stands);
    let hide = |at: Vec3| Cover::Hiding { at, enemy: Vec3::new(48.0, 0.0, 35.0), started: 0, arrived: None, wait_ms: 1_000, repeek: true };
    let mut r = Reflex::default();
    r.maneuver.push = Some(super::legs::Push { toward: Vec3::new(48.0, 0.0, 35.0), from: 0, until: 9_000, run: true, why: LegsWhy::Punish });
    r.outrange.range_step = Some(Vec3::new(30.0, 0.0, 35.0));
    r.maneuver.cover = hide(Vec3::new(20.0, 0.0, 35.0));
    r.footwork.strafe_fire = true;
    r.keep_on_leash(leashed);
    assert_eq!(r.maneuver.push, None);
    assert_eq!(r.outrange.range_step, None);
    assert!(matches!(r.maneuver.cover, Cover::Open));
    assert!(!r.footwork.strafe_fire);
    let on_a_stand = hide(stands[1].at);
    r.maneuver.cover = on_a_stand;
    r.keep_on_leash(leashed);
    assert_eq!(r.maneuver.cover, on_a_stand);
}

/// What the bots go by for the mechanism weapons with a trigger of their own (`4513` Flamethrower, `4514` Gatling):
/// - Flamethrower clamps engagement range to `10.5 m` and holds continuously with `pause = 0`.
/// - Gatling excludes `550 ms` cold spin-up from `Gun::shots_held` and holds `>= 550 + 900 ms` with `pause = 0`.
#[test]
fn mechanism_weapons_enforce_range_cap_and_spin_up() {
    use super::super::guns::{DICT_METRO_FLAMETHROWER, DICT_METRO_GATLING, Gun};

    let base_params = survarium::v026g::weapons::all()
        .iter()
        .find(|w| w.automatic() && w.magazine_capacity >= 30)
        .expect("an automatic weapon in game data");

    // 1. Flamethrower (4513): 10.5 m range cap, continuous stream.
    let mut flame_params = *base_params;
    flame_params.dict_id = DICT_METRO_FLAMETHROWER;
    flame_params.rounds_per_minute = 900;
    flame_params.magazine_capacity = 115;
    let flame = Gun::of(&flame_params);
    assert_eq!(flame.max_engage_m, Some(10.5));
    assert_eq!(flame.spin_up_ms, 0);
    assert!(flame.continuous_fire);

    let aim = AimTuning::default();
    assert_eq!(aim.combat.fire_range_m(&flame, 80.0), 10.5);
    assert_eq!(aim.combat.fire_range_m(&flame, 8.0), 8.0);

    // 2. Gatling (4514): 550 ms spin-up excluded from shots_held, sustained hold >= 1450 ms, pause = 0.
    let mut gatling_params = *base_params;
    gatling_params.dict_id = DICT_METRO_GATLING;
    gatling_params.rounds_per_minute = 600;
    gatling_params.magazine_capacity = 75;
    let gatling = Gun::of(&gatling_params);
    assert_eq!(gatling.max_engage_m, None);
    assert_eq!(gatling.spin_up_ms, 550);
    assert_eq!(gatling.shots_held(0), 0);
    assert_eq!(gatling.shots_held(550), 0, "spin-up time spends no rounds");
    assert_eq!(gatling.shots_held(600), 1, "first 50 ms past spin-up fires 1 round");
    assert_eq!(gatling.shots_held(1_450), 9, "900 ms at 600 RPM = 9 rounds");

    let mut rng = Rng::new(42);
    let mut r_gatling = Reflex::default();
    assert!(r_gatling.shot_wanted(&gatling, 2_000, 25.0, (&aim, 0.5), &mut rng));
    assert!(
        r_gatling.bursts.burst_until >= 2_000 + 550 + 900,
        "Gatling burst must clear spin-up + 900 ms: {}",
        r_gatling.bursts.burst_until - 2_000
    );
    assert_eq!(
        r_gatling.bursts.pause_until, r_gatling.bursts.burst_until,
        "Gatling pause_ms must be 0"
    );

    let mut r_flame = Reflex::default();
    assert!(r_flame.shot_wanted(&flame, 2_000, 8.0, (&aim, 0.5), &mut rng));
    assert!(r_flame.bursts.burst_until >= 2_900);
    assert_eq!(
        r_flame.bursts.pause_until, r_flame.bursts.burst_until,
        "Flamethrower pause_ms must be 0"
    );
}

/// The mechanism of its gun (a Tikhar's tank) is worked with the reload key: out of a fight, with nothing to load and the pressure a
/// world showed low, one stroke, and no other before a world of after it shows it low again. A stroke is no reload to the ledger.
#[test]
fn a_low_mechanism_is_pumped_with_the_reload_key() {
    use super::gun::{PUMP_STROKE_MS, PUMP_UNDER};
    let c = CombatTuning::default();
    let shown = |at: u32, state: GunAt, rounds: u32, pressure: Option<u8>| GunWorld { pressure, ..gun_at(at, state, rounds, Some(60)) };
    let mut r = gun_ledger(30, 60);
    keep_ticks(&mut r, 1_000, 2_000);
    assert_eq!(r.reload(false, 2_050, &c), 0, "no world has shown a mechanism");
    for (pressure, why) in [(None, "a gun without one"), (Some(PUMP_UNDER), "enough")] {
        r.gun_world(shown(1_900, GunAt::Idle, 30, pressure));
        assert_eq!(r.reload(false, 2_050, &c), 0, "{why}");
    }
    r.gun_world(shown(1_950, GunAt::Busy, 30, Some(PUMP_UNDER - 1)));
    assert_eq!(r.reload(true, 2_050, &c), 0, "an enemy in sight");
    r.cover_reload.known_line = Some((1, Vec3::new(10.0, 0.0, 0.0)));
    assert_eq!(r.reload(false, 2_050, &c), 0, "in a known enemy's line of fire");
    r.cover_reload.known_line = None;
    r.hands().held_mut().rounds = 5;
    assert_ne!(r.reload(false, 2_050, &c), 0, "a magazine to load comes first");
    assert_eq!(r.reload_note().map(|note| note.left), Some(5));

    // Just out of sight: the fight may go on.
    let mut r = gun_ledger(30, 60);
    keep_ticks(&mut r, 1_000, 2_000);
    r.gun_world(shown(1_950, GunAt::Idle, 30, Some(PUMP_UNDER - 1)));
    r.engage.last_seen = 2_000;
    assert_eq!(r.reload(false, 2_050, &c), 0, "an enemy seen a moment ago");
    assert_eq!(r.reload(false, 2_000 + c.reload_idle_ms, &c), key::RELOAD);

    // In a life with no reload before the stroke, and in one with.
    for reloaded in [false, true] {
        let mut r = gun_ledger(30, 60);
        if reloaded {
            r.hands().held_mut().rounds = 5;
            let ended = count_reload(&mut r, 1_000);
            keep_ticks(&mut r, 1_000, ended + 50);
        }
        let before = r.reload_note();
        assert_eq!(before.is_some(), reloaded);
        let now = 9_000;
        keep_ticks(&mut r, 8_000, now - 50);
        r.gun_world(shown(now - 100, GunAt::Idle, 30, Some(PUMP_UNDER - 1)));
        assert_eq!((r.hands().held().rounds, r.reload(false, now, &c)), (30, key::RELOAD), "reloaded before: {reloaded}");
        let done = now + PUMP_STROKE_MS;
        assert_eq!(r.gun.busy_until, done);
        assert_eq!(r.reload_state(), Some((now, done)), "the body is held as in a reload");
        keep_ticks(&mut r, now, done + 200);
        assert!(r.gun.journal.iter().all(|kept| kept.now < now || kept.reload.is_none()), "no reload to the count");
        let reads = r.gun_reads();
        // A world made in the stroke: the reload state, the pressure as before it, and the stroke's own clip.
        r.gun_world(shown(now + 450, GunAt::Reloading, 30, Some(PUMP_UNDER - 1)));
        assert_eq!(r.reload_clip(now + 450, guns::ReloadClip::Ends(now + 1_400)), None);
        assert_eq!((r.reload_note(), r.gun.busy_until), (before, done));
        assert_eq!(r.reload(false, done + 50, &c), 0, "one stroke, until a world of after it");
        r.gun_world(shown(done + 100, GunAt::Idle, 30, Some(40)));
        assert_eq!((r.reload_note(), r.gun_reads().reload_found, r.gun_reads().reload_ended), (before, reads.reload_found, reads.reload_ended));
        assert_eq!(r.reload(false, done + 250, &c), key::RELOAD, "still low: another");
        // A world shows the magazine was not full: the key began a reload, and the ledger has it.
        keep_ticks(&mut r, done + 250, done + 600);
        r.gun_world(shown(done + 500, GunAt::Reloading, 6, Some(40)));
        assert_eq!(r.gun_reads().reload_found, reads.reload_found + 1);
        assert_eq!(r.reload_note().map(|note| (note.at, note.left)), Some((done + 500, 6)));
        assert!(r.reload_under_way(done + 600).is_some());
    }
}
