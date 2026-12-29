use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use mission::map::Position;
use mission::story::{Deed, Timing};
use mission::things::Target;
use mission::words::Bark;
use mission::{Drawn, Mission, Name, Seconds, Text};

use mission_rule::Friendly;

use super::super::blame::{Fire, NeededFriend, SquadThing, Stands};
use super::super::meadow::{Bell, Meadow, PLANS, drawn, name, with_a_foe};
use super::super::run::{End, Noted, Plan};
use super::super::tell::{Around, Does};
use super::super::watch::{Eye, Lying, Player, Press, Sight, ToldAFriend};
use super::super::word::{Friend, FriendWord};
use super::{Due, InPlay, Scene};

/// The only player, at place 3 of the match. The bridge is at (5, 0, 0).
const PLAYER: usize = 3;

struct Nobody;

impl Around for Nobody {
    fn place_of(&self, _: &Name) -> Option<usize> {
        None
    }

    fn distance(&self, _: usize, _: &Name) -> Option<f64> {
        None
    }

    fn is_foe_alarmed_within(&self, _: Position, _: f64) -> bool {
        false
    }

    fn is_foe_within(&self, _: Position, _: f64) -> bool {
        false
    }

    fn away(&self, _: usize, _: Position) -> Option<f64> {
        None
    }
}

/// The player goes to the bank, then rings the bell at the bridge.
fn bell() -> Arc<Drawn> {
    drawn(bells())
}

fn bells() -> Mission {
    let walk = "
    goal find_bridge marker=bridge
    on enter=bank {
        objective done find_bridge
        hint \"Hold the key.\"
        goto ring
    }
    on tripped=snare {
        hint \"Something snapped.\"
    }";
    let ring = "
    on use=bridge hold=2 prompt=\"Ring\" {
        say radio \"Well rung.\"
        win
    }";
    let bell = Bell {
        tasks: "objective find_bridge order=1 {
    goal \"Find the bridge.\"
}",
        things: "trap snare at=\"weir\"",
        stages: &[("walk", walk), ("ring", ring)],
        ..Bell::default()
    };
    bell.compiled()
}

/// The player stands so far to the east and looks at the bridge, with these presses of his use key.
fn with_scene<T>(at: Duration, east: f64, presses: &[Press], does: impl FnOnce(&Scene) -> T) -> T {
    with_done(at, east, presses, &[], does)
}

/// The same, and the mission's people have done this.
fn with_done<T>(at: Duration, east: f64, presses: &[Press], done: &[Does], does: impl FnOnce(&Scene) -> T) -> T {
    with_around(at, east, presses, done, &Nobody, false, does)
}

/// The same, with the server's word on who is where.
fn with_around<T>(at: Duration, east: f64, presses: &[Press], done: &[Does], around: &dyn Around, speaks: bool, does: impl FnOnce(&Scene) -> T) -> T {
    with_match(at, east, presses, done, &Meadow::default(), around, speaks, does)
}

/// The same in a match that is so.
#[allow(clippy::too_many_arguments)]
fn with_match<T>(at: Duration, east: f64, presses: &[Press], done: &[Does], world: &Meadow, around: &dyn Around, speaks: bool, does: impl FnOnce(&Scene) -> T) -> T {
    let bridge = Position { x: 5.0, y: 0.0, z: 0.0 };
    let eye = Position { x: east, y: 1.5, z: 0.0 };
    let far = (bridge.x - eye.x).hypot(eye.y);
    let player = Player {
        feet: Position { y: 0.0, ..eye },
        eye: Eye {
            at: eye,
            ahead: Position { x: (bridge.x - eye.x) / far, y: -eye.y / far, z: 0.0 },
        },
        medkit: false,
        aims: false,
        health: 1.0,
        presses: presses.to_vec(),
    };
    does(&Scene {
        sight: Sight {
            at,
            players: BTreeMap::from([(PLAYER, player)]),
            down: Default::default(),
            dead: Default::default(),
            dead_men: Default::default(),
            men: Default::default(),
            under_fire: Default::default(),
            speaking: speaks.then_some(PLAYER).into_iter().collect(),
            characters: BTreeMap::new(),
            friends: BTreeMap::new(),
            shots: Vec::new(),
            blasts: Vec::new(),
            groups_call: Vec::new(),
            threatened: Default::default(), alerted: Default::default(),
            threatened_men: Default::default(),
            things: BTreeMap::new(),
            doors: Default::default(),
            waiting: Default::default(),
            is_clear: &|_, _| true,
        },
        world,
        around,
        done,
        wrecked: &[],
        held_for: Duration::ZERO,
        at_work: &[],
        workers: &[],
        calling: &[],
    })
}

/// A scene in which the baker stands at the bridge, where the player looks.
fn with_baker<T>(at: Duration, does: impl FnOnce(&Scene) -> T) -> T {
    with_scene(at, 5.5, &[], |scene| {
        let sight = Sight {
            at,
            players: scene.sight.players.clone(),
            down: Default::default(),
            dead: Default::default(),
            dead_men: Default::default(),
            men: Default::default(),
            under_fire: Default::default(),
            speaking: Default::default(),
            characters: BTreeMap::from([(name("baker"), Position { x: 5.0, y: 0.0, z: 0.0 })]),
            friends: BTreeMap::new(),
            shots: Vec::new(),
            blasts: Vec::new(),
            groups_call: Vec::new(),
            things: BTreeMap::new(),
            doors: BTreeMap::new(),
            threatened: Default::default(), alerted: Default::default(),
            threatened_men: Default::default(),
            waiting: Default::default(),
            is_clear: scene.sight.is_clear,
        };
        does(&Scene { sight, world: scene.world, around: scene.around, done: &[], wrecked: &[], at_work: &[], workers: &[], calling: &[], held_for: scene.held_for })
    })
}

