//! Players as actors of a short scene: who is one, what he is told, and that no way out of a scene leaves it, or him,
//! held.

use ::mission::map::Seat;
use ::mission::motions::Pair;
use ::mission::story::Order;
use ::mission::words::Rest;
use ::mission::Span;
use mission_rule::{Aim, Command, Direction, Gaze, Place};
use mission_run::meadow::WAY_OUT;

use super::*;

/// A scene of the baker's with places for players. The first of them it sets down, turns and sends to walk, the second
/// it sets down and turns; after it the first is set down again.
const SCENE: &str = "
    players most=3
    mark at=bridge
    needs calm-within=30 together=10 wait=5
    actors baker
    shot close=baker for=3 through=black {
        teleport player_1 at=\"tree\"
        teleport player_2 at=\"weir\"
        say baker \"First.\"
    }
    shot with=baker side=beside for=4 {
        pose player_1 easy gun=hidden
        face player_1 at=baker
        face player_2 at=baker
        go player_1 to=tree timeout=2
        say baker \"Second.\"
    }
    shot through=own-eyes for=4 {
        face player_1 at=tree
        at 2 {
            face player_1 at=weir
        }
    }
    after {
        teleport player_1 at=\"tree\"
    }
    captions-only {
        say baker \"First.\"
        say baker \"Second.\"
    }";

#[test]
fn a_players_own_eyes_are_turned_in_a_shot() {
    let mut bench = shown(1, 1.0);
    until_told(&mut bench, 0);
    ends(&mut bench);
    let mut looks = Vec::new();
    for (_, command) in commands(&bench) {
        if let Command::Direct { place, direction: Some(Direction { aim: Aim::Look(gaze), .. }) } = command
            && place.get() == 0
            && looks.last() != Some(&gaze)
        {
            looks.push(gaze);
        }
    }
    // at the baker, then in the shot through his own eyes at the one point and then at the other
    assert!(looks.len() >= 3, "{looks:?}");
}

/// A match of so many players in which that scene is shown at once. Each stands `east` of the bridge, one behind the
/// other, and the baker on it.
fn shown(humans: u8, east: f32) -> Bench {
    let stage = format!("\n on entered {{\n show chat\n }}{WAY_OUT}");
    let stages = [("talking", stage.as_str())];
    let motions = "pose easy clip=\"srp_talk_long\" base=stand\n";
    let bell = Bell { stages: &stages, cutscene: Some(("chat", SCENE)), humans: Some((1, 3)), motions, ..Bell::default() };
    let mut mission = bell.compiled();
    mission.head.restarts = 2;
    let setup = roster(&mission, humans.into());
    let mut bench = patrol_bench_of(mission, setup, open_floor());
    for player in 1..usize::from(humans) {
        bench.join(player);
    }
    assert!(bench.until(5_000, |bench| bench.clients[0].entered().len() > usize::from(humans) && plays(bench)));
    for player in 0..usize::from(humans) {
        bench.clients[player].say_on_panel(0, "L en");
    }
    stands(&mut bench, humans, east);
    bench
}

/// Every game shows the players `east` of the bridge and the baker on it.
fn stands(bench: &mut Bench, humans: u8, east: f32) {
    let [x, y, z] = bridge();
    for player in 0..humans {
        everyone_shows(bench, humans, player.into(), Some([x + east, y, z + 1.5 * f32::from(player)]));
    }
    everyone_shows(bench, humans, humans.into(), Some([x, y, z]));
}

fn everyone_shows(bench: &mut Bench, games: u8, place: usize, at: Option<[f32; 3]>) {
    for game in 0..usize::from(games) {
        show_in(bench, game, place, at);
    }
}

fn direction(bench: &Bench, place: u8) -> Option<Direction> {
    bench.clients[0].sim.mission_at(bench.clock()).direction(Place::new(place).expect("a place"))
}

