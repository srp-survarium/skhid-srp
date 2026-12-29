//! A man who begins a motion at a door or with another is eased onto his place for it, and what becomes of such a motion
//! when the story teleports him.

use ::mission::map::Leaf;
use ::mission::story::{DoorWord, Pairing, Partners};
use ::mission::things::Door;
use ::mission::words::{LeafModel, Way};
use ::mission::Degrees;
use mapdata::Vec3;

use super::*;

/// A match of one player in which the story does `steps` once he comes to the bridge, in a mission with the calm baker
/// and weaver at its meeting and a door "hut" beside it. In come the player and the two, at places 1 and 2.
fn told(steps: Vec<Step>) -> Bench {
    let mut mission = with_calm_men(mission(Humans { least: 1, most: 1 }, 1));
    let villagers = mission.cast.groups.get_mut(&name("villagers")).expect("villagers");
    villagers.life = None;
    let People::Character(baker) = &mut villagers.people[0] else { panic!("{:?}", villagers.people) };
    baker.starts = Some(Start { at: name("meeting"), has_body: true, pose: None, gun: None });
    // `meeting` is another name for the bridge or a tree, as drawn: here always the bridge, the first.
    mission.head.variants[0].options.truncate(1);
    let meeting = mission.map.points[&name("bridge")].position;
    // The door's one leaf, shut, and its point before it: a few steps east of where the two begin.
    let hinge = Position { x: meeting.x + 4.0, ..meeting };
    let leaf = Leaf { hinge, shut: Degrees(90.0), open: Degrees(0.0), width: Metres(1.0), height: Metres(2.0), model: LeafModel::Pale };
    mission.map.leaves = vec![leaf];
    let before_it = Position { x: hinge.x + 0.5, z: hinge.z + 1.0, ..hinge };
    mission.map.points.insert(name("hut_door"), Point { position: before_it, yaw: None, ..mission.map.points[&name("bridge")] });
    let door = Door { at: name("hut_door"), title: None, starts_open: false, only: Default::default(), locked: false, key: None };
    mission.doors = [(name("hut"), door)].into();
    let pull = mission.shared.motions.openings.get_mut(&name("pull")).expect("an opening");
    // he takes this leaf from the side that pulls it: a clip of the game's list, for with one that it lacks the man only
    // stands, gets no job and is not eased
    (pull.clip, pull.usual) = (Some("doors/door_01_open_front_nowpn".into()), true);
    let push = mission.shared.motions.openings.get_mut(&name("push")).expect("an opening");
    (push.clip, push.usual, push.way) = (Some("doors/door_03_open_front".into()), false, Way::Push);
    lays_the_hand_over(&mut mission);
    let mission = with_rules(mission, vec![at_the_bridge(steps)]);
    let setup = roster(&mission, 1);
    let mut bench = patrol_bench_of(mission, setup, open_floor());
    assert!(bench.until(5_000, |bench| bench.clients[0].entered().len() == 3 && plays(bench)));
    let [x, y, z] = bridge();
    // The server has a man where the game shows him: the two are seen at their place before the player comes.
    show(&mut bench, 0, Some([-20.0, 0.0, 20.0]));
    for man in [1, 2] {
        show(&mut bench, man, Some([x, y, z]));
    }
    bench.run(5_000);
    show(&mut bench, 0, Some([x, y, z - 1.4]));
    bench
}

fn commands(bench: &Bench) -> Vec<Command> {
    bench.clients[0].sim.commands_until(bench.clock()).into_iter().map(|(_, command)| command).collect()
}

fn eased(bench: &Bench) -> Vec<(u8, mission_rule::Spot)> {
    let commands = commands(bench).into_iter();
    commands
        .filter_map(|command| match command {
            Command::Ease { place, to } => Some((place.get(), to)),
            _ => None,
        })
        .collect()
}

/// Waits until each of these places has a spot to stand at, then shows each a few centimetres and degrees off his own,
/// standing. Gives the spots.
fn stand_near<const N: usize>(bench: &mut Bench, places: [usize; N]) -> [(Vec3, f32); N] {
    let have = |bench: &Bench| places.map(|place| bench.game().stand_of_place(place));
    assert!(bench.until(10_000, |bench| have(bench).iter().all(Option::is_some)), "nowhere to stand: {:?}", commands(bench));
    let spots = have(bench).map(|spot| spot.expect("a spot"));
    for (place, (at, yaw)) in places.into_iter().zip(spots) {
        // Nearer than the 3 cm within which his bot stands: farther off it steps on, and a body that is only shown never gets there.
        show_looking(bench, place, [at.x + 0.02, at.y, at.z], yaw + 0.03);
    }
    spots
}

fn spot((at, yaw): (Vec3, f32)) -> mission_rule::Spot {
    mission_rule::Spot::at([at.x, at.z], yaw)
}

fn hand_over() -> Step {
    let men = [name("baker"), name("weaver")];
    Step::Deed(Deed::Pair(Pairing { partners: Partners::Men(men), motion: None, thing: None, within: Seconds(30.0) }))
}

fn is_pair(command: &Command) -> bool {
    matches!(command, Command::Pair { .. })
}

#[test]
fn a_man_who_takes_a_door_is_eased_onto_his_place_for_it() {
    let opens = Step::Deed(Deed::Door { door: name("hut"), word: DoorWord::Open, who: Some(name("weaver")) });
    let mut bench = told(vec![opens]);
    let [stand] = stand_near(&mut bench, [2]);
    assert!(bench.until(10_000, |bench| !eased(bench).is_empty()), "{:?}", commands(&bench));
    assert_eq!(eased(&bench), [(2, spot(stand))]);
    bench.assert_no_faults();
}

#[test]
fn the_two_of_a_motion_are_each_eased_onto_his_place_as_it_begins() {
    let mut bench = told(vec![hand_over()]);
    let stands = stand_near(&mut bench, [1, 2]);
    assert!(bench.until(10_000, |bench| eased(bench).len() == 2), "{:?}", commands(&bench));
    assert_eq!(eased(&bench), [(1, spot(stands[0])), (2, spot(stands[1]))]);
    assert_eq!(commands(&bench).iter().filter(|command| is_pair(command)).count(), 1);
    bench.assert_no_faults();
}

#[test]
fn a_man_who_is_teleported_out_of_a_motion_of_two_ends_it_for_both() {
    let moves = Step::Deed(Deed::Teleport { who: Who::Character(name("weaver")), at: vec![name("log")], black: true });
    // The story goes on at the motion's mark, while it still runs.
    let mut bench = told(vec![Step::Sequence(vec![hand_over(), moves])]);
    stand_near(&mut bench, [1, 2]);
    assert!(bench.until(10_000, |bench| commands(bench).iter().any(is_pair)), "they never begin");
    let landed = |bench: &Bench| commands(bench).iter().any(|command| matches!(command, Command::Teleport { to: Some(_), .. }));
    assert!(bench.until(10_000, |bench| landed(bench)), "he is never set down");
    bench.run(3_000);
    let told = commands(&bench);
    for man in [1, 2] {
        let ends = Command::Motion { place: Place::new(man).expect("a place"), motion: None };
        assert!(told.contains(&ends), "{man}: {told:?}");
    }
    assert_eq!(told.iter().filter(|command| is_pair(command)).count(), 1, "not begun again");
    bench.assert_no_faults();
}
