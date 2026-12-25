//! The form of the lines that a panel is told: `<kind> <field> <field>...|<text>`.

use std::fmt;

use mission::Metres;
use mission::map::Position;
use mission::words::{self, Word};
use survarium::v026g::lobby::TaskState;

use super::super::word::FriendWord;
use super::tasks::Listed;

pub(super) enum Line<'a> {
    /// The present goal: the task's number in the mission, its pin and its line.
    Goal {
        task: usize,
        /// So many seconds are left on the clock that the goal shows, and it runs.
        left: Option<u64>,
        pin: Pin,
        text: String,
    },
    /// There is no goal now.
    NoGoal,
    /// The pins beside the goal's, each with its label. None of them: there is none any more.
    Pins(Vec<(Pin, String)>),
    /// The circles to search in: the middle and the radius of each.
    Circles(Vec<(Position, Metres)>),
    /// One task's row on Tab's page.
    Task(&'a Listed),
    /// What stands beside the player's crosshair: what the use key does now, and for how many seconds it has to be held.
    Prompt {
        word: Prompt,
        hold: Option<u64>,
    },
    NoPrompt,
    /// The friend at this place in the match does what the player at `by` has told him. None: it was the panel's own player.
    Friend {
        does: FriendWord,
        place: usize,
        by: Option<usize>,
        /// The panel's player can call him from where he is.
        can_be_called: bool,
        name: String,
    },
    NoFriend,
    /// The places of the mission's named friends.
    Named(Vec<usize>),
    /// So many seconds are left of the mission's time, and it runs, or stands: the mission has ended.
    Time {
        left: u64,
        stands: bool,
    },
    Hint {
        seconds: u64,
        text: String,
    },
    /// Somebody speaks.
    Caption {
        seconds: u64,
        voice: Voice,
        words: &'a str,
    },
    /// An enemy, who has this name and stands there, does something. The sentence is the panel's.
    Enemy {
        does: words::Caption,
        at: Position,
        name: String,
    },
}

/// What a use is called.
pub(super) enum Prompt {
    /// The panel has a word of its own for it.
    Talk,
    /// So has it for what a friend is told.
    Tell(FriendWord),
    /// And for mending a thing.
    Repair,
    /// The mission's words.
    Own(String),
}

/// Where a goal's pin stands.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Pin {
    Nowhere,
    At(Position),
    /// On the person at this place in the match, and it goes with him.
    On(usize),
}

/// Who is seen to speak.
pub(super) enum Voice {
    /// The panel has a word of its own for it.
    NoBody,
    Of {
        name: String,
        /// His faction's, by the game's own word.
        emblem: Option<String>,
        heard: Heard,
    },
}

/// How a man's words reach a player.
#[derive(Clone, Copy)]
pub(super) enum Heard {
    Himself,
    ByRadio,
}

impl fmt::Display for Line<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Line::Goal { task, left, pin, text } => {
                write!(f, "G {task} ")?;
                match left {
                    Some(left) => write!(f, "{left}")?,
                    None => f.write_str("-")?,
                }
                write!(f, " {pin}|{text}")
            }
            Line::NoGoal => f.write_str("G 0 - -|"),
            Line::Pins(pins) if pins.is_empty() => f.write_str("I -|"),
            Line::Pins(pins) => {
                f.write_str("I")?;
                for (pin, _) in pins {
                    write!(f, " {pin}")?;
                }
                for (_, label) in pins {
                    write!(f, "|{label}")?;
                }
                Ok(())
            }
            Line::Circles(circles) if circles.is_empty() => f.write_str("O -|"),
            Line::Circles(circles) => {
                f.write_str("O")?;
                for (Position { x, z, .. }, Metres(radius)) in circles {
                    write!(f, " {},{},{}", centimetres(*x), centimetres(*z), centimetres(*radius))?;
                }
                f.write_str("|")
            }
            Line::Task(Listed { number, facts, asks }) => {
                let state = match facts.state {
                    TaskState::Open => 0,
                    TaskState::Done => 1,
                    TaskState::Failed => 2,
                };
                let flags = u8::from(facts.optional) + 2 * u8::from(facts.lost_the_mission);
                let (done, of) = facts.counted.map_or((0, 0), |(done, of)| (done, of.get()));
                write!(f, "K {number} {state} {flags} {done} {of}|{}|{asks}", facts.title)
            }
            Line::Prompt { word, hold } => {
                let hold = hold.map_or("-".to_owned(), |seconds| seconds.to_string());
                match word {
                    Prompt::Talk => write!(f, "U talk {hold}|"),
                    Prompt::Tell(FriendWord::Wait) => write!(f, "U wait {hold}|"),
                    Prompt::Tell(FriendWord::Follow) => write!(f, "U follow {hold}|"),
                    Prompt::Tell(FriendWord::Lead) => write!(f, "U lead {hold}|"),
                    Prompt::Repair => write!(f, "U repair {hold}|"),
                    Prompt::Own(text) => write!(f, "U own {hold}|{text}"),
                }
            }
            Line::NoPrompt => f.write_str("U - -|"),
            Line::Friend { does, place, by, can_be_called, name } => {
                let does = match does {
                    FriendWord::Wait => "waits",
                    FriendWord::Follow | FriendWord::Lead => "comes",
                };
                let by = by.map_or("you".to_owned(), |by| by.to_string());
                let call = if *can_be_called { "call" } else { "-" };
                write!(f, "W {does} {place} {by} {call}|{name}")
            }
            Line::NoFriend => f.write_str("W - - - -|"),
            Line::Named(places) if places.is_empty() => f.write_str("F -|"),
            Line::Named(places) => {
                let places: Vec<String> = places.iter().map(usize::to_string).collect();
                write!(f, "F {}|", places.join(","))
            }
            Line::Time { left, stands } => write!(f, "N {left} {}|", if *stands { 's' } else { 'r' }),
            Line::Hint { seconds, text } => write!(f, "H {seconds}|{text}"),
            Line::Caption {
                seconds,
                voice,
                words,
            } => write!(f, "S {seconds} {voice}|{words}"),
            Line::Enemy { does, at, name } => {
                write!(f, "E {} {}|{name}", does.written(), Pin::At(*at))
            }
        }
    }
}

pub(super) fn centimetres(metres: f64) -> i64 {
    (metres * 100.0).round() as i64
}

impl fmt::Display for Pin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {

        match self {
            Pin::Nowhere => f.write_str("-"),
            Pin::At(Position { x, y, z }) => {
                let [x, y, z] = [x, y, z].map(|metres| centimetres(*metres));
                write!(f, "{x},{y},{z}")
            }
            Pin::On(place) => write!(f, "@{place}"),
        }
    }
}

/// `<emblem> <how>|<name>`
impl fmt::Display for Voice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Voice::NoBody => f.write_str("- v|"),
            Voice::Of {
                name,
                emblem,
                heard,
            } => {
                let emblem = emblem.as_deref().unwrap_or("-");
                let how = match heard {
                    Heard::Himself => "n",
                    Heard::ByRadio => "r",
                };
                write!(f, "{emblem} {how}|{name}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_friend_can_be_told_is_a_word_of_the_panels() {
        for (word, line) in [
            (FriendWord::Wait, "U wait -|"),
            (FriendWord::Follow, "U follow -|"),
            (FriendWord::Lead, "U lead -|"),
        ] {
            let word = Prompt::Tell(word);
            assert_eq!(Line::Prompt { word, hold: None }.to_string(), line);
        }
    }
}