fn in_scene(bench: &Bench) -> bool {
    bench.clients[0].sim.mission_at(bench.clock()).view().is_some()
}

/// One of the scene's own pictures is shown. The black of a restart holds the players too, and has no shot.
fn scene_runs(bench: &Bench) -> bool {
    bench.clients[0].sim.mission_at(bench.clock()).view().is_some_and(|(view, _)| view.shot.is_some())
}

fn gun_is_away(bench: &Bench, place: u8) -> bool {
    bench.clients[0].sim.mission_at(bench.clock()).stowed(Place::new(place).expect("a place"))
}

fn commands(bench: &Bench) -> Vec<(u32, Command)> {
    bench.clients[0].sim.commands_until(bench.clock())
}

/// The places that have been told to be actors, in the order of their first telling.
fn told(bench: &Bench) -> Vec<u8> {
    let mut told = Vec::new();
    for (_, command) in commands(bench) {
        match command {
            Command::Direct { place, .. } if !told.contains(&place.get()) => told.push(place.get()),
            _ => {}
        }
    }
    told
}

/// The places that have been set down somewhere, each time.
fn set_down(bench: &Bench) -> Vec<u8> {
    let commands = commands(bench).into_iter();
    commands
        .filter_map(|(_, command)| match command {
            Command::Teleport { place, to: Some(_) } => Some(place.get()),
            _ => None,
        })
        .collect()
}

/// The scene begins and ends, and nobody is an actor once it has. The actors are told before the games have the
/// camera, so one who has been told is not yet one who sees it.
fn ends(bench: &mut Bench) {
    assert!(bench.until(40_000, |bench| scene_runs(bench)), "the scene never begins");
    over(bench);
}

/// The scene that runs ends, and nobody is an actor once it has.
fn over(bench: &mut Bench) {
    assert!(bench.until(40_000, |bench| !in_scene(bench)), "the scene never ends");
    bench.run(500);
    assert_eq!([0, 1, 2].map(|place| direction(bench, place)), [None; 3], "somebody is still held as an actor");
    assert_eq!([0, 1, 2].map(|place| gun_is_away(bench, place)), [false; 3], "somebody has not got his gun back");
    bench.assert_no_faults();
}

fn until_told(bench: &mut Bench, place: u8) {
    assert!(bench.until(30_000, |bench| direction(bench, place).is_some()), "{place} is never an actor");
}

#[test]
fn the_nearest_players_are_told_moved_and_let_go() {
    let mut bench = shown(2, 1.0);
    until_told(&mut bench, 0);
    until_told(&mut bench, 1);
    ends(&mut bench);
    assert_eq!(told(&bench), [0, 1]);
    // both behind the first black, and the first again behind the last
    assert_eq!(set_down(&bench), [0, 1, 0]);
}

#[test]
fn a_dead_player_is_no_actor_and_what_is_of_the_second_is_left_out() {
    let mut bench = shown(2, 1.0);
    everyone_shows(&mut bench, 2, 1, None);
    until_told(&mut bench, 0);
    ends(&mut bench);
    assert_eq!(told(&bench), [0]);
    assert_eq!(set_down(&bench), [0, 0]);
}

#[test]
fn an_actor_who_dies_is_let_go_and_told_nothing_more() {
    let mut bench = shown(2, 1.0);
    until_told(&mut bench, 1);
    everyone_shows(&mut bench, 2, 1, None);
    assert!(bench.until(5_000, |bench| direction(bench, 1).is_none()));
    let so_far = commands(&bench).len();
    ends(&mut bench);
    let after = &commands(&bench)[so_far..];
    assert!(!after.iter().any(|(_, one)| matches!(one, Command::Direct { place, .. } if place.get() == 1)), "{after:?}");
}

#[test]
fn an_actor_who_leaves_and_comes_back_is_no_actor_again() {
    let mut bench = shown(2, 1.0);
    until_told(&mut bench, 1);
    bench.clients[1].drop_link();
    assert!(bench.until(5_000, |bench| direction(bench, 1).is_none()), "he has left and is still an actor");
    bench.restart(1);
    bench.join(1);
    ends(&mut bench);
}

