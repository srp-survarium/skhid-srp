//! A round of a story in work: what came, the rules that fire for it, and what their steps do.

use std::time::Duration;

use mission::condition::Condition;
use mission::story::{Deed, Event, Fires, Happening, Rule, Stage, Step};
use mission::words::TaskVerb;
use mission::{Drawn, Name, Seconds};

use super::conditions::{Asked, World};
use super::{End, Entry, Noted, State};

/// More changes of the stage than this in one round are a mistake of the mission: stages that lead to each other for ever.
const MOST_CHANGES: usize = 8;

/// Something that has happened in the match, and when. Of two the lesser one counts as the first.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Happened {
    pub at: Duration,
    pub what: Happening,
}

/// What came of a round.
#[derive(Debug, Default, PartialEq)]
pub struct Round {
    /// For others to do, in this order.
    pub deeds: Vec<Deed>,
    /// For the timeline of the match.
    pub noted: Vec<Entry>,
}

/// A round in work.
pub(super) struct Playing<'a> {
    mission: &'a Drawn,
    difficulty: &'a Name,
    world: &'a dyn World,
    state: &'a mut State,
    round: Round,
    /// How often the stage has changed in it.
    changes: usize,
}

/// Something that rules wait for and that comes at its own time. Of two at one moment the lesser one counts as the first.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Came {
    RanOut(Name),
    Happening(Happening),
}

/// Where the steps of an event's rules take the story.
enum Turn<'a> {
    Goto(&'a Name),
    End(End),
}