/// The baker stands at place 7, out of everybody's sight.
struct Baker;

impl Around for Baker {
    fn place_of(&self, _: &Name) -> Option<usize> {
        Some(7)
    }

    fn distance(&self, _: usize, _: &Name) -> Option<f64> {
        Some(300.0)
    }

    fn is_foe_alarmed_within(&self, _: Position, _: f64) -> bool {
        false
    }

    fn is_foe_within(&self, _: Position, _: f64) -> bool {
        false
    }

    fn away(&self, _: usize, _: Position) -> Option<f64> {
        None
    }
}

#[test]
fn a_living_player_calls_a_friend_who_waits_from_wherever_he_is() {
    let called = |from: usize, line: &str, offers: Option<FriendWord>| {
        with_scene(Duration::from_secs(9), 20.0, &[], |scene| {
            let friends = BTreeMap::from([(name("baker"), Friend { offers, last: None })]);
            let sight = Sight { friends, players: scene.sight.players.clone(), down: scene.sight.down.clone(), dead: scene.sight.dead.clone(), dead_men: Default::default(), shots: Vec::new(), blasts: Vec::new(), men: Default::default(), under_fire: Default::default(), speaking: Default::default(), characters: BTreeMap::new(), groups_call: Vec::new(), things: BTreeMap::new(), threatened: scene.sight.threatened.clone(), alerted: scene.sight.alerted.clone(), threatened_men: scene.sight.threatened_men.clone(), doors: scene.sight.doors.clone(), waiting: Default::default(), ..scene.sight };
            begun().panel_says(from, line, &Scene { sight, around: &Baker, ..*scene }).words
        })
    };
    let comes = Some(FriendWord::Lead);
    let told = ToldAFriend { by: PLAYER, friend: name("baker"), word: FriendWord::Lead };
    assert_eq!(called(PLAYER, "C 7", comes), [told]);
    assert_eq!(called(PLAYER, "C 7", Some(FriendWord::Wait)), [], "somebody else has called him");
    assert_eq!(called(PLAYER, "C 7", None), []);
    assert_eq!(called(PLAYER, "C 6", comes), [], "nobody goes with them there");
    assert_eq!(called(5, "C 7", comes), [], "that player is dead");
}

fn begun() -> InPlay {
    let begun = with_scene(Duration::ZERO, 20.0, &[], |scene| InPlay::begin(bell(), scene));
    begun.unwrap_or_else(|why| panic!("{why}")).0
}

fn lines(due: &Due) -> Vec<&str> {
    due.told.iter().map(|told| told.line.as_str()).collect()
}

/// The player's fire takes the whole of the baker's health, and a world then shows him dead.
fn kills_the_baker(play: &mut InPlay, sums: &mut Friendly, life: u32) {
    const BODY: usize = 5;
    let mut hears = |sums: &Friendly, stands| {
        let friends = [NeededFriend { name: name("baker"), place: BODY, stands, enemy_near: false }];
        let fire = Fire { sums, players: [Some(PLAYER), None, None, None], friends: &friends, things: &[], restarts: 0 };
        play.hears_fire(&fire, |_| "Sam".to_owned());
    };
    hears(sums, Stands::Lives { life, health: 1.0 });
    sums[BODY][0].struck = sums[BODY][0].struck.wrapping_add(10_000);
    hears(sums, Stands::Dead);
}

#[test]
fn a_strike_is_told_and_the_second_one_after_a_restart_puts_out() {
    let mut play = begun();
    opens_a_panel(&mut play, (0, 20.0, None, false));
    let kept = play.keep();
    let mut sums = Friendly::default();
    let look = |play: &mut InPlay, second| with_scene(Duration::from_secs(second), 20.0, &[], |scene| play.round(scene));

    kills_the_baker(&mut play, &mut sums, 1);
    let first = look(&mut play, 1);
    assert!(lines(&first).iter().any(|line| line.contains("Your fire killed")), "{:?}", lines(&first));
    assert_eq!(first.put_out, Vec::<usize>::new());

    play.put_back(kept);
    kills_the_baker(&mut play, &mut sums, 2);
    let second = look(&mut play, 2);
    assert_eq!(second.put_out, [PLAYER]);
    assert!(!lines(&second).iter().any(|line| line.contains("Sam")), "he is told nothing on his panel");
}

/// The mission with a set that one player's quiet fire destroys.
fn begun_with_a_set() -> InPlay {
    let mut mission = bells();
    let at = mission.map.points.keys().next().expect("a point").clone();
    let title = Text::read("The set").expect("a line");
    let set = Target { at, title, lives: 1, by_work: false, fire_life: Some(200), model: None, mend: None, work: None, of: None, task: None, under_attack: None };
    mission.targets = [(name("radio"), set)].into_iter().collect();
    let begun = with_scene(Duration::ZERO, 20.0, &[], |scene| InPlay::begin(drawn(mission), scene));
    begun.unwrap_or_else(|why| panic!("{why}")).0
}

#[test]
fn whoever_destroyed_a_thing_in_quiet_is_told_in_the_round_that_destroys_it() {
    let mut play = begun_with_a_set();
    opens_a_panel(&mut play, (0, 20.0, None, false));
    let things = [SquadThing { name: name("radio"), points: [200, 0, 0, 0], life: 200, enemy_near: false }];
    let fire = Fire { sums: &Friendly::default(), players: [Some(PLAYER), None, None, None], friends: &[], things: &things, restarts: 0 };
    play.hears_fire(&fire, |_| "Sam".to_owned());
    play.target_shot(&name("radio"), 200);
    let due = with_scene(Duration::from_secs(1), 20.0, &[], |scene| play.round(scene));
    let told = "Destroyed by your fire: The set.";
    assert!(lines(&due).iter().any(|line| line.contains(told)), "{:?}", lines(&due));
    assert_eq!(due.put_out, Vec::<usize>::new());
}