#[test]
fn a_scene_skipped_by_vote_still_sets_its_actors_down_and_lets_them_go() {
    let mut bench = shown(2, 1.0);
    until_told(&mut bench, 1);
    bench.run(1_000);
    for player in 0..2 {
        bench.clients[player].say_on_panel(1, "X");
    }
    assert!(bench.until(8_000, |bench| !in_scene(bench)), "the vote does not skip it");
    over(&mut bench);
    assert_eq!(set_down(&bench).last(), Some(&0), "what comes after the scene is done all the same");
}

#[test]
fn captions_move_nobody_and_tell_nobody() {
    let mut bench = shown(2, 20.0);
    bench.run(25_000);
    assert!(!in_scene(&bench));
    assert_eq!((told(&bench), set_down(&bench)), (Vec::new(), Vec::new()));
    bench.assert_no_faults();
}

/// All of these players die, and the squad goes back for the `nth` time. In the black nobody is an actor, and everybody
/// has his gun.
fn goes_back(bench: &mut Bench, humans: u8, nth: u8) {
    for player in 0..usize::from(humans) {
        everyone_shows(bench, humans, player, None);
    }
    let restarts = |bench: &Bench| bench.clients[0].sim.mission_at(bench.clock()).restarts();
    assert!(bench.until(40_000, |bench| restarts(bench) == nth), "nobody goes back");
    assert_eq!([0, 1, 2].map(|place| direction(bench, place)), [None; 3]);
    assert_eq!([0, 1, 2].map(|place| gun_is_away(bench, place)), [false; 3]);
}

/// The scene is played again, as far as the shot in which the first actor has put his gun away.
fn plays_again(bench: &mut Bench) {
    assert!(bench.until(40_000, |bench| scene_runs(bench) && gun_is_away(bench, 0)), "the scene is not played again");
}

/// Every game has its own view back.
fn has_the_view_back(bench: &Bench, humans: usize) {
    for game in 0..humans {
        assert_eq!(bench.clients[game].sim.mission_at(bench.clock()).view(), None, "game {game} is still held");
    }
}

#[test]
fn a_restart_in_the_middle_of_a_scene_leaves_nobody_an_actor() {
    let mut bench = shown(2, 1.0);
    plays_again(&mut bench);
    goes_back(&mut bench, 2, 1);
    stands(&mut bench, 2, 1.0);
    ends(&mut bench);
    has_the_view_back(&bench, 2);
}

#[test]
fn a_scene_that_is_restarted_twice_still_ends_with_everybody_free() {
    let mut bench = shown(2, 1.0);
    for nth in 1..=2 {
        plays_again(&mut bench);
        goes_back(&mut bench, 2, nth);
        stands(&mut bench, 2, 1.0);
    }
    ends(&mut bench);
    has_the_view_back(&bench, 2);
}

#[test]
fn one_of_three_who_leaves_after_a_restart_is_no_actor_in_the_scene_played_again() {
    let mut bench = shown(3, 1.0);
    until_told(&mut bench, 2);
    plays_again(&mut bench);
    goes_back(&mut bench, 3, 1);
    bench.clients[2].drop_link();
    let [x, y, z] = bridge();
    for player in 0..2_u8 {
        everyone_shows(&mut bench, 2, player.into(), Some([x + 1.0, y, z + 1.5 * f32::from(player)]));
    }
    everyone_shows(&mut bench, 2, 3, Some([x, y, z]));
    plays_again(&mut bench);
    assert_eq!(direction(&bench, 2), None);
    ends(&mut bench);
    has_the_view_back(&bench, 2);
}

