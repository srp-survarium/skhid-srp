//! What players choose from in a question or a talk, and what a brief tells them, has room on the screen.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt;

use super::Breach;
use super::tongue::Tongue;
use crate::files::{FileFault, Sources};
use crate::forms::{BriefWord, StepKind};
use crate::read::{Given, Lines};
use crate::shown_text::letters;

/// So many answers a question or a talk shows at the most.
const ANSWERS: usize = 6;
/// The letters of an answer that is voted on: beside it stand those who picked it.
const VOTED: usize = 40;

/// Something to choose or to read that the screen does not hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnswerSlip {
    /// So many answers to one question.
    ToQuestion(usize),
    /// So many lines to pick in one talk.
    InTalk(usize),
    /// The brief has a row with this word already, at the line `first`.
    RowTwice { first: u32 },
    /// A row about the pay of a mission that has none.
    NoPay,
    /// An answer that is voted on has so many letters.
    VotedOn(usize),
}

pub(super) fn faults(sources: &Sources, tongue: &Tongue) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for file in sources.own_files() {
        let lines = file.checked.lines();
        let steps = lines.deep().into_iter();
        let questions = steps.filter(|line| line.step() == Some(StepKind::Ask));
        let questions = questions.flat_map(|question| of_question(question, tongue));
        let mut slips: Vec<(Given, AnswerSlip)> = questions.collect();
        let has_pay = sources.head().bonus.is_some();
        let cards = lines.deep().into_iter().filter(|line| line.step() == Some(StepKind::Ready));
        slips.extend(cards.flat_map(|card| of_brief(card, has_pay)));
        if file.checked.block() == "talk-file" {
            slips.extend(of_talk(lines.once("talk"), has_pay));
        }
        let slips = slips.into_iter();
        faults.extend(slips.map(|(line, slip)| {
            let breach = tongue.breach(Breach::Answer(slip));
            file.fault(line.node.line, breach)
        }));
    }
    faults
}

fn of_question<'a>(question: Given<'a>, tongue: &Tongue) -> Vec<(Given<'a>, AnswerSlip)> {
    let mut slips = Vec::new();
    let answers: Vec<Given> = question.block().all("answer").collect();
    if !(2..=ANSWERS).contains(&answers.len()) {
        slips.push((question, AnswerSlip::ToQuestion(answers.len())));
    }
    if question.one("vote") {
        for answer in answers {
            let letters = letters(&tongue.say(answer.one("label")));
            if letters > VOTED {
                slips.push((answer, AnswerSlip::VotedOn(letters)));
            }
        }
    }
    slips
}

fn of_talk(talk: Given, has_pay: bool) -> Vec<(Given, AnswerSlip)> {
    let mut slips = Vec::new();
    let lines: Lines = talk.block();
    let job = lines.at_most_once("job");
    // The way out is one more.
    let picks = lines.all("topic").chain(job).count() + 1;
    if picks > ANSWERS {
        slips.push((talk, AnswerSlip::InTalk(picks)));
    }
    if let Some(job) = job {
        slips.extend(of_brief(job.block().once("brief"), has_pay));
    }
    slips
}

fn of_brief(brief: Given, has_pay: bool) -> Vec<(Given, AnswerSlip)> {
    let mut slips = Vec::new();
    let mut first = BTreeMap::new();
    for row in brief.block().all("row") {
        let word: BriefWord = row.one("w");
        let first = *first.entry(word).or_insert(row.node.line);
        if first != row.node.line {
            slips.push((row, AnswerSlip::RowTwice { first }));
        }
        if word == BriefWord::Pay && !has_pay {
            slips.push((row, AnswerSlip::NoPay));
        }
    }
    slips
}

impl fmt::Display for AnswerSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnswerSlip::ToQuestion(answers) => write!(
                f,
                "a question has 2 to {ANSWERS} answers, and this one has {answers}"
            ),
            AnswerSlip::InTalk(picks) => write!(
                f,
                "a talk shows {ANSWERS} lines to pick at the most, and this one has {picks} with its way out"
            ),
            AnswerSlip::RowTwice { first } => write!(
                f,
                "the brief has a row with this word already (line {first})"
            ),
            AnswerSlip::NoPay => {
                f.write_str("the mission pays nothing more than its match: its file has no 'pay'")
            }
            AnswerSlip::VotedOn(letters) => write!(
                f,
                "{letters} letters, and the screen holds {VOTED} in an answer that is voted on"
            ),
        }
    }
}