/// The match tells that a trap has gone off; the story takes it once, at its next round.
#[test]
fn a_trap_that_goes_off_is_heard_by_the_story_once() {
    let mut play = begun();
    let look = |play: &mut InPlay, second| with_scene(Duration::from_secs(second), 20.0, &[], |scene| play.round(scene));
    opens_a_panel(&mut play, (0, 20.0, None, false));
    play.trap_tripped(name("snare"));
    let said = |due: Due| lines(&due).iter().any(|line| line.contains("Something snapped."));
    let first = look(&mut play, 1);
    assert!(said(first), "the trap is heard");
    assert!(!said(look(&mut play, 2)), "and only once");
}

#[test]
fn what_an_enemy_does_is_read_in_the_round_in_which_it_is_seen() {
    let mut play = begun_with_a_foe();
    opens_a_panel(&mut play, MOMENTS[0]);
    let due = plays(&mut play, (1, 20.0, None, true));
    assert_eq!(lines(&due), ["E alarm 500,0,-125|Villager"]);
}

/// The player at this look stands, lies or is dead: what the match's log says of him then.
fn logged(play: &mut InPlay, second: u64, is: &str) -> Vec<String> {
    with_scene(Duration::from_secs(second), 20.0, &[], |scene| {
        let feet = scene.sight.players[&PLAYER].feet;
        let down = (is == "lies").then_some((PLAYER, Lying { feet, medkit: true })).into_iter().collect();
        let dead = (is == "dead").then_some(PLAYER).into_iter().collect();
        let players = if is == "stands" { scene.sight.players.clone() } else { BTreeMap::new() };
        let sight = Sight { players, down, dead, dead_men: Default::default(), shots: Vec::new(), blasts: Vec::new(), men: Default::default(), under_fire: Default::default(), speaking: Default::default(), characters: BTreeMap::new(), friends: BTreeMap::new(), groups_call: Vec::new(), things: BTreeMap::new(), threatened: scene.sight.threatened.clone(), alerted: scene.sight.alerted.clone(), threatened_men: scene.sight.threatened_men.clone(), doors: scene.sight.doors.clone(), waiting: Default::default(), ..scene.sight };
        let due = play.round(&Scene { sight, ..*scene });
        let his = due.noted.iter().filter(|note| matches!(note.what, Noted::Player { .. }));
        his.map(|note| note.what.to_string().trim().to_owned()).collect()
    })
}

#[test]
fn the_log_tells_a_fall_a_help_and_a_death_apart() {
    let mut play = begun();
    let looks = (1..).zip(["stands", "lies", "stands", "lies", "dead", "dead"]);
    let logged: Vec<String> = looks.flat_map(|(second, is)| logged(&mut play, second, is)).collect();
    assert_eq!(logged, ["player 3: fallen", "player 3: helped up", "player 3: fallen", "player 3: died"]);
}

/// One round of a mission: its second, how far to the east the player stands, since when he holds his key, and whether the villager
/// raises the alarm.
type Moment = (u64, f64, Option<u64>, bool);

/// The player goes to the bank and rings the bell. A foe has seen him meanwhile, and nobody reads it twice in so short a time.
const MOMENTS: [Moment; 6] = [
    (1, 20.0, None, false),
    (2, 4.5, None, true),
    (3, 4.5, Some(3), true),
    (4, 4.5, Some(3), false),
    (5, 4.5, Some(3), true),
    (6, 4.5, Some(3), false),
];

fn plays(play: &mut InPlay, (second, east, held_since, raises): Moment) -> Due {
    let held = held_since.map(|down| Press { down: Duration::from_secs(down), up: None });
    let raises = raises.then(|| Does {
        man: 0,
        what: Bark::SawYou,
        at: Position { x: 5.0, y: 0.0, z: -1.25 },
        caused_by: Some(PLAYER),
        within: None,
    });
    let at = Duration::from_secs(second);
    with_done(at, east, held.as_slice(), raises.as_slice(), |scene| play.round(scene))
}

/// His panel is empty and says its language, at the last of these moments.
fn opens_a_panel(play: &mut InPlay, (second, east, ..): Moment) -> Due {
    play.panel_leaves(PLAYER);
    with_scene(Duration::from_secs(second), east, &[], |scene| play.panel_says(PLAYER, "L en", scene))
}

fn begun_with_a_foe() -> InPlay {
    let foe = drawn(with_a_foe(bells()));
    let begun = with_scene(Duration::ZERO, 20.0, &[], |scene| InPlay::begin(foe, scene));
    begun.unwrap_or_else(|why| panic!("{why}")).0
}

/// Kept at every moment in turn, also while he holds the key, and played to the end from there twice.
#[test]
fn what_follows_a_moment_that_is_put_back_is_what_followed_it() {
    for kept_at in 0..MOMENTS.len() {
        let mut play = begun_with_a_foe();
        let (before, after) = MOMENTS.split_at(kept_at + 1);
        for &moment in before {
            plays(&mut play, moment);
        }
        let kept = play.keep();
        play.put_back(kept.clone());
        let goes_on = |play: &mut InPlay| -> Vec<Due> {
            let shown = opens_a_panel(play, MOMENTS[kept_at]);
            let rounds = after.iter().map(|&moment| plays(play, moment));
            [shown].into_iter().chain(rounds).collect()
        };
        let followed = goes_on(&mut play);
        play.put_back(kept.clone());
        assert_eq!(play.keep(), kept, "at moment {kept_at}");
        assert_eq!(goes_on(&mut play), followed, "after moment {kept_at}");
    }
}

