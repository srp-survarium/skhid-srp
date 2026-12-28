use crate::compile::tests::compiled;
use crate::rules::tests::texts_with;

const GATE: &str = include_str!("the_gate.kdl");

const POINTS: &str = "format 1
map \"meadow\"
point tree_1 x=0 y=0 z=0
point bridge x=5 y=0 z=0
point gate_mark x=20 y=0 z=0
point gate_porter x=20 y=0 z=6
point gate_door x=20 y=0 z=9
point gate_road x=20 y=0 z=-30
point gate_far_1 x=20 y=0 z=-4
point gate_far_2 x=21.5 y=0 z=-5
point gate_far_3 x=18.5 y=0 z=-5.5
point gate_near_1 x=20 y=0 z=4.8
point gate_near_2 x=21.5 y=0 z=4
point gate_near_3 x=18.5 y=0 z=3.6
respawn-group meadow_start {
    tree_1
}
project \"valley/day\"
";

const MOTIONS: &str = "format 1
pose stand
pose sit clip=\"sit_idle\"
pair hand clip=\"sit_down\" second=\"sit_down\" length=3 mark=1.5 apart=1.2 usual=#true
";

/// What the compiler says of the small mission which shows `scene`.
fn told(scene: &str) -> Vec<String> {
    let show = "    on entered {\n        show the_gate\n    }";
    let more = [("maps/meadow/points.kdl", POINTS), ("shared/motions.kdl", MOTIONS), ("first/scenes/gate.kdl", scene)];
    compiled(&texts_with("", show, &more)).err().unwrap_or_default()
}

/// The scene with one piece of it written another way.
fn changed(piece: &str, into: &str) -> Vec<String> {
    assert!(GATE.contains(piece), "{piece}");
    told(&GATE.replacen(piece, into, 1))
}

fn says(told: &[String], words: &str) -> bool {
    told.iter().any(|one| one.contains(words))
}

#[test]
fn the_example_scene_breaks_no_rule() {
    assert_eq!(told(GATE), Vec::<String>::new());
}

#[test]
fn a_player_is_told_only_what_he_can_do_and_only_in_a_scene_that_has_him() {
    let too_many = changed("players most=3", "players most=2");
    assert!(says(&too_many, "player_3 is named"), "{too_many:?}");
    let order = changed("face player_1 at=gate_door", "release player_1");
    assert!(says(&order, "a player can be told only to"), "{order:?}");
    let outside = changed("say porter \"In you go.\"\n    }\n}", "say porter \"In you go.\"\n        face player_1 at=gate_door\n    }\n}");
    assert!(says(&outside, "actors of a short scene"), "{outside:?}");
}

#[test]
fn a_shot_that_nobody_can_fill_and_a_form_without_a_shot_are_refused() {
    let nobody = changed("for=3 players-to=1", "for=3 players-from=2 players-to=1");
    assert!(says(&nobody, "no number of players shows this shot"), "{nobody:?}");
    let empty = "format 1
cutscene the_gate most=25 {
    players most=2
    mark at=gate_mark
    needs calm-within=30 together=10 wait=10
    actors porter
    shot close=porter for=3 players-from=2 {
        say porter \"Two of you.\"
    }
    captions-only {
        say porter \"Two of you.\"
    }
}
";
    let told = told(empty);
    assert!(says(&told, "with 1 players the scene has no shot"), "{told:?}");
}

#[test]
fn a_scene_is_as_long_as_its_most_says() {
    let long = GATE.replace("for=5", "for=25");
    assert!(says(&told(&long), "most="), "{:?}", told(&long));
    assert_eq!(told(&long.replace("most=25", "most=120")), Vec::<String>::new());
}

#[test]
fn a_far_return_is_measured_from_the_scenes_mark() {
    let with_mark = changed("mark at=gate_mark", "mark at=gate_mark\n    far-return 25");
    assert_eq!(with_mark, Vec::<String>::new());
    let unmarked = changed("mark at=gate_mark\n    needs calm-within=30 together=10 wait=10", "far-return 25");
    assert!(says(&unmarked, "'far-return' is measured from the scene's 'mark'"), "{unmarked:?}");
}

#[test]
fn a_player_whom_a_shot_only_keeps_sharp_is_named_inside_a_scene() {
    let told = changed("shot with=porter side=before", "shot focus=player_1 with=porter side=before");
    assert_eq!(told, Vec::<String>::new());
}
