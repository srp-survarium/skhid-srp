//! The free world: it answers whatever a condition asks in every way that can make a difference, one way a playing.

use std::cell::RefCell;

use mission::condition::{Condition, Quantity, Reading};
use mission::story::{Event, Happening};
use mission::words::{Alarm, Alert, Relation};
use mission::{Drawn, Name};

use super::men::{Gone, Men};
use super::super::World;

/// The choices of one playing of a move, turned like an odometer until every way the world can answer has been played.
#[derive(Default)]
pub(super) struct Odometer {
    /// Each choice made, and of how many.
    picks: Vec<(usize, usize)>,
    at: usize,
}

impl Odometer {
    fn pick(&mut self, of: usize) -> usize {
        if self.at == self.picks.len() {
            self.picks.push((0, of));
        }
        self.at += 1;
        self.picks[self.at - 1].0
    }

    /// On to the next way; false: every one has been.
    pub fn turn(&mut self) -> bool {
        self.picks.truncate(self.at);
        self.at = 0;
        while let Some((picked, of)) = self.picks.pop() {
            if picked + 1 < of {
                self.picks.push((picked + 1, of));
                return true;
            }
        }
        false
    }
}

/// What a condition of the mission can ask of the match, and which answers can make a difference.
pub(super) struct Values {
    numbers: Vec<(Reading, Vec<f64>)>,
    answers: Vec<(Name, Name)>,
}

impl Values {
    pub fn of(mission: &Drawn) -> Values {
        let mut values = Values { numbers: Vec::new(), answers: Vec::new() };
        for (_, rule) in mission.every_rule() {
            if let Event::When(condition) = &rule.on {
                values.ask(condition);
            }
            if let Some(condition) = &rule.only_if {
                values.ask(condition);
            }
        }
        let questions = mission.talks.values().flat_map(|talk| &talk.questions);
        for question in questions {
            if let Some(condition) = question.only_if() {
                values.ask(condition);
            }
        }
        values
    }

    /// Every reading that a condition holds against something.
    pub fn readings(&self) -> impl Iterator<Item = &Reading> {
        self.numbers.iter().map(|(reading, _)| reading)
    }

    fn of_reading(&self, reading: &Reading) -> &[f64] {
        let values = self.numbers.iter().find(|(one, _)| one == reading);
        values.map_or(&[0.0, 1.0], |(_, values)| values)
    }

    fn ask(&mut self, condition: &Condition) {
        match condition {
            Condition::All(parts) | Condition::Any(parts) => parts.iter().for_each(|part| self.ask(part)),
            Condition::Not(part) => self.ask(part),
            Condition::Numbers { left, right, .. } => {
                for (one, other) in [(left, right), (right, left)] {
                    if let Quantity::Reading(reading) = one {
                        // Each side of every number it is held against: below it, at it and above it.
                        match other {
                            Quantity::Number(number) => self.may_be(reading, &[number - 1.0, *number, number + 1.0]),
                            _ => self.may_be(reading, &[0.0, 1.0, 2.0, 3.0]),
                        }
                    }
                }
            }
            Condition::Answered { question, answer: Some(answer) } => {
                self.answers.push((question.clone(), answer.clone()));
            }
            Condition::Alert { .. }
            | Condition::Alarm { .. }
            | Condition::Relation { .. }
            | Condition::Drawn { .. }
            | Condition::Answered { answer: None, .. }
            | Condition::Difficulty(_) => {}
        }
    }

    fn may_be(&mut self, reading: &Reading, more: &[f64]) {
        let place = self.numbers.iter().position(|(one, _)| one == reading);
        let place = place.unwrap_or_else(|| {
            self.numbers.push((reading.clone(), vec![0.0, 1.0]));
            self.numbers.len() - 1
        });
        let values = &mut self.numbers[place].1;
        for value in more {
            if *value >= 0.0 && !values.contains(value) {
                values.push(*value);
            }
        }
    }
}

/// What was asked of the free world in one playing of a move, so that it answers the same each time.
#[derive(PartialEq)]
enum Asked {
    Number(Reading),
    Alert(Name),
    Alarm(Name),
    Answer(Name),
    So(Happening),
}

/// A world in which everything may be that the dead, the missing and the count of players leave open.
pub(super) struct Free<'a> {
    values: &'a Values,
    pub men: &'a Men,
    pub gone: Gone<'a>,
    players: u8,
    odometer: &'a RefCell<Odometer>,
    said: RefCell<Vec<(Asked, usize)>>,
}

impl<'a> Free<'a> {
    pub fn new(values: &'a Values, men: &'a Men, gone: Gone<'a>, players: u8, odometer: &'a RefCell<Odometer>) -> Free<'a> {
        Free { values, men, gone, players, odometer, said: RefCell::default() }
    }

    fn one_of(&self, asked: Asked, of: usize) -> usize {
        if let Some((_, picked)) = self.said.borrow().iter().find(|(one, _)| *one == asked) {
            return *picked;
        }
        let picked = self.odometer.borrow_mut().pick(of);
        self.said.borrow_mut().push((asked, picked));
        picked
    }
}

impl World for Free<'_> {
    fn number(&self, reading: &Reading) -> f64 {
        if let Some(known) = self.men.known(reading, self.gone) {
            return known;
        }
        let players = f64::from(self.players);
        let values = self.values.of_reading(reading).iter().copied();
        let values: Vec<f64> = match reading {
            Reading::Humans => return players,
            // No more players than there are.
            Reading::HumansStanding | Reading::HumansDown | Reading::HumansIn(_) => {
                values.filter(|value| *value < players).chain([players]).collect()
            }
            // One who lives has some health.
            Reading::Health(_) => values.filter(|value| *value > 0.0).collect(),
            _ => values.collect(),
        };
        values[self.one_of(Asked::Number(reading.clone()), values.len())]
    }

    fn alert(&self, group: &Name) -> Alert {
        const ALL: [Alert; 6] =
            [Alert::Calm, Alert::Wary, Alert::Suspicious, Alert::Looking, Alert::Searching, Alert::Fighting];
        ALL[self.one_of(Asked::Alert(group.clone()), ALL.len())]
    }

    fn alarm(&self, group: &Name) -> Alarm {
        const ALL: [Alarm; 3] = [Alarm::Calm, Alarm::Wary, Alarm::Fighting];
        ALL[self.one_of(Asked::Alarm(group.clone()), ALL.len())]
    }

    // No step that a compiled mission holds changes how two sides stand.
    fn relation(&self, _: &[Name; 2]) -> Relation {
        Relation::Neutral
    }

    /// Every post that a part asks for is held: what a skipped scene leaves out, a played one has.
    fn holder(&self, _: &Name) -> Option<usize> {
        Some(0)
    }

    fn answer(&self, question: &Name) -> Option<Name> {
        let answers = self.values.answers.iter().filter(|(of, _)| of == question);
        let answers: Vec<&Name> = answers.map(|(_, answer)| answer).collect();
        let picked = self.one_of(Asked::Answer(question.clone()), answers.len() + 1);
        picked.checked_sub(1).map(|place| answers[place].clone())
    }

    // That a talk is done the story knows itself.
    fn is_so(&self, happening: &Happening) -> bool {
        self.one_of(Asked::So(happening.clone()), 2) == 1
    }
}
