//! The free world: it answers whatever a condition asks in every way that can make a difference, one way a playing.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use mission::condition::{Comparison, Condition, Level, Quantity, Reading};
use mission::story::{Event, Happening};
use mission::words::{Alarm, Alert, Relation};
use mission::{Drawn, Name};

use super::men::{Gone, Men};
use super::reads::conditions;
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

/// What the story can ask of the match, and which answers can make a difference: of the answers that everything which asks
/// takes alike, one is tried.
pub(super) struct Values {
    numbers: Vec<(Reading, Vec<f64>)>,
    alerts: Vec<(Name, Vec<Alert>)>,
    alarms: Vec<(Name, Vec<Alarm>)>,
    answers: Vec<(Name, Name)>,
}

const ALERTS: [Alert; 6] = [Alert::Calm, Alert::Wary, Alert::Suspicious, Alert::Looking, Alert::Searching, Alert::Fighting];
const ALARMS: [Alarm; 3] = [Alarm::Calm, Alarm::Wary, Alarm::Fighting];

impl Values {
    pub fn of(mission: &Drawn, players: u8) -> Values {
        let mut asks = Asks::default();
        conditions(mission).into_iter().for_each(|condition| asks.of_condition(condition));
        for objective in mission.objectives.values() {
            if let Some(tally) = &objective.count {
                asks.holds_against(&tally.counts, Comparison::AtLeast, &Quantity::Number(tally.of as f64));
            }
        }
        asks.of_the_story_itself(mission);
        asks.values(f64::from(players))
    }

    /// Every reading that something holds against something.
    pub fn readings(&self) -> impl Iterator<Item = &Reading> {
        self.numbers.iter().map(|(reading, _)| reading)
    }

    fn of_reading(&self, reading: &Reading) -> &[f64] {
        let values = self.numbers.iter().find(|(one, _)| one == reading);
        values.map_or(&[0.0, 1.0], |(_, values)| values)
    }

    fn of_alert(&self, group: &Name) -> &[Alert] {
        let values = self.alerts.iter().find(|(one, _)| one == group);
        values.map_or(&ALERTS, |(_, values)| values)
    }

    fn of_alarm(&self, group: &Name) -> &[Alarm] {
        let values = self.alarms.iter().find(|(one, _)| one == group);
        values.map_or(&ALARMS, |(_, values)| values)
    }
}

/// How what was asked for is held against something fixed.
#[derive(Clone, Copy)]
struct Test<T> {
    is: Comparison,
    than: T,
    /// The fixed thing stands on the left.
    is_turned: bool,
}

impl<T: PartialOrd + Copy> Test<T> {
    fn holds(&self, value: T) -> bool {
        let (left, right) = if self.is_turned { (self.than, value) } else { (value, self.than) };
        self.is.holds(left.partial_cmp(&right))
    }
}

/// Everything that is held against one asked thing.
struct Held<T> {
    tests: Vec<Test<T>>,
    /// It is also held against something that is not fixed, so no two answers are known to be alike.
    is_open: bool,
}

impl<T> Default for Held<T> {
    fn default() -> Self {
        Held { tests: Vec::new(), is_open: false }
    }
}

impl<T: PartialOrd + Copy> Held<T> {
    /// Of these answers the first of each kind that the tests tell apart.
    fn told_apart(&self, answers: impl Iterator<Item = T>) -> Vec<T> {
        if self.is_open {
            return answers.collect();
        }
        let mut kinds = BTreeSet::new();
        answers.filter(|&answer| kinds.insert(self.tests.iter().map(|test| test.holds(answer)).collect::<Vec<_>>())).collect()
    }
}

/// What is asked while the conditions are read.
#[derive(Default)]
struct Asks {
    numbers: Vec<(Reading, Held<f64>)>,
    alerts: BTreeMap<Name, Held<Alert>>,
    alarms: BTreeMap<Name, Held<Alarm>>,
    answers: Vec<(Name, Name)>,
}

