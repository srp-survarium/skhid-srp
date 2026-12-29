mod doors;
mod pair;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::map::Position;
use mission::story::{Happening, PlayersPart};
use mission::words::Word;
use mission::{Company, Name, Seconds, Spot, Who};

use super::super::carried::{ThingAt, Things};
use super::super::meadow::{WAY_OUT, Bell, Play, name};
use super::super::run::Happened;
use super::super::word::{Friend, FriendWord};
use super::{Eye, Handling, Lying, Offer, Player, Press, Seen, Sight, Watch, offered};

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
        medkit: false,
        aims: false,
        health: 1.0,
        presses: Vec::new(),
    }
}

/// What the watch has told of the players of a story, one line for each happening.
struct Watched {
    play: Play,
    watch: Watch,
    baker: Position,
    /// The groups of which a man has told of a player, for the next look.
    groups_call: Vec<Happening>,
    /// What the baker can be told now.
    word: Option<FriendWord>,
    /// A wall stands across the way so far to the east. The floor is at the height of the points.
    wall: Option<f64>,
    /// Where the players lie, by their places, and the places of those who are dead.
    down: BTreeMap<usize, Lying>,
    dead: BTreeSet<usize>,
    /// The mission's people who are dead, by their places among them.
    dead_men: BTreeSet<usize>,
    things: Things,
    /// Where the mission's people are who live, and where players have fired and their grenades gone off since the last look.
    men: BTreeMap<usize, Position>,
    shots: Vec<Position>,
    blasts: Vec<Position>,
    threatened: BTreeSet<usize>,
    threatened_men: BTreeSet<Name>,
    waiting: BTreeMap<Spot, PlayersPart>,
}

/// The rules of the stage that [`Watched::new`] begins in.
const RING: &str = "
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

impl Watched {
    /// The present stage waits for every use that these tests make.
    fn new() -> Watched {
        Watched::waiting_for(RING)
    }

    /// The story begins in a stage with these rules.
    fn waiting_for(ring: &str) -> Watched {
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
            groups_call: Vec::new(),
            word: None,
            wall: None,
            down: BTreeMap::new(),
            dead: BTreeSet::new(),
            dead_men: BTreeSet::new(),
            things: Things::new(),
            men: BTreeMap::new(),
            shots: Vec::new(),
            blasts: Vec::new(),
            threatened: BTreeSet::new(),
            threatened_men: BTreeSet::new(),
            waiting: BTreeMap::new(),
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
            dead_men: self.dead_men.clone(),
            men: self.men.clone(),
            under_fire: Default::default(),
            speaking: Default::default(),
            characters: BTreeMap::from([(name("baker"), self.baker)]),
            friends: BTreeMap::from([(name("baker"), Friend { offers: self.word, last: None })]),
            groups_call: std::mem::take(&mut self.groups_call),
            threatened: self.threatened.clone(), alerted: Default::default(),
            threatened_men: self.threatened_men.clone(),
            shots: std::mem::take(&mut self.shots),
            blasts: std::mem::take(&mut self.blasts),
            things: self.things.clone(),
            doors: self.play.world.doors.clone(),
            waiting: self.waiting.clone(),
            is_clear: &|from, to| {
                let is_past = |wall: f64| (from.x < wall) != (to.x < wall);
                to.y > 0.0 && !self.wall.is_some_and(is_past)
            },
        };
        does(&mut self.watch, &self.play, &sight)
    }

    /// What the watch tells at this time, when these players live.
    fn look(&mut self, millis: u64, players: &[(usize, Player)]) -> Vec<String> {
        let Seen { happened, told, .. } = self.with_sight(millis, players, |watch, play, sight| {
            watch.look(sight, &play.run, &play.world)
        });
        let told = told.iter().map(|told| format!("{millis} {} tells {} {:?}", told.by, told.friend, told.word));
        let seen = happened.iter().map(|happened| {
            let what = match &happened.what {
                Happening::Enter { area, who: Who::Humans } => format!("enters {area}"),
                Happening::Enter { area, who: Who::Character(name) } => format!("{name} comes into {area}"),
                Happening::Enter { area, who: Who::Company(Company::Group(name) | Company::Side(name)) } => {
                    format!("one of {name} comes into {area}")
                }
                Happening::Shot(area) => format!("a shot in {area}"),
                Happening::Grenade(area) => format!("a blast in {area}"),
                Happening::Look { at, .. } => format!("has looked at {}", word(at)),
                Happening::Arrived { who, at } => format!("{who} comes to {at}"),
                Happening::Use { spot, hold } => {
                    format!("uses {}{}", word(spot), held(*hold))
                }
                Happening::Seen(group) => format!("{group} has seen a player"),
                Happening::Killed(who) => format!("{who:?} dies"),
                Happening::Missing(group) => format!("{group} misses a mate"),
                Happening::BodyFound(group) => format!("{group} has found a body"),
                Happening::Human(what) => what.written().to_owned(),
                Happening::Taken { thing, by: None } => format!("{thing} is taken"),
                Happening::Dropped(thing) => format!("{thing} is dropped"),
                Happening::Delivered { thing, by: None } => format!("{thing} is delivered"),
                other => panic!("{other:?}"),
            };
            format!("{} {what}", happened.at.as_millis())
        });
        seen.chain(told).collect()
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
            offered.map(|(place, offer)| match offer {
                Offer::Use(one) => format!("{place} {}{}", word(one.spot), held(one.hold)),
                Offer::Word(_, word) => format!("{place} {word:?}"),
            });
        words.collect()
    })
}