#[test]
fn a_scene_skipped_right_after_a_restart_leaves_everybody_free() {
    let mut bench = shown(2, 1.0);
    plays_again(&mut bench);
    goes_back(&mut bench, 2, 1);
    // the server hears of the games' restart, puts its run back and makes the panels anew
    assert!(
        bench.until(10_000, |bench| (0..2).all(|p| bench.clients[p].panel_lines().iter().filter(|l| *l == "M|").count() >= 2)),
        "the panels are not made anew after the restart"
    );
    // A restart makes the panels anew, and each says its language again, as the game's does when it is told that this
    // is a mission: a player whose panel has not can read nothing of a scene, and has no vote on it.
    for player in 0..2 {
        bench.clients[player].say_on_panel(1, "L en");
    }
    stands(&mut bench, 2, 1.0);
    assert!(bench.until(40_000, |bench| scene_runs(bench)), "the scene is not played again");
    for player in 0..2 {
        bench.clients[player].say_on_panel(2, "X");
    }
    assert!(bench.until(8_000, |bench| !in_scene(bench)), "the vote does not skip it");
    over(&mut bench);
    has_the_view_back(&bench, 2);
}

/// Takes the squad back in the middle of the scene and looks at every game, five milliseconds at a time, from the black
/// until its scene has its first shot: none of them may have the player's own view meanwhile. `late`: how long the
/// messages of the last player take, each way.
fn holds_the_black_until_the_scene(humans: u8, late: u64) {
    let mut bench = shown(humans, 1.0);
    bench.one_way = vec![0; usize::from(humans)];
    bench.one_way[usize::from(humans) - 1] = late;
    plays_again(&mut bench);
    goes_back(&mut bench, humans, 1);
    stands(&mut bench, humans, 1.0);
    let began = bench.clock();
    loop {
        let views: Vec<_> = (0..usize::from(humans))
            .map(|game| bench.clients[game].sim.mission_at(bench.clock()).view().map(|(view, _)| view))
            .collect();
        for (game, view) in views.iter().enumerate() {
            assert!(
                view.is_some_and(|view| view.black || view.shot.is_some()),
                "game {game} has its own view {} ms after the players stood again: {view:?}",
                bench.clock() - began
            );
        }
        // the opening black of a scene with actors names its first shot already: the picture stands when the black is gone
        if views.iter().all(|view| view.is_some_and(|view| !view.black && view.shot.is_some())) {
            break;
        }
        assert!(bench.clock() - began < 40_000, "the scene is not played again");
        bench.run(5);
    }
    // the actors have been told what they are told when the picture stands
    assert!((0..humans.min(3)).all(|place| direction(&bench, place).is_some()));
    ends(&mut bench);
    has_the_view_back(&bench, usize::from(humans));
}

#[test]
fn the_black_of_a_restart_holds_until_one_player_has_the_scene() {
    holds_the_black_until_the_scene(1, 0);
}

#[test]
fn the_black_of_a_restart_holds_until_three_players_have_the_scene() {
    holds_the_black_until_the_scene(3, 0);
}

#[test]
fn the_black_of_a_restart_holds_for_a_player_whose_messages_come_late() {
    holds_the_black_until_the_scene(3, 400);
}

/// Nobody is near enough for the scene, which is then told in captions: the players have their view as soon as the
/// restart's black has had its time, and the safety limit plays no part in it.
fn gives_the_view_back_at_once_without_a_scene(humans: u8) {
    let mut bench = shown(humans, 20.0);
    bench.run(1_000);
    goes_back(&mut bench, humans, 1);
    let restarted = bench.clock();
    stands(&mut bench, humans, 20.0);
    assert!(bench.until(12_000, |bench| !in_scene(bench)), "the black never lifts");
    // the black of a restart to which everybody is back lasts four seconds
    let black = bench.clock() - restarted;
    assert!((3_000..4_600).contains(&black), "{black} ms");
    has_the_view_back(&bench, usize::from(humans));
}

#[test]
fn one_player_without_a_scene_has_his_view_back_at_once() {
    gives_the_view_back_at_once_without_a_scene(1);
}

