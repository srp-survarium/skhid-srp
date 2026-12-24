use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::map::Position;
use mission::story::Happening;
use mission::words::Word;
use mission::{Name, Seconds, Spot};

use super::super::meadow::{Bell, Play, name};
use super::{Eye, Player, Press, Sight, Watch, offered};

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
        presses: Vec::new(),
    }
}

/// What the watch has told of the players of a story, one line for each happening.
struct Watched {
    play: Play,
    watch: Watch,
    baker: Position,
    /// A wall stands across the way so far to the east. The floor is at the height of the points.
    wall: Option<f64>,
    /// The places of the players who lie, and of those who are dead.
    down: BTreeSet<usize>,
    dead: BTreeSet<usize>,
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
            wall: None,
            down: BTreeSet::new(),
            dead: BTreeSet::new(),
        }
    }

    /// The match at this time, when these players live.
    fn with_sight<T>(
        &mut self,
        millis: u64,
        players: &[(usize, Player)],
        does: impl FnOnce(&mut Watch, &Play, &Sight) -> T,
    ) -> T {
        let sight = Sight {
            at: Duration::from_millis(millis),
            players: players.iter().cloned().collect(),
            down: self.down.clone(),
            dead: self.dead.clone(),
            characters: BTreeMap::from([(name("baker"), self.baker)]),
            is_clear: &|from, to| {
                let is_past = |wall: f64| (from.x < wall) != (to.x < wall);
                to.y > 0.0 && !self.wall.is_some_and(is_past)
            },
        };
        does(&mut self.watch, &self.play, &sight)
    }

    /// What the watch tells at this time, when these players live.
    fn look(&mut self, millis: u64, players: &[(usize, Player)]) -> Vec<String> {
        let happened = self.with_sight(millis, players, |watch, play, sight| {
            watch.look(sight, &play.run, &play.world)
        });
        let told = happened.iter().map(|happened| {
            let what = match &happened.what {
                Happening::Enter(area) => format!("enters {area}"),
                Happening::Use { spot, hold } => {
                    format!("uses {}{}", word(spot), held(*hold))
                }
                Happening::Human(what) => what.written().to_owned(),
                other => panic!("{other:?}"),
            };
            format!("{} {what}", happened.at.as_millis())
        });
        told.collect()
    }

    /// The same for one player, with these presses of his use key.
    fn uses(&mut self, millis: u64, player: &Player, presses: &[Press]) -> Vec<String> {
        let presses = presses.to_vec();
        let player = Player {
            presses,
            ..player.clone()
        };
        let told = self.look(millis, &[(0, player)]);
        told.into_iter()
            .filter(|line| line.contains("uses"))
            .collect()
    }
}

/// What these players could use now, by their places.
fn offers(watched: &mut Watched, players: &[(usize, Player)]) -> Vec<String> {
    watched.with_sight(1000, players, |_, play, sight| {
        let offered = offered(sight, &play.run, &play.world).into_iter();
        let words =
            offered.map(|(place, one)| format!("{place} {}{}", word(one.spot), held(one.hold)));
        words.collect()
    })
}

fn word(spot: &Spot) -> &Name {
    match spot {
        Spot::Point(name) | Spot::Character(name) | Spot::Crate(name) | Spot::Thing(name) => name,
    }
}

fn held(hold: Option<Seconds>) -> String {
    hold.map_or(String::new(), |hold| format!(" for {}", hold.0))
}

/// The key is down since then.
fn since(millis: u64) -> [Press; 1] {
    let down = Duration::from_millis(millis);
    [Press { down, up: None }]
}

/// The key was down from the one time to the other.
fn from_to(down: u64, up: u64) -> Press {
    let [down, up] = [down, up].map(Duration::from_millis);
    Press { down, up: Some(up) }
}

const NOTHING: [&str; 0] = [];

#[test]
fn each_player_comes_into_an_area_when_he_was_not_in_it_before() {
    let mut watched = Watched::new();
    let (outside, on_the_bank) = (player(20.0, TREE), player(6.0, TREE));
    assert_eq!(
        watched.look(0, &[(0, outside.clone()), (1, outside.clone())]),
        NOTHING
    );
    let told = watched.look(100, &[(0, on_the_bank.clone()), (1, outside.clone())]);
    assert_eq!(told, ["100 enters bank"]);
    let told = watched.look(200, &[(0, on_the_bank.clone()), (1, on_the_bank.clone())]);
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
    assert_eq!(watched.uses(1000, &he, &since(950)), ["950 uses bridge"]);
    assert_eq!(watched.uses(2900, &he, &since(950)), NOTHING);
    assert_eq!(
        watched.uses(2950, &he, &since(950)),
        ["2950 uses bridge for 2"]
    );
    assert_eq!(watched.uses(3000, &he, &since(950)), NOTHING);
    assert_eq!(watched.uses(9000, &he, &since(950)), NOTHING);
    assert_eq!(watched.uses(9100, &he, &[]), NOTHING);
    assert_eq!(watched.uses(9200, &he, &since(9150)), ["9150 uses bridge"]);
}