fn word(spot: &Spot) -> &Name {
    match spot {
        Spot::Point(name) | Spot::Character(name) | Spot::Crate(name) | Spot::Thing(name) | Spot::Door(name) => name,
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
fn at_a_friend_at_whom_no_rule_waits_the_key_is_a_players_word() {
    let before_him = player(9.0, at(10.0, 1.2));
    let presses = |down| Player {
        presses: since(down).to_vec(),
        ..before_him.clone()
    };
    let mut watched = Watched::new();
    watched.word = Some(FriendWord::Wait);
    assert_eq!(offers(&mut watched, &[(0, before_him.clone())]), ["0 baker"]);
    let used = watched.look(1000, &[(0, presses(900))]);
    assert_eq!(used, ["1000 enters bank", "900 uses baker"]);

    let ring = "
    on use=tree prompt=\"Ring\" {
        win
    }";
    watched.play = Play::of(&Bell {
        stages: &[("ring", ring)],
        ..Bell::default()
    });
    assert_eq!(offers(&mut watched, &[(0, before_him.clone())]), ["0 Wait"]);
    assert_eq!(watched.look(1100, &[(0, presses(900))]), NOTHING, "the key was down before");
    assert_eq!(watched.look(1200, &[(0, presses(1150))]), ["1200 0 tells baker Wait"]);
    assert_eq!(watched.look(1300, &[(0, presses(1150))]), NOTHING, "once a press");
    watched.word = None;
    assert_eq!(watched.look(1400, &[(0, presses(1350))]), NOTHING, "he takes no word now");
}

#[test]
fn in_a_fight_the_key_at_a_friend_is_for_a_word_and_not_for_his_talk() {
    let talk = "
    greet {
        say baker \"Ring it for me.\"
    }
    leave \"Not now.\"";
    let ring = "
    on use=baker again=0 {
        talk chat
    }";
    let ring = format!("{ring}{WAY_OUT}");
    let mut watched = Watched::new();
    watched.play = Play::of(&Bell {
        stages: &[("ring", &ring)],
        talk: Some(("chat", talk)),
        ..Bell::default()
    });
    watched.word = Some(FriendWord::Wait);
    let players = [(0, player(9.0, at(10.0, 1.2)))];
    assert_eq!(offers(&mut watched, &players), ["0 baker"]);
    watched.threatened = BTreeSet::from([0]);
    assert_eq!(offers(&mut watched, &players), ["0 Wait"]);
    watched.threatened = BTreeSet::new();
    watched.threatened_men = BTreeSet::from([name("baker")]);
    assert_eq!(offers(&mut watched, &players), ["0 Wait"]);
    // A man who takes no word keeps his talk: nothing else wants the key.
    watched.word = None;
    assert_eq!(offers(&mut watched, &players), ["0 baker"]);
}

/// He passes the bridge, turns round and comes back to it.
#[test]
fn a_character_comes_to_a_point_each_time_that_he_gets_near_it() {
    let mut watched = Watched::new();
    let mut told = Vec::new();
    for (second, x) in [10.0, 7.5, 6.5, 5.0, 2.5, 4.0].into_iter().enumerate() {
        watched.baker = at(x, 0.0);
        told.extend(watched.look(second as u64 * 1000, &[]));
    }
    assert_eq!(told, ["2000 baker comes to bridge", "5000 baker comes to bridge"]);
}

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
fn one_of_the_missions_people_comes_into_an_area_as_himself_and_as_one_of_his_own() {
    let mut watched = Watched::new();
    let cast = &watched.play.run.mission().cast;
    let is_baker = |man: &mission::cast::Man| man.character.is_some_and(|own| own.name == name("baker"));
    let baker = cast.men().iter().position(is_baker).expect("the baker is one of them");
    let (group, side) = (cast.men()[baker].group.clone(), cast.groups[cast.men()[baker].group].side.clone());
    watched.men.insert(baker, at(20.0, 0.0));
    assert_eq!(watched.look(0, &[]), NOTHING);
    watched.men.insert(baker, at(6.0, 0.0));
    let came = ["baker comes into bank".to_owned(), format!("one of {group} comes into bank"), format!("one of {side} comes into bank")];
    assert_eq!(watched.look(100, &[]), came.map(|line| format!("100 {line}")));
    assert_eq!(watched.look(200, &[]), NOTHING, "he is in still");
}

#[test]
fn a_shot_and_a_blast_are_told_of_each_area_that_they_are_in_once() {
    let mut watched = Watched::new();
    // Both are clear of the orchard, whose edge is at 5.
    watched.shots = vec![at(6.0, 0.0), at(7.0, 0.0), at(30.0, 0.0)];
    watched.blasts = vec![at(30.0, 0.0)];
    assert_eq!(watched.look(0, &[]), ["0 a shot in bank"]);
    watched.blasts = vec![at(7.0, 0.0)];
    assert_eq!(watched.look(100, &[]), ["100 a blast in bank"]);
}

#[test]
fn a_look_counts_once_after_its_time_and_anew_after_he_has_looked_away() {
    let mut watched = Watched::waiting_for("\n    on look=tree within=10 hold=1 again=0 {\n        add rung 1\n    }\n    on enter=bank if=\"rung == 9\" {\n        goto rest\n    }");
    let looks = |watched: &mut Watched, millis, x, to| {
        let told = watched.look(millis, &[(0, player(x, to))]);
        told.into_iter().filter(|line| line.contains("looked")).collect::<Vec<_>>()
    };
    // From 20 m he is too far.
    assert_eq!(looks(&mut watched, 0, 20.0, TREE), NOTHING);
    assert_eq!(looks(&mut watched, 2_000, 20.0, TREE), NOTHING);
    assert_eq!(looks(&mut watched, 2_100, 8.0, TREE), NOTHING);
    assert_eq!(looks(&mut watched, 3_000, 8.0, TREE), NOTHING);
    assert_eq!(looks(&mut watched, 3_100, 8.0, TREE), ["3100 has looked at tree"]);
    assert_eq!(looks(&mut watched, 9_000, 8.0, TREE), NOTHING);
    assert_eq!(looks(&mut watched, 9_100, 8.0, at(20.0, 1.0)), NOTHING);
    assert_eq!(looks(&mut watched, 9_200, 8.0, TREE), NOTHING);
    assert_eq!(looks(&mut watched, 10_200, 8.0, TREE), ["10200 has looked at tree"]);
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
fn a_use_at_a_lever_is_a_pull_by_that_player_with_all_who_stand() {
    let mut watched = Watched::new();
    let things = "thing power levers at=\"bridge tree\" seconds=1 together=6 title=\"Power switch\"";
    let ring = "
    on thrown=power {
        win
    }";
    watched.play = Play::of(&Bell { things, stages: &[("ring", ring)], ..Bell::default() });
    let players = [(0, player(0.5, TREE)), (1, Player { presses: since(1000).to_vec(), ..player(4.5, BRIDGE) })];
    let seen = watched.with_sight(2000, &players, |watch, play, sight| watch.look(sight, &play.run, &play.world));
    let pulled = Happening::Pulled { levers: name("power"), at: name("bridge"), by: 1, standing: 2 };
    let uses = seen.happened.iter().filter(|happened| matches!(happened.what, Happening::Pulled { .. }));
    assert_eq!(uses.map(|happened| &happened.what).collect::<Vec<_>>(), [&pulled]);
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

#[test]
fn what_a_man_calls_out_for_his_group_is_a_happening_each_time() {
    let mut watched = Watched::new();
    watched.groups_call = vec![Happening::Seen(name("villagers")), Happening::Seen(name("villagers"))];
    let seen = "1000 villagers has seen a player";
    assert_eq!(watched.look(1000, &[]), [seen, seen]);
    assert_eq!(watched.look(1100, &[]), NOTHING);
    watched.groups_call = vec![Happening::Missing(name("villagers")), Happening::BodyFound(name("villagers"))];
    let called = ["1200 villagers misses a mate", "1200 villagers has found a body"];
    assert_eq!(watched.look(1200, &[]), called);
}

#[test]
fn beside_a_fallen_mate_the_key_is_for_him_and_not_for_the_story() {
    let mut watched = Watched::new();
    let he = player(4.0, BRIDGE);
    for (lies, why) in [(at(5.2, 0.0), "he looks at him"), (at(3.2, 0.0), "behind his back"), (at(6.0, 0.0), "too far")] {
        watched.down = [(1, Lying { feet: lies, medkit: true })].into();
        let offered: &[&str] = if why == "he looks at him" { &[] } else { &["0 bridge"] };
        assert_eq!(offers(&mut watched, &[(0, he.clone())]), offered, "{why}");
    }
    let near = |medkit| [(1, Lying { feet: at(5.2, 0.0), medkit })].into();
    watched.down = near(false);
    assert_eq!(offers(&mut watched, &[(0, he.clone())]), ["0 bridge"], "neither has a medkit, so he cannot help");
    let with_medkit = Player { medkit: true, ..he.clone() };
    assert_eq!(offers(&mut watched, &[(0, with_medkit)]), NOTHING, "the helper has one");
    watched.down = near(true);
    assert_eq!(watched.uses(1000, &he, &since(950)), NOTHING);
    watched.down.clear();
    assert_eq!(watched.uses(1100, &he, &since(950)), NOTHING, "that press was for his mate");
    assert_eq!(watched.uses(1200, &he, &since(1150)), ["1150 uses bridge"]);
}

/// What the watch tells of the player at place 0 at each of these looks: `stands`, `lies`, `dead` or `gone`.
fn fates(looks: &[&str]) -> Vec<String> {
    let mut watched = Watched::new();
    let mut told = Vec::new();
    for (now, look) in (0..).step_by(100).zip(looks) {
        watched.down = (*look == "lies").then_some((0, Lying { feet: TREE, medkit: true })).into_iter().collect();
        watched.dead = (*look == "dead").then_some(0).into_iter().collect();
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

/// A player who is hit while he mends a thing loses what he has done, and has to press anew.
#[test]
fn a_hit_breaks_off_a_mending() {
    let mut play = Play::of(&Bell {
        things: "target bell at=\"tree\" title=\"The bell\" lives=2 mend=5",
        stages: &[("ring", "\n on enter=bank {\n win\n }")],
        ..Bell::default()
    });
    play.happens(Duration::from_secs(1), Happening::Damaged(name("bell")));
    let mut watched = Watched { play, ..Watched::new() };
    let mends = |watched: &mut Watched, millis, player: Player| {
        let seen = watched.with_sight(millis, &[(0, player)], |watch, play, sight| watch.look(sight, &play.run, &play.world));
        seen.happened.iter().any(|happened| matches!(happened.what, Happening::Mended(_)))
    };
    let held = |health, down| Player { health, presses: since(down).to_vec(), ..player(0.5, TREE) };
    assert!(!mends(&mut watched, 2000, held(1.0, 2000)));
    assert!(!mends(&mut watched, 4000, held(0.5, 2000)), "hit");
    assert!(!mends(&mut watched, 9000, held(0.5, 2000)), "the old press counts no more");
    assert!(!mends(&mut watched, 10_000, held(0.5, 10_000)));
    assert!(mends(&mut watched, 15_100, held(0.5, 10_000)));
}

#[test]
fn a_death_of_the_missions_people_is_told_once_for_each() {
    let mut watched = Watched::new();
    let happened = |watched: &mut Watched, millis| {
        watched.with_sight(millis, &[], |watch, play, sight| watch.look(sight, &play.run, &play.world).happened)
    };
    assert_eq!(happened(&mut watched, 100), []);
    watched.dead_men.insert(0);
    let at = Duration::from_millis(200);
    let man = &watched.play.run.mission().cast.men()[0];
    let group = Who::Company(Company::Group(man.group.clone()));
    let himself = man.character.map(|character| Who::Character(character.name.clone()));
    let told: Vec<_> = himself.into_iter().chain([group]).map(|who| Happened { at, what: Happening::Killed(who) }).collect();
    assert_eq!(happened(&mut watched, 200), told);
    assert_eq!(happened(&mut watched, 300), []);
}

#[test]
fn a_thing_is_taken_dropped_and_delivered_once_each_time() {
    let mut watched = Watched::new();
    let lies = ThingAt::Ground(BRIDGE);
    for (second, is, told) in [
        (0, ThingAt::Nowhere, None),
        (1, lies, None),
        (2, ThingAt::Hands(4), Some("taken")),
        (3, ThingAt::Hands(4), None),
        (4, lies, Some("dropped")),
        (5, lies, None),
        (6, ThingAt::Hands(4), Some("taken")),
        // From hand to hand between two looks.
        (7, ThingAt::Hands(0), Some("taken")),
        (8, ThingAt::Delivered { at: BRIDGE, by: 0 }, Some("delivered")),
        (9, ThingAt::Delivered { at: BRIDGE, by: 0 }, None),
    ] {
        watched.things = [(name("box"), is)].into();
        let told: Vec<String> = told.map(|what| format!("{second}000 box is {what}")).into_iter().collect();
        assert_eq!(watched.look(second * 1000, &[]), told, "{is:?}");
    }
}

#[test]
fn a_thing_is_used_where_it_lies_and_not_in_somebodys_hands() {
    let mut watched = Watched::new();
    let ring = "
    on use=box hold=2 {
        win
    }";
    watched.play = Play::of(&Bell {
        things: "thing box carried at=\"tree\" title=\"A box\" carriers=\"baker\"",
        stages: &[("ring", ring)],
        ..Bell::default()
    });
    let he = [(0, player(4.5, BRIDGE))];
    for (is, offered) in [
        (ThingAt::Ground(BRIDGE), &["0 box for 2"][..]),
        (ThingAt::Ground(TREE), &[]),
        (ThingAt::Hands(0), &[]),
        (ThingAt::Nowhere, &[]),
    ] {
        watched.things = [(name("box"), is)].into();
        assert_eq!(offers(&mut watched, &he), offered, "{is:?}");
    }
}

/// A hold of the key at the thing takes it up; with it in his hands, a hold at the place it is for puts it down.
#[test]
fn a_player_takes_the_thing_up_where_it_lies_and_puts_it_down_where_it_is_for() {
    let mut watched = Watched::new();
    let ring = "
    on delivered=box {
        win
    }";
    watched.play = Play::of(&Bell {
        things: "thing box carried at=\"tree\" title=\"A box\" seconds=2 carriers=\"humans\" deliver=bridge",
        stages: &[("ring", ring)],
        ..Bell::default()
    });
    let holds = |watched: &mut Watched, player: &Player, from: u64| {
        let mut handled = Vec::new();
        for millis in [from, from + 1_000, from + 2_000, from + 3_000] {
            let presses = since(from).to_vec();
            let he = [(0, Player { presses, ..player.clone() })];
            let seen = watched.with_sight(millis, &he, |watch, play, sight| watch.look(sight, &play.run, &play.world));
            handled.extend(seen.handled.iter().map(|one| (millis - from, one.by, one.handling)));
        }
        handled
    };
    let at_the_tree = player(0.5, TREE);
    let at_the_bridge = player(4.5, BRIDGE);
    watched.things = [(name("box"), ThingAt::Ground(TREE))].into();
    assert_eq!(holds(&mut watched, &at_the_tree, 1_000), [(2_000, 0, Handling::TakeUp)]);
    // Another has it: there is nothing for this one to do, here or there.
    watched.things = [(name("box"), ThingAt::Hands(3))].into();
    assert_eq!(holds(&mut watched, &at_the_bridge, 10_000), []);
    watched.things = [(name("box"), ThingAt::Hands(0))].into();
    assert_eq!(offers(&mut watched, &[(0, at_the_bridge.clone())]), ["0 bridge for 2"]);
    assert_eq!(holds(&mut watched, &at_the_bridge, 20_000), [(2_000, 0, Handling::PutDown)]);
    // Once it stands there for good it is nobody's to take.
    watched.things = [(name("box"), ThingAt::Delivered { at: BRIDGE, by: 0 })].into();
    assert_eq!(holds(&mut watched, &at_the_bridge, 30_000), []);
}

#[test]
fn a_use_with_a_motion_has_its_player_at_work_while_he_holds_it_and_a_hit_ends_that() {
    let mut watched = Watched::waiting_for(&format!("{RING}\n    on use=tree prompt=\"Untie\" hold=2 motion=untie {{\n        add rung 1\n    }}"));
    let working = |watched: &mut Watched, millis, health: f64| {
        let player = Player { health, presses: since(1000).to_vec(), ..player(0.5, TREE) };
        let seen = watched.with_sight(millis, &[(0, player)], |watch, play, sight| watch.look(sight, &play.run, &play.world));
        seen.working.into_iter().map(|(place, work)| (place, work.to_string())).collect::<Vec<_>>()
    };
    let at_it = vec![(0, "untie".to_owned())];
    assert_eq!(working(&mut watched, 1000, 100.0), at_it);
    assert_eq!(working(&mut watched, 2000, 100.0), at_it);
    assert_eq!(working(&mut watched, 2500, 90.0), [], "he is hit, and the key has to be pressed anew");
}
