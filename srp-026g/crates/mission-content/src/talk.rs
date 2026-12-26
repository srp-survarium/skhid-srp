//! The talks of a mission.

#[cfg(test)]
pub(crate) mod tests;

use std::collections::BTreeMap;

use mission::Name;
use mission::condition::Condition;
use mission::story::Step;
use mission::cutscene::TopicShot;
use mission::talk::{Answer, Away, BriefLine, Fight, Job, Question, Row, Staged, Talk, Topic};

use crate::condition::Written;
use crate::cutscene::shot;
use crate::definitions::Definitions;
use crate::forms::BriefWord;
use crate::read::{Given, Lines};
use crate::reader::Reader;
use crate::story::{Said, say, steps, steps_among};
use crate::{Fault, Unfit};

pub(crate) fn read(definitions: &mut Definitions) -> BTreeMap<Name, Talk> {
    definitions.told("talk-file", "talk", |reader, line| {
        let block = line.block();
        // A talk shows its own words, under its own speaker: neither a low voice nor a name on the radio shows there.
        for said in block.deep().into_iter().filter(|said| said.word() == "say") {
            if said.flag("low") || said.has("as") {
                reader.fault(Fault::new(said.node.line, Unfit::LowInTalk));
            }
        }
        let staged = block.at_most_once("staged").map(staging);
        // The checker has seen to it that a staged talk has its "done" and any other its "leave".
        let way_out = "a checked talk has its way out";
        let leave = match staged {
            Some(_) => done(block.at_most_once("done").expect(way_out)),
            None => answer(reader, block.at_most_once("leave").expect(way_out)),
        };
        Talk {
            with: line.one("with"),
            staged,
            greet: steps_of(reader, block.at_most_once("greet")),
            questions: block
                .in_order(&["topic", "job"])
                .map(|line| question(reader, line))
                .collect(),
            leave,
            on_fight: block.at_most_once("on-fight").map(fight),
            on_away: block.at_most_once("on-away").map(away),
            on_dead: block.at_most_once("on-dead").and_then(|line| {
                reader.not_yet_values(line, &["goto"]);
                line.at_most_one("mode")
            }),
            cleanup: steps_of(reader, block.at_most_once("cleanup")),
        }
    })
}

/// Of each staged talk: how long it waits, and the shots of its topics, which belong to the scenes that open it.
pub(crate) fn staged(definitions: &mut Definitions) -> BTreeMap<Name, (Staged, Vec<TopicShot>)> {
    let talks = definitions.told("talk-file", "talk", |reader, line| {
        let block = line.block();
        let staged = block.at_most_once("staged").map(staging)?;
        let shots = block.all("topic").filter_map(|line| topic_shot(reader, line)).collect();
        Some((staged, shots))
    });
    talks.into_iter().filter_map(|(name, staged)| Some((name, staged?))).collect()
}

fn staging(line: Given) -> Staged {
    Staged {
        lasts: line.one("for"),
        idle: line.one("idle"),
    }
}

/// The shot of the topic in this line, if it has one.
fn topic_shot(reader: &mut Reader, line: Given) -> Option<TopicShot> {
    let shot_line = line.block().at_most_once("shot")?;
    Some(TopicShot {
        topic: line.one("id"),
        shot: shot(reader, shot_line)?,
    })
}

/// "done" says nothing and does nothing.
fn done(line: Given) -> Answer {
    Answer {
        label: line.one("label"),
        steps: Vec::new(),
    }
}

/// What a fight does to a talk or a scene.
pub(crate) fn fight(line: Given) -> Fight {
    Fight {
        does: line.one("mode"),
        resume: line.at_most_one("resume"),
    }
}

/// What the players walking away does to a talk or a scene.
pub(crate) fn away(line: Given) -> Away {
    Away {
        distance: line.one("distance"),
        stop_after: line.one("stop-after"),
        call: line.at_most_one("call"),
    }
}

pub(crate) fn steps_of(reader: &mut Reader, line: Option<Given>) -> Vec<Step> {
    line.map_or_else(Vec::new, |line| steps(reader, line.block()))
}

fn question(reader: &mut Reader, line: Given) -> Question {
    if line.word() == "job" {
        return Question::Job(job(reader, line));
    }
    Question::Topic(Topic {
        name: line.one("id"),
        ask: Answer {
            label: line.one("ask"),
            steps: steps_among(reader, line.block().without(&["shot"])),
        },
        repeat: line.flag("repeat"),
        only_if: only_if(reader, line),
    })
}

fn only_if(reader: &mut Reader, line: Given) -> Option<Condition> {
    let written: Option<Written> = line.at_most_one("if");
    written.map(|written| reader.condition(&written))
}

fn job(reader: &mut Reader, line: Given) -> Job {
    let block = line.block();
    let brief = block.once("brief").block();
    Job {
        name: line.one("id"),
        ask: line.one("ask"),
        only_if: only_if(reader, line),
        brief: brief_lines(reader, brief),
        lens: brief.at_most_once("lens").map(|line| line.one("at")),
        start: answer(reader, block.once("start")),
        back: block.once("back").one("label"),
    }
}

fn answer(reader: &mut Reader, line: Given) -> Answer {
    Answer {
        label: line.one("label"),
        steps: steps(reader, line.block()),
    }
}

fn brief_lines(reader: &mut Reader, lines: Lines) -> Vec<BriefLine> {
    let lines = lines.in_order(&["say", "row"]);
    let lines = lines.filter_map(|line| {
        if line.word() == "row" {
            return row(reader, line).map(BriefLine::Row);
        }
        let at = line.node.line;
        let Said { speaker, line, gesture, shares, low: _ } = say(reader, line);
        if !shares.is_empty() {
            reader.fault(Fault::new(at, Unfit::ShareInBrief));
        }
        Some(BriefLine::Say { speaker, line, gesture })
    });
    lines.collect()
}

/// None: the row lacks its text.
pub(crate) fn row(reader: &mut Reader, line: Given) -> Option<Row> {
    let text = line.at_most_one("t");
    let row = match line.one("w") {
        BriefWord::Where => text.map(Row::Where),
        BriefWord::Who => text.map(Row::Who),
        BriefWord::Time => Some(Row::Time(text)),
        BriefWord::Pay => Some(Row::Pay(text)),
    };
    if row.is_none() {
        reader.fault(Fault::new(line.node.line, Unfit::RowWithoutText));
    }
    row
}
