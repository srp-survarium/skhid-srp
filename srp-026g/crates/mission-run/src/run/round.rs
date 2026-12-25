//! A round of a story in work: what came, the rules that fire for it, and what their steps do.

use std::time::Duration;

use mission::condition::{Condition, Reading};
use mission::story::{Deed, Event, Fires, Happening, Objective, Rule, Stage, Step};
use mission::words::TaskVerb;
use mission::{DeadEnd, Drawn, Name, Played, Seconds, Spot, Who};

use super::conditions::{Asked, World};
use super::{Cause, End, Loss, Note, Noted, State, Task};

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
    pub noted: Vec<Note>,
    /// The round came to a checkpoint. Of two the later one counts.
    pub checkpoint: Option<Mark<State>>,
    /// The squad is to go back to the last checkpoint, and why.
    pub restart: Option<Loss>,
    /// A stash was found in it.
    pub found_a_stash: bool,
}

/// A checkpoint among the deeds of a round, with what is kept at it.
#[derive(Debug, PartialEq)]
pub struct Mark<Kept> {
    pub kept: Kept,
    /// How many of the round's deeds stand before it: the match does these before it keeps its own part.
    pub deeds_before: usize,
    /// The respawn group where the players begin from here on.
    pub group: Name,
}

impl<Kept> Mark<Kept> {
    /// The same place, with more kept at it.
    pub fn map<More>(self, more: impl FnOnce(Kept) -> More) -> Mark<More> {
        let Mark { kept, deeds_before, group } = self;
        Mark { kept: more(kept), deeds_before, group }
    }
}

impl Round {
    /// Adds what came of a later round of the same moment: its deeds stand behind these.
    pub fn append(&mut self, later: Round) {
        let Round { deeds, noted, checkpoint, restart, found_a_stash } = later;
        if let Some(mark) = checkpoint {
            let deeds_before = self.deeds.len() + mark.deeds_before;
            self.checkpoint = Some(Mark { deeds_before, ..mark });
        }
        self.restart = self.restart.take().or(restart);
        self.deeds.extend(deeds);
        self.noted.extend(noted);
        self.found_a_stash |= found_a_stash;
    }
}

