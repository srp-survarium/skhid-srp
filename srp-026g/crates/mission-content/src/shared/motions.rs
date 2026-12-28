use mission::motions::{Act, Gesture, HandPlace, Opening, Pair, Pose, Work};
use mission::words::{Base, BodyPart, Way};
use mission::{Metres, Motions, Seconds};

use crate::definitions::Definitions;
use crate::read::Given;
use crate::{Fault, Unfit};

pub(super) fn read(definitions: &mut Definitions) -> Motions {
    Motions {
        poses: definitions.all("motions", "pose", pose),
        gestures: definitions.all("motions", "gesture", gesture),
        acts: definitions.sound("motions", "act", act),
        works: definitions.all("motions", "work", work),
        pairs: definitions.sound("motions", "pair", pair),
        openings: definitions.sound("motions", "opening", opening),
    }
}

fn pose(line: Given) -> Pose {
    Pose {
        clip: line.at_most_one("clip"),
        base: base(line),
        stands_for: line.at_most_one("for"),
        on: line.at_most_one("on"),
        gun: line.at_most_one("gun"),
        height: line.at_most_one("height"),
        room: line.at_most_one("room"),
        into: line.at_most_one("in"),
        out: line.at_most_one("out"),
        alarm: line.at_most_one("alarm"),
    }
}

/// The stance under a motion; left out, the man stands.
fn base(line: Given) -> Base {
    line.at_most_one("base").unwrap_or(Base::Stand)
}

fn gesture(line: Given) -> Gesture {
    Gesture {
        clip: line.at_most_one("clip"),
        length: line.one("length"),
        body: line.at_most_one("body").unwrap_or(BodyPart::Arms),
    }
}

/// The `mark` of the motion in this `line`, which lies inside its `length`.
fn mark(line: Given, length: Option<Seconds>, mark: Seconds) -> Result<Seconds, Fault> {
    match length {
        Some(length) if mark <= length => Ok(mark),
        Some(_) | None => Err(Fault::new(line.node.line, Unfit::Mark)),
    }
}

fn act(line: Given) -> Result<Act, Fault> {
    let length = line.at_most_one("length");
    let marked = line.at_most_one("mark");
    Ok(Act {
        clip: line.at_most_one("clip"),
        length,
        mark: marked.map(|at| mark(line, length, at)).transpose()?,
        from: line.at_most_one("from"),
        to: line.at_most_one("to"),
        gun: line.at_most_one("gun"),
    })
}

fn work(line: Given) -> Work {
    Work {
        clip: line.one("clip"),
        round: line.one("round"),
        base: base(line),
        apart: line.one("apart"),
        usual: line.flag("usual"),
    }
}

fn pair(line: Given) -> Result<Pair, Fault> {
    let length = line.one("length");
    Ok(Pair {
        clips: [line.one("clip"), line.one("second")],
        length,
        mark: mark(line, Some(length), line.one("mark"))?,
        apart: line.one("apart"),
        aside: line.at_most_one("aside").unwrap_or(Metres(0.0)),
        usual: line.flag("usual"),
        wait_mark: line.at_most_one("wait-mark"),
    })
}

/// Where a man stands for the opening of this `line`, which names all of it or nothing.
fn hand_place(line: Given) -> Result<Option<HandPlace>, Fault> {
    match (line.at_most_one("face"), line.at_most_one::<f64>("aside"), line.at_most_one("handle")) {
        (Some(face), Some(aside), Some(handle)) => Ok(Some(HandPlace { face, aside: Metres(aside), handle })),
        (None, None, None) => Ok(None),
        _ => Err(Fault::new(line.node.line, Unfit::HandPlace)),
    }
}

fn opening(line: Given) -> Result<Opening, Fault> {
    let length = line.one("length");
    Ok(Opening {
        clip: line.at_most_one("clip"),
        length,
        mark: mark(line, Some(length), line.one("mark"))?,
        way: line.at_most_one("way").unwrap_or(Way::Push),
        stand: hand_place(line)?,
        gun: line.at_most_one("gun"),
        usual: line.flag("usual"),
    })
}
