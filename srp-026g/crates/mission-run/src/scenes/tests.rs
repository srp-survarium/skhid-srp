use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use mission::map::Position;
use mission::{Drawn, Name};

use super::super::in_play::{Due, InPlay, Scene};
use super::super::meadow::{Bell, Meadow, drawn};
use super::super::tell::Around;
use super::super::watch::{Eye, Player, Sight};
use super::Pick;

/// The only player, at place 3 of the match.
const PLAYER: usize = 3;

/// The baker has the body at place 7, so far from every player.
struct Baker {
    metres: f64,
}

impl Around for Baker {
    fn place_of(&self, _: &Name) -> Option<usize> {
        Some(7)
    }

    fn distance(&self, _: usize, _: &Name) -> Option<f64> {
        Some(self.metres)
    }

    fn away(&self, _: usize, _: Position) -> Option<f64> {
        Some(self.metres)
    }
}

/// A talk opens as the story begins; when it is over the players are told where to go.
fn mission() -> Arc<Drawn> {
    with_remarks("")
}

fn with_remarks(remarks: &str) -> Arc<Drawn> {
    let talk = "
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
    topic why \"Why ring it?\" if=\"asked(who) == 1\" closed=\"Ask who he is first.\" {
        say baker \"It is noon.\"
        say baker \"They are hungry.\"
    }
    job take \"I will ring it.\" {
        brief {
            say baker \"Mind the rope.\"
            row where \"The old tower\"
            row time
        }
        start \"Start\" {
            say baker \"Off you go.\"
        }
        back \"Back\"
    }
    leave \"Not now.\"";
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

/// A mission under way, and how far the player is from the baker.
struct Show {
    play: InPlay,
    metres: f64,
    is_dead: bool,
}

impl Show {
    /// The story has begun and the player's panel is there.
    fn begun() -> (Show, Vec<String>) {
        Show::of(mission())
    }

    fn of(mission: Arc<Drawn>) -> (Show, Vec<String>) {
        let begun = scene(Duration::ZERO, 2.0, |scene| InPlay::begin(mission, scene));
        let (play, _) = begun.unwrap_or_else(|why| panic!("{why}"));
        let mut show = Show {
            play,
            metres: 2.0,
            is_dead: false,
        };
        let shown = show.says(0.0, "L en");
        (show, shown)
    }

    /// The lines that the panel gets at this second, of the talk and of hints.
    fn at(&mut self, second: f64) -> Vec<String> {
        let at = Duration::from_secs_f64(second);
        let dead = self.is_dead;
        let due = scene_without(at, self.metres, dead, |scene| self.play.round(scene));
        of_the_talk(due)
    }

    fn says(&mut self, second: f64, line: &str) -> Vec<String> {
        let at = Duration::from_secs_f64(second);
        let due = scene(at, self.metres, |scene| self.play.panel_says(PLAYER, line, scene));
        of_the_talk(due)
    }
}

/// Without the lines of the goal, the time, the use key and where the friends are.
fn of_the_talk(due: Due) -> Vec<String> {
    let lines = due.told.into_iter().map(|told| told.line);
    lines.filter(|line| !line.starts_with(['F', 'G', 'N', 'U'])).collect()
}

fn scene<T>(at: Duration, metres: f64, does: impl FnOnce(&Scene) -> T) -> T {
    scene_without(at, metres, false, does)
}

/// A dead player is not among those whom a scene has.
fn scene_without<T>(at: Duration, metres: f64, is_dead: bool, does: impl FnOnce(&Scene) -> T) -> T {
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
        presses: Vec::new(),
    };
    does(&Scene {
        sight: Sight {
            at,
            players: BTreeMap::from([(PLAYER, player)])
                .into_iter()
                .filter(|_| !is_dead)
                .collect(),
            down: BTreeMap::new(),
            dead: is_dead.then_some(PLAYER).into_iter().collect(),
            characters: BTreeMap::new(),
            friends: BTreeMap::new(),
            groups_call: Vec::new(),
            is_clear: &|_, _| true,
        },
        world: &Meadow::default(),
        around: &Baker { metres },
        done: &[],
    })
}

const OPENS: &str = "T 1 loner|Villager";
const FIRST_LIST: [&str; 4] = [
    "A 1 w 4 *|Who are you?",
    "A 2 d 4|Why ring it?|Ask who he is first.",
    "A 3 y 4|I will ring it.",
    "A 4 w 4|Not now.",
];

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
    // A closed question is not picked, nor a row of a talk that is not open.
    assert_eq!(show.says(3.0, "P 1 2"), [""; 0]);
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
        "A 1 y 2 *|Start",
        "A 2 w 2|Back",
    ];
    let told = show.says(10.0, "P 1 3");
    assert_eq!(told[0], "Q|I will ring it.");
    assert_eq!(told[1..], with_list("S - loner 1 1|Villager|Mind the rope.", &brief));
    assert_eq!(show.says(13.0, "P 1 2")[0], "A 1 g 4|Who are you?");
    show.says(14.0, "P 1 3");
    assert_eq!(show.says(17.0, "P 1 1"), ["S - loner 1 1|Villager|Off you go."]);
    assert_eq!(show.at(19.0), ["T -|"]);
    // The story hears of it in its next round.
    assert_eq!(show.at(19.1), ["H 2|Go now."]);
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
    show.metres = 9.0;
    assert_eq!(show.at(3.0), [""; 0]);
    assert_eq!(show.at(5.9), [""; 0]);
    let cut = show.at(6.0);
    assert_eq!(cut, ["T -|", "H 2|He turns away.", "S 2 loner n|Villager|Come back."]);
    // A cut talk was not held, so nothing comes of it.
    assert_eq!(show.at(6.1), [""; 0]);
}

#[test]
fn whoever_dies_in_a_talk_is_told_that_it_is_over() {
    let (mut show, _) = Show::begun();
    show.is_dead = true;
    assert_eq!(show.at(1.0), ["T -|", "H 2|He turns away."]);
}

#[test]
fn a_remark_that_comes_due_while_a_talk_is_on_is_dropped() {
    let remark = "remark slow baker no-progress=60 {\n    line \"We cannot wait.\"\n}";
    let (mut show, _) = Show::of(with_remarks(remark));
    let heard = (1..700).flat_map(|tenth| show.at(f64::from(tenth) / 10.0)).collect::<Vec<_>>();
    assert!(!heard.iter().any(|line| line.contains("We cannot wait.")), "{heard:?}");
}
