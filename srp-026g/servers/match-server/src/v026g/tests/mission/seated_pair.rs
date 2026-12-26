//! Two men who sit side by side make a motion of two where they sit, and sit on after it.

use ::mission::Span;
use ::mission::map::Seat;
use ::mission::story::{Pairing, Partners};
use ::mission::words::Rest;
use mission_rule::MotionRow;

use super::*;
use crate::v026g::missions::{pose_row, stays_row};

/// The baker and the weaver sit a metre apart, and once the player comes to the bridge they make a motion of two. In come
/// the player and the two, at places 1 and 2.
fn sat() -> (Bench, Mission) {
    let mut mission = with_calm_men(mission(Humans { least: 1, most: 1 }, 1));
    mission.cast.groups.get_mut(&name("villagers")).expect("villagers").life = None;
    mission.head.variants[0].options.truncate(1);
    // the baker comes into the match only with a body of its own; with no life at a place he has none in the kept mission
    let villagers = &mut mission.cast.groups.get_mut(&name("villagers")).expect("villagers").people;
    let People::Character(baker) = &mut villagers[0] else { panic!("{villagers:?}") };
    baker.starts.as_mut().expect("a start").has_body = true;
    let bridge_point = mission.map.points[&name("bridge")].clone();
    let seat = Some(Seat { height: Metres(0.45), kind: Rest::Seat });
    for (says, east) in [("seat_a", 0.0), ("seat_b", 1.0)] {
        let position = Position { x: bridge_point.position.x + east, ..bridge_point.position };
        let point = Point { position, yaw: Some(::mission::Degrees(0.0)), seat, ..bridge_point.clone() };
        mission.map.points.insert(name(says), point);
    }
    let act = |clip: &str| Act { clip: Some(clip.to_owned()), length: None, mark: None, from: None, to: None, gun: None };
    mission.shared.motions.acts.insert(name("down"), act("srp_fire_in"));
    mission.shared.motions.acts.insert(name("up"), act("srp_fire_out"));
    let sit = Pose {
        clip: Some("srp_fire_hold".to_owned()),
        base: Base::Crouch,
        stands_for: None,
        on: Some(Rest::Seat),
        gun: Some(Gun::Down),
        height: Some(Span { low: 0.3, high: 0.6 }),
        room: None,
        into: Some(name("down")),
        out: Some(name("up")),
        alarm: None,
    };
    mission.shared.motions.poses.retain(|_, pose| pose.on.is_none());
    mission.shared.motions.poses.insert(name("sit"), sit);
    // a metre to his side, looking the same way
    let pair = Pair {
        clips: ["06_bridge_prisoner_free_1".to_owned(), "06_bridge_prisoner_release_knee".to_owned()],
        length: Seconds(7.8),
        mark: Seconds(3.8),
        apart: Metres(0.0),
        aside: Metres(1.0),
        usual: true,
        wait_mark: None,
    };
    mission.shared.motions.pairs = BTreeMap::from([(name("share"), pair)]);
    let men = [name("baker"), name("weaver")];
    let pairing = Pairing { partners: Partners::Men(men.clone()), motion: None, thing: None, within: Seconds(30.0) };
    let mission = with_rules(mission, vec![at_the_bridge(vec![Step::Deed(Deed::Pair(pairing))])]);
    let setup = roster(&mission, 1);
    let mut bench = patrol_bench_of(mission.clone(), setup, open_floor());
    show(&mut bench, 0, Some([-20.0, 0.0, 20.0]));
    assert!(bench.until(5_000, |bench| bench.clients[0].entered().len() == 3 && plays(bench)));
    let [baker, weaver] = men.each_ref().map(|man| mission.cast.man(man));
    for (man, seat) in [(baker, "seat_a"), (weaver, "seat_b")] {
        let stays = Order::Stay { at: name(seat), pose: Some(name("sit")) };
        bench.server.games.get_mut(&bench.match_id).expect("the match is running").order(&[man], Some(&stays));
    }
    for (place, seat) in [(1, "seat_a"), (2, "seat_b")] {
        let at = mission.map.points[&name(seat)].position;
        show_looking(&mut bench, place, [at.x, at.y, at.z].map(|metres| metres as f32), 0.0);
    }
    (bench, mission)
}

fn commands(bench: &Bench) -> Vec<Command> {
    bench.clients[0].sim.commands_until(bench.clock()).into_iter().map(|(_, command)| command).collect()
}

/// The rows that the man at `place` has been told in `commands`, in their order.
fn told_rows(commands: &[Command], place: u8) -> Vec<MotionRow> {
    let rows = commands.iter().filter_map(|command| match *command {
        Command::Motion { place: of, motion } if of.get() == place => motion,
        _ => None,
    });
    rows.collect()
}

#[test]
fn who_sat_through_a_motion_of_two_is_not_told_to_sit_down_again() {
    let (mut bench, mission) = sat();
    let sits = pose_row(&mission.shared.motions, "sit").expect("a row");
    let sits_on = stays_row(&mission, sits).expect("a row without the way in");
    let both_told = |bench: &Bench, row| [1, 2].iter().all(|&place| told_rows(&commands(bench), place).contains(&row));
    assert!(bench.until(10_000, |bench| both_told(bench, sits)), "they never sit: {:?}", commands(&bench));
    bench.run(6_000);
    let [x, y, z] = bridge();
    show(&mut bench, 0, Some([x, y, z - 1.4]));
    assert!(bench.until(10_000, |bench| both_told(bench, sits_on)), "they are not told to sit on: {:?}", commands(&bench));
    bench.run(5_000);
    let told = commands(&bench);
    let begins = told.iter().position(|command| matches!(command, Command::Pair { .. })).expect("they make their motion");
    for place in [1, 2] {
        assert_eq!(told_rows(&told[begins..], place), [sits_on], "{told:?}");
    }
    assert!(!told.iter().any(|command| matches!(command, Command::Ease { .. })), "who sits is not moved: {told:?}");
    bench.assert_no_faults();
}