#[test]
fn three_players_without_a_scene_have_their_view_back_at_once() {
    gives_the_view_back_at_once_without_a_scene(3);
}

/// The baker has an order to stay at the weir. A scene sets him down at the tree: he is the scene's until it ends.
#[test]
fn a_character_of_a_scene_stays_where_it_put_him_whatever_he_was_ordered() {
    is_held_at_the_tree(false);
}

#[test]
fn a_character_of_a_scene_is_not_called_back_to_his_seat() {
    is_held_at_the_tree(true);
}

/// `sits`: the weir is a seat, and he sits on it when the scene takes him.
fn is_held_at_the_tree(sits: bool) {
    const HELD: &str = "
    players most=3
    mark at=bridge
    needs calm-within=30 together=10 wait=5
    actors baker
    shot close=baker for=3 through=black {
        teleport baker at=\"tree\"
        say baker \"First.\"
    }
    shot with=baker side=beside for=20 {
        say baker \"Second.\"
    }
    captions-only {
        say baker \"First.\"
        say baker \"Second.\"
    }";
    let stage = format!("\n on entered {{\n order baker {{\n stay at=weir\n }}\n show chat\n }}{WAY_OUT}");
    let stages = [("talking", stage.as_str())];
    let bell = Bell { stages: &stages, cutscene: Some(("chat", HELD)), humans: Some((1, 3)), ..Bell::default() };
    let mut mission = bell.compiled();
    if sits {
        let seat = Some(Seat { height: Metres(0.45), kind: Rest::Seat });
        mission.map.points.get_mut(&name("weir")).expect("a weir").seat = seat;
        let pose = Pose {
            clip: Some("srp_fire_hold".to_owned()),
            base: Base::Crouch,
            stands_for: None,
            on: Some(Rest::Seat),
            gun: Some(Gun::Down),
            height: Some(Span { low: 0.3, high: 0.6 }),
            room: None,
            into: None,
            out: None,
            alarm: None,
        };
        mission.shared.motions.poses.retain(|_, pose| pose.on.is_none());
        mission.shared.motions.poses.insert(name("sit"), pose);
    }
    let at = |point: &str| {
        let at = mission.map.points[&name(point)].position;
        [at.x, at.z].map(|metres| metres as f32)
    };
    let (tree, weir) = (at("tree"), at("weir"));
    let setup = roster(&mission, 1);
    let mut bench = patrol_bench_of(mission.clone(), setup, open_floor());
    assert!(bench.until(5_000, |bench| bench.clients[0].entered().len() > 1 && plays(bench)));
    bench.clients[0].say_on_panel(0, "L en");
    if sits {
        let stays = Order::Stay { at: name("weir"), pose: Some(name("sit")) };
        let man = mission.cast.man(&name("baker"));
        bench.server.games.get_mut(&bench.match_id).expect("the match is running").order(&[man], Some(&stays));
    }
    stands(&mut bench, 1, 1.0);
    let baker_is_to_stand = |bench: &Bench, at: [f32; 2]| {
        bench.game().duty_point_of(1).is_some_and(|point| (point.x - at[0]).hypot(point.z - at[1]) < 0.1)
    };
    assert!(bench.until(10_000, |bench| scene_runs(bench) && baker_is_to_stand(bench, tree)), "he is not held where the scene set him");
    assert!(bench.until(40_000, |bench| !scene_runs(bench) || !baker_is_to_stand(bench, tree)));
    assert!(baker_is_to_stand(&bench, tree), "he left his place while the scene ran");
    assert!(bench.until(10_000, |bench| baker_is_to_stand(bench, weir)), "his order is his again");
}