/// He held the key at the bell and read the hint about it. The key still counts as down.
#[test]
fn a_mission_that_is_put_back_goes_on_with_free_hands_and_without_the_hint() {
    let mut play = begun();
    MOMENTS[..3].iter().for_each(|&moment| drop(plays(&mut play, moment)));
    let shown = |play: &mut InPlay| -> Vec<String> {
        let due = opens_a_panel(play, MOMENTS[2]);
        lines(&due).into_iter().map(str::to_owned).collect()
    };
    assert!(shown(&mut play).iter().any(|line| line.starts_with("H ")));
    let kept = play.keep();
    play.put_back(kept);
    assert!(shown(&mut play).iter().all(|line| !line.starts_with("H ")));
    for second in 4..9 {
        assert_eq!(plays(&mut play, (second, 4.5, Some(3), false)).end, None, "nothing is held");
    }
    plays(&mut play, (9, 4.5, Some(9), false));
    assert!(plays(&mut play, (11, 4.5, Some(9), false)).end.is_some(), "he rings anew");
}

/// The villagers fight by a plan from the moment the player comes to the bank. While nobody is alarmed the first of its tasks is open.
#[test]
fn the_match_is_told_of_a_plan_once_and_that_there_is_none_after_it_is_put_back() {
    let walk = "
    on enter=bank {
        encounter defence
    }
    on use=bridge prompt=\"Ring\" {
        win
    }";
    let bell = Bell { stages: &[("walk", walk)], encounter: Some(("defence", PLANS)), ..Bell::default() };
    let begun = with_scene(Duration::ZERO, 20.0, &[], |scene| InPlay::begin(drawn(bell.compiled()), scene));
    let mut play = begun.unwrap_or_else(|why| panic!("{why}")).0;
    let kept = play.keep();
    let told = |play: &mut InPlay, second: u64, east: f64| -> Vec<Vec<String>> {
        let due = with_scene(Duration::from_secs(second), east, &[], |scene| play.round(scene));
        let names = |plan: Plan| plan.tasks.into_iter().map(|task| task.name.to_string()).collect();
        due.plans.into_iter().map(names).collect()
    };
    assert_eq!(told(&mut play, 1, 20.0), Vec::<Vec<String>>::new());
    assert_eq!(told(&mut play, 2, 5.0), [["posts"]]);
    assert_eq!(told(&mut play, 3, 5.0), Vec::<Vec<String>>::new());
    play.put_back(kept);
    assert_eq!(told(&mut play, 1, 20.0), [Vec::<String>::new()]);
}

#[test]
fn a_panel_that_stays_is_told_the_goal_that_is_put_back() {
    let mut play = begun();
    opens_a_panel(&mut play, MOMENTS[0]);
    plays(&mut play, MOMENTS[0]);
    let kept = play.keep();
    assert!(lines(&plays(&mut play, MOMENTS[1])).contains(&"G 0 - -|"));
    play.put_back(kept);
    assert_eq!(lines(&plays(&mut play, MOMENTS[0])), ["G 0 - 500,0,0|Find the bridge.", "U - -|"]);
}

/// What the player does reaches the story, and what comes of it reaches his panel, in the same round.
#[test]
fn a_mission_goes_from_its_first_goal_to_its_end() {
    let secs = Duration::from_secs;
    let mut play = begun();
    let shown = with_scene(secs(1), 20.0, &[], |scene| {
        play.round(scene);
        play.panel_says(PLAYER, "L en", scene)
    });
    let shown: Vec<_> = shown.told.iter().map(|told| (told.to, told.line.as_str())).collect();
    assert_eq!(shown, [(PLAYER, "G 0 - 500,0,0|Find the bridge."), (PLAYER, "N 599 r|"), (PLAYER, "U - -|")]);

    let at_the_bank = with_scene(secs(2), 4.5, &[], |scene| play.round(scene));
    assert_eq!(lines(&at_the_bank), ["G 0 - -|", "U own 2|Ring", "H 2|Hold the key."]);
    assert_eq!(at_the_bank.end, None);

    let held = [Press { down: secs(3), up: None }];
    let begins = with_scene(secs(3), 4.5, &held, |scene| play.round(scene));
    assert_eq!((lines(&begins), &begins.end), (vec![], &None));
    let rung = with_scene(secs(5), 4.5, &held, |scene| play.round(scene));
    assert_eq!(lines(&rung), ["U - -|", "S 2 - v||Well rung.", "N 595 s|", "H 7|Victory"]);
    assert_eq!(rung.end, Some(End::Won));

    let after = with_scene(secs(6), 4.5, &held, |scene| play.round(scene));
    assert_eq!((after.end, after.deeds), (None, vec![]), "a mission ends once");
}

/// Two restarts in a row, with nothing between them, leave the same: the test of what a checkpoint keeps.
#[test]
fn two_restarts_in_a_row_leave_the_same() {
    let begun = with_scene(Duration::ZERO, 20.0, &[], |scene| InPlay::begin(bell(), scene));
    let (mut play, due) = begun.unwrap_or_else(|why| panic!("{why}"));
    let start = due.checkpoint.expect("the mission's start").kept;
    MOMENTS.iter().for_each(|&moment| drop(plays(&mut play, moment)));
    let mut restarted = || {
        play.put_back(start.clone());
        drop(with_scene(Duration::ZERO, 20.0, &[], |scene| play.resume(scene)));
        play.keep()
    };
    assert_eq!(restarted(), restarted());
}

