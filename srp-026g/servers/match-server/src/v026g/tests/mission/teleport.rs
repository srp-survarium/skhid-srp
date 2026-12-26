//! The story's `teleport`, as a mission's games are told of it.

use mission_rule::{Aside, Command, FADE_MS, Landing};
use mission_run::meadow::WAY_OUT;

use super::*;

/// What the game of place 0 has been told of teleports so far: the tick, the place, and where he stands from then on.
/// None: his own picture goes black.
fn teleports(bench: &Bench) -> Vec<(u32, u8, Option<Landing>)> {
    let commands = bench.clients[0].sim.commands_until(bench.clock()).into_iter();
    commands
        .filter_map(|(at, command)| match command {
            Command::Teleport { place, to } => Some((at, place.get(), to)),
            _ => None,
        })
        .collect()
}

/// Who has been set down where: the place, and the landing.
fn landings(bench: &Bench) -> Vec<(u8, Landing)> {
    teleports(bench).into_iter().filter_map(|(_, place, to)| Some((place, to?))).collect()
}

fn on(mission: &Mission, point: &str) -> Landing {
    Landing::on(row_at(mission, &name(point)).expect("a point"))
}

fn teleport(who: Who, at: &[&str]) -> Step {
    let at = at.iter().map(|point| name(point)).collect();
    Step::Deed(Deed::Teleport { who, at, black: true })
}

fn point(mission: &Mission, point: &str) -> [f32; 3] {
    let at = mission.map.points[&name(point)].position;
    [at.x, at.y, at.z].map(|metres| metres as f32)
}

/// A match of so many players whose story does `step` once one of them comes to the bridge, with so many weavers. All are
/// in and every game shows them: the players at the bridge's end, the weavers off the way. The weavers' places follow the
/// players' and the baker's, who has no body.
fn told_at_the_bridge(humans: u8, weavers: usize, step: Step) -> (Bench, Mission) {
    let (mut bench, mission) = ready_by_the_bridge(humans, weavers, step);
    come_to_the_bridge(&mut bench, humans);
    (bench, mission)
}

fn come_to_the_bridge(bench: &mut Bench, humans: u8) {
    let [x, y, z] = bridge();
    for player in 0..humans {
        shows(bench, humans, player.into(), Some([x, y, z + 1.5 * f32::from(player)]));
    }
}

/// [`told_at_the_bridge`] before the players have come to it.
fn ready_by_the_bridge(humans: u8, weavers: usize, step: Step) -> (Bench, Mission) {
    let mission = with_rules(mission(Humans { least: humans.into(), most: 3 }, weavers), vec![at_the_bridge(vec![step])]);
    let setup = roster(&mission, humans.into());
    let mut bench = patrol_bench_of(mission.clone(), setup, open_floor());
    for player in 1..usize::from(humans) {
        bench.join(player);
    }
    let first = usize::from(humans) + 1;
    assert!(bench.until(5_000, |bench| bench.clients[0].entered().len() == usize::from(humans) + weavers && plays(bench)));
    for weaver in 0..weavers {
        shows(&mut bench, humans, first + weaver, Some([-10.0 - 2.0 * weaver as f32, 0.0, 10.0]));
    }
    (bench, mission)
}

fn shows(bench: &mut Bench, games: u8, place: usize, at: Option<[f32; 3]>) {
    for game in 0..usize::from(games) {
        show_in(bench, game, place, at);
    }
}

#[test]
fn a_character_is_set_down_at_the_point_and_nobody_else_is_touched() {
    let (mut bench, mission) = told_at_the_bridge(1, 1, teleport(Who::Character(name("weaver")), &["log"]));
    assert!(bench.until(10_000, |bench| !landings(bench).is_empty()), "he is never set down");
    bench.run(3_000);
    // No player is moved, so nobody's picture goes black.
    assert_eq!(teleports(&bench).len(), 1);
    assert_eq!(landings(&bench), [(2, on(&mission, "log"))]);
    bench.assert_no_faults();
}