/// A shot that is cut to directly sets the baker and a player down and has them make a motion of two: all of it is done
/// on the tick of the cut.
#[test]
fn who_a_direct_cut_sets_down_lands_on_its_tick_and_the_motion_of_two_begins_with_it() {
    const CUT: &str = "
    players most=3
    mark at=bridge
    needs calm-within=30 together=10 wait=5
    actors baker
    shot close=baker for=3 through=black {
        say baker \"First.\"
    }
    shot with=baker side=beside for=5 {
        teleport baker at=\"weir\" black=#false
        teleport player_1 at=\"tree\" black=#false
        pair baker player_1 timeout=10
    }
    captions-only {
        say baker \"First.\"
    }";
    let stage = format!("\n on entered {{\n show chat\n }}{WAY_OUT}");
    let stages = [("talking", stage.as_str())];
    let bell = Bell { stages: &stages, cutscene: Some(("chat", CUT)), humans: Some((1, 3)), ..Bell::default() };
    let mut mission = bell.compiled();
    let share = Pair {
        clips: ["06_bridge_prisoner_free_1".to_owned(), "06_bridge_prisoner_release_knee".to_owned()],
        length: Seconds(7.8),
        mark: Seconds(3.8),
        apart: Metres(0.6),
        aside: Metres(0.15),
        usual: true,
        wait_mark: None,
    };
    mission.shared.motions.pairs = BTreeMap::from([(name("share"), share)]);
    // every command of the cut goes out on a body's lane of its own, so the mission has four bodies
    let villagers = &mut mission.cast.groups.get_mut(&name("villagers")).expect("villagers").people;
    let People::Character(baker) = villagers[0].clone() else { panic!("{villagers:?}") };
    for says in ["miller", "carter", "thatcher"] {
        villagers.push(People::Character(Character { name: name(says), ..baker.clone() }));
    }
    let setup = roster(&mission, 1);
    let mut bench = patrol_bench_of(mission.clone(), setup, open_floor());
    assert!(bench.until(5_000, |bench| bench.clients[0].entered().len() > 1 && plays(bench)));
    bench.clients[0].say_on_panel(0, "L en");
    stands(&mut bench, 1, 1.0);
    let made = |bench: &Bench| commands(bench).into_iter().find(|(_, command)| matches!(command, Command::Pair { .. }));
    assert!(bench.until(20_000, |bench| made(bench).is_some()), "the motion of two is never made");
    let (at, _) = made(&bench).expect("made");
    let told = commands(&bench);
    let on_it: Vec<&Command> = told.iter().filter(|(time, _)| *time == at).map(|(_, command)| command).collect();
    let landed = on_it.iter().filter(|command| matches!(command, Command::Teleport { to: Some(_), .. })).count();
    let is_cut = on_it.iter().any(|command| matches!(command, Command::Hold(view) if view.shot.is_some()));
    assert_eq!((landed, is_cut), (2, true), "{at}: {told:?}");

    // the two are the motion's until it ends: the man neither walks nor turns, wherever the server still has him
    let stood = |bench: &mut Bench| {
        let now = bench.now();
        let game = bench.server.games.get_mut(&bench.match_id).expect("the match is running");
        game.stands_of_body(1, now).expect("his body")
    };
    // once the games have shown him where he landed
    bench.run(1_000);
    let (at_first, way_first) = stood(&mut bench);
    for _ in 0..260 {
        bench.run(25);
        let (at, way) = stood(&mut bench);
        assert!((at - at_first).length() <= 0.02 && (way - way_first).abs() <= 2.0_f32.to_radians(), "at {}: {at:?} {way}, was {at_first:?} {way_first}", bench.clock());
    }
}

/// Runs the scene that is shown at once until a command to the one player's place is `wanted`.
fn tells_the_player(wanted: impl Fn(&Command) -> bool) -> Vec<Command> {
    let mut bench = shown(1, 1.0);
    let told = |bench: &Bench| commands(bench).into_iter().map(|(_, command)| command).collect::<Vec<_>>();
    assert!(bench.until(30_000, |bench| told(bench).iter().any(|command| wanted(command))), "{:?}", told(&bench));
    told(&bench)
}