/// The bank has a rule's line or none, and a remark of the baker's.
fn remarking(rule: &str) -> InPlay {
    let stage = format!("\n    on enter=bank {{\n        {rule}\n    }}\n    on enter=orchard {{\n        win\n    }}");
    let bell = Bell {
        stages: &[("walk", &stage)],
        remarks: "remark view baker enter=bank {\n    line \"Look at that.\"\n}",
        ..Bell::default()
    };
    let begun = with_scene(Duration::ZERO, -20.0, &[], |scene| InPlay::begin(drawn(bell.compiled()), scene));
    let (mut play, _) = begun.unwrap_or_else(|why| panic!("{why}"));
    opens_a_panel(&mut play, (0, -20.0, None, false));
    play
}

/// What is said as the player comes into the bank.
fn said_at_the_bank(play: &mut InPlay) -> Vec<String> {
    let due = plays(play, (1, 0.0, None, false));
    let said = due.deeds.into_iter().filter_map(|deed| match deed {
        Deed::Say { line, .. } => Some(line.written().to_owned()),
        _ => None,
    });
    said.collect()
}

#[test]
fn a_remark_is_said_where_nothing_else_is_and_dropped_over_another_line() {
    let mut free = remarking("hint \"A hint.\"");
    assert_eq!(said_at_the_bank(&mut free), ["Look at that."]);
    let mut taken = remarking("say radio \"Listen.\"");
    assert_eq!(said_at_the_bank(&mut taken), ["Listen."]);
    assert_eq!(said_at_the_bank(&mut taken), [""; 0], "it counts as made");
}

/// A mission with a stash at the bridge, at which the player looks, and one at the tree. In its story nothing happens near.
fn with_stashes() -> InPlay {
    let things = "thing box stash at=\"bridge\"\nthing sack stash at=\"tree\"";
    let wait = "
    on enter=orchard {
        win
    }";
    let mission = Bell { stages: &[("wait", wait)], things, ..Bell::default() }.compiled();
    let begun = with_scene(Duration::ZERO, 5.5, &[], |scene| InPlay::begin(drawn(mission), scene));
    begun.unwrap_or_else(|why| panic!("{why}")).0
}

/// A round at this second, the player beside the stash at the bridge, holding his key since that second.
fn searches(play: &mut InPlay, second: u64, held_since: u64) -> Due {
    let held = [Press { down: Duration::from_secs(held_since), up: None }];
    with_scene(Duration::from_secs(second), 5.5, &held, |scene| play.round(scene))
}

fn found(play: &InPlay) -> Vec<&str> {
    play.stashes().filter(|&(_, is_found)| is_found).map(|(stash, _)| stash.as_str()).collect()
}

/// The prompt stands while the stash is not found; a key held for 3 s finds it, and every panel reads how many are.
#[test]
fn a_search_of_three_seconds_finds_a_stash_and_every_panel_reads_how_many_are() {
    let mut play = with_stashes();
    let opened = with_scene(Duration::from_secs(1), 5.5, &[], |scene| play.panel_says(PLAYER, "L en", scene));
    assert!(lines(&opened).contains(&"U own 3|Search the stash"), "{:?}", lines(&opened));
    searches(&mut play, 2, 2);
    searches(&mut play, 4, 2);
    assert_eq!(found(&play), [""; 0], "two seconds are not enough");
    let due = searches(&mut play, 5, 2);
    assert_eq!(found(&play), ["box"]);
    assert!(lines(&due).contains(&"H 3|Stash found: 1 of 2"), "{:?}", lines(&due));
    assert!(lines(&due).contains(&"U - -|"), "no prompt at what is found: {:?}", lines(&due));
    assert_eq!(play.facts(PLAYER).expect("a panel that spoke").stashes, 2, "his results have a slot for each");
}

/// The things of a mission at the bridge, one of each kind that is found, and a use there that needs the key.
fn with_finds(things: &str, rules: &str) -> InPlay {
    let wait = format!("\n    on enter=orchard {{\n        win\n    }}\n{rules}");
    let mission = Bell { stages: &[("wait", &wait)], things, ..Bell::default() }.compiled();
    let begun = with_scene(Duration::ZERO, 5.5, &[], |scene| InPlay::begin(drawn(mission), scene));
    begun.unwrap_or_else(|why| panic!("{why}")).0
}

fn opened(play: &mut InPlay) -> Due {
    with_scene(Duration::from_secs(1), 5.5, &[], |scene| play.panel_says(PLAYER, "L en", scene))
}

#[test]
fn papers_are_searched_and_a_key_is_taken_and_every_panel_reads_that_the_key_is_found() {
    let letter = "thing letter document at=\"bridge\" title=\"A letter\" {\n    page \"Come at dawn.\"\n}";
    let mut play = with_finds(letter, "");
    let due = opened(&mut play);
    assert!(lines(&due).contains(&"U own 3|Search the papers"), "{:?}", lines(&due));

    let mut play = with_finds("thing latch key at=\"bridge\" title=\"A latch key\"", "");
    let due = opened(&mut play);
    assert!(lines(&due).contains(&"U take 3|"), "{:?}", lines(&due));
    searches(&mut play, 2, 2);
    let due = searches(&mut play, 5, 2);
    assert!(lines(&due).contains(&"H 3|Found: A latch key"), "{:?}", lines(&due));
}

#[test]
fn a_use_that_lacks_a_key_says_what_it_needs_and_holding_the_key_does_nothing() {
    let things = "thing latch key at=\"far_shed\" title=\"A latch key\"";
    let rules = "    on use=bridge prompt=\"Open the hatch\" hold=3 needs=latch {\n        win\n    }";
    let mut play = with_finds(things, rules);
    let due = opened(&mut play);
    assert!(lines(&due).contains(&"U needs -|A latch key"), "{:?}", lines(&due));
    searches(&mut play, 2, 2);
    let due = searches(&mut play, 6, 2);
    assert!(due.end.is_none(), "{:?}", due.end);
}

