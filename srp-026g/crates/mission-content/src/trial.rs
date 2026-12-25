//! `tests/*.kdl`: runs of a mission by test players.

#[cfg(test)]
pub(crate) mod tests;

use std::collections::BTreeMap;

use mission::Name;
use mission::trial::{Act, Expect, Hint, Trial};

use crate::definitions::Definitions;
use crate::forms::{HintKind, TestActKind};
use crate::read::Given;
use crate::reader::Reader;
use crate::{Fault, Unfit};

pub(crate) fn read(definitions: &mut Definitions) -> BTreeMap<Name, Trial> {
    definitions.told("test-file", "test", |reader, line| {
        let block = line.block();
        reader.not_yet_values(line, &["difficulty", "seed"]);
        reader.not_yet_lines(block, &["draw", "lies"]);
        let acts = block.at_most_once("do");
        let acts = acts.into_iter().flat_map(|line| line.block().every());
        let acts = acts.filter_map(|line| act(reader, line)).collect();
        let stages = block.all("at");
        let stages = stages.map(|line| {
            let hints = line.block().every();
            let hints = hints.filter_map(|line| hint(reader, line)).collect();
            (line.one("s"), hints)
        });
        Trial {
            humans: line.one("humans"),
            from: line.at_most_one("from"),
            acts,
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

/// None for one that is not compiled yet; the same for hints.
fn act(reader: &mut Reader, line: Given) -> Option<Act> {
    match TestActKind::of(line.word()) {
        Some(TestActKind::Kill) => Some(Act::Kill(line.one("c"))),
        Some(TestActKind::KillHumans | TestActKind::Hurt | TestActKind::Disconnect) | None => {
            reader.not_yet(line);
            None
        }
    }
}

fn hint(reader: &mut Reader, line: Given) -> Option<Hint> {
    match HintKind::of(line.word()) {
        Some(HintKind::Walk) => Some(Hint::Walk {
            to: line.one("to"),
            avoid: line.at_most_one("avoid"),
        }),
        Some(HintKind::Use) => Some(Hint::Use(reader.one(line, "at"))),
        Some(HintKind::Clear) => Some(Hint::Clear(line.one("g"))),
        Some(HintKind::Answer) => Some(Hint::Answer(reader.one(line, "id"))),
        Some(HintKind::Start) => Some(Hint::Start),
        Some(HintKind::Back) => Some(Hint::Back),
        Some(
            HintKind::Sneak
            | HintKind::Search
            | HintKind::KeepNear
            | HintKind::Defend
            | HintKind::Idle
            | HintKind::Fall
            | HintKind::Help
            | HintKind::Tell
            | HintKind::Skip,
        )
        | None => {
            reader.not_yet(line);
            None
        }
    }
}

fn expect(reader: &mut Reader, line: Given) -> Expect {
    if line.node.named.is_empty() {
        reader.fault(Fault::new(line.node.line, Unfit::ExpectsNothing));
    }
    reader.not_yet_values(line, &["stage", "restarts-used", "never", "holds"]);
    Expect {
        result: line.at_most_one("result"),
        within: line.at_most_one("within"),
    }
}
