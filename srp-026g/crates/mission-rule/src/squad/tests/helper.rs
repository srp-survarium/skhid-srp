use super::super::helper::TESTED_WAY;
use super::*;

/// A pair of which the mate, on the fallen player's belly side, has the key down for one step.
fn helping() -> Game {
    let mut game = Game::of(&[FALLEN, MATE]);
    game.player(MATE).feet = [-1.0, 0.0, 0.0];
    game.kill(FALLEN);
    game.player(MATE).uses = Some(place(FALLEN));
    game.step(MATE);
    game
}

/// The same with the bar full.
fn pulling() -> Game {
    let mut game = helping();
    game.after(HELP_MS, [FALLEN]);
    game
}

fn clips(game: &Game) -> [Option<SquadClip>; 2] {
    [FALLEN, MATE].map(|at| game.rule.clip(place(at), game.now).map(|(clip, _)| clip))
}

#[test]
fn the_helper_kneels_from_the_key_and_the_lie_ends_with_the_bar() {
    let mut game = helping();
    let began = game.now;
    let fell = began - 50;
    let mate = Engaged::Helps { fallen: place(FALLEN), since: began };
    assert_eq!(game.rule.engaged(place(MATE)), Some(mate));
    assert_eq!(game.rule.clip(place(FALLEN), game.now), Some((SquadClip::Fall, fell)), "the key does not cut the fall");
    assert_eq!(game.rule.clip(place(MATE), game.now), Some((SquadClip::Kneel, began)));
    game.after(SquadClip::Fall.ms() - 50, [FALLEN]);
    assert_eq!(game.rule.clip(place(FALLEN), game.now), Some((SquadClip::Helped, began)));
    game.player(MATE).uses = None;
    game.step(MATE);
    assert_eq!((game.rule.engaged(place(MATE)), clips(&game)), (None, [Some(SquadClip::Lie), None]));
}

#[test]
fn a_key_let_go_during_the_fall_leaves_the_fall_as_it_was() {
    let mut game = helping();
    let fell = game.now - 50;
    game.player(MATE).uses = None;
    game.step(MATE);
    assert_eq!((game.rule.engaged(place(MATE)), clips(&game)), (None, [Some(SquadClip::Fall), None]));
    assert_eq!(game.rule.clip(place(FALLEN), game.now), Some((SquadClip::Fall, fell)));
}

#[test]
fn the_helper_is_held_until_the_one_he_pulls_stands() {
    let mut game = pulling();
    let since = game.now;
    game.player(MATE).uses = None;
    game.step(MATE);
    assert_eq!(game.rule.engaged(place(MATE)), Some(Engaged::Pulls { fallen: place(FALLEN), since }));
    assert_eq!(clips(&game), [Some(SquadClip::Pulled), Some(SquadClip::Pull)]);
    game.after(SquadClip::Pulled.ms(), [FALLEN]);
    assert_eq!((game.rule.engaged(place(MATE)), clips(&game)), (None, [None, None]));
}

#[test]
fn a_hit_on_the_helper_just_before_the_bar_is_full_keeps_nothing_and_costs_no_medkit() {
    let mut game = helping();
    game.after(HELP_MS - 100, [FALLEN]);
    game.player(MATE).uses = None;
    game.rule.hit(place(MATE));
    game.now += 50;
    let actions = game.rule.step_squad(&tables(), game.now, &game.members);
    assert!(!actions.spends(place(FALLEN)) && !actions.spends(place(MATE)));
    assert!(matches!(game.stance(FALLEN), Stance::Down { help: None, .. }));
    game.player(MATE).uses = Some(place(FALLEN));
    assert_eq!(game.after(200, [FALLEN]), [None], "the 200 ms that were left do not count");
}

/// The pull is broken off `into` ms after the bar by what `breaks` it: the other gets up all the same, by the
/// clip of getting up alone from the moment given.
fn breaks_off(into: u32, alone_at: u32, breaks: impl FnOnce(&mut Game)) {
    let mut game = pulling();
    game.now += into - 50;
    breaks(&mut game);
    game.step(FALLEN);
    let since = game.now - alone_at;
    assert_eq!(game.rule.clip(place(FALLEN), game.now), Some((SquadClip::Alone, since)));
    assert_eq!(game.rule.engaged(place(MATE)), None);
    assert_eq!(game.after(SquadClip::Alone.ms() - alone_at, [FALLEN]), [Some(Act::Stand)]);
}

#[test]
fn a_hit_on_the_helper_after_the_bar_frees_him_and_saves_the_other() {
    breaks_off(50, 2, |game| game.rule.hit(place(MATE)));
}

#[test]
fn a_helper_who_dies_in_the_pull_saves_the_other_who_goes_on_from_where_he_is() {
    breaks_off(3_500, 970, |game| game.player(MATE).hit_dead = true);
}

#[test]
fn a_helper_whose_connection_is_lost_in_the_pull_saves_the_other() {
    breaks_off(5_000, 2_200, |game| game.members[MATE] = Member::Absent);
}