const LETTER: &str = "thing letter document at=\"bridge\" title=\"A letter\" {\n    page \"Come at dawn.\"\n}";

/// The lines of the round that tell of a note, each behind the place of its panel.
fn notes_told(due: &Due) -> Vec<(usize, &str)> {
    let told = due.told.iter().filter(|told| told.line.starts_with("D ") || told.line.starts_with("R "));
    told.map(|told| (told.to, told.line.as_str())).collect()
}

#[test]
fn whoever_held_the_key_at_the_papers_is_told_that_the_note_is_his_find() {
    let mut play = with_finds(LETTER, "");
    opened(&mut play);
    with_scene(Duration::from_secs(1), 5.5, &[], |scene| play.panel_says(4, "L en", scene));
    searches(&mut play, 2, 2);
    let due = searches(&mut play, 5, 2);
    let note = "D 0 0|A letter|Come at dawn.";
    assert_eq!(notes_told(&due), [(PLAYER, note), (PLAYER, "R 0 own|"), (4, note), (4, "R 0 mate|")]);
}

#[test]
fn a_restart_takes_back_the_note_that_was_found_since_its_checkpoint() {
    let mut play = with_finds(LETTER, "");
    opened(&mut play);
    let kept = play.keep();
    searches(&mut play, 2, 2);
    searches(&mut play, 5, 2);
    play.put_back(kept);
    let due = with_scene(Duration::from_secs(1), 5.5, &[], |scene| play.resume(scene));
    assert_eq!(notes_told(&due), [(PLAYER, "D 0 -|")]);
}

#[test]
fn a_tied_man_is_offered_to_be_untied() {
    let rules = "    on use=baker hold=3 motion=untie {\n        win\n    }";
    let mut play = with_finds("", rules);
    let due = with_baker(Duration::from_secs(1), |scene| play.panel_says(PLAYER, "L en", scene));
    assert!(lines(&due).contains(&"U untie 3|Villager"), "{:?}", lines(&due));
}

/// The story's paced waves go to the director, and its `end-fight` takes them back.
#[test]
fn a_paced_wave_of_the_story_is_let_come_and_a_wave_of_now_is_not_the_directors() {
    let wave = |wave, timing| Deed::Wave {
        wave,
        group: name("raiders"),
        from: vec![name("bridge")],
        after: Some(Seconds(2.0)),
        entry_wait: Seconds(20.0),
        wait_at_most: Seconds(30.0),
        timing,
        order: None,
        count: 1,
        per_player: None,
    };
    let look = |play: &mut InPlay, second| with_scene(Duration::from_secs(second), 20.0, &[], |scene| play.round(scene).released);
    let mut play = begun();
    play.direct(&[wave(0, Timing::Now), wave(1, Timing::Paced)], Duration::from_secs(1));
    assert_eq!([2, 3, 4].map(|second| look(&mut play, second)), [None, Some(1), None], "two seconds after it was sent");
    play.direct(&[wave(2, Timing::Paced), Deed::EndFight], Duration::from_secs(5));
    assert_eq!([30, 31].map(|second| look(&mut play, second)), [None, None]);
}

/// The card comes to a panel with its rows; the only player's press sets him out at once and takes the card away.
#[test]
fn one_player_is_shown_the_card_and_sets_out_by_his_press() {
    let walk = "
    on entered {
        do {
            ready t=\"Set out\" countdown=10 {
                row where \"Over the bridge.\"
            }
            hint \"Go.\"
        }
    }
    on use=bridge prompt=\"Ring\" {
        win
    }";
    let bell = Bell { stages: &[("walk", walk)], ..Bell::default() };
    let begun = with_scene(Duration::ZERO, 20.0, &[], |scene| InPlay::begin(drawn(bell.compiled()), scene));
    let mut play = begun.unwrap_or_else(|why| panic!("{why}")).0;
    let shown = opens_a_panel(&mut play, (1, 20.0, None, false));
    let shown = lines(&shown).join("\n");
    let round = with_scene(Duration::from_secs(1), 20.0, &[], |scene| play.round(scene));
    let shown = shown + "\n" + &lines(&round).join("\n");
    assert!(shown.contains("J r 1 1 where|Over the bridge."), "{shown}");
    assert!(shown.contains("J w - 1|Set out"), "{shown}");
    let pressed = with_scene(Duration::from_secs(2), 20.0, &[], |scene| play.panel_says(PLAYER, "J 1", scene));
    assert!(lines(&pressed).contains(&"J -|"), "{:?}", lines(&pressed));
    assert!(lines(&pressed).iter().any(|line| line.contains("Go.")), "{:?}", lines(&pressed));
    assert!(play.state().has_set_out());
}

/// The baker stands this far from every player.
struct Away(f64);

impl Around for Away {
    fn place_of(&self, _: &Name) -> Option<usize> {
        Some(7)
    }

    fn distance(&self, _: usize, _: &Name) -> Option<f64> {
        Some(self.0)
    }

    fn is_foe_alarmed_within(&self, _: Position, _: f64) -> bool {
        false
    }

    fn is_foe_within(&self, _: Position, _: f64) -> bool {
        false
    }

    fn away(&self, _: usize, _: Position) -> Option<f64> {
        Some(self.0)
    }
}

/// What the story does at this time, the player in the bank and the baker so far from him.
fn does_at_ms(play: &mut InPlay, ms: u64, away: f64) -> Due {
    hears_at_ms(play, ms, away, false)
}

/// The same, while the player speaks in the voice chat or not.
fn hears_at_ms(play: &mut InPlay, ms: u64, away: f64, speaks: bool) -> Due {
    with_around(Duration::from_millis(ms), 0.0, &[], &[], &Away(away), speaks, |scene| play.round(scene))
}

