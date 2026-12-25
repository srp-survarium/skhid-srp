use crate::files::tests::files;
use crate::rules::tests::{broken_with, head};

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

/// Two sites with one bell have one.
#[test]
fn a_map_has_no_more_bells_than_a_match_has_sounds() {
    let on_map = format!("{}{}", files()[POINTS], points(10));
    let told = |bells: &[usize]| {
        let site = |(number, bell): (usize, &usize)| format!("site s{number} center=bridge {{\n    alarm at=p{bell}\n}}\n");
        let sites: String = bells.iter().enumerate().map(site).collect();
        let sites = format!("format 1\nmap \"meadow\"\n{sites}");
        broken_with("", "", &[(POINTS, &on_map), (SITES, &sites)])
    };
    assert_eq!(told(&[0, 1, 2, 3, 4, 5, 6, 7, 7, 0]), [""; 0]);
    let slip = "no room for this bell: the map's sites have 10, and a match has 8 of them";
    assert_eq!(told(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]), [format!("{SITES}:28: {slip}")]);
}

/// The match with the most players is asked: it has the fewest bodies.
#[test]
fn a_mission_has_no_more_men_than_a_match_has_bodies_beside_its_players() {
    let told = |humans: &str, men: usize| {
        let cast = format!(
            "format 1
side hamlet with-players=#true
side guards
group watch side=guards {{
    character porter name=villager look=villager profile=man
    characters {} look=villager profile=man name=villager
    life {{
        patrol route=round
    }}
}}
",
            men - 1
        );
        let head = head("").replace("humans 1 1", humans);
        broken_with("", "", &[("first/mission.kdl", &head), ("first/cast.kdl", &cast)])
    };
    let slip = |men, players, bodies| {
        format!(
            "first/mission.kdl:6: the mission has {men} men at its hardest level, those of every wave among them, and beside \
             its players ({players}) a match has bodies for {bodies}"
        )
    };
    assert_eq!(told("humans 1 1", 19), [""; 0]);
    assert_eq!(told("humans 1 1", 20), [slip(20, 1, 19)]);
    assert_eq!(told("humans 1 3", 17), [""; 0]);
    assert_eq!(told("humans 1 3", 18), [slip(18, 3, 17)]);
}
