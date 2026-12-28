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
    /// The pins beside the goal's. None of them: there is none any more.
    Pins(Vec<SidePin>),
    /// The circles to search in: the middle, the radius and the label of each.
    Circles(Vec<SearchCircle>),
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
        /// The named friend at whom it is: his name and what the key does stand as one.
        whom: Option<String>,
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
    /// The places of the mission's named friends, and of its named people who are neither enemy nor mate. Of the
    /// friends those whose name stands over them: left behind, always; near, while the player looks at them.
    Named {
        friends: Vec<usize>,
        neutrals: Vec<usize>,
        behind: Vec<usize>,
        near: Vec<usize>,
    },
    /// What an enemy is at for as long as this stands: it takes the place of the line with the dart by its rank.
    Standing(Deed, Option<StandingDeed>),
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

/// A search circle shown on the maps.
pub(super) struct SearchCircle {
    pub(super) at: Position,
    pub(super) radius: Metres,
    pub(super) label: String,
}

/// A pin beside the goal's.
pub(super) struct SidePin {
    pub(super) pin: Pin,
    /// Empty for a thing's: what lies there says what it is.
    pub(super) label: String,
    /// It stands in the world too, not on the maps alone.
    pub(super) in_world: bool,
}

impl SidePin {
    pub(super) fn of_a_thing(pin: Pin) -> SidePin {
        SidePin { pin, label: String::new(), in_world: false }
    }
}

/// The deeds that the panel is told of for as long as they go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Deed {
    /// A man works at a thing that is to be guarded.
    Breaking,
    /// A man calls for help by radio.
    Calling,
}

impl Deed {
    fn written(self) -> &'static str {
        match self {
            Deed::Breaking => "breaking",
            Deed::Calling => "calling",
        }
    }
}

/// Where the player sees a deed going on.
pub(super) struct StandingDeed {
    /// The thing for a man at it, else the man.
    pub(super) at: Position,
    pub(super) height: Height,
    pub(super) name: String,
    /// The mission's words for what he does; empty: the panel's own.
    pub(super) words: String,
}

/// Whether a place is clearly above or below the player, by a floor or more.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Height {
    #[default]
    Level,
    Above,
    Below,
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
    /// The man himself, in a low voice.
    Low,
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
                for SidePin { pin, in_world, .. } in pins {
                    let in_world = if *in_world { "^" } else { "" };
                    write!(f, " {in_world}{pin}")?;
                }
                for SidePin { label, .. } in pins {
                    write!(f, "|{label}")?;
                }
                Ok(())
            }
            Line::Circles(circles) if circles.is_empty() => f.write_str("O -|"),
            Line::Circles(circles) => {
                f.write_str("O")?;
                for SearchCircle { at: Position { x, y, z }, radius: Metres(radius), .. } in circles {
                    write!(f, " {},{},{},{}", centimetres(*x), centimetres(*z), centimetres(*radius), centimetres(*y))?;
                }
                for SearchCircle { label, .. } in circles {
                    write!(f, "|{label}")?;
                }
                Ok(())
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
            Line::Prompt { word, hold, whom } => {
                let hold = hold.map_or("-".to_owned(), |seconds| seconds.to_string());
                let (kind, words) = match word {
                    Prompt::Talk => ("talk", None),
                    Prompt::Tell(FriendWord::Wait) => ("wait", None),
                    Prompt::Tell(FriendWord::Follow) => ("follow", None),
                    Prompt::Tell(FriendWord::Lead) => ("lead", None),
                    Prompt::Repair => ("repair", None),
                    Prompt::Untie => ("untie", None),
                    Prompt::Take => ("take", None),
                    Prompt::PutDown => ("put", None),
                    Prompt::Give => ("give", None),
                    Prompt::Open => ("open", None),
                    Prompt::Shut => ("close", None),
                    Prompt::Locked => ("locked", None),
                    Prompt::Needs(thing) => ("needs", Some(thing)),
                    Prompt::Own(text) => ("own", Some(text)),
                };
                // The words of a kind that has its own are the name of the friend it is at.
                let words = words.or(whom.as_ref()).map_or("", String::as_str);
                write!(f, "U {kind} {hold}|{words}")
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
            Line::Named { friends, neutrals, behind, near } => {
                write!(f, "F {} {} {} {}|", Places(friends), Places(neutrals), Places(behind), Places(near))
            }
            Line::Standing(deed, None) => write!(f, "E {} -|", deed.written()),
            Line::Standing(deed, Some(StandingDeed { at, height, name, words })) => {
                let height = match height {
                    Height::Level => "-",
                    Height::Above => "u",
                    Height::Below => "d",
                };
                write!(f, "E {} {} {height}|{name}|{words}", deed.written(), Pin::At(*at))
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
                    Heard::Low => "q",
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
            assert_eq!(Line::Prompt { word, hold: None, whom: None }.to_string(), line);
        }
    }
}