#[test]
fn a_low_voice_is_said_only_where_somebody_is_near_enough_to_hear_it() {
    for (away, lines) in [(3.0, 1), (20.0, 0)] {
        let bell = Bell {
            stages: &[("walk", "\n    on enter=orchard {\n        win\n    }")],
            remarks: "remark hush baker enter=bank low=#true {\n    line \"Quietly.\"\n}",
            ..Bell::default()
        };
        let begun = with_scene(Duration::ZERO, -20.0, &[], |scene| InPlay::begin(drawn(bell.compiled()), scene));
        let (mut play, _) = begun.unwrap_or_else(|why| panic!("{why}"));
        let due = does_at_ms(&mut play, 1000, away);
        let low = due.deeds.iter().filter(|deed| matches!(deed, Deed::Say { low: true, .. }));
        assert_eq!(low.count(), lines, "{away} m away");
    }
}

#[test]
fn he_turns_and_signs_first_and_says_the_line_after_his_beat() {
    for step_ms in [25, 20] {
        let bell = Bell {
            stages: &[("walk", "\n    on enter=orchard {\n        win\n    }")],
            remarks: "remark see baker enter=bank face=bridge gesture=nod after=1 {\n    line \"There.\"\n}",
            ..Bell::default()
        };
        let begun = with_scene(Duration::ZERO, -20.0, &[], |scene| InPlay::begin(drawn(bell.compiled()), scene));
        let (mut play, _) = begun.unwrap_or_else(|why| panic!("{why}"));
        let (mut signed, mut said) = (Vec::new(), Vec::new());
        for ms in (1000..3000).step_by(step_ms) {
            for deed in does_at_ms(&mut play, ms, 3.0).deeds {
                match deed {
                    Deed::Face { .. } | Deed::Gesture { .. } => signed.push(ms),
                    Deed::Say { .. } => said.push(ms),
                    _ => {}
                }
            }
        }
        assert_eq!((signed.len(), said.len()), (2, 1), "step {step_ms} ms");
        let beat = said[0] - signed[0];
        assert!((1000..1000 + step_ms as u64).contains(&beat), "{beat} ms at a step of {step_ms} ms");
    }
}

/// The baker, an enemy, with these remarks, another of his group alive and the group fighting. The story waits at the bank.
struct Fight {
    play: InPlay,
    world: Meadow,
    away: f64,
    /// A player lies, and the baker's mate has a clear line to him, or none.
    lying: Option<bool>,
}