#[test]
fn three_players_go_black_together_and_then_each_to_his_point() {
    let points = ["log", "tree_1", "room"];
    let (mut bench, mission) = told_at_the_bridge(3, 1, teleport(Who::Humans, &points));
    assert!(bench.until(10_000, |bench| landings(bench).len() == 3), "{:?}", teleports(&bench));
    let told = teleports(&bench);
    let blacks: Vec<(u32, u8)> = told.iter().filter(|one| one.2.is_none()).map(|&(at, place, _)| (at, place)).collect();
    assert_eq!(blacks.iter().map(|one| one.1).collect::<BTreeSet<_>>(), BTreeSet::from([0, 1, 2]));
    // Each is moved only once his own picture is whole black.
    let own: BTreeMap<u8, u32> = blacks.iter().map(|&(at, place)| (place, at)).collect();
    let moved = told.iter().filter(|one| one.2.is_some());
    assert!(moved.clone().all(|&(at, place, _)| at >= own[&place] + FADE_MS), "moved in sight: {told:?}");
    let stands: BTreeMap<u8, Landing> = landings(&bench).into_iter().collect();
    assert_eq!(stands, BTreeMap::from([0, 1, 2].map(|place| (place, on(&mission, points[usize::from(place)])))));
    bench.assert_no_faults();
}

#[test]
fn a_group_goes_together_and_its_dead_and_its_man_without_a_body_stay() {
    let villagers = Who::Company(Company::Group(name("villagers")));
    let (mut bench, _) = told_at_the_bridge(1, 2, teleport(villagers, &["log", "tree_1", "room"]));
    shows(&mut bench, 1, 3, None);
    assert!(bench.until(10_000, |bench| !landings(bench).is_empty()));
    bench.run(6_000);
    let moved: Vec<u8> = landings(&bench).iter().map(|one| one.0).collect();
    assert_eq!(moved, [2], "place 3 is dead, and the baker at place 1 has no body");
    bench.assert_no_faults();
}

/// The player stays on the point that the weaver is sent to.
#[test]
fn a_man_waits_for_a_taken_point_and_is_set_down_beside_it_in_the_end() {
    let (mut bench, mission) = told_at_the_bridge(1, 1, teleport(Who::Character(name("weaver")), &["bridge"]));
    bench.run(3_000);
    assert_eq!(teleports(&bench), []);
    assert!(bench.until(8_000, |bench| !landings(bench).is_empty()), "the story's man is held back for good");
    bench.run(3_000);
    let [(2, landing)] = landings(&bench)[..] else { panic!("{:?}", landings(&bench)) };
    assert_eq!(landing.point, on(&mission, "bridge").point);
    assert_ne!(landing.aside, Aside::ON);
    bench.assert_no_faults();
}

#[test]
fn a_man_who_is_set_down_goes_on_with_his_order() {
    let weaver = || Who::Character(name("weaver"));
    let order = Order::Follow { who: Who::Humans, listens: false };
    let both = Step::Sequence(vec![
        Step::Deed(Deed::Order { who: weaver(), order: order.clone() }),
        teleport(weaver(), &["log"]),
    ]);
    let (mut bench, mission) = told_at_the_bridge(1, 1, both);
    assert!(bench.until(10_000, |bench| !landings(bench).is_empty()));
    bench.run(500);
    let log = mission.map.points[&name("log")].position;
    assert!(sets_off_when_shown_at(&mut bench, 2, log), "he stands where he was set down");
    assert_eq!(bench.game().order_of(1), Some(order));
    bench.assert_no_faults();
}

/// A scene of the baker's whose second shot begins by setting him down elsewhere, behind the black of the join. `apart`:
/// what it does as captions besides saying its lines.
fn talk_that_moves(apart: &str) -> String {
    format!(
        "
    mark at=bridge
    needs calm-within=30 together=10 wait=5
    actors baker
    shot close=baker for=3 {{
        say baker \"First.\"
    }}
    shot with=baker side=beside for=3 through=black {{
        teleport baker at=\"tree\"
        say baker \"Second.\"
    }}
    captions-only {{
        say baker \"First.\"
        {apart}
        say baker \"Second.\"
    }}"
    )
}

