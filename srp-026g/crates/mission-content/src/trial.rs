//! `tests/*.kdl`: runs of a mission by test players.

#[cfg(test)]
pub(crate) mod tests;

use std::collections::BTreeMap;

use mission::Name;
use mission::trial::{Act, Expect, Hint, Trial};

use crate::condition::Written;
use crate::definitions::Definitions;
use crate::forms::{HintKind, TestActKind};
use crate::read::Given;
use crate::reader::Reader;
use crate::{Fault, Unfit};

/// The seed of a test that names none.
const SEED: u64 = 1;

/// `first`: the level of a test that names none, the mission's first.
pub(crate) fn read(definitions: &mut Definitions, first: &Name) -> BTreeMap<Name, Trial> {
    definitions.told("test-file", "test", |reader, line| {
        let block = line.block();
        let draws = block.all("draw").map(|line| (line.one("v"), line.one("o")));
        let lies = block.all("lies").map(|line| (line.one("t"), line.one("p")));
        let acts = block.at_most_once("do");
        let acts = acts.into_iter().flat_map(|line| line.block().every());
        let stages = block.all("at");
        let stages = stages.map(|line| {
            let hints = line.block().every();
            let hints = hints.map(|line| hint(reader, line)).collect();
            (line.one("s"), hints)
        });
        Trial {
            humans: line.one("humans"),
            level: line
                .at_most_one("difficulty")
                .unwrap_or_else(|| first.clone()),
            seed: line
                .at_most_one("seed")
                .map_or(SEED, |seed: i64| seed.unsigned_abs()),
            draws: draws.collect(),
            lies: lies.collect(),
            from: line.at_most_one("from"),
            acts: acts.map(act).collect(),
            posts: block
                .all("draw-posts")
                .flat_map(|line| line.one::<Vec<Name>>("posts"))
                .collect(),
            routes: block
                .all("draw-route")
                .map(|line| line.one("route"))
                .collect(),
            stages: stages.collect(),
            expect: block
                .all("expect")
                .map(|line| expect(reader, line))
                .collect(),
        }
    })
}

fn act(line: Given) -> Act {
    match TestActKind::of(line.word()).expect("a word of the schema") {
        TestActKind::Kill => Act::Kill(line.one("c")),
        TestActKind::KillHumans => Act::KillHumans,
        TestActKind::Hurt => Act::Hurt {
            character: line.one("c"),
            to: line.one("to"),
        },
        TestActKind::Disconnect => Act::Disconnect {
            player: player(line),
            away: line.one("for"),
        },
    }
}

/// The number of the player that the line names.
pub(crate) fn player(line: Given) -> u8 {
    u8::try_from(line.one::<i64>("player")).expect("a number that the schema holds small")
}

fn hint(reader: &mut Reader, line: Given) -> Hint {
    match HintKind::of(line.word()).expect("a word of the schema") {
        HintKind::Walk => Hint::Walk {
            to: line.one("to"),
            avoid: line.at_most_one("avoid"),
        },
        HintKind::Sneak => Hint::Sneak { to: line.one("to") },
        HintKind::Tell => Hint::Tell {
            character: line.one("c"),
            word: line.one("w"),
        },
        HintKind::Use => Hint::Use(reader.one(line, "at")),
        HintKind::Clear => match line.at_most_one::<i64>("kill") {
            None => Hint::Clear(line.one("g")),
            Some(kill) => Hint::Thin {
                group: line.one("g"),
                kill: u8::try_from(kill).expect("a number that the schema holds small"),
            },
        },
        HintKind::Answer => Hint::Answer(reader.one(line, "id")),
        HintKind::Start => Hint::Start,
        HintKind::Back => Hint::Back,
        HintKind::Search => Hint::Search(line.one("s")),
        HintKind::KeepNear => Hint::KeepNear {
            character: line.one("c"),
            within: line.one("within"),
        },
        HintKind::Defend => Hint::Defend(line.one("a")),
        HintKind::Idle => Hint::Idle(line.one("s")),
        HintKind::Fall => Hint::Fall { player: player(line) },
        HintKind::Help => Hint::Help { player: player(line) },
        HintKind::Skip => Hint::Skip,
        HintKind::Ready => Hint::Ready,
    }
}

fn expect(reader: &mut Reader, line: Given) -> Expect {
    if line.node.named.is_empty() {
        reader.fault(Fault::new(line.node.line, Unfit::ExpectsNothing));
    }
    let holds: Option<Written> = line.at_most_one("holds");
    Expect {
        result: line.at_most_one("result"),
        within: line.at_most_one("within"),
        deaths: line.at_most_one("deaths"),
        stage: line.at_most_one("stage"),
        restarts_used: line.at_most_one("restarts-used"),
        never: line.at_most_one("never"),
        holds: holds.map(|written| reader.condition(&written)),
    }
}
