//! What a story did, and when: the lines that a match against bots keeps of it, for whoever wants to know why.

use std::fmt;
use std::time::Duration;

use mission::Name;
use mission::words::{HumanEvent, OnOff, Word};

use super::{End, Loss, Task};

/// A line of the timeline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub at: Duration,
    pub what: Noted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Noted {
    /// This stage has begun.
    Stage(Name),
    /// The round had changed the stage too often already, so this one did not begin.
    NotEntered(Name),
    /// A side track is switched on and begins, or is switched off.
    Track {
        track: Name,
        to: OnOff,
    },
    /// Tracks had begun too often in the round already, so this one did not.
    NotBegun(Name),
    /// The rule at this line of the file of the stage, chapter or track `within` has fired.
    Fired {
        within: Name,
        line: u32,
        cause: Cause,
    },
    Fact {
        fact: Name,
        value: i64,
    },
    Task {
        objective: Name,
        task: Task,
    },
    RadioCut(Name),
    Checkpoint(Name),
    /// The squad is to go back to the last checkpoint, for this.
    Restart(Loss),
    /// Its group fights by it from now on.
    Encounter(Name),
    /// A scene that begins is skipped, as nobody holds the post of one of its parts. For the server's log this is a
    /// warning.
    Skipped { scene: Name, part: Name, post: Name },
    /// A short scene is not to be, as nobody held the post of one of its parts. For the server's log this is a warning.
    GivenUp {
        scene: Name,
        part: Name,
        post: Name,
        is_alarmed: bool,
    },
    /// The group has these tasks from now on.
    Plan {
        group: Name,
        tasks: Vec<Name>,
    },
    /// What has become of the player at this place in the match. A fall is no death: he dies, if at all, in a line of
    /// its own.
    Player {
        place: usize,
        fate: HumanEvent,
    },
    /// This stash, document or key has been found.
    Found(Name),
    /// These levers have been thrown.
    Thrown(Name),
    End(End),
    /// A talk opens, or closes.
    Talk {
        talk: Name,
        is_open: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// What the rule waits for came.
    Came,
    /// It was already so as the stage began.
    AlreadySo,
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:7.1} {}", self.at.as_secs_f64(), self.what)
    }
}

impl fmt::Display for Noted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Noted::Stage(stage) => write!(f, "stage {stage}"),
            Noted::GivenUp { scene, part, post, is_alarmed } => {
                let why = if *is_alarmed { "the men are alarmed" } else { "it has waited its time" };
                write!(f, "scene {scene} skipped: part {part} has nobody on {post} (given up: {why})")
            }
            Noted::Skipped { scene, part, post } => write!(f, "scene {scene} skipped: part {part} has nobody on {post}"),
            Noted::Track { track, to } => write!(f, "    track {track} {}", to.written()),
            Noted::NotBegun(track) => write!(f, "    track {track} not begun: tracks switch each other for ever"),
            Noted::NotEntered(stage) => {
                write!(
                    f,
                    "stage {stage} does not begin: too many changes in one round"
                )
            }
            Noted::Fired { within, line, cause } => {
                let why = match cause {
                    Cause::Came => "",
                    Cause::AlreadySo => ", already so",
                };
                write!(f, "  rule {within}:{line}{why}")
            }
            Noted::Fact { fact, value } => write!(f, "    {fact} = {value}"),
            Noted::Task { objective, task } => {
                let task = match task {
                    Task::Hidden => "hidden",
                    Task::Open => "open",
                    Task::Done => "done",
                    Task::Failed => "failed",
                };
                write!(f, "    {objective} {task}")
            }
            Noted::RadioCut(site) => write!(f, "    the radio of {site} is dead"),
            Noted::Encounter(encounter) => write!(f, "    encounter {encounter}"),
            Noted::Plan { group, tasks } => {
                let tasks: Vec<&str> = tasks.iter().map(Name::as_str).collect();
                write!(f, "    {group} does: {}", tasks.join(", "))
            }
            Noted::Talk { talk, is_open } => {
                let does = if *is_open { "opens" } else { "closes" };
                write!(f, "    talk {talk} {does}")
            }
            Noted::Player { place, fate } => {
                let fate = match fate {
                    HumanEvent::Down => "fallen",
                    HumanEvent::Helped => "helped up",
                    HumanEvent::Died => "died",
                };
                write!(f, "    player {place}: {fate}")
            }
            Noted::Found(stash) => write!(f, "    {stash} found"),
            Noted::Thrown(levers) => write!(f, "    levers {levers} thrown"),
            Noted::End(End::Won) => f.write_str("won"),
            Noted::End(End::Lost(loss)) => write!(f, "lost: {}", reason(loss)),
            Noted::Checkpoint(name) => write!(f, "    checkpoint {name}"),
            Noted::Restart(why) => write!(f, "back to the checkpoint: {}", reason(why)),
        }
    }
}

fn reason(loss: &Loss) -> &str {
    match loss {
        Loss::TimeLimit => "the time limit",
        Loss::Told(why) => why.written(),
        Loss::SquadDown => "nobody of the squad stands",
    }
}