#[test]
fn a_key_that_went_down_and_up_between_two_looks_is_a_use() {
    let mut watched = Watched::new();
    let he = player(4.5, BRIDGE);
    let tapped = [from_to(930, 960)];
    assert_eq!(watched.uses(1000, &he, &tapped), ["930 uses bridge"]);
    let twice = [from_to(1010, 1040), from_to(1060, 1090)];
    let told = watched.uses(1100, &he, &twice);
    assert_eq!(told, ["1010 uses bridge", "1060 uses bridge"]);
}

#[test]
fn a_long_use_counts_if_its_time_had_come_as_the_key_was_let_go() {
    let (he, away) = (player(4.5, BRIDGE), player(4.5, TREE));
    for (up, told) in [
        (2990, NOTHING.to_vec()),
        (3000, vec!["3000 uses bridge for 2"]),
    ] {
        let mut watched = Watched::new();
        watched.uses(1000, &he, &since(1000));
        watched.uses(2950, &he, &since(1000));
        assert_eq!(watched.uses(3050, &away, &[from_to(1000, up)]), told);
    }
}

#[test]
fn a_press_that_is_told_late_is_a_use() {
    let mut watched = Watched::new();
    let he = player(4.5, BRIDGE);
    assert_eq!(watched.uses(1000, &he, &[]), NOTHING);
    assert_eq!(watched.uses(1100, &he, &since(990)), ["990 uses bridge"]);
}

#[test]
fn a_key_that_was_down_before_a_life_uses_nothing_in_it() {
    let mut watched = Watched::new();
    let he = player(4.5, BRIDGE);
    watched.uses(1000, &he, &since(900));
    assert_eq!(watched.look(1100, &[]), NOTHING);
    assert_eq!(watched.uses(1200, &he, &since(900)), NOTHING);
    assert_eq!(watched.uses(4000, &he, &since(900)), NOTHING);
    assert_eq!(watched.uses(4100, &he, &since(4050)), ["4050 uses bridge"]);
}

#[test]
fn letting_go_or_looking_away_starts_a_long_use_over() {
    let mut watched = Watched::new();
    let (he, away) = (player(4.5, BRIDGE), player(4.5, TREE));
    watched.uses(1000, &he, &since(1000));
    assert_eq!(watched.uses(2000, &he, &since(1900)), ["1900 uses bridge"]);
    assert_eq!(watched.uses(3500, &he, &since(1900)), NOTHING);
    assert_eq!(watched.uses(3600, &away, &since(1900)), NOTHING);
    assert_eq!(watched.uses(4000, &he, &since(1900)), NOTHING);
    assert_eq!(watched.uses(9000, &he, &since(1900)), NOTHING);
}

#[test]
fn a_key_that_is_down_already_uses_nothing_that_comes_into_reach() {
    let mut watched = Watched::new();
    assert_eq!(
        watched.uses(1000, &player(1.0, BRIDGE), &since(900)),
        NOTHING
    );
    assert_eq!(
        watched.uses(2000, &player(4.5, BRIDGE), &since(900)),
        NOTHING
    );
}