#[test]
fn a_helper_who_falls_or_leaves_during_the_bar_lets_him_lie() {
    let mut game = Game::of(&[FALLEN, MATE, THIRD]);
    game.player(MATE).feet = [-1.0, 0.0, 0.0];
    game.kill(FALLEN);
    game.player(MATE).uses = Some(place(FALLEN));
    game.step(MATE);
    assert_eq!(game.kill(MATE), Some(Act::Fall));
    assert!(matches!(game.stance(FALLEN), Stance::Down { help: None, .. }));
    let mut left = helping();
    left.members[MATE] = Member::Absent;
    left.step(FALLEN);
    assert!(matches!(left.stance(FALLEN), Stance::Down { help: None, .. }));
}

#[test]
fn one_who_pulls_helps_nobody_else() {
    let mut game = Game::of(&[FALLEN, MATE, THIRD]);
    game.player(MATE).feet = [-1.0, 0.0, 0.0];
    game.kill(FALLEN);
    game.player(MATE).uses = Some(place(FALLEN));
    game.step(MATE);
    game.after(HELP_MS, [FALLEN]);
    game.kill(THIRD);
    game.player(MATE).uses = Some(place(THIRD));
    game.step(MATE);
    assert!(matches!(game.stance(THIRD), Stance::Down { help: None, .. }));
}

#[test]
fn without_room_he_gets_up_alone_and_the_helper_is_free() {
    let mut game = helping();
    game.player(MATE).room = false;
    game.after(HELP_MS, [FALLEN]);
    assert_eq!((game.rule.engaged(place(MATE)), clips(&game)), (None, [Some(SquadClip::Alone), None]));
}

fn apart(one: [f32; 2], other: [f32; 2]) -> f32 {
    (one[0] - other[0]).abs().max((one[1] - other[1]).abs())
}

/// Steps of the game's tick from `from` to `until` ms after `since`, from `feet`.
fn walk(engaged: Engaged, since: u32, from: u32, until: u32, mut feet: [f32; 3]) -> [f32; 3] {
    for after in (from + 50..=until).step_by(50) {
        // He faced +x as he fell, so his right is -z.
        let step = helper_step(engaged, since + after, 50, [10.0, 1.0, 20.0], [1.0, 0.0], feet);
        [feet[0], feet[2]] = step.feet;
    }
    feet
}

#[test]
fn he_is_walked_to_where_he_kneels_and_then_by_the_way_of_the_pull() {
    let (fallen, since) = (place(FALLEN), 7_000);
    let helps = Engaged::Helps { fallen, since };
    // The kneeling place is 0.05 to the fallen one's left and 0.89 ahead of him.
    let halfway = walk(helps, since, 0, 400, [11.5, 1.0, 21.0]);
    assert!(apart([halfway[0], halfway[2]], [11.195, 20.525]) < 0.01, "{halfway:?}");
    let kneels = walk(helps, since, 400, HELP_MS, halfway);
    assert!(apart([kneels[0], kneels[2]], [10.89, 20.05]) < 0.001, "{kneels:?}");
    let pulls = Engaged::Pulls { fallen, since };
    let pulled = walk(pulls, since, 0, SquadClip::Pull.ms() + 50, kneels);
    assert!(apart([pulled[0], pulled[2]], [9.91, 21.45]) < 0.001, "{pulled:?}");
}

#[test]
fn he_faces_the_fallen_one_and_turns_there_over_the_way_in() {
    let helps = Engaged::Helps { fallen: place(FALLEN), since: 7_000 };
    let first = helper_step(helps, 7_050, 50, [0.0; 3], [0.0, 1.0], [0.0; 3]);
    // 162 degrees to the left of +z: back and to the left.
    assert!(apart(first.facing, [-0.309, -0.951]) < 0.001, "{first:?}");
    assert!((first.turn - 1.0 / 16.0).abs() < 0.001, "{first:?}");
    assert_eq!(helper_step(helps, 7_800, 50, [0.0; 3], [0.0, 1.0], [0.0; 3]).turn, 1.0);
}

#[test]
fn the_places_to_keep_free_are_on_the_side_he_pulls_from() {
    let [far, stand] = room_probes([10.0, 1.0, 20.0], [1.0, 0.0]);
    assert!(apart([far[0], far[2]], [9.89, 21.75]) < 0.001 && far[1] == 1.0, "{far:?}");
    assert!(apart([stand[0], stand[2]], [10.32, 21.13]) < 0.001, "{stand:?}");
}

/// The content cuts the helper's clips about the same way.
#[test]
fn the_way_is_the_one_the_clips_are_cut_to() {
    let rows = include_str!("../../../../../scripts/downed/way.tsv").lines().filter(|line| !line.starts_with('#'));
    let said: Vec<(u32, [f32; 2])> = rows
        .map(|row| {
            let cells: Vec<&str> = row.split('\t').collect();
            (cells[0].parse().unwrap(), [cells[1].parse().unwrap(), cells[2].parse().unwrap()])
        })
        .collect();
    assert_eq!(said, TESTED_WAY);
}