/// A match of one player in which that scene is shown at once; he stands `east` of the bridge, the baker on it.
fn scene_that_moves(apart: &str, east: f32) -> (Bench, Landing) {
    let chat = talk_that_moves(apart);
    // The match goes on after the scene.
    let stage = format!("\n on entered {{\n show chat\n }}{WAY_OUT}");
    let bell = Bell { stages: &[("talking", &stage)], cutscene: Some(("chat", &chat)), ..Bell::default() };
    let mission = bell.compiled();
    let landing = on(&mission, "tree");
    let [x, y, z] = point(&mission, "bridge");
    let setup = roster(&mission, 1);
    let mut bench = patrol_bench_of(mission, setup, open_floor());
    assert!(bench.until(5_000, |bench| bench.clients[0].entered().contains(&1) && plays(bench)));
    bench.clients[0].say_on_panel(0, "L en");
    show(&mut bench, 0, Some([x + east, y, z]));
    show(&mut bench, 1, Some([x, y, z]));
    (bench, landing)
}

fn is_black(bench: &Bench, at: u32) -> bool {
    bench.clients[0].sim.mission_at(at).view().is_some_and(|(view, _)| view.black)
}

#[test]
fn a_man_is_set_down_in_the_black_before_the_shot_that_shows_him_elsewhere() {
    let (mut bench, landing) = scene_that_moves("", -1.0);
    assert!(bench.until(30_000, |bench| !teleports(bench).is_empty()), "he is never set down");
    bench.run(3_000);
    let [(at, 1, Some(to))] = teleports(&bench)[..] else { panic!("{:?}", teleports(&bench)) };
    assert_eq!((to, is_black(&bench, at)), (landing, true));
    bench.assert_no_faults();
}

#[test]
fn a_skipped_scene_still_sets_its_man_down_in_the_black() {
    let (mut bench, landing) = scene_that_moves("", -1.0);
    assert!(bench.until(30_000, |bench| bench.clients[0].sim.mission_at(bench.clock()).view().is_some()), "no scene");
    bench.run(1_500);
    assert_eq!(teleports(&bench), []);
    bench.clients[0].say_on_panel(1, "X");
    assert!(bench.until(10_000, |bench| !teleports(bench).is_empty()));
    bench.run(3_000);
    let [(at, 1, Some(to))] = teleports(&bench)[..] else { panic!("{:?}", teleports(&bench)) };
    assert_eq!((to, is_black(&bench, at)), (landing, true));
    assert!(!is_black(&bench, bench.clock()), "it is over");
    bench.assert_no_faults();
}

/// The player stands too far off for the scene, which plays as captions.
#[test]
fn a_scene_that_plays_as_captions_moves_whom_its_captions_move_and_no_other() {
    for (apart, moves) in [("", false), ("teleport baker at=\"tree\"", true)] {
        let (mut bench, landing) = scene_that_moves(apart, 20.0);
        bench.run(25_000);
        let expected: &[(u8, Landing)] = if moves { &[(1, landing)] } else { &[] };
        assert_eq!(landings(&bench), expected, "{apart:?}");
        assert_eq!(teleports(&bench).len(), expected.len(), "nobody's picture goes black");
        bench.assert_no_faults();
    }
}

#[test]
fn a_man_who_is_set_down_while_he_holds_the_map_out_is_parted_from_the_player() {
    let weaver = Who::Character(name("weaver"));
    let later = Step::Sequence(vec![Step::Wait(Seconds(12.0)), teleport(weaver, &["log"])]);
    let mut hand_over = HandOver::offered_beside(60.0, vec![later]);
    hand_over.until_he_holds_it_out();
    assert!(hand_over.bench.until(15_000, |bench| !landings(bench).is_empty()), "he is never set down");
    hand_over.until_he_plays(3_000, None);
    hand_over.bench.run(5_000);
    hand_over.until_he_plays(0, None);
    assert_ne!(hand_over.prompt().as_deref(), Some("U take -|Villager"), "nothing is offered any more");
    hand_over.bench.assert_no_faults();
}