/// A pose with a clip plays on a player as on a character.
#[test]
fn a_players_own_body_takes_the_clip_of_the_pose_that_a_scene_gives_him() {
    tells_the_player(|command| matches!(command, Command::Job { place, motion: Some(_) } if place.get() == 0));
}

/// Whoever a scene sets down looks the way of his point, whatever he looked at from where he stood.
#[test]
fn an_actor_who_is_set_down_looks_the_way_of_his_point() {
    let mission = ::mission::kept_mission();
    let way = mission.map.points[&name("bridge")].yaw.map_or(0.0, |yaw| -(yaw.0 as f32));
    let ahead = Direction { aim: Aim::Look(Gaze::toward(way.to_radians() / std::f32::consts::TAU, 0.0)), crouched: false };
    tells_the_player(|command| matches!(command, Command::Direct { place, direction: Some(told) } if place.get() == 0 && *told == ahead));
}

/// A man whom a scene holds has the calm body with his gun down from its first tick, whatever he was about.
#[test]
fn a_man_of_a_scene_is_calm_all_through_it() {
    let mut bench = shown(1, 1.0);
    assert!(bench.until(10_000, |bench| calm_and_commands(bench, 1).0), "never calm");
    for _ in 0..60 {
        assert!(calm_and_commands(&bench, 1).0, "at {}", bench.clock());
        bench.run(100);
    }
}

/// A player posed crouched stays crouched across a teleport and face until posed standing again.
#[test]
fn a_crouched_player_stays_crouched_across_teleport_and_face() {
    const CUT: &str = "
    players most=3
    mark at=bridge
    needs calm-within=30 together=10 wait=5
    actors baker
    shot close=baker for=1 through=black {
        pose player_1 low
        teleport player_1 at=\"tree\" black=#false
        face player_1 at=baker
    }
    shot with=baker side=beside for=1 {
        pose player_1 up
        face player_1 at=baker
    }
    captions-only {
        say baker \"First.\"
    }";
    let stage = format!("\n on entered {{\n show chat\n }}{WAY_OUT}");
    let stages = [("talking", stage.as_str())];
    let motions = "pose low clip=\"srp_talk_long\" base=crouch\npose up clip=\"srp_talk_long\" base=stand\n";
    let bell = Bell { stages: &stages, cutscene: Some(("chat", CUT)), humans: Some((1, 3)), motions, ..Bell::default() };
    let mission = bell.compiled();
    let setup = roster(&mission, 1);
    let mut bench = patrol_bench_of(mission, setup, open_floor());
    assert!(bench.until(5_000, |bench| bench.clients[0].entered().len() > 1 && plays(bench)));
    bench.clients[0].say_on_panel(0, "L en");
    stands(&mut bench, 1, 1.0);
    let dirs = |bench: &Bench| -> Vec<Direction> {
        commands(bench)
            .into_iter()
            .filter_map(|(_, command)| match command {
                Command::Direct { place, direction: Some(direction) } if place.get() == 0 => Some(direction),
                _ => None,
            })
            .collect()
    };
    assert!(bench.until(30_000, |bench| dirs(bench).iter().filter(|direction| direction.crouched).count() >= 3), "{:?}", dirs(&bench));
    assert!(bench.until(30_000, |bench| dirs(bench).iter().rev().take_while(|direction| !direction.crouched).count() >= 2), "{:?}", dirs(&bench));
    let seen = dirs(&bench);
    let first_crouch = seen.iter().position(|direction| direction.crouched).expect("crouched");
    let after_stand = seen[first_crouch..].iter().position(|direction| !direction.crouched).expect("stood up");
    assert!(after_stand >= 3, "expected crouch kept across pose, teleport, and face: {seen:?}");
    assert!(seen[first_crouch + after_stand..].iter().all(|direction| !direction.crouched), "expected stand kept: {seen:?}");
}