#[test]
fn a_spot_is_used_only_within_reach_with_nothing_between() {
    let mut watched = Watched::new();
    let mut key = 0;
    let mut told = |watched: &mut Watched, player: Player| {
        key += 100;
        watched.uses(key, &player, &since(key))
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
    // However close behind the wall it is.
    watched.wall = Some(4.95);
    assert_eq!(told(&mut watched, player(4.5, BRIDGE)), NOTHING);
}

#[test]
fn a_man_is_used_wherever_the_player_looks_at_him() {
    let mut watched = Watched::new();
    for (key, height) in [(100, 0.2), (200, 1.0), (300, 1.8)] {
        let told = watched.uses(key, &player(8.8, at(10.0, height)), &since(key));
        assert_eq!(told, [format!("{key} uses baker")], "{height}");
    }
    watched.wall = Some(9.95);
    let behind_a_wall = watched.uses(350, &player(8.8, at(10.0, 1.0)), &since(350));
    assert_eq!(behind_a_wall, NOTHING);
    watched.wall = None;
    let over_his_head = watched.uses(400, &player(8.8, at(10.0, 2.4)), &since(400));
    assert_eq!(over_his_head, NOTHING);
}

#[test]
fn of_two_spots_near_the_view_the_nearest_is_used() {
    let mut watched = Watched::new();
    watched.baker = at(5.2, 0.0);
    let told = watched.uses(1000, &player(4.5, BRIDGE), &since(1000));
    assert_eq!(told, ["1000 uses bridge"]);
}

#[test]
fn a_look_from_one_spot_to_another_with_the_key_down_uses_nothing() {
    let mut watched = Watched::new();
    watched.baker = at(6.0, 0.0);
    let (the_baker, the_bridge) = (player(5.5, at(6.0, 1.0)), player(5.5, BRIDGE));
    let told = watched.uses(1000, &the_baker, &since(1000));
    assert_eq!(told, ["1000 uses baker"]);
    assert_eq!(watched.uses(1100, &the_bridge, &since(1000)), NOTHING);
    assert_eq!(watched.uses(3100, &the_bridge, &since(1000)), NOTHING);
    let anew = watched.uses(3200, &the_bridge, &since(3200));
    assert_eq!(anew, ["3200 uses bridge"]);
}

#[test]
fn only_what_the_present_stage_waits_for_can_be_used() {
    let mut watched = Watched::new();
    let told = watched.uses(1000, &player(0.5, TREE), &since(1000));
    assert_eq!(told, NOTHING);
}

#[test]
fn each_player_is_offered_what_he_looks_at() {
    let mut watched = Watched::new();
    let players = [
        (0, player(4.5, BRIDGE)),
        (1, player(9.5, BAKER)),
        (2, player(4.5, at(4.5, 9.0))),
        (3, player(0.5, TREE)),
    ];
    assert_eq!(offers(&mut watched, &players), ["0 bridge", "1 baker"]);
}

/// The bell can be rung once the rope hangs, which it does after the first use of the tree.
#[test]
fn what_would_do_nothing_is_not_offered_and_cannot_be_used() {
    let ring = "
    on use=tree prompt=\"Hang the rope\" {
        set rope 1
    }
    on use=bridge if=\"rope == 1\" prompt=\"Ring\" {
        win
    }";
    let mut watched = Watched::new();
    watched.play = Play::of(&Bell {
        head: "fact rope 0 min=0 max=1",
        stages: &[("ring", ring)],
        ..Bell::default()
    });
    let (at_the_tree, at_the_bridge) = (player(0.5, TREE), player(4.5, BRIDGE));
    let players = [(0, at_the_tree.clone()), (1, at_the_bridge.clone())];
    assert_eq!(offers(&mut watched, &players), ["0 tree"]);
    assert_eq!(watched.uses(1000, &at_the_bridge, &since(1000)), NOTHING);

    let hangs = Happening::Use {
        spot: Spot::Point(name("tree")),
        hold: None,
    };
    watched.play.happens(Duration::from_secs(1), hangs);
    assert_eq!(offers(&mut watched, &players), ["1 bridge"]);
    let told = watched.uses(1200, &at_the_tree, &since(1200));
    assert_eq!(told, NOTHING, "the rope hangs");
    let told = watched.uses(1400, &at_the_bridge, &since(1400));
    assert_eq!(told, ["1400 uses bridge"]);
}

/// What the watch tells of the player at place 0 at each of these looks: `stands`, `lies`, `dead` or `gone`.
fn fates(looks: &[&str]) -> Vec<String> {
    let mut watched = Watched::new();
    let mut told = Vec::new();
    for (now, look) in (0..).step_by(100).zip(looks) {
        let places = |is: &str| (*look == is).then_some(0).into_iter().collect();
        (watched.down, watched.dead) = (places("lies"), places("dead"));
        let standing = [(0, player(20.0, TREE))];
        told.extend(watched.look(now, if *look == "stands" { &standing } else { &[] }));
    }
    told
}

#[test]
fn a_player_who_falls_and_is_helped_up_is_told_of_once_each() {
    assert_eq!(fates(&["stands", "lies", "lies", "stands", "stands"]), ["100 down", "300 helped"]);
}

#[test]
fn a_player_who_dies_is_told_of_once_however_he_came_to_it() {
    assert_eq!(fates(&["stands", "lies", "dead", "dead", "stands"]), ["100 down", "200 died"]);
    assert_eq!(fates(&["stands", "dead", "dead"]), ["100 died"], "nobody could help him");
    assert_eq!(fates(&["stands", "lies", "gone", "gone"]), ["100 down", "200 died"], "he left as he lay");
    assert_eq!(fates(&["stands", "gone"]), NOTHING, "he left on his feet");
}

/// He stood when the watch was kept, and is dead when the story goes on from there.
#[test]
fn what_became_of_a_player_before_a_restart_is_not_told_after_it() {
    let mut watched = Watched::new();
    watched.look(0, &[(0, player(20.0, TREE))]);
    watched.watch = watched.watch.as_kept();
    watched.dead = [0].into();
    assert_eq!(watched.look(100, &[]), NOTHING);
}
