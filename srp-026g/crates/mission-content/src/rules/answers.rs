//! What players choose from in a question or a talk, and what a brief tells them, has room on the screen.

#[cfg(test)]
mod tests;

use std::fmt;

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::forms::StepKind;
use crate::read::{Given, Lines};
use crate::shown_text::ShownText;

/// So many answers a question or a talk shows at the most.
const ANSWERS: usize = 6;
const BRIEF_ROWS: usize = 4;
/// The letters of an answer that is voted on: beside it stand those who picked it.
const VOTED: usize = 40;
/// The letters of a closed answer and the word that says why, together: they stand in one row.
const CLOSED: usize = 60;

/// Something to choose or to read that the screen does not hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnswerSlip {
    /// So many answers to one question.
    ToQuestion(usize),
    /// So many lines to pick in one talk.
    InTalk(usize),
    /// So many rows in one brief.
    InBrief(usize),
    /// An answer that is voted on has so many letters.
    VotedOn(usize),
    /// A closed answer and the word beside it have so many letters together.
    Closed(usize),
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for file in sources.own_files() {
        let lines = file.checked.lines();
        let steps = lines.deep().into_iter();
        let questions = steps.filter(|line| line.step() == Some(StepKind::Ask));
        let mut slips: Vec<(Given, AnswerSlip)> = questions.flat_map(of_question).collect();
        if file.checked.block() == "talk-file" {
            slips.extend(of_talk(lines.once("talk")));
        }
        let slips = slips.into_iter();
        faults.extend(slips.map(|(line, slip)| file.fault(line.node.line, Breach::Answer(slip))));
    }
    faults
}

fn of_question(question: Given) -> Vec<(Given, AnswerSlip)> {
    let mut slips = Vec::new();
    let answers: Vec<Given> = question.block().all("answer").collect();
    if !(2..=ANSWERS).contains(&answers.len()) {
        slips.push((question, AnswerSlip::ToQuestion(answers.len())));
    }
    if question.one("vote") {
        for answer in answers {
            let letters = answer.one::<ShownText>("label").letters();
            if letters > VOTED {
                slips.push((answer, AnswerSlip::VotedOn(letters)));
            }
        }
    }
    slips
}

fn of_talk(talk: Given) -> Vec<(Given, AnswerSlip)> {
    let mut slips = Vec::new();
    let lines: Lines = talk.block();
    let job = lines.at_most_once("job");
    let asked: Vec<Given> = lines.all("topic").chain(job).collect();
    // The way out is one more.
    let picks = asked.len() + 1;
    if picks > ANSWERS {
        slips.push((talk, AnswerSlip::InTalk(picks)));
    }
    for line in asked {
        if let Some(closed) = line.at_most_one::<ShownText>("closed") {
            let letters = line.one::<ShownText>("ask").letters() + closed.letters();
            if letters > CLOSED {
                slips.push((line, AnswerSlip::Closed(letters)));
            }
        }
    }
    if let Some(job) = job {
        let brief = job.block().once("brief");
        let rows = brief.block().all("row").count();
        if rows > BRIEF_ROWS {
            slips.push((brief, AnswerSlip::InBrief(rows)));
        }
    }
    slips
}

impl fmt::Display for AnswerSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnswerSlip::ToQuestion(answers) => write!(
                f,
                "a question has two to {ANSWERS} answers, and this one has {answers}"
            ),
            AnswerSlip::InTalk(picks) => write!(
                f,
                "a talk shows {ANSWERS} lines to pick at the most, and this one has {picks} with its way out"
            ),
            AnswerSlip::InBrief(rows) => write!(
                f,
                "a brief has {BRIEF_ROWS} rows at the most, and this one has {rows}"
            ),
            AnswerSlip::VotedOn(letters) => write!(
                f,
                "{letters} letters, and the screen holds {VOTED} in an answer that is voted on"
            ),
            AnswerSlip::Closed(letters) => write!(
                f,
                "a closed answer and the word beside it stand in one row: {letters} letters together, and the screen holds {CLOSED}"
            ),
        }
    }
}