/// From now on, or no more, nothing that the server commands reaches the game of place 0; the rest of its line carries on.
fn deaf(bench: &mut Bench, is_deaf: bool) {
    let is_a_value = move |datagram: &[u8]| datagram.windows(3).any(|bytes| bytes[0] == id::PROFILE_INPUT_RELAY && bytes[2] < mission_rule::PLACES);
    bench.clients[0].lose = is_deaf.then(|| Box::new(move |datagram: &[u8]| is_a_value(datagram)) as _);
}

/// The blacks that the game has played, by their ticks.
fn blacks(bench: &Bench) -> Vec<u32> {
    teleports(bench).into_iter().filter(|one| one.2.is_none()).map(|one| one.0).collect()
}

fn lands_at(bench: &Bench) -> Vec<u32> {
    teleports(bench).into_iter().filter(|one| one.2.is_some()).map(|one| one.0).collect()
}

#[test]
fn a_landing_that_got_lost_is_sent_again_once() {
    let (mut bench, mission) = ready_by_the_bridge(1, 1, teleport(Who::Character(name("weaver")), &["log"]));
    deaf(&mut bench, true);
    come_to_the_bridge(&mut bench, 1);
    let from = bench.clock();
    bench.run(1_600);
    deaf(&mut bench, false);
    assert!(bench.until(8_000, |bench| !landings(bench).is_empty()), "he is never set down");
    bench.run(6_000);
    assert_eq!(landings(&bench), [(2, on(&mission, "log"))]);
    assert!(lands_at(&bench)[0] > from + 1_000, "it is the second one: {:?}", teleports(&bench));
    bench.assert_no_faults();
}

#[test]
fn a_black_that_got_lost_is_sent_again_and_whole_before_the_landing() {
    let (mut bench, mission) = ready_by_the_bridge(1, 1, teleport(Who::Humans, &["log"]));
    deaf(&mut bench, true);
    come_to_the_bridge(&mut bench, 1);
    let from = bench.clock();
    bench.run(1_600);
    assert_eq!(teleports(&bench), []);
    deaf(&mut bench, false);
    assert!(bench.until(8_000, |bench| !landings(bench).is_empty()), "he is never set down");
    bench.run(6_000);
    let (black, landing) = (blacks(&bench), lands_at(&bench));
    assert_eq!((black.len(), landing.len()), (1, 1), "{:?}", teleports(&bench));
    assert!(black[0] > from + 1_000, "it is a new one");
    assert!(landing[0] >= black[0] + FADE_MS && landing[0] < black[0] + mission_rule::BLACKOUT_MS, "{:?}", teleports(&bench));
    assert_eq!(landings(&bench), [(0, on(&mission, "log"))]);
    bench.assert_no_faults();
}

#[test]
fn a_player_whose_landing_got_lost_goes_black_again_before_he_is_moved() {
    let (mut bench, _) = told_at_the_bridge(1, 1, teleport(Who::Humans, &["log"]));
    assert!(bench.until(5_000, |bench| !blacks(bench).is_empty()), "no black");
    deaf(&mut bench, true);
    bench.run(2_000);
    assert_eq!(landings(&bench), []);
    deaf(&mut bench, false);
    assert!(bench.until(8_000, |bench| !landings(bench).is_empty()), "he is never set down");
    bench.run(6_000);
    let (black, landing) = (blacks(&bench), lands_at(&bench));
    assert_eq!((black.len(), landing.len()), (2, 1), "{:?}", teleports(&bench));
    assert!(landing[0] >= black[1] + FADE_MS && landing[0] < black[1] + mission_rule::BLACKOUT_MS, "{:?}", teleports(&bench));
    bench.assert_no_faults();
}

#[test]
fn a_landing_that_got_lost_twice_arrives_the_third_time() {
    let (mut bench, mission) = ready_by_the_bridge(1, 1, teleport(Who::Character(name("weaver")), &["log"]));
    deaf(&mut bench, true);
    come_to_the_bridge(&mut bench, 1);
    bench.run(3_200);
    deaf(&mut bench, false);
    assert!(bench.until(8_000, |bench| !landings(bench).is_empty()), "he is never set down");
    bench.run(6_000);
    assert_eq!(landings(&bench), [(2, on(&mission, "log"))]);
    bench.assert_no_faults();
}

