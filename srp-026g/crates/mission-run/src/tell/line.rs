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
        /// The clock that the goal shows.
        clock: Option<Clock>,
        pin: Pin,
        /// How the goal's thing is to be looked for, when no pin shows it.
        search: Option<Search>,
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
    /// A note that the squad has found: its number among the mission's finds, whether its task is done, its name and what
    /// is written in it. Told again as that changes.
    Note {
        number: usize,
        is_done: bool,
        name: String,
        words: String,
    },
    /// A checkpoint that was gone back to has taken this note from the squad again.
    NoNote(usize),
    /// A note has just been found, by the player of this panel or by a mate.
    NoteFound {
        number: usize,
        own: bool,
    },
    /// The names of the keys that the squad has and something still needs.
    Keys(Vec<String>),
    /// The small line about a thing with lives; a man works at it, or it says what is left of it.
    Thing {
        is_worked_at: bool,
        text: String,
    },
    /// Nothing is wrong with any.
    NoThing,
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
    /// The places of the mission's named friends, and of its named people who are neither enemy nor mate.
    Named {
        friends: Vec<usize>,
        neutrals: Vec<usize>,
    },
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

/// The goal's clock, in the seconds that are left on it.
pub(super) enum Clock {
    Runs(u64),
    /// It waits for what it runs while, and this is read under it.
    Stands { left: u64, why: String },
}

/// What a use is called.
pub(super) enum Prompt {
    /// The panel has a word of its own for it.
    Talk,
    /// So has it for what a friend is told.
    Tell(FriendWord),
    /// And for mending a thing,
    Repair,
    /// for untying a man,
    Untie,
    /// for taking what lies there, or a carried thing up,
    Take,
    /// for putting that down,
    PutDown,
    /// for giving a man what he reaches for,
    Give,
    /// and for a use that does not happen until the squad has found what is named here.
    Needs(String),
    /// A door that opens, one that shuts, and one that is locked.
    Open,
    Shut,
    Locked,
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
    /// At a thing with lives at which a man works: it stands out until he stops.
    Worked(Position),
}

/// How a thing that no pin shows is looked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Search {
    /// Somewhere in a circle on the map.
    Circle,
    /// By the hint that its task's page tells.
    Hint,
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
    /// The same two of an enemy, whose name the panel shows in the enemies' colour.
    Foe,
    FoeByRadio,
}

/// Places of the match, as a line lists them: by commas, `-` for none.
struct Places<'a>(&'a [usize]);

impl fmt::Display for Places<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            return f.write_str("-");
        }
        for (n, place) in self.0.iter().enumerate() {
            let comma = if n == 0 { "" } else { "," };
            write!(f, "{comma}{place}")?;
        }
        Ok(())
    }
}

impl fmt::Display for Line<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Line::Goal { task, clock, pin, search, text } => {
                write!(f, "G {task} ")?;
                match clock {
                    Some(Clock::Runs(left)) => write!(f, "{left}"),
                    // `=`: these seconds do not run down, and what is read under them follows the goal's line.
                    Some(Clock::Stands { left, .. }) => write!(f, "={left}"),
                    None => f.write_str("-"),
                }?;
                write!(f, " {pin}")?;
                match search {
                    Some(Search::Circle) => f.write_str(" c")?,
                    Some(Search::Hint) => f.write_str(" h")?,
                    None => {}
                }
                write!(f, "|{text}")?;
                match clock {
                    Some(Clock::Stands { why, .. }) => write!(f, "|{why}"),
                    Some(Clock::Runs(_)) | None => Ok(()),
                }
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
            Line::Note { number, is_done, name, words } => {
                write!(f, "D {number} {}|{name}|{words}", u8::from(*is_done))
            }
            Line::NoNote(number) => write!(f, "D {number} -|"),
            Line::NoteFound { number, own } => write!(f, "R {number} {}|", if *own { "own" } else { "mate" }),
            Line::Keys(names) => write!(f, "Y |{}", names.join("|")),
            Line::Thing { is_worked_at, text } => write!(f, "L {}|{text}", if *is_worked_at { 'w' } else { 'c' }),
            Line::NoThing => f.write_str("L -|"),
            Line::Prompt { word, hold } => {
                let hold = hold.map_or("-".to_owned(), |seconds| seconds.to_string());
                match word {
                    Prompt::Talk => write!(f, "U talk {hold}|"),
                    Prompt::Tell(FriendWord::Wait) => write!(f, "U wait {hold}|"),
                    Prompt::Tell(FriendWord::Follow) => write!(f, "U follow {hold}|"),
                    Prompt::Tell(FriendWord::Lead) => write!(f, "U lead {hold}|"),
                    Prompt::Repair => write!(f, "U repair {hold}|"),
                    Prompt::Untie => write!(f, "U untie {hold}|"),
                    Prompt::Take => write!(f, "U take {hold}|"),
                    Prompt::PutDown => write!(f, "U put {hold}|"),
                    Prompt::Give => write!(f, "U give {hold}|"),
                    Prompt::Open => write!(f, "U open {hold}|"),
                    Prompt::Shut => write!(f, "U close {hold}|"),
                    Prompt::Locked => write!(f, "U locked {hold}|"),
                    Prompt::Needs(thing) => write!(f, "U needs {hold}|{thing}"),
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
            Line::Named { friends, neutrals } => write!(f, "F {} {}|", Places(friends), Places(neutrals)),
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
            Pin::Worked(at) => write!(f, "!{}", Pin::At(*at)),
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
                    Heard::Foe => "e",
                    Heard::FoeByRadio => "f",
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