impl<'a> Playing<'a> {
    pub fn new(
        mission: &'a Drawn,
        difficulty: &'a Name,
        world: &'a dyn World,
        state: &'a mut State,
    ) -> Playing<'a> {
        Playing {
            mission,
            difficulty,
            world,
            state,
            round: Round::default(),
            changes: 0,
        }
    }

    pub fn begin(mut self, first: &Name) -> Round {
        let turn = self.enter(first, Duration::ZERO);
        self.settle(turn, Duration::ZERO);
        self.round
    }

    pub fn go_on(mut self, now: Duration, happened: Vec<Happened>) -> Round {
        self.take_what_came(now, happened);
        self.state.time = now;
        self.round
    }

    fn take_what_came(&mut self, now: Duration, happened: Vec<Happened>) {
        for (at, came) in self.in_order(now, happened) {
            if self.state.end.is_some() {
                return;
            }
            let event = match came {
                Came::RanOut(clock) if self.state.clocks.get(&clock) == Some(&at) => {
                    self.state.clocks.remove(&clock);
                    Event::Timer(clock)
                }
                // This round has stopped it, started it anew or left its stage.
                Came::RanOut(_) => continue,
                Came::Happening(happening) => Event::Happening(happening),
            };
            let turn = self.fire(self.rules_on(&event), at);
            self.settle(turn, at);
        }
    }

    fn in_order(&self, now: Duration, happened: Vec<Happened>) -> Vec<(Duration, Came)> {
        let ran_out = self.state.clocks.iter().filter(|(_, end)| **end <= now);
        let ran_out = ran_out.map(|(clock, end)| (*end, Came::RanOut(clock.clone())));
        let happened = happened.into_iter();
        let happened = happened.map(|happened| (happened.at, Came::Happening(happened.what)));
        let mut came: Vec<_> = ran_out.chain(happened).collect();
        came.sort();
        came
    }

    /// One event for the rules at these places: each that may fire does its steps. Of two that lead somewhere the last one
    /// counts.
    fn fire(&mut self, places: Vec<usize>, at: Duration) -> Option<Turn<'a>> {
        let mut turn = None;
        for place in places {
            let rule = &self.rules()[place];
            if !self.may_fire(place, rule, at) {
                continue;
            }
            self.state.fired.insert(place, at);
            let fired = Noted::Fired {
                stage: self.state.stage.clone(),
                line: rule.line,
            };
            self.note(at, fired);
            for step in &rule.steps {
                let turned = self.take(step, at);
                turn = turned.or(turn);
            }
        }
        turn
    }

    fn may_fire(&self, place: usize, rule: &Rule, at: Duration) -> bool {
        let ready = match (self.state.fired.get(&place), rule.fires) {
            (None, _) => true,
            (Some(_), Fires::Once | Fires::OnceFromNow) => false,
            (Some(last), Fires::Again(apart)) => at >= last.saturating_add(duration(apart)),
        };
        let condition = rule.only_if.as_ref();
        ready && condition.is_none_or(|condition| self.holds(condition))
    }

    fn take(&mut self, step: &'a Step, at: Duration) -> Option<Turn<'a>> {
        match step {
            Step::Goto(stage) => return Some(Turn::Goto(stage)),
            Step::Win => return Some(Turn::End(End::Won)),
            Step::Fail(why) => return Some(Turn::End(End::Lost(why.clone()))),
            Step::Set { fact, value } => self.set(fact, *value, at),
            Step::Add { fact, by } => {
                self.set(fact, self.state.facts[fact].saturating_add(*by), at)
            }
            Step::Timer { clock, runs } => {
                self.state
                    .clocks
                    .insert(clock.clone(), at.saturating_add(duration(*runs)));
            }
            Step::Cancel(clock) => {
                self.state.clocks.remove(clock);
            }
            Step::Objective { objective, verb } => self.tick(objective, *verb, at),
            Step::Deed(deed) => self.round.deeds.push(deed.clone()),
        }
        None
    }

    /// The fact becomes this, or the bound of its range that is nearest to it.
    fn set(&mut self, name: &Name, value: i64, at: Duration) {
        let mut facts = self.mission.head.facts.iter();
        let fact = facts.find(|fact| fact.name == *name);
        let value = fact.map_or(value, |fact| value.clamp(fact.min, fact.max));
        if self.state.facts.insert(name.clone(), value) != Some(value) {
            let fact = name.clone();
            self.note(at, Noted::Fact { fact, value });
        }
    }

    fn tick(&mut self, objective: &Name, verb: TaskVerb, at: Duration) {
        let task = self.state.tasks[objective].after(verb);
        if self.state.tasks.insert(objective.clone(), task) != Some(task) {
            let objective = objective.clone();
            self.note(at, Noted::Task { objective, task });
        }
    }

    /// Goes where the rules of an event lead, and on from there while the first rules of a stage lead further.
    fn settle(&mut self, turn: Option<Turn<'a>>, at: Duration) {
        let mut next = turn;
        while let Some(turn) = next {
            next = match turn {
                Turn::End(end) => {
                    self.end(end, at);
                    None
                }
                Turn::Goto(stage) if self.changes == MOST_CHANGES => {
                    self.note(at, Noted::NotEntered(stage.clone()));
                    None
                }
                Turn::Goto(stage) => {
                    self.changes += 1;
                    self.enter(stage, at)
                }
            };
        }
    }

    fn enter(&mut self, stage: &Name, at: Duration) -> Option<Turn<'a>> {
        self.state.stage = stage.clone();
        self.state.clocks.clear();
        self.state.fired.clear();
        self.note(at, Noted::Stage(stage.clone()));
        if let Some(goal) = &self.stage().goal {
            self.tick(&goal.objective, TaskVerb::Show, at);
        }
        self.fire(self.rules_on(&Event::Entered), at)
    }

    fn end(&mut self, end: End, at: Duration) {
        let verb = match end {
            End::Won => TaskVerb::Done,
            End::Lost(_) => TaskVerb::Failed,
        };
        if let Some(goal) = &self.stage().goal {
            self.tick(&goal.objective, verb, at);
        }
        self.state.end = Some(end.clone());
        self.note(at, Noted::End(end));
    }

    fn note(&mut self, at: Duration, what: Noted) {
        self.round.noted.push(Entry { at, what });
    }

    fn stage(&self) -> &'a Stage {
        &self.mission.stages[&self.state.stage]
    }

    fn rules(&self) -> &'a [Rule] {
        &self.stage().rules
    }

    fn rules_on(&self, event: &Event) -> Vec<usize> {
        let rules = self.rules().iter().enumerate();
        rules
            .filter(|(_, rule)| rule.on == *event)
            .map(|(place, _)| place)
            .collect()
    }

    fn holds(&self, condition: &Condition) -> bool {
        let asked = Asked {
            mission: self.mission,
            difficulty: self.difficulty,
            state: self.state,
            world: self.world,
        };
        asked.holds(condition)
    }
}

/// The files hold no time below zero, and one that is too long to be reckoned never comes.
fn duration(seconds: Seconds) -> Duration {
    Duration::try_from_secs_f64(seconds.0).unwrap_or(Duration::MAX)
}