#[test]
fn a_move_that_is_always_lost_is_given_up_and_not_done_late() {
    let (mut bench, _) = ready_by_the_bridge(1, 1, teleport(Who::Character(name("weaver")), &["log"]));
    deaf(&mut bench, true);
    come_to_the_bridge(&mut bench, 1);
    bench.run(12_000);
    deaf(&mut bench, false);
    bench.run(10_000);
    assert_eq!(teleports(&bench), [], "none late");
    assert!(plays(&bench), "the mission goes on");
    bench.assert_no_faults();
}

#[test]
fn a_scene_waits_in_its_black_for_a_landing_that_got_lost() {
    let (mut bench, landing) = scene_that_moves("", -1.0);
    assert!(bench.until(30_000, |bench| is_black(bench, bench.clock())), "no black before the second shot");
    deaf(&mut bench, true);
    bench.run(1_600);
    assert_eq!(teleports(&bench), []);
    deaf(&mut bench, false);
    assert!(bench.until(10_000, |bench| !teleports(bench).is_empty()), "he is never set down");
    bench.run(100);
    let [(at, 1, Some(to))] = teleports(&bench)[..] else { panic!("{:?}", teleports(&bench)) };
    assert_eq!((to, is_black(&bench, at)), (landing, true), "behind the black that was to hide it");
    assert!(bench.until(15_000, |bench| bench.clients[0].sim.mission_at(bench.clock()).view().is_none()), "the scene never ends");
    bench.assert_no_faults();
}

/// The player holds the key at a use with work of his hands, and is moved away from it.
#[test]
fn a_player_who_is_moved_from_his_work_is_told_to_end_it() {
    let mut mission = mission(Humans { least: 1, most: 1 }, 1);
    let uses = Happening::Use { spot: Spot::Character(name("weaver")), hold: Some(Seconds(30.0)) };
    // a work that the kept mission's motions have: a server refuses a mission whose use names another. Its clip is here
    // one of the game's list, for with one that it lacks the games are told no job
    let work = mission.shared.motions.works.get_mut(&name("mend")).expect("a work");
    (work.clip, work.base) = ("srp_fire_hold".into(), Base::Crouch);
    let works = Rule { motion: Some(name("mend")), prompt: Some(Text::read("Mend").expect("a text")), ..once(uses, Vec::new()) };
    let moves = at_the_bridge(vec![Step::Wait(Seconds(10.0)), teleport(Who::Humans, &["log"])]);
    mission = with_rules(mission, vec![works, moves]);
    // the weaver stands at the meeting, which has to be the bridge that the player stands at
    mission.head.variants[0].options.truncate(1);
    let setup = roster(&mission, 1);
    let mut bench = patrol_bench_of(mission.clone(), setup, open_floor());
    assert!(bench.until(5_000, |bench| bench.clients[0].entered().len() == 2 && plays(bench)));
    let [x, y, z] = bridge();
    show(&mut bench, 2, Some([x, y, z]));
    // before him and looking at him, as the use key asks
    show(&mut bench, 0, Some([x, y, z - 1.4]));
    // the story offers its uses from its first look on, which comes some time after the match plays
    bench.run(3_000);
    uses_what_he_looks_at(&mut bench.clients[0]);
    let jobs = |bench: &Bench| {
        let commands = bench.clients[0].sim.commands_until(bench.clock()).into_iter();
        let jobs = commands.filter_map(|(_, command)| match command {
            Command::Job { place, motion } => Some((place.get(), motion.is_some())),
            _ => None,
        });
        jobs.collect::<Vec<_>>()
    };
    assert!(bench.until(2_000, |bench| jobs(bench) == [(0, true)]), "{:?}", jobs(&bench));
    assert!(bench.until(8_000, |bench| !landings(bench).is_empty()), "he is never set down");
    let [x, y, z] = point(&mission, "log");
    show(&mut bench, 0, Some([x, y, z]));
    assert!(bench.until(5_000, |bench| jobs(bench) == [(0, true), (0, false)]), "{:?}", jobs(&bench));
    bench.assert_no_faults();
}
