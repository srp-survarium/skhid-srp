use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use mission::map::Position;
use mission::story::{Partners, PlayersPart};
use mission::{Drawn, Name};

use super::super::in_play::{Due, InPlay, Scene};
use super::super::meadow::{Bell, Meadow, drawn};
use super::super::tell::Around;
use super::super::watch::{Eye, Player, Sight};
use super::Pick;

mod choice;
mod fight;
mod vote;

/// The player of the talks that one plays, at place 3 of the match.
const PLAYER: usize = 3;

/// The baker has the body at place 7, so far from each player.
struct Baker<'a> {
    metres: &'a BTreeMap<usize, f64>,
    /// He has no body any more.
    is_gone: bool,
}

impl Around for Baker<'_> {
    fn place_of(&self, _: &Name) -> Option<usize> {
        (!self.is_gone).then_some(7)
    }

    fn distance(&self, player: usize, _: &Name) -> Option<f64> {
        self.metres.get(&player).copied()
    }

    fn is_foe_alarmed_within(&self, _: Position, _: f64) -> bool {
        false
    }

    fn is_foe_within(&self, _: Position, _: f64) -> bool {
        false
    }

    fn away(&self, player: usize, _: Position) -> Option<f64> {
        self.metres.get(&player).copied()
    }
}

/// A talk opens as the story begins; when it is over the players are told where to go.
fn mission() -> Arc<Drawn> {
    with_remarks("")
}

fn with_remarks(remarks: &str) -> Arc<Drawn> {
    talking(TALK, remarks)
}

/// The baker's talk, as the tests of this file have it.
const TALK: &str = "
    on-fight ignore
    on-away distance=8 stop-after=3 call=\"Come back.\"
    cleanup {
        hint \"He turns away.\"
    }
    greet {
        say baker \"Ring it for me.\"
    }
    topic who \"Who are you?\" {
        say baker \"The baker.\"
    }
    topic why \"Why ring it?\" if=\"asked(who) == 1\" {
        say baker \"It is noon.\"
        say baker \"They are hungry.\"
    }
    job take \"I will ring it.\" if=\"asked(who) == 1\" {
        brief {
            say baker \"Mind the rope.\"
            row where \"The old tower\"
            row time
            lens at=bridge
        }
        start \"Start\" {
            say baker \"Off you go.\"
        }
        back \"Back\"
    }
    leave \"Not now.\"";

fn talking(talk: &str, remarks: &str) -> Arc<Drawn> {
    let stage = "
    on entered {
        talk chat
    }
    on done=chat {
        hint \"Go now.\"
    }
    on enter=orchard {
        win
    }";
    let bell = Bell {
        stages: &[("talking", stage)],
        talk: Some(("chat", talk)),
        remarks,
        ..Bell::default()
    };
    drawn(bell.compiled())
}

/// A mission under way, how far each player is from the baker, and which of them are dead.
struct Show {
    play: InPlay,
    metres: BTreeMap<usize, f64>,
    dead: BTreeSet<usize>,
    /// The places that a foe threatens.
    threatened: BTreeSet<usize>,
    is_baker_gone: bool,
}

impl Show {
    /// The story has begun and the one player's panel is there.
    fn begun() -> (Show, Vec<String>) {
        Show::of_mission(mission())
    }

    fn of_mission(mission: Arc<Drawn>) -> (Show, Vec<String>) {
        let mut show = Show::with(mission, &[(PLAYER, 2.0)]);
        let shown = show.says(0.0, "L en");
        (show, shown)
    }

    /// The story has begun with a player at each place, so far from the baker. No panel has said its language yet.
    fn of(players: &[(usize, f64)]) -> (Show, ()) {
        (Show::with(mission(), players), ())
    }

    /// The story begins with these places threatened.
    fn threatened_from_the_start(mission: Arc<Drawn>, places: &[usize]) -> Show {
        Show::begins(mission, &[(PLAYER, 2.0)], places.iter().copied().collect())
    }

    fn with(mission: Arc<Drawn>, players: &[(usize, f64)]) -> Show {
        Show::begins(mission, players, BTreeSet::new())
    }

