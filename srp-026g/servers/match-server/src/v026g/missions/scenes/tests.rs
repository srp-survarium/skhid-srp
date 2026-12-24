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
}

/// A talk opens as the story begins; when it is over the players are told where to go.
fn mission() -> Arc<Drawn> {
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
        ..Bell::default()
    };
    drawn(bell.compiled())
}

/// A mission under way, and how far the player is from the baker.
struct Show {
    play: InPlay,
    metres: f64,
}

impl Show {
    /// The story has begun and the player's panel is there.
    fn begun() -> (Show, Vec<String>) {
        let begun = scene(Duration::ZERO, 2.0, |scene| InPlay::begin(mission(), scene));
        let (play, _) = begun.unwrap_or_else(|why| panic!("{why}"));
        let mut show = Show { play, metres: 2.0 };
        let shown = show.says(0.0, "L en");
        (show, shown)
    }

    /// The lines that the panel gets at this second, of the talk and of hints.
    fn at(&mut self, second: f64) -> Vec<String> {
        let at = Duration::from_secs_f64(second);
        let due = scene(at, self.metres, |scene| self.play.round(scene));
        of_the_talk(due)
    }

    fn says(&mut self, second: f64, line: &str) -> Vec<String> {
        let at = Duration::from_secs_f64(second);
        let due = scene(at, self.metres, |scene| self.play.panel_says(PLAYER, line, scene));
        of_the_talk(due)
    }
}

/// Without the lines of the goal, the time and the use key.
fn of_the_talk(due: Due) -> Vec<String> {
    let lines = due.told.into_iter().map(|told| told.line);
    lines.filter(|line| !line.starts_with(['G', 'N', 'U'])).collect()
}

fn scene<T>(at: Duration, metres: f64, does: impl FnOnce(&Scene) -> T) -> T {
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
        presses: Vec::new(),
    };
    does(&Scene {
        sight: Sight {
            at,
            players: BTreeMap::from([(PLAYER, player)]),
            characters: BTreeMap::new(),
            is_clear: &|_, _| true,
        },
        world: &Meadow::default(),
        around: &Baker { metres },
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

#[test]
fn a_talk_is_asked_in_any_order_and_the_job_ends_it() {
    let (mut show, shown) = Show::begun();
    assert_eq!(shown, [OPENS, "S - loner 1 1|Villager|Ring it for me."]);
    assert_eq!(show.at(1.9), [""; 0]);
    assert_eq!(show.at(2.0), FIRST_LIST);
    // A closed question is not picked, nor a row of a talk that is not open.
    assert_eq!(show.says(3.0, "P 1 2"), [""; 0]);
    assert_eq!(show.says(3.0, "P 7 1"), [""; 0]);
    assert_eq!(
        show.says(3.0, "P 1 1"),
        ["Q|Who are you?", "S - loner 1 1|Villager|The baker."]
    );
    let asked = [
        "A 1 g 4|Who are you?",
        "A 2 w 4 *|Why ring it?",
        "A 3 y 4|I will ring it.",
        "A 4 w 4|Not now.",
    ];
    assert_eq!(show.at(5.0), asked);
    // Two lines are two pages; a player who goes on does not wait for the reading time.
    assert_eq!(
        show.says(6.0, "P 1 2"),
        ["Q|Why ring it?", "S - loner 1 2|Villager|It is noon."]
    );
    assert_eq!(show.says(6.1, "P 1 0"), ["S - loner 2 2|Villager|They are hungry."]);
    assert_eq!(show.at(9.0).len(), 4);
    assert_eq!(
        show.says(10.0, "P 1 3"),
        ["Q|I will ring it.", "S - loner 1 1|Villager|Mind the rope."]
    );
    let brief = [
        "B 1 2 where|The old tower",
        "B 2 2 time|10",
        "A 1 y 2 *|Start",
        "A 2 w 2|Back",
    ];
    assert_eq!(show.at(12.0), brief);
    assert_eq!(show.says(13.0, "P 1 2")[0], "A 1 g 4|Who are you?");
    show.says(14.0, "P 1 3");
    assert_eq!(show.at(16.0), brief);
    assert_eq!(show.says(17.0, "P 1 1"), ["S - loner 1 1|Villager|Off you go."]);
    assert_eq!(show.at(19.0), ["T -|"]);
    // The story hears of it in its next round.
    assert_eq!(show.at(19.1), ["H 2|Go now."]);
}

#[test]
fn a_panel_that_comes_back_is_shown_the_talk_as_it_stands() {
    let (mut show, _) = Show::begun();
    show.at(2.0);
    show.play.panel_leaves(PLAYER);
    let shown = show.says(3.0, "L en");
    assert_eq!(shown[..2], [OPENS, "S - loner 1 1|Villager|Ring it for me."]);
    assert_eq!(shown[2..], FIRST_LIST);
}

#[test]
fn whoever_walks_away_is_called_and_the_talk_is_cut() {
    let (mut show, _) = Show::begun();
    show.at(2.0);
    show.metres = 9.0;
    assert_eq!(show.at(3.0), [""; 0]);
    assert_eq!(show.at(5.9), [""; 0]);
    let cut = show.at(6.0);
    assert_eq!(cut, ["T -|", "H 2|He turns away.", "S 2 loner n|Villager|Come back."]);
    // A cut talk was not held, so nothing comes of it.
    assert_eq!(show.at(6.1), [""; 0]);
}
