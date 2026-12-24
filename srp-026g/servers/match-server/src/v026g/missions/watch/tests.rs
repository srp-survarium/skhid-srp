use std::collections::BTreeMap;
use std::time::Duration;

use mission::map::Position;
use mission::story::Happening;
use mission::{Name, Seconds, Spot};

use super::super::meadow::{Bell, Play, name};
use super::{Eye, Player, Sight, UseKey, Watch};

/// The bridge stands 5 m east of the tree, and the baker 5 m east of the bridge, if a test says nothing else.
const TREE: Position = at(0.0, 0.0);
const BRIDGE: Position = at(5.0, 0.0);
const BAKER: Position = at(10.0, 0.0);

const fn at(x: f64, y: f64) -> Position {
    Position { x, y, z: 0.0 }
}

/// A player with his feet here, who looks at that place with his eyes 1.5 m over his feet.
fn player(x: f64, looks_at: Position) -> Player {
    let eye = at(x, 1.5);
    let (east, up) = (looks_at.x - eye.x, looks_at.y - eye.y);
    let far = east.hypot(up);
    Player {
        feet: at(x, 0.0),
        eye: Eye {
            at: eye,
            ahead: at(east / far, up / far),
        },
        use_key: UseKey::Up,
    }
}

/// What the watch has told of the players of a story, one line for each happening.
struct Watched {
    play: Play,
    watch: Watch,
    baker: Position,
    is_clear: bool,
}

impl Watched {
    /// The present stage waits for every use that these tests make.
    fn new() -> Watched {
        let ring = "
    on use=bridge again=0 prompt=\"Ring\" {
        add rung 1
    }
    on use=bridge again=1 prompt=\"Ring\" {
        add rung 1
    }
    on use=bridge hold=2 again=0 prompt=\"Ring\" {
        add rung 1
    }
    on use=baker again=0 {
        add rung 1
    }
    on enter=bank if=\"rung == 9\" {
        goto rest
    }";
        let rest = "
    on use=tree prompt=\"Ring\" {
        win
    }";
        let play = Play::of(&Bell {
            head: "fact rung 0 min=0 max=9",
            stages: &[("ring", ring), ("rest", rest)],
            ..Bell::default()
        });
        Watched {
            play,
            watch: Watch::default(),
            baker: BAKER,
            is_clear: true,
        }
    }

    /// What the watch tells at this time, when these players live.
    fn look(&mut self, millis: u64, players: &[(usize, Player)]) -> Vec<String> {
        let sight = Sight {
            at: Duration::from_millis(millis),
            players: players.iter().copied().collect(),
            characters: BTreeMap::from([(name("baker"), self.baker)]),
            is_clear: &|_, _| self.is_clear,
        };
        let happened = self.watch.look(&sight, &self.play.run);
        let told = happened.iter().map(|happened| {
            let what = match &happened.what {
                Happening::Enter(area) => format!("enters {area}"),
                Happening::Use { spot, hold } => {
                    format!("uses {}{}", word(spot), held(*hold))
                }
                other => panic!("{other:?}"),
            };
            format!("{} {what}", happened.at.as_millis())
        });
        told.collect()
    }

    /// The same for one player, whose use key does this.
    fn uses(&mut self, millis: u64, player: Player, use_key: UseKey) -> Vec<String> {
        let told = self.look(millis, &[(0, Player { use_key, ..player })]);
        told.into_iter()
            .filter(|line| line.contains("uses"))
            .collect()
    }
}

fn word(spot: &Spot) -> &Name {
    match spot {
        Spot::Point(name) | Spot::Character(name) | Spot::Crate(name) | Spot::Thing(name) => name,
    }
}

fn held(hold: Option<Seconds>) -> String {
    hold.map_or(String::new(), |hold| format!(" for {}", hold.0))
}

fn since(millis: u64) -> UseKey {
    UseKey::Held(Duration::from_millis(millis))
}

const NOTHING: [&str; 0] = [];

#[test]
fn each_player_comes_into_an_area_when_he_was_not_in_it_before() {
    let mut watched = Watched::new();
    let (outside, on_the_bank) = (player(20.0, TREE), player(6.0, TREE));
    assert_eq!(watched.look(0, &[(0, outside), (1, outside)]), NOTHING);
    let told = watched.look(100, &[(0, on_the_bank), (1, outside)]);
    assert_eq!(told, ["100 enters bank"]);
    let told = watched.look(200, &[(0, on_the_bank), (1, on_the_bank)]);
    assert_eq!(told, ["200 enters bank"]);
    assert_eq!(watched.look(300, &[(0, outside)]), NOTHING);
    let told = watched.look(400, &[(0, on_the_bank)]);
    assert_eq!(told, ["400 enters bank"]);
}

#[test]
fn a_player_who_lives_again_comes_into_the_area_where_he_stands() {
    let mut watched = Watched::new();
    let on_the_bank = [(0, player(6.0, TREE))];
    assert_eq!(watched.look(0, &on_the_bank), ["0 enters bank"]);
    assert_eq!(watched.look(100, &[]), NOTHING);
    assert_eq!(watched.look(200, &on_the_bank), ["200 enters bank"]);
}