    fn begins(mission: Arc<Drawn>, players: &[(usize, f64)], threatened: BTreeSet<usize>) -> Show {
        let metres: BTreeMap<usize, f64> = players.iter().copied().collect();
        let dead = BTreeSet::new();
        let around = Baker { metres: &metres, is_gone: false };
        let begun = scene(Duration::ZERO, &around, &dead, &threatened, |scene| InPlay::begin(mission, scene));
        let (play, _) = begun.unwrap_or_else(|why| panic!("{why}"));
        Show {
            play,
            metres,
            dead,
            threatened,
            is_baker_gone: false,
        }
    }

    /// The lines that the panels get at this second, of the talk, its vote and hints, with whom each is for.
    fn round(&mut self, second: f64) -> Vec<(usize, String)> {
        let at = Duration::from_secs_f64(second);
        let around = Baker { metres: &self.metres, is_gone: self.is_baker_gone };
        let due = scene(at, &around, &self.dead, &self.threatened, |scene| self.play.round(scene));
        of_the_talk(due)
    }

    fn hears(&mut self, from: usize, second: f64, line: &str) -> Vec<(usize, String)> {
        let at = Duration::from_secs_f64(second);
        let around = Baker { metres: &self.metres, is_gone: self.is_baker_gone };
        let due = scene(at, &around, &self.dead, &self.threatened, |scene| {
            self.play.panel_says(from, line, scene)
        });
        of_the_talk(due)
    }

    fn at(&mut self, second: f64) -> Vec<String> {
        self.round(second).into_iter().map(|(_, line)| line).collect()
    }

    fn says(&mut self, second: f64, line: &str) -> Vec<String> {
        self.hears(PLAYER, second, line).into_iter().map(|(_, line)| line).collect()
    }
}

/// Without the lines of the goal, the time, the use key and where the friends are.
fn of_the_talk(due: Due) -> Vec<(usize, String)> {
    let lines = due.told.into_iter().map(|told| (told.to, told.line));
    lines.filter(|(_, line)| !line.starts_with(['F', 'G', 'N', 'U'])).collect()
}

/// A dead player is not among those whom a scene has.
fn scene<T>(
    at: Duration,
    around: &Baker,
    dead: &BTreeSet<usize>,
    threatened: &BTreeSet<usize>,
    does: impl FnOnce(&Scene) -> T,
) -> T {
    let feet = Position {
        x: 20.0,
        y: 0.0,
        z: 0.0,
    };
    let player = Player {
        feet,
        eye: Eye {
            at: Position { y: 1.5, ..feet },
            ahead: Position { x: 1.0, y: 0.0, z: 0.0 },
        },
        medkit: false,
        aims: false,
        health: 1.0,
        presses: Vec::new(),
    };
    does(&Scene {
        sight: Sight {
            at,
            players: around
                .metres
                .keys()
                .filter(|place| !dead.contains(place))
                .map(|&place| (place, player.clone()))
                .collect(),
            down: BTreeMap::new(),
            dead: dead.clone(),
            dead_men: Default::default(),
            men: Default::default(),
            under_fire: Default::default(),
            speaking: Default::default(),
            characters: BTreeMap::new(),
            friends: BTreeMap::new(),
            shots: Vec::new(),
            blasts: Vec::new(),
            groups_call: Vec::new(),
            threatened: threatened.clone(), alerted: Default::default(),
            threatened_men: Default::default(),
            things: BTreeMap::new(),
            doors: Default::default(),
            waiting: Default::default(),
            is_clear: &|_, _| true,
        },
        world: &Meadow::default(),
        around,
        done: &[],
        wrecked: &[],
        held_for: Duration::ZERO,
        at_work: &[],
        workers: &[],
        calling: &[],
    })
}

const OPENS: &str = "T 1 loner|Villager";
const FIRST_LIST: [&str; 2] = ["A 1 w 2 *|Who are you?", "A 2 w 2|Not now."];

