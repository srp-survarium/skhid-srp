//! Calm men at a pastime hold what it says, and carry the gun as it says.

use ::mission::map::Leg;
use ::mission::shared::{Bearing, Prop};
use ::mission::words::PropKind;
use mission_rule::MotionRow;

use super::*;
use crate::v026g::missions::{held_row, pose_row};

/// The men of the lodge have their pastime standing as this says.
fn at_a_pastime(gun: Gun, holding: Option<&str>) -> (Bench, Mission) {
    let (mut mission, first) = with_two_at_the_lodge();
    // a pose of its own for those who only stand, without a clip: the game's own stance
    let clip = holding.map(|_| "srp_talk_long".to_owned());
    let lean = Pose { clip, base: Base::Stand, stands_for: None, on: None, gun: None, height: None, room: None, into: None, out: None, alarm: None };
    mission.shared.motions.poses.insert(name("lean"), lean);
    let cigarette = Prop { kind: PropKind::Hand, model: "cigarette".to_owned(), lies: None };
    mission.shared.props.insert(name("cigarette"), cigarette);
    let bearing = Bearing { pose: name("lean"), gun: Some(gun), holding: holding.map(name) };
    for pastime in mission.shared.pastimes.values_mut() {
        pastime.men.low = 1.0;
        pastime.each = Some(bearing.clone());
    }
    let setup = roster(&mission, 1);
    let mut bench = patrol_bench_of(mission.clone(), setup, open_floor());
    let [door, fire] = [first + 1, first + 2].map(|place| u8::try_from(place).expect("a place"));
    show(&mut bench, 0, None);
    assert!(bench.until(3_000, |bench| [door, fire].iter().all(|p| bench.clients[0].entered().contains(p)) && plays(bench)));
    for place in [door, fire] {
        if let Some(post) = bench.game().duty_point_of(usize::from(place)) {
            show(&mut bench, usize::from(place), Some([post.x, post.y, post.z]));
        }
    }
    (bench, mission)
}

/// Each motion that anybody has been told, with his place, in the order of the telling.
fn motions(bench: &Bench) -> Vec<(u8, Option<MotionRow>)> {
    let commands = bench.clients[0].sim.commands_until(bench.clock()).into_iter();
    let motions = commands.filter_map(|(_, command)| match command {
        Command::Motion { place, motion } => Some((place.get(), motion)),
        _ => None,
    });
    motions.collect()
}

#[test]
fn a_man_holds_the_thing_of_his_pastime_until_he_is_troubled() {
    let (mut bench, mission) = at_a_pastime(Gun::Down, Some("cigarette"));
    let held = held_row(&mission, &name("lean"), &name("cigarette")).expect("a row");
    assert_ne!(Some(held), pose_row(&mission.shared.motions, "lean"));
    let holder = |bench: &Bench| motions(bench).into_iter().find(|&(_, motion)| motion == Some(held)).map(|(place, _)| place);
    assert!(bench.until(60_000, |bench| holder(bench).is_some()), "nobody holds it: {:?}", motions(&bench));
    let place = holder(&bench).expect("just seen");
    let plays_it = |bench: &Bench| bench.clients[0].sim.motion_at(bench.clock(), Place::new(place).expect("a place")).is_some();
    bench.run(500);
    assert!(plays_it(&bench));
    show(&mut bench, 0, Some(bridge()));
    assert!(bench.until(10_000, |bench| !plays_it(bench)), "the player at his side does not end it: {:?}", motions(&bench));
    bench.assert_no_faults();
}

#[test]
fn who_has_his_gun_ready_for_his_pastime_is_not_shown_calm() {
    let calm = |bench: &Bench| {
        let entered = bench.clients[0].entered().into_iter();
        entered.filter(|&place| calm_and_commands(bench, place).0).count()
    };
    let [ready, low] = [Gun::Ready, Gun::Down].map(|gun| {
        let (mut bench, _) = at_a_pastime(gun, None);
        bench.run(60_000);
        bench.assert_no_faults();
        calm(&bench)
    });
    assert!(ready < low, "ready: {ready}, low: {low}");
}

#[test]
fn a_man_at_a_stop_that_has_his_gun_ready_is_not_shown_calm_there() {
    let man = 2;
    let calm_after = |gun: Gun| {
        let mut mission = with_calm_men(with_a_patrol(1));
        mission.cast.groups.get_mut(&name("villagers")).expect("villagers").side = name("millers");
        for leg in mission.map.routes.values_mut().flat_map(|route| &mut route.way) {
            match leg {
                Leg::Stop(stop) => (stop.gun, stop.act, stop.meet) = (Some(gun), None, false),
                Leg::Fork(ways) => ways.values_mut().flatten().for_each(|stop| (stop.gun, stop.act, stop.meet) = (Some(gun), None, false)),
            }
        }
        let mut bench = patrol_bench(mission, open_floor());
        show(&mut bench, 0, None);
        assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&man) && plays(bench)));
        show(&mut bench, usize::from(man), Some(bridge()));
        bench.run(5_000);
        bench.assert_no_faults();
        calm_and_commands(&bench, man).0
    };
    assert!(calm_after(Gun::Down));
    assert!(!calm_after(Gun::Ready));
}
