use mission::Metres;
use mission::Motions;
use mission::motions::{Act, Gesture, Opening, Pair, Pose, Work};
use mission::words::{Base, BodyPart};

use crate::definitions::Definitions;
use crate::read::Given;

pub(super) fn read(definitions: &mut Definitions) -> Motions {
    Motions {
        poses: definitions.all("motions", "pose", pose),
        gestures: definitions.all("motions", "gesture", gesture),
        acts: definitions.all("motions", "act", act),
        works: definitions.all("motions", "work", work),
        pairs: definitions.all("motions", "pair", pair),
        openings: definitions.all("motions", "opening", opening),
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

fn act(line: Given) -> Act {
    Act {
        clip: line.at_most_one("clip"),
        length: line.at_most_one("length"),
        mark: line.at_most_one("mark"),
        from: line.at_most_one("from"),
        to: line.at_most_one("to"),
        gun: line.at_most_one("gun"),
    }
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

fn pair(line: Given) -> Pair {
    Pair {
        clips: [line.one("clip"), line.one("second")],
        length: line.one("length"),
        mark: line.one("mark"),
        apart: line.one("apart"),
        aside: line.at_most_one("aside").unwrap_or(Metres(0.0)),
        usual: line.flag("usual"),
    }
}

fn opening(line: Given) -> Opening {
    Opening {
        clip: line.one("clip"),
        length: line.one("length"),
        mark: line.one("mark"),
        gun: line.at_most_one("gun"),
        usual: line.flag("usual"),
    }
}