/// A round in work.
pub(super) struct Playing<'a> {
    mission: &'a Drawn,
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
    pub fn new(mission: &'a Drawn, world: &'a dyn World, state: &'a mut State) -> Playing<'a> {
        Playing {
            mission,
            world,
            state,
            round: Round::default(),
            changes: 0,
        }
    }

    /// The first stage begins. The mission's start is a checkpoint like any other.
    pub fn begin(mut self) -> Round {
        let mission = self.mission;
        self.mark_checkpoint(&mission.head.start, Duration::ZERO);
        self.begin_the_stage_again()
    }

    /// The present stage begins at the story's present time.
    pub fn begin_the_stage_again(mut self) -> Round {
        let (stage, at) = (self.state.stage.clone(), self.state.time);
        let turn = self.enter(&stage, at);
        self.settle(turn, at);
        self.round
    }

    fn mark_checkpoint(&mut self, group: &Name, at: Duration) {
        self.round.checkpoint = Some(Mark {
            kept: self.state.as_kept(at),
            deeds_before: self.round.deeds.len(),
            group: group.clone(),
        });
    }

    pub fn take_steps(mut self, steps: &'a [Step], now: Duration) -> Round {
        for step in steps {
            if self.state.end.is_some() {
                break;
            }
            let turn = self.take(step, now);
            self.settle(turn, now);
        }
        self.round
    }

    pub fn go_on(mut self, now: Duration, happened: Vec<Happened>) -> Round {
        self.take_what_came(now, happened);
        self.tick_the_counted(now);
        self.look_round(now);
        self.lose_with_the_dead(now);
        self.lose_with_the_squad(now);
        self.keep_the_time_limit(now);
        self.state.time = now;
        self.round
    }

    fn take_what_came(&mut self, now: Duration, happened: Vec<Happened>) {
        for (at, came) in self.in_order(now, happened) {
            if self.state.end.is_some() {
                return;
            }
            let rules = match came {
                Came::RanOut(clock) if self.state.clocks.get(&clock) == Some(&at) => {
                    self.state.clocks.remove(&clock);
                    self.rules_on(&Event::Timer(clock))
                }
                // This round has stopped it, started it anew or left its stage.
                Came::RanOut(_) => continue,
                // The use that searches a stash is the story's own: it finds it once, and the rules hear of that.
                Came::Happening(Happening::Use { spot: Spot::Thing(thing), .. }) if self.mission.stashes.contains_key(&thing) => {
                    if !self.state.found.insert(thing.clone()) {
                        continue;
                    }
                    self.round.found_a_stash = true;
                    self.note(at, Noted::Found(thing.clone()));
                    self.rules_that_wait_for(&Happening::Found(thing))
                }
                Came::Happening(happening) if !self.changes_a_target(&happening) => self.rules_that_wait_for(&happening),
                Came::Happening(Happening::Damaged(target)) => {
                    self.damage(target, at);
                    continue;
                }
                Came::Happening(happening) => {
                    if !self.mend(&happening) {
                        continue;
                    }
                    self.rules_on(&Event::Happening(happening))
                }
            };
            let turn = self.fire(rules, Cause::Came, at);
            self.settle(turn, at);
        }
    }

    fn changes_a_target(&self, happening: &Happening) -> bool {
        matches!(happening, Happening::Damaged(_) | Happening::Mended(_))
    }

    /// A target loses a life, and with its last it is destroyed. One that is destroyed loses nothing more.
    fn damage(&mut self, target: Name, at: Duration) {
        let Some(left) = self.state.lives.get_mut(&target).filter(|left| **left > 0) else {
            return;
        };
        *left -= 1;
        let is_destroyed = *left == 0;
        let turn = self.fire(self.rules_on(&Event::Happening(Happening::Damaged(target.clone()))), Cause::Came, at);
        self.settle(turn, at);
        if is_destroyed && self.state.end.is_none() {
            let turn = self.fire(self.rules_on(&Event::Happening(Happening::Destroyed(target))), Cause::Came, at);
            self.settle(turn, at);
        }
    }

    /// Whether the target of this mending gets a life back: none that is whole or destroyed does.
    fn mend(&mut self, happening: &Happening) -> bool {
        let Happening::Mended(target) = happening else {
            return false;
        };
        let whole = self.mission.targets.get(target).map(|target| target.lives);
        let left = self.state.lives.get_mut(target);
        let Some(left) = left.filter(|left| **left > 0 && whole.is_some_and(|whole| **left < whole)) else {
            return false;
        };
        *left += 1;
        true
    }

    /// The clocks that ran out and what happened. A clock that is started and runs out within one round comes in the next one.
    fn in_order(&self, now: Duration, happened: Vec<Happened>) -> Vec<(Duration, Came)> {
        let ran_out = self.state.clocks.iter().filter(|(_, end)| **end <= now);
        let ran_out = ran_out.map(|(clock, end)| (*end, Came::RanOut(clock.clone())));
        let happened = happened.into_iter();
        let happened = happened.map(|happened| (happened.at, Came::Happening(happened.what)));
        let mut came: Vec<_> = ran_out.chain(happened).collect();
        came.sort();
        came
    }

    /// The rules that nothing calls: they are looked at in every round.
    fn look_round(&mut self, now: Duration) {
        if self.state.end.is_some() {
            return;
        }
        for (place, rule) in self.rules().iter().enumerate() {
            let came = match &rule.on {
                Event::When(condition) => self.becomes_true(place, condition).then_some(now),
                Event::NoProgress(apart) => self.stands_still(*apart, now),
                Event::Entered | Event::Timer(_) | Event::Happening(_) => None,
            };
            let turn = came.and_then(|at| self.fire(vec![place], Cause::Came, at));
            if turn.is_some() {
                // The next stage has looked at its own rules as it began.
                return self.settle(turn, now);
            }
        }
    }

    /// Whether the condition that the rule at this place waits for holds and did not hold before.
    fn becomes_true(&mut self, place: usize, condition: &Condition) -> bool {
        if self.asked().holds(condition) {
            self.state.held.insert(place)
        } else {
            self.state.held.remove(&place);
            false
        }
    }

    /// The moment since the last round at which the story had not moved for so long, or for twice, three times so long.
    fn stands_still(&self, apart: Seconds, now: Duration) -> Option<Duration> {
        let apart = apart.duration();
        let stood = self.state.time.saturating_sub(self.state.moved);
        let times = stood.as_nanos().checked_div(apart.as_nanos())? + 1;
        let stands = apart.saturating_mul(u32::try_from(times).ok()?);
        let at = self.state.moved.saturating_add(stands);
        (at <= now).then_some(at)
    }

    /// Some characters the mission does not outlive, and says so in its own words.
    fn lose_with_the_dead(&mut self, now: Duration) {
        if self.state.end.is_some() {
            return;
        }
        let mission = self.mission;
        let characters = mission.cast.men().into_iter();
        for character in characters.filter_map(|man| man.character) {
            let (why, may_restart) = match &character.needed {
                Some(DeadEnd::Fail(why)) => (why, false),
                Some(DeadEnd::Restart(why)) => (why, true),
                Some(DeadEnd::Stage(_)) | None => continue,
            };
            let is_dead = Reading::Killed(Who::Character(character.name.clone()));
            if self.world.number(&is_dead) == 0.0 {
                continue;
            }
            if may_restart {
                self.restart_or_lose(Loss::Told(why.clone()), now);
            } else {
                self.end(End::Lost(Loss::Told(why.clone())), now);
            }
            if self.state.end.is_some() {
                return;
            }
        }
    }

    /// The squad goes back to the last checkpoint while the mission has a restart left for it, and else it is lost.
    fn restart_or_lose(&mut self, why: Loss, now: Duration) {
        if i64::from(self.state.restarts_used) >= self.mission.head.restarts {
            self.end(End::Lost(why), now);
        } else if self.round.restart.is_none() {
            self.note(now, Noted::Restart(why.clone()));
            self.round.restart = Some(why);
        }
    }

    /// The squad is down when none of two or more players stands. One player alone never makes it so: until a mission has
    /// checkpoints his only way back is the game's respawn, and his death must not end the mission.
    fn lose_with_the_squad(&mut self, now: Duration) {
        let is_down = self.state.end.is_none()
            && self.world.number(&Reading::Humans) >= 2.0
            && self.world.number(&Reading::HumansStanding) == 0.0;
        if is_down {
            self.restart_or_lose(Loss::SquadDown, now);
        }
    }

    fn keep_the_time_limit(&mut self, now: Duration) {
        if self.state.end.is_none() && now >= self.mission.head.time_limit.duration() {
            self.end(End::Lost(Loss::TimeLimit), now);
        }
    }

    /// One event for the rules at these places: each that may fire does its steps. Of two that lead somewhere the last one
    /// counts.
    fn fire(&mut self, places: Vec<usize>, cause: Cause, at: Duration) -> Option<Turn<'a>> {
        let mut turn = None;
        for place in places {
            let rule = &self.rules()[place];
            if !self.asked().may_fire(place, rule, at) {
                continue;
            }
            self.state.fired.insert(place, at);
            let fired = Noted::Fired {
                stage: self.state.stage.clone(),
                line: rule.line,
                cause,
            };
            self.note(at, fired);
            let turned = self.take_all(&rule.steps, at);
            // A mission that is won or lost stays so; of two stages that rules lead to the later rule's counts.
            turn = match (turn, turned) {
                (Some(end @ Turn::End(_)), _) => Some(end),
                (turn, turned) => turned.or(turn),
            };
        }
        turn
    }

    /// The first step that leads somewhere counts, and none behind it takes its place. What stands behind a "goto" is still
    /// done; a mission that is won or lost does nothing more.
    fn take_all(&mut self, steps: &'a [Step], at: Duration) -> Option<Turn<'a>> {
        let mut turn = None;
        for step in steps {
            if matches!(turn, Some(Turn::End(_))) {
                break;
            }
            let turned = self.take(step, at);
            turn = turn.or(turned);
        }
        turn
    }

    fn take(&mut self, step: &'a Step, at: Duration) -> Option<Turn<'a>> {
        match step {
            Step::Goto(stage) => return Some(Turn::Goto(stage)),
            Step::Win => return Some(Turn::End(End::Won)),
            Step::Fail(why) => return Some(Turn::End(End::Lost(Loss::Told(why.clone())))),
            Step::Set { fact, value } => self.set(fact, *value, at),
            Step::Add { fact, by } => {
                self.set(fact, self.state.facts[fact].saturating_add(*by), at)
            }
            Step::Timer { clock, runs } => {
                self.state
                    .clocks
                    .insert(clock.clone(), at.saturating_add(runs.duration()));
            }
            Step::Cancel(clock) => {
                self.state.clocks.remove(clock);
            }
            Step::Objective { objective, verb, why } => {
                let is_ticked = self.tick(objective, *verb, at);
                if let Some(why) = why
                    && is_ticked
                    && *verb == TaskVerb::Failed
                {
                    self.state.why_failed.insert(objective.clone(), why.clone());
                }
            }
            Step::CutRadio(site) => {
                if self.state.cut_radios.insert(site.clone()) {
                    self.note(at, Noted::RadioCut(site.clone()));
                }
            }
            // No mission with one is offered.
            Step::Encounter(_) => log::error!("A mission has the step {step:?}, which no match of this server plays"),
            Step::Checkpoint { name, group } => {
                self.mark_checkpoint(group, at);
                self.note(at, Noted::Checkpoint(name.clone()));
            }
            Step::Deed(deed) => self.round.deeds.push(deed.clone()),
            Step::If { only_if, then, otherwise } => {
                let steps = if self.asked().holds(only_if) { then } else { otherwise };
                return self.take_all(steps, at);
            }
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

    /// Every open task whose count is reached is done.
    fn tick_the_counted(&mut self, at: Duration) {
        if self.state.end.is_some() {
            return;
        }
        let is_full = |name: &Name, objective: &Objective| {
            let count = objective.count.as_ref();
            self.state.tasks[name] == Task::Open
                && count.is_some_and(|tally| self.asked().number(&tally.counts) >= tally.of as f64)
        };
        let full = self.mission.objectives.iter().filter(|(name, objective)| is_full(name, objective));
        let full: Vec<Name> = full.map(|(name, _)| name.clone()).collect();
        for task in full {
            self.tick(&task, TaskVerb::Done, at);
        }
    }

    /// The tasks still open that a win ticks by itself.
    fn tick_what_a_win_ticks(&mut self, at: Duration) {
        let is_ticked = |name: &Name, objective: &Objective| {
            objective.is_optional && objective.is_ticked_at_win && self.state.tasks[name] == Task::Open
        };
        let open = self.mission.objectives.iter().filter(|(name, objective)| is_ticked(name, objective));
        let open: Vec<Name> = open.map(|(name, _)| name.clone()).collect();
        for task in open {
            self.tick(&task, TaskVerb::Done, at);
        }
    }

    /// Whether the task changed.
    fn tick(&mut self, objective: &Name, verb: TaskVerb, at: Duration) -> bool {
        let task = self.state.tasks[objective].after(verb);
        let is_changed = self.state.tasks.insert(objective.clone(), task) != Some(task);
        if is_changed {
            let objective = objective.clone();
            self.note(at, Noted::Task { objective, task });
            if task == Task::Done {
                self.state.moved = at;
            }
        }
        is_changed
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
        self.state.moved = at;
        self.state.clocks.clear();
        self.state.fired.clear();
        self.state.held.clear();
        self.note(at, Noted::Stage(stage.clone()));
        if let Some(goal) = &self.stage().goal {
            self.tick(&goal.objective, TaskVerb::Show, at);
        }
        let turn = self.fire(self.rules_on(&Event::Entered), Cause::Came, at);
        turn.or_else(|| self.look_back(at))
    }

    /// The rules of a new stage that wait for what is already so. One that fires again and again counts each time from now
    /// on, but for a condition.
    fn look_back(&mut self, at: Duration) -> Option<Turn<'a>> {
        let mut looked_at = Vec::new();
        for (place, rule) in self.rules().iter().enumerate() {
            let places = match &rule.on {
                Event::When(condition) => {
                    let holds = self.becomes_true(place, condition);
                    if holds && rule.fires != Fires::OnceFromNow {
                        vec![place]
                    } else {
                        continue;
                    }
                }
                Event::Happening(happening) if !looked_at.contains(&happening) => {
                    looked_at.push(happening);
                    if !(rule.on.lasts() && self.is_so(happening)) {
                        continue;
                    }
                    let mut places = self.rules_on(&rule.on);
                    places.retain(|place| self.rules()[*place].fires == Fires::Once);
                    places
                }
                Event::Happening(_) | Event::Entered | Event::Timer(_) | Event::NoProgress(_) => {
                    continue;
                }
            };
            let turn = self.fire(places, Cause::AlreadySo, at);
            if turn.is_some() {
                return turn;
            }
        }
        None
    }

    /// Whether what a happening that lasts leaves is so: what the story knows itself, or else the match.
    fn is_so(&self, happening: &Happening) -> bool {
        match happening {
            Happening::Done(Played::Talk(talk)) => self.state.talked.contains(talk),
            Happening::Destroyed(target) => self.state.lives.get(target) == Some(&0),
            Happening::Found(thing) => self.state.found.contains(thing),
            happening => self.world.is_so(happening),
        }
    }

    fn end(&mut self, end: End, at: Duration) {
        let verb = match end {
            End::Won => TaskVerb::Done,
            End::Lost(_) => TaskVerb::Failed,
        };
        // Before the end stands: a count that was reached in this very round is still its task's.
        self.tick_the_counted(at);
        if let Some(goal) = &self.stage().goal {
            self.tick(&goal.objective, verb, at);
        }
        if end == End::Won {
            self.tick_what_a_win_ticks(at);
        }
        self.state.end = Some(end.clone());
        // What has ended does not begin again.
        self.round.restart = None;
        self.note(at, Noted::End(end));
    }

    fn note(&mut self, at: Duration, what: Noted) {
        self.round.noted.push(Note { at, what });
    }

    fn stage(&self) -> &'a Stage {
        &self.mission.stages[&self.state.stage]
    }

    fn rules(&self) -> &'a [Rule] {
        &self.stage().rules
    }

    fn rules_on(&self, event: &Event) -> Vec<usize> {
        self.rules_where(|on| on == event)
    }

    /// A thing changes hands for all rules at once, also for those that ask whose hands: the world says it of whoever has it now.
    fn rules_that_wait_for(&self, happening: &Happening) -> Vec<usize> {
        let is_it = |waited: &Happening| match (waited, happening) {
            (Happening::Taken { thing, by: Some(_) }, Happening::Taken { thing: taken, by: None }) => {
                thing == taken && self.world.is_so(waited)
            }
            (Happening::Delivered { thing, by: Some(_) }, Happening::Delivered { thing: delivered, by: None }) => {
                thing == delivered && self.world.is_so(waited)
            }
            _ => waited == happening,
        };
        self.rules_where(|on| matches!(on, Event::Happening(waited) if is_it(waited)))
    }

    fn rules_where(&self, is_meant: impl Fn(&Event) -> bool) -> Vec<usize> {
        let rules = self.rules().iter().enumerate();
        rules.filter(|(_, rule)| is_meant(&rule.on)).map(|(place, _)| place).collect()
    }

    fn asked(&self) -> Asked<'_> {
        Asked {
            mission: self.mission,
            state: self.state,
            world: self.world,
        }
    }
}