#[test]
fn a_pick_is_a_panel_line() {
    assert_eq!(Pick::read("P 2 3"), Some(Pick { talk: 2, row: 3 }));
    for line in ["L en", "P 2", "P two 3", "P 2 -1"] {
        assert_eq!(Pick::read(line), None, "{line}");
    }
}

/// The list comes with the last page of what was said.
fn with_list(words: &str, list: &[&str]) -> Vec<String> {
    std::iter::once(words)
        .chain(list.iter().copied())
        .map(str::to_owned)
        .collect()
}

#[test]
fn a_talk_is_asked_in_any_order_and_the_job_ends_it() {
    let (mut show, shown) = Show::begun();
    assert_eq!(shown[0], OPENS);
    assert_eq!(
        shown[1..],
        with_list("S - loner 1 1|Villager|Ring it for me.", &FIRST_LIST)
    );
    // What waits for another question is not in the list yet, so no row of it is picked, nor of a talk that is not
    // open.
    assert_eq!(show.says(3.0, "P 1 3"), [""; 0]);
    assert_eq!(show.says(3.0, "P 7 1"), [""; 0]);
    let asked = [
        "A 1 g 4|Who are you?",
        "A 2 w 4 *|Why ring it?",
        "A 3 y 4|I will ring it.",
        "A 4 w 4|Not now.",
    ];
    let told = show.says(3.0, "P 1 1");
    assert_eq!(told[0], "Q|Who are you?");
    assert_eq!(told[1..], with_list("S - loner 1 1|Villager|The baker.", &asked));
    // Two lines are two pages; a player who goes on does not wait for the reading time.
    assert_eq!(
        show.says(6.0, "P 1 2"),
        ["Q|Why ring it?", "S - loner 1 2|Villager|It is noon."]
    );
    // With every question asked, the mark is on the job.
    let told = show.says(6.1, "P 1 0");
    assert_eq!(told[0], "S - loner 2 2|Villager|They are hungry.");
    assert_eq!(told[3], "A 3 y 4 *|I will ring it.");
    let brief = [
        "B 1 2 where|The old tower",
        "B 2 2 time|10",
        "Z 500,0|",
        "A 1 y 2 *|Start",
        "A 2 w 2|Back",
    ];
    let told = show.says(10.0, "P 1 3");
    assert_eq!(told[0], "Q|I will ring it.");
    assert_eq!(told[1..], with_list("S - loner 1 1|Villager|Mind the rope.", &brief));
    // Back to the list: the words are told anew, which takes the rows of the brief away.
    assert_eq!(
        show.says(13.0, "P 1 2")[..2],
        ["S - loner 1 1|Villager|Mind the rope.", "A 1 g 4|Who are you?"]
    );
    show.says(14.0, "P 1 3");
    assert_eq!(show.says(17.0, "P 1 1"), ["S - loner 1 1|Villager|Off you go."]);
    assert_eq!(show.at(19.0), ["T -|"]);
    // The story hears of it in its next round.
    assert_eq!(show.at(19.1), ["H 2|Go now."]);
}

#[test]
fn a_question_with_repeat_can_be_asked_again() {
    let who = "topic who \"Who are you?\"";
    let talk = TALK.replace(who, &format!("{who} repeat=#true"));
    let (mut show, _) = Show::of_mission(talking(&talk, ""));
    let told = show.says(3.0, "P 1 1");
    assert_eq!(told[2], "A 1 r 4|Who are you?");
    let told = show.says(6.0, "P 1 1");
    assert_eq!(told[..2], ["Q|Who are you?", "S - loner 1 1|Villager|The baker."]);
    // It was asked, not asked twice: what waits for it stays in the list.
    assert_eq!(told[3], "A 2 w 4 *|Why ring it?");
}

#[test]
fn a_panel_that_comes_back_is_shown_the_talk_as_it_stands() {
    let (mut show, _) = Show::begun();
    show.play.panel_leaves(PLAYER);
    let shown = show.says(3.0, "L en");
    assert_eq!(shown[..2], [OPENS, "S - loner 1 1|Villager|Ring it for me."]);
    assert_eq!(shown[2..], FIRST_LIST);
}

