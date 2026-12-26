use crate::files::tests::files;
use crate::rules::tests::broken_with;

const POINTS: &str = "maps/meadow/points.kdl";
const SITES: &str = "maps/meadow/sites.kdl";

/// What is told of the mission on a map with these points besides its two, from line 11 of their file on.
fn told_of_points(more: &str) -> Vec<String> {
    let points = format!("{}{more}", files()[POINTS]);
    broken_with("", "", &[(POINTS, &points)])
}

fn points(count: usize) -> String {
    let points = (0..count).map(|number| format!("point p{number} x={number} y=0 z=9\n"));
    points.collect()
}

#[test]
fn a_point_is_not_farther_out_than_the_games_can_be_told() {
    assert_eq!(told_of_points("point edge x=655 y=0 z=-655\n"), [""; 0]);
    for far in ["x=656 y=0 z=0", "x=0 y=0 z=-656", "x=0 y=700 z=0"] {
        let told = told_of_points(&format!("point edge {far}\n"));
        let slip = "the point 'edge' lies too far out: a match can have one up to 655 m from the middle of its map, along each axis";
        assert_eq!(told, [format!("{POINTS}:9: {slip}")], "{far}");
    }
}

/// The map has two points of its own.
#[test]
fn a_map_has_no_more_points_than_a_match() {
    let room = "x=1 y=0 z=9";
    let few = |count: usize| (0..count).map(|number| format!("point p{number} {room}\n")).collect::<String>();
    assert_eq!(told_of_points(&few(1022)), [""; 0]);
    let slip = "no room for this point: the map has 1026 with its seats, and a match has 1024 of them";
    assert_eq!(told_of_points(&few(1024)), [format!("{POINTS}:{}: {slip}", 9 + 1022)]);
}

#[test]
fn a_mission_marks_no_more_places_than_a_panel_has_pins() {
    let on_map = format!("{}{}", files()[POINTS], points(10));
    let told = |places: &[usize]| {
        let marker = |place: &usize| format!("        marker at=p{place} label=\"Here\"\n");
        let markers: String = places.iter().map(marker).collect();
        let rules = format!("    on entered {{\n{markers}    }}");
        broken_with("", &rules, &[(POINTS, &on_map)])
    };
    assert_eq!(told(&[0, 1, 2, 3, 4, 5, 6, 7, 0, 7]), [""; 0]);
    let slip = "no room for this pin: the mission can pin 9 places, and a panel shows 8 pins beside the goal's";
    assert_eq!(told(&[0, 1, 2, 3, 4, 5, 6, 7, 8]), [format!("first/stages/crossing.kdl:12: {slip}")]);
}

/// Two sites with one bell have one row, and so have the steps that play a sound at a point and end it there.
#[test]
fn a_mission_has_no_more_sounds_than_a_match_has_rows() {
    let on_map = format!("{}{}", files()[POINTS], points(30));
    let told = |bells: std::ops::Range<usize>, heard: std::ops::Range<usize>| {
        let site = |number: usize| format!("site s{number} center=bridge {{\n    alarm at=p{number}\n}}\n");
        let twin = "site twin center=bridge {\n    alarm at=p0\n}\n";
        let sites: String = bells.map(site).collect();
        let sites = format!("format 1\nmap \"meadow\"\n{sites}{twin}");
        let step = |n: usize| format!("        sound \"crow\" at=p{n}\n        sound-off \"crow\" at=p{n}\n");
        let steps: String = heard.map(step).collect();
        let rules = format!("    on entered {{\n{steps}    }}");
        broken_with("", &rules, &[(POINTS, &on_map), (SITES, &sites)])
    };
    assert_eq!(told(0..10, 10..24), [""; 0]);
    let told = told(0..10, 10..25);
    let takes = (0..10).map(|n| format!("bell at p{n}")).chain((10..25).map(|n| format!("crow at p{n}")));
    let slip = format!(
        "no room for this sound: a match has 24 rows of sounds, one for each bell of the map and each sound that steps \
         play at a point, and here are 25: {}",
        takes.collect::<Vec<_>>().join(", ")
    );
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].starts_with("first/stages/crossing.kdl:") && told[0].ends_with(&slip), "{told:?}");
}

#[test]
fn a_mission_has_no_more_stashes_than_its_results_screen_shows() {
    let told = |count: usize| {
        let stashes: String = (0..count).map(|number| format!("thing box{number} stash at=\"bridge\"\n")).collect();
        broken_with("", "", &[("first/things.kdl", &format!("format 1\n{stashes}"))])
    };
    assert_eq!(told(3), [""; 0]);
    let slip = "no room for this stash: the mission has 4, and its results screen shows 3";
    assert_eq!(told(4), [format!("first/things.kdl:5: {slip}")]);
}

/// What is told of the mission with two short scenes of so many shots.
fn told_of_shots(first: usize, second: usize) -> Vec<String> {
    let scene = |name: &str, shots: usize| {
        let shots = "    shot close=porter for=1\n".repeat(shots);
        format!("format 1\ncutscene {name} most=600 always=#true {{\n    actors porter\n{shots}}}\n")
    };
    let (dawn, dusk) = (scene("dawn", first), scene("dusk", second));
    let told = broken_with("", "", &[("first/scenes/dawn.kdl", &dawn), ("first/scenes/dusk.kdl", &dusk)]);
    told.into_iter().filter(|one| one.contains("no room for this shot")).collect()
}

#[test]
fn a_mission_has_no_more_shots_in_all_its_short_scenes_than_a_match() {
    assert_eq!(told_of_shots(64, 63), [""; 0]);
    let slip = "no room for this shot: the mission's short scenes have 128 shots together, and a match has 127 of them";
    assert_eq!(told_of_shots(64, 64), [format!("first/scenes/dusk.kdl:{}: {slip}", 3 + 64)]);
}
