//! The talks of a mission.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use mission::Name;
use mission::story::Step;
use mission::talk::{Answer, Away, BriefLine, Fight, Job, Question, Talk, Topic};

use crate::condition::Written;
use crate::definitions::Definitions;
use crate::read::{Given, Lines};
use crate::reader::Reader;
use crate::story::{say, steps};

pub(crate) fn read(definitions: &mut Definitions) -> BTreeMap<Name, Talk> {
    definitions.told("talk-file", "talk", |reader, line| {
        let block = line.block();
        Talk {
            with: line.one("with"),
            greet: steps_of(reader, block.at_most_once("greet")),
            questions: block
                .in_order(&["topic", "job"])
                .map(|line| question(reader, line))
                .collect(),
            leave: block.at_most_once("leave").map(|line| Answer {
                label: line.one("label"),
                steps: steps(reader, line.block()),
            }),
            on_fight: block.at_most_once("on-fight").map(|line| Fight {
                does: line.one("mode"),
                resume: line.at_most_one("resume"),
            }),
            on_away: block.at_most_once("on-away").map(|line| Away {
                distance: line.one("distance"),
                stop_after: line.one("stop-after"),
                call: line.at_most_one("call"),
            }),
            on_dead: block.at_most_once("on-dead").and_then(|line| {
                reader.not_yet_values(line, &["goto"]);
                line.at_most_one("mode")
            }),
            cleanup: steps_of(reader, block.at_most_once("cleanup")),
        }
    })
}

fn steps_of(reader: &mut Reader, line: Option<Given>) -> Vec<Step> {
    line.map_or_else(Vec::new, |line| steps(reader, line.block()))
}

fn question(reader: &mut Reader, line: Given) -> Question {
    if line.word() == "job" {
        return Question::Job(job(reader, line));
    }
    reader.not_yet_values(line, &["repeat"]);
    let only_if: Option<Written> = line.at_most_one("if");
    Question::Topic(Topic {
        name: line.one("id"),
        ask: Answer {
            label: line.one("ask"),
            steps: steps(reader, line.block()),
        },
        only_if: only_if.map(|written| reader.condition(&written)),
        closed: line.at_most_one("closed"),
    })
}

fn job(reader: &mut Reader, line: Given) -> Job {
    reader.not_yet_values(line, &["if", "closed"]);
    let block = line.block();
    let start = block.once("start");
    let brief = block.at_most_once("brief");
    Job {
        name: line.one("id"),
        ask: line.one("ask"),
        brief: brief.map_or_else(Vec::new, |line| brief_lines(reader, line.block())),
        start: Answer {
            label: start.one("label"),
            steps: steps(reader, start.block()),
        },
        back: block.at_most_once("back").map(|line| line.one("label")),
    }
}

fn brief_lines(reader: &mut Reader, lines: Lines) -> Vec<BriefLine> {
    reader.not_yet_lines(lines, &["lens"]);
    let lines = lines.in_order(&["say", "row"]);
    let lines = lines.map(|line| {
        if line.word() == "row" {
            return BriefLine::Row(line.one("t"));
        }
        let (speaker, line) = say(reader, line);
        BriefLine::Say { speaker, line }
    });
    lines.collect()
}