#[test]
fn whoever_walks_away_is_called_and_the_talk_is_cut() {
    let (mut show, _) = Show::begun();
    show.metres.insert(PLAYER, 9.0);
    assert_eq!(show.at(3.0), [""; 0]);
    assert_eq!(show.at(5.9), [""; 0]);
    let cut = show.at(6.0);
    assert_eq!(cut, ["T -|", "H 2|He turns away.", "S 2 loner n|Villager|Come back."]);
    // A cut talk was not held, so nothing comes of it.
    assert_eq!(show.at(6.1), [""; 0]);
}

/// A talk with this greeting opens as the story begins.
fn greeting(greet: &str) -> Show {
    let talk = format!("\n    greet {{\n        {greet}\n    }}\n    leave \"Not now.\"");
    let stage = "
    on entered {
        talk chat
    }
    on enter=orchard {
        win
    }";
    let bell = Bell {
        stages: &[("talking", stage)],
        talk: Some(("chat", &talk)),
        ..Bell::default()
    };
    Show::of_mission(drawn(bell.compiled())).0
}

/// The first of the tenths of a second at which a panel gets a line that ends so.
fn told_at(show: &mut Show, ending: &str) -> Option<u32> {
    (1..200).find(|&tenth| show.at(f64::from(tenth) / 10.0).iter().any(|line| line.ends_with(ending)))
}

#[test]
fn a_line_of_a_talk_has_its_steps_at_their_share_of_its_time() {
    let say = "say baker \"Ring it for me.\" {\n at-share 0 {\n hint \"Now.\"\n }\n at-share 100 {\n hint \"Then.\"\n }\n }";
    let mut show = greeting(say);
    let now = told_at(&mut show, "|Now.").expect("as the line begins");
    let then = told_at(&mut greeting(say), "|Then.").expect("as it has been read");
    assert!(now == 1 && then > 10, "{now} {then}");
}

#[test]
fn a_talk_leaves_the_screen_while_a_player_is_to_take_from_the_speaker_and_comes_back() {
    let talk = "
    greet {
        say baker \"Take it.\"
        pair baker humans timeout=30
        say baker \"Keep it safe.\"
    }
    leave \"Not now.\"";
    let takes = Partners::Player { man: Name::new("baker").unwrap(), player: PlayersPart::Takes };
    let is_safe = |lines: &[String]| lines.iter().any(|line| line.contains("Keep it safe."));
    for has_taken in [true, false] {
        let (mut show, shown) = Show::of_mission(talking(talk, ""));
        assert!(shown.contains(&OPENS.to_owned()), "{shown:?}");
        assert_eq!(show.at(8.0), ["T -|"], "off the screen");
        assert_eq!(show.at(20.0), [""; 0]);
        let back = if has_taken {
            show.play.pair_is_over(&takes, Duration::from_secs(21));
            show.at(21.0)
        } else {
            show.at(39.0)
        };
        assert!(back.iter().any(|line| line.starts_with("T 2 ")) && is_safe(&back), "{back:?}");
    }
}

#[test]
fn a_talk_waits_to_the_mark_of_an_act() {
    let mut show = greeting("act baker pick\n say baker \"Done.\"");
    assert_eq!(told_at(&mut show, "|Done."), Some(20));
}

#[test]
fn whoever_dies_in_a_talk_is_told_that_it_is_over() {
    let (mut show, _) = Show::begun();
    show.dead.insert(PLAYER);
    assert_eq!(show.at(1.0), ["T -|", "H 2|He turns away."]);
}

#[test]
fn a_remark_that_comes_due_while_a_talk_is_on_is_dropped() {
    let remark = "remark slow baker no-progress=60 {\n    line \"We cannot wait.\"\n}";
    let (mut show, _) = Show::of_mission(with_remarks(remark));
    let heard = (1..700).flat_map(|tenth| show.at(f64::from(tenth) / 10.0)).collect::<Vec<_>>();
    assert!(!heard.iter().any(|line| line.contains("We cannot wait.")), "{heard:?}");
}