impl Fight {
    fn new(remarks: &str) -> Fight {
        let bell = Bell {
            stages: &[("walk", "
    on enter=orchard {
        win
    }
    on enter=bank {
        say radio \"Listen.\"
    }")],
            remarks,
            ..Bell::default()
        };
        let world = Meadow { mates: 1, fighting: vec![name("villagers")], ..Meadow::default() };
        let mission = drawn(with_a_foe(bell.compiled()));
        let begun = with_match(Duration::ZERO, 20.0, &[], &[], &world, &Nobody, false, |scene| InPlay::begin(mission, scene));
        let mut fight = Fight { play: begun.unwrap_or_else(|why| panic!("{why}")).0, world, away: 30.0, lying: None };
        with_scene(Duration::ZERO, 20.0, &[], |scene| fight.play.panel_says(PLAYER, "L en", scene));
        fight
    }

    /// The captions that the player is told in the round at this second.
    fn round(&mut self, second: u64) -> Vec<String> {
        self.round_at(Duration::from_secs(second))
    }

    fn round_at(&mut self, at: Duration) -> Vec<String> {
        let (play, world, away, lying) = (&mut self.play, &self.world, Away(self.away), self.lying);
        with_scene(at, 20.0, &[], |scene| {
            let feet = scene.sight.players[&PLAYER].feet;
            let down = lying.map(|_| (PLAYER, Lying { feet, medkit: true })).into_iter().collect();
            let is_clear = move |_, _| lying == Some(true);
            let sight = Sight {
                at: scene.sight.at,
                players: if lying.is_some() { BTreeMap::new() } else { scene.sight.players.clone() },
                down,
                dead: Default::default(),
                dead_men: Default::default(),
                men: BTreeMap::from([(0, feet)]),
                under_fire: Default::default(),
                speaking: Default::default(),
                characters: BTreeMap::new(),
                friends: BTreeMap::new(),
                shots: Vec::new(),
                blasts: Vec::new(),
                groups_call: Vec::new(),
                threatened: Default::default(), alerted: Default::default(),
                threatened_men: Default::default(),
                things: BTreeMap::new(),
                doors: Default::default(),
                waiting: Default::default(),
                is_clear: &is_clear,
            };
            let due = play.round(&Scene { sight, world, around: &away, ..*scene });
            let captions = due.told.into_iter().filter(|told| told.line.starts_with("S "));
            captions.map(|told| told.line.split_once(' ').unwrap().1.split_once(' ').unwrap().1.to_owned()).collect()
        })
    }
}

fn counted(fight: &mut Fight, second: u64, counted: u8) -> Vec<String> {
    (fight.world.counted, fight.world.fallen) = (counted, 6 - counted);
    fight.round(second)
}

const LOSES: &str = "remark gap baker loses=villagers again=1 {
    line \"One down.\"
}
";

/// Whether a caption, from its emblem on, names this way of hearing.
fn heard_as(caption: &str, how: &str) -> bool {
    caption.split_once('|').is_some_and(|(head, _)| head.split(' ').next_back() == Some(how))
}

#[test]
fn an_enemy_is_heard_as_far_as_he_shouts_and_over_his_radio_by_all() {
    let shout = |away: f64, radio: &str| {
        let mut fight = Fight::new(&format!("remark gap baker loses=villagers {radio} {{\n    line \"One down.\"\n}}"));
        fight.away = away;
        counted(&mut fight, 1, 5);
        counted(&mut fight, 2, 4)
    };
    let [near, shouted, far] = [10.0, 45.0, 60.0].map(|away| shout(away, ""));
    assert!(heard_as(&near[0], "e") && near[0].ends_with("|One down."), "{near:?}");
    assert!(heard_as(&shouted[0], "e"), "{shouted:?}");
    assert_eq!(far, [""; 0]);
    let by_radio = shout(60.0, "radio=#true");
    assert!(heard_as(&by_radio[0], "f"), "{by_radio:?}");
}

#[test]
fn an_enemys_lines_stand_apart_and_one_that_matters_more_comes_sooner() {
    let big = "remark onyx baker does=villagers what=fires-artefact rank=3 {\n    line \"My turn.\"\n}";
    let mut fight = Fight::new(&format!("{LOSES}{big}"));
    counted(&mut fight, 1, 6);
    assert_eq!(counted(&mut fight, 2, 5).len(), 1);
    assert_eq!(counted(&mut fight, 13, 4), [""; 0], "11 s after his last: dropped, not told late");
    assert_eq!(counted(&mut fight, 14, 4), [""; 0]);
    assert_eq!(counted(&mut fight, 20, 3).len(), 1);
    let fires = Does { man: 0, what: Bark::FiresArtefact, at: Position { x: 0.0, y: 0.0, z: 0.0 }, caused_by: None, within: None };
    let (play, world) = (&mut fight.play, &fight.world);
    let due = with_match(Duration::from_secs(25), 20.0, &[], &[fires], world, &Away(30.0), false, |scene| play.round(scene));
    assert!(due.told.iter().any(|told| told.line.ends_with("|My turn.")), "{:?}", due.told);
}

#[test]
fn an_enemys_pause_ends_at_its_time_whatever_the_step_of_the_rounds() {
    let second_fall = |at: Duration| {
        let mut fight = Fight::new(LOSES);
        counted(&mut fight, 1, 6);
        counted(&mut fight, 2, 5);
        (fight.world.counted, fight.world.fallen) = (4, 2);
        fight.round_at(at).len()
    };
    let pause_over = Duration::from_secs(14);
    for step in [25, 20].map(Duration::from_millis) {
        assert_eq!([second_fall(pause_over - step), second_fall(pause_over)], [0, 1], "rounds of {step:?}");
    }
}

#[test]
fn an_enemy_does_not_speak_over_another_line() {
    let mut fight = Fight::new(LOSES);
    counted(&mut fight, 1, 6);
    // A player is at the bank: the radio speaks.
    fight.world.inside.push(name("bank"));
    fight.lying = None;
    let said = {
        (fight.world.counted, fight.world.fallen) = (5, 1);
        let world = &fight.world;
        let play = &mut fight.play;
        with_match(Duration::from_secs(2), 4.5, &[], &[], world, &Away(10.0), false, |scene| play.round(scene))
    };
    let captions: Vec<_> = said.told.iter().filter(|told| told.line.starts_with("S ")).collect();
    assert_eq!(captions.len(), 1, "{captions:?}");
    assert!(captions[0].line.ends_with("|Listen."));
}

#[test]
fn an_enemy_speaks_of_a_player_who_lies_only_where_one_of_his_sees_him() {
    let line = "remark push baker human=down again=1 {\n    line \"One is down!\"\n}";
    for (sees, captions) in [(false, 0), (true, 1)] {
        let mut fight = Fight::new(line);
        fight.round(1);
        fight.lying = Some(sees);
        assert_eq!(fight.round(2).len(), captions, "sees him: {sees}");
    }
}

/// When the baker says his line, a player so far from him speaking until `until_ms`.
fn says_after_a_voice(remark: &str, away: f64, until_ms: u64, step_ms: usize) -> Vec<u64> {
    let bell = Bell {
        stages: &[("walk", "\n    on enter=orchard {\n        win\n    }")],
        remarks: remark,
        ..Bell::default()
    };
    let begun = with_scene(Duration::ZERO, -20.0, &[], |scene| InPlay::begin(drawn(bell.compiled()), scene));
    let (mut play, _) = begun.unwrap_or_else(|why| panic!("{why}"));
    let mut said = Vec::new();
    for ms in (1000..12_000).step_by(step_ms) {
        let due = hears_at_ms(&mut play, ms, away, ms < until_ms);
        said.extend(due.deeds.iter().filter(|deed| matches!(deed, Deed::Say { .. })).map(|_| ms));
    }
    said
}

#[test]
fn he_holds_a_remark_while_a_player_near_him_speaks_and_drops_one_that_has_grown_old() {
    let remark = "remark see baker enter=bank {\n    line \"There.\"\n}";
    for step_ms in [25, 20] {
        // Near him: after the voice, with a breath between.
        let said = says_after_a_voice(remark, 3.0, 3000, step_ms);
        assert_eq!(said.len(), 1, "step {step_ms} ms");
        let waited = said[0] - 3000;
        assert!((800 - step_ms as u64..800 + step_ms as u64).contains(&waited), "{waited} ms at a step of {step_ms} ms");
        // Somebody far off who speaks holds nothing back.
        assert_eq!(says_after_a_voice(remark, 20.0, 3000, step_ms), [1000], "step {step_ms} ms");
        // A voice that goes on and on: the remark is dropped.
        assert_eq!(says_after_a_voice(remark, 3.0, 8000, step_ms), [0; 0], "step {step_ms} ms");
    }
}