#[test]
fn a_use_comes_once_with_each_press_and_a_long_one_when_its_time_has_come() {
    let mut watched = Watched::new();
    let he = player(4.5, BRIDGE);
    assert_eq!(watched.uses(1000, he, since(950)), ["950 uses bridge"]);
    assert_eq!(watched.uses(2900, he, since(950)), NOTHING);
    assert_eq!(
        watched.uses(2950, he, since(950)),
        ["2950 uses bridge for 2"]
    );
    assert_eq!(watched.uses(3000, he, since(950)), NOTHING);
    assert_eq!(watched.uses(9000, he, since(950)), NOTHING);
    assert_eq!(watched.uses(9100, he, UseKey::Up), NOTHING);
    assert_eq!(watched.uses(9200, he, since(9150)), ["9150 uses bridge"]);
}

#[test]
fn a_key_that_went_down_and_up_between_two_looks_is_a_use() {
    let mut watched = Watched::new();
    let tapped = UseKey::Tapped(Duration::from_millis(930));
    let told = watched.uses(1000, player(4.5, BRIDGE), tapped);
    assert_eq!(told, ["930 uses bridge"]);
}

#[test]
fn letting_go_or_looking_away_starts_a_long_use_over() {
    let mut watched = Watched::new();
    let (he, away) = (player(4.5, BRIDGE), player(4.5, TREE));
    watched.uses(1000, he, since(1000));
    assert_eq!(watched.uses(2000, he, since(1900)), ["1900 uses bridge"]);
    assert_eq!(watched.uses(3500, he, since(1900)), NOTHING);
    assert_eq!(watched.uses(3600, away, since(1900)), NOTHING);
    assert_eq!(watched.uses(4000, he, since(1900)), NOTHING);
    assert_eq!(watched.uses(9000, he, since(1900)), NOTHING);
}

#[test]
fn a_key_that_is_down_already_uses_nothing_that_comes_into_reach() {
    let mut watched = Watched::new();
    assert_eq!(watched.uses(1000, player(1.0, BRIDGE), since(900)), NOTHING);
    assert_eq!(watched.uses(2000, player(4.5, BRIDGE), since(900)), NOTHING);
}

#[test]
fn a_spot_is_used_only_within_reach_with_nothing_between() {
    let mut watched = Watched::new();
    let mut key = 0;
    let mut told = |watched: &mut Watched, player: Player| {
        key += 100;
        watched.uses(key, player, since(key))
    };
    for x in [3.4, 5.0, 6.6] {
        assert_eq!(told(&mut watched, player(x, BRIDGE)).len(), 1, "{x}");
    }
    for x in [3.3, 6.7] {
        assert_eq!(told(&mut watched, player(x, BRIDGE)), NOTHING, "{x}");
    }
    let behind_him = player(4.5, at(4.0, 3.0));
    for looks_elsewhere in [player(4.5, TREE), behind_him] {
        assert_eq!(told(&mut watched, looks_elsewhere), NOTHING);
    }
    watched.is_clear = false;
    assert_eq!(told(&mut watched, player(4.5, BRIDGE)), NOTHING);
}

#[test]
fn a_man_is_used_wherever_the_player_looks_at_him() {
    let mut watched = Watched::new();
    for (key, height) in [(100, 0.2), (200, 1.0), (300, 1.8)] {
        let told = watched.uses(key, player(8.8, at(10.0, height)), since(key));
        assert_eq!(told, [format!("{key} uses baker")], "{height}");
    }
    let over_his_head = watched.uses(400, player(8.8, at(10.0, 2.4)), since(400));
    assert_eq!(over_his_head, NOTHING);
}

#[test]
fn of_two_spots_near_the_view_the_nearest_is_used() {
    let mut watched = Watched::new();
    watched.baker = at(5.2, 0.0);
    let told = watched.uses(1000, player(4.5, BRIDGE), since(1000));
    assert_eq!(told, ["1000 uses bridge"]);
}

#[test]
fn a_look_from_one_spot_to_another_with_the_key_down_uses_nothing() {
    let mut watched = Watched::new();
    watched.baker = at(6.0, 0.0);
    let (the_baker, the_bridge) = (player(5.5, at(6.0, 1.0)), player(5.5, BRIDGE));
    let told = watched.uses(1000, the_baker, since(1000));
    assert_eq!(told, ["1000 uses baker"]);
    assert_eq!(watched.uses(1100, the_bridge, since(1000)), NOTHING);
    assert_eq!(watched.uses(3100, the_bridge, since(1000)), NOTHING);
    let anew = watched.uses(3200, the_bridge, since(3200));
    assert_eq!(anew, ["3200 uses bridge"]);
}

#[test]
fn only_what_the_present_stage_waits_for_can_be_used() {
    let mut watched = Watched::new();
    let told = watched.uses(1000, player(0.5, TREE), since(1000));
    assert_eq!(told, NOTHING);
}