impl Asks {
    fn of_condition(&mut self, condition: &Condition) {
        match condition {
            Condition::All(parts) | Condition::Any(parts) => parts.iter().for_each(|part| self.of_condition(part)),
            Condition::Not(part) => self.of_condition(part),
            Condition::Numbers { left, is, right } => self.holds_against(left, *is, right),
            Condition::Alert { group, is, level } => held_level(&mut self.alerts, group, *is, level),
            Condition::Alarm { group, is, level } => held_level(&mut self.alarms, group, *is, level),
            Condition::Answered { question, answer: Some(answer) } => {
                self.answers.push((question.clone(), answer.clone()));
            }
            Condition::Relation { .. }
            | Condition::Drawn { .. }
            | Condition::Answered { answer: None, .. }
            | Condition::Difficulty(_) => {}
        }
    }

    /// What the story asks of the match without a condition of the mission: whether the whole squad is down, and whether
    /// those of whom a rule waits to hear that they died are dead.
    fn of_the_story_itself(&mut self, mission: &Drawn) {
        let mut is_it_none = |reading: Reading| {
            self.holds_against(&Quantity::Reading(reading), Comparison::Equal, &Quantity::Number(0.0));
        };
        is_it_none(Reading::HumansStanding);
        for (_, rule) in mission.every_rule() {
            if let Event::Happening(Happening::Killed(who)) = &rule.on {
                is_it_none(Reading::Killed(who.clone()));
            }
        }
    }

    fn holds_against(&mut self, left: &Quantity, is: Comparison, right: &Quantity) {
        for (one, other, is_turned) in [(left, right, false), (right, left, true)] {
            let Quantity::Reading(reading) = one else {
                continue;
            };
            let place = self.numbers.iter().position(|(of, _)| of == reading);
            let place = place.unwrap_or_else(|| {
                self.numbers.push((reading.clone(), Held::default()));
                self.numbers.len() - 1
            });
            let held = &mut self.numbers[place].1;
            match other {
                Quantity::Number(than) => held.tests.push(Test { is, than: *than, is_turned }),
                _ => held.is_open = true,
            }
        }
    }

    /// The answers to try, in a match of so many players.
    fn values(self, players: f64) -> Values {
        let numbers = self.numbers.into_iter().map(|(reading, held)| {
            // Each side of every number it is held against: below it, at it and above it.
            let around = held.tests.iter().flat_map(|test| [test.than - 1.0, test.than, test.than + 1.0]);
            let others = if held.is_open { &[2.0, 3.0][..] } else { &[] };
            let mut answers: Vec<f64> = [0.0, 1.0].iter().chain(others).copied().chain(around).filter(|one| *one >= 0.0).collect();
            match reading {
                // No more players than there are.
                Reading::HumansStanding | Reading::HumansDown | Reading::HumansIn(_) => {
                    answers.retain(|answer| *answer < players);
                    answers.push(players);
                }
                // One who lives has some health.
                Reading::Health(_) => answers.retain(|answer| *answer > 0.0),
                _ => {}
            }
            answers.sort_by(f64::total_cmp);
            answers.dedup();
            (reading, held.told_apart(answers.into_iter()))
        });
        let numbers = numbers.collect();
        let alerts = self.alerts.into_iter().map(|(group, held)| (group, held.told_apart(ALERTS.into_iter())));
        let alarms = self.alarms.into_iter().map(|(group, held)| (group, held.told_apart(ALARMS.into_iter())));
        Values { numbers, alerts: alerts.collect(), alarms: alarms.collect(), answers: self.answers }
    }
}

/// A group's level held against a fixed one, or against another group's.
fn held_level<T: Copy + PartialOrd>(held: &mut BTreeMap<Name, Held<T>>, group: &Name, is: Comparison, level: &Level<T>) {
    match level {
        Level::Is(than) => {
            let than = *than;
            held.entry(group.clone()).or_default().tests.push(Test { is, than, is_turned: false });
        }
        Level::Of(other) => {
            for of in [group, other] {
                held.entry(of.clone()).or_default().is_open = true;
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
        if *reading == Reading::Humans {
            return f64::from(self.players);
        }
        let values = self.values.of_reading(reading);
        values[self.one_of(Asked::Number(reading.clone()), values.len())]
    }

    fn alert(&self, group: &Name) -> Alert {
        let levels = self.values.of_alert(group);
        levels[self.one_of(Asked::Alert(group.clone()), levels.len())]
    }

    fn alarm(&self, group: &Name) -> Alarm {
        let levels = self.values.of_alarm(group);
        levels[self.one_of(Asked::Alarm(group.clone()), levels.len())]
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
