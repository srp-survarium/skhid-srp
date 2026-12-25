//! A round of a story in work: what came, the rules that fire for it, and what their steps do.

use std::time::Duration;

use mission::condition::{Condition, Reading};
use mission::story::{Deed, Event, Fires, Happening, Step};
use mission::words::{OnOff, TaskVerb};
use mission::{DeadEnd, Drawn, Name, Played, Seconds, Who};

use super::conditions::{Asked, World};
use super::live::{self, Clock, Layer, LiveRule, RuleAt};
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
}

/// A round in work.
pub(super) struct Playing<'a> {
    mission: &'a Drawn,
    world: &'a dyn World,
    state: &'a mut State,
    round: Round,
    /// How often the stage has changed in it.
    changes: usize,
    /// The tracks that are switched on and have not begun yet, in the order in which they were.
    to_begin: Vec<Name>,
    /// How many tracks have begun in it.
    begun: usize,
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
            to_begin: Vec::new(),
            begun: 0,
        }
    }

    pub fn begin(mut self, first: &Name) -> Round {
        self.to_begin = self.mission.head.tracks.clone();
        let turn = self.enter(first, None, Duration::ZERO);
        self.settle(turn, Duration::ZERO);
        self.round
    }

    pub fn take_steps(mut self, steps: &'a [Step], now: Duration) -> Round {
        for step in steps {
            if self.state.end.is_some() {
                break;
            }
            // A talk ends with its stage.
            let turn = self.take(step, Layer::Stage, now);
            self.settle(turn, now);
        }
        self.round
    }

    pub fn go_on(mut self, now: Duration, happened: Vec<Happened>) -> Round {
        self.take_what_came(now, happened);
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
            let event = match came {
                Came::RanOut(clock) if self.state.clock_ends(&clock) == Some(at) => {
                    self.state.clocks.remove(&clock);
                    Event::Timer(clock)
                }
                // This round has stopped it, started it anew or left its stage.
                Came::RanOut(_) => continue,
                Came::Happening(happening) if !self.changes_a_target(&happening) => Event::Happening(happening),
                Came::Happening(Happening::Damaged(target)) => {
                    self.damage(target, at);
                    continue;
                }
                Came::Happening(happening) => {
                    if !self.mend(&happening) {
                        continue;
                    }
                    Event::Happening(happening)
                }
            };
            let turn = self.fire(self.rules_on(&event), Cause::Came, at);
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
        let ran_out = self.state.clocks.iter().filter(|(_, clock)| clock.ends <= now);
        let ran_out = ran_out.map(|(name, clock)| (clock.ends, Came::RanOut(name.clone())));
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
        for live in self.rules() {
            if !self.is_live(&live) {
                continue;
            }
            let came = match &live.rule.on {
                Event::When(condition) => self.becomes_true(live.at, condition).then_some(now),
                Event::NoProgress(apart) => self.stands_still(*apart, now),
                Event::Entered | Event::Timer(_) | Event::Happening(_) => None,
            };
            let turn = came.and_then(|at| self.fire(vec![live], Cause::Came, at));
            let leaves = turn.is_some();
            self.settle(turn, now);
            if leaves {
                // The next stage has looked at its own rules as it began.
                return;
            }
        }
    }

    /// Whether the condition that this rule waits for holds and did not hold before.
    fn becomes_true(&mut self, rule: RuleAt, condition: &Condition) -> bool {
        if self.asked().holds(condition) {
            self.state.held.insert(rule)
        } else {
            self.state.held.remove(&rule);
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
        let characters = self.mission.cast.men().into_iter();
        let mut characters = characters.filter_map(|man| man.character);
        let lost = characters.find_map(|character| match &character.needed {
            Some(DeadEnd::Fail(why)) => {
                let is_dead = Reading::Killed(Who::Character(character.name.clone()));
                (self.world.number(&is_dead) > 0.0).then_some(why)
            }
            Some(DeadEnd::Restart(_) | DeadEnd::Stage(_)) | None => None,
        });
        if let Some(why) = lost {
            self.end(End::Lost(Loss::Told(why.clone())), now);
        }
    }

    /// The squad is down when none of two or more players stands. One player alone never makes it so: until a mission has
    /// checkpoints his only way back is the game's respawn, and his death must not end the mission.
    ///
    /// A player who lies when the fight is ended counts as saved.
    fn lose_with_the_squad(&mut self, now: Duration) {
        let is_down = self.state.end.is_none()
            && !self.state.fight_over
            && self.world.number(&Reading::Humans) >= 2.0
            && self.world.number(&Reading::HumansStanding) == 0.0;
        if is_down {
            self.end(End::Lost(Loss::SquadDown), now);
        }
    }

    fn keep_the_time_limit(&mut self, now: Duration) {
        if self.state.end.is_none() && now >= self.mission.head.time_limit.duration() {
            self.end(End::Lost(Loss::TimeLimit), now);
        }
    }

    /// One event for these rules: each that may fire does its steps. Of two that lead somewhere the last one counts.
    fn fire(&mut self, rules: Vec<LiveRule<'a>>, cause: Cause, at: Duration) -> Option<Turn<'a>> {
        let mut turn = None;
        for live in rules {
            if !self.is_live(&live) || !self.asked().may_fire(&live, at) {
                continue;
            }
            self.state.fired.insert(live.at, at);
            let fired = Noted::Fired {
                within: live.within.clone(),
                line: live.rule.line,
                cause,
            };
            self.note(at, fired);
            let turned = self.take_all(&live.rule.steps, live.at.layer, at);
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
    fn take_all(&mut self, steps: &'a [Step], of: Layer, at: Duration) -> Option<Turn<'a>> {
        let mut turn = None;
        for step in steps {
            if matches!(turn, Some(Turn::End(_))) {
                break;
            }
            let turned = self.take(step, of, at);
            turn = turn.or(turned);
        }
        turn
    }

    /// `of`: whose the rule is that takes the step.
    fn take(&mut self, step: &'a Step, of: Layer, at: Duration) -> Option<Turn<'a>> {
        match step {
            Step::Goto(stage) => return Some(Turn::Goto(stage)),
            Step::Win => return Some(Turn::End(End::Won)),
            Step::Fail(why) => return Some(Turn::End(End::Lost(Loss::Told(why.clone())))),
            Step::Set { fact, value } => self.set(fact, *value, at),
            Step::Add { fact, by } => {
                self.set(fact, self.state.facts[fact].saturating_add(*by), at)
            }
            // Its track was switched off by a step before this one: the clock would be nobody's.
            Step::Timer { .. } if !self.has_owner(of) => {}
            Step::Timer { clock, runs } => {
                let ends = at.saturating_add(runs.duration());
                self.state.clocks.insert(clock.clone(), Clock { ends, of });
            }
            Step::Cancel(clock) => {
                self.state.clocks.remove(clock);
            }
            Step::Objective { objective, verb } => self.tick(objective, *verb, at),
            Step::CutRadio(site) => {
                if self.state.cut_radios.insert(site.clone()) {
                    self.note(at, Noted::RadioCut(site.clone()));
                }
            }
            // No mission with one is offered.
            Step::Encounter(_) => log::error!("A mission has the step {step:?}, which no match of this server plays"),
            Step::Track { track, to: OnOff::On } => self.switch_on(track),
            Step::Track { track, to: OnOff::Off } => self.switch_off(track, at),
            // A clock that still runs may send a wave after the fight is over: none comes any more.
            Step::Deed(Deed::Wave { .. }) if self.state.fight_over => {}
            Step::Deed(deed) => {
                self.state.fight_over |= *deed == Deed::EndFight;
                self.round.deeds.push(deed.clone());
            }
            Step::If { only_if, then, otherwise } => {
                let steps = if self.asked().holds(only_if) { then } else { otherwise };
                return self.take_all(steps, of, at);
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

    fn tick(&mut self, objective: &Name, verb: TaskVerb, at: Duration) {
        let task = self.state.tasks[objective].after(verb);
        if self.state.tasks.insert(objective.clone(), task) != Some(task) {
            let objective = objective.clone();
            self.note(at, Noted::Task { objective, task });
            if task == Task::Done {
                self.state.moved = at;
            }
        }
    }

    /// Goes where the rules of an event lead, and on from there while the first rules of a stage lead further; then
    /// begins the tracks that were switched on, which may lead on again.
    fn settle(&mut self, turn: Option<Turn<'a>>, at: Duration) {
        let mut next = turn;
        loop {
            next = match next {
                Some(Turn::End(end)) => return self.end(end, at),
                Some(Turn::Goto(stage)) if self.changes == MOST_CHANGES => {
                    self.note(at, Noted::NotEntered(stage.clone()));
                    None
                }
                Some(Turn::Goto(stage)) => {
                    self.changes += 1;
                    let mission = self.mission;
                    let left = mission.stages[&self.state.stage].chapter.as_ref();
                    self.enter(stage, left, at)
                }
                None if self.state.end.is_some() || self.to_begin.is_empty() => return,
                None => {
                    let track = self.to_begin.remove(0);
                    self.begin_track(track, at)
                }
            };
        }
    }

    /// Goes into this stage, from a stage of the chapter `left`. A chapter goes on while the story goes from stage to stage
    /// of it: what it has fired and its clocks stay, and it has not been entered again. The tracks go on over every change.
    fn enter(&mut self, stage: &Name, left: Option<&Name>, at: Duration) -> Option<Turn<'a>> {
        let chapter = self.mission.stages[stage].chapter.as_ref();
        let goes_on = chapter.is_some() && chapter == left;
        let begins_anew = |layer| match layer {
            Layer::Stage => true,
            Layer::Chapter => !goes_on,
            Layer::Track(_) => false,
        };
        self.state.stage = stage.clone();
        self.state.moved = at;
        self.forget(begins_anew);
        self.note(at, Noted::Stage(stage.clone()));
        if let Some(goal) = self.mission.goal_in(stage) {
            self.tick(&goal.objective, TaskVerb::Show, at);
        }
        let begins: Vec<_> = self.rules().filter(|live| begins_anew(live.at.layer)).collect();
        self.begin_rules(&begins, at)
    }

    /// The track is on from here. It may switch others, and itself anew; more often than each track once, and as often
    /// again as a stage may change, is a mistake of the mission.
    fn begin_track(&mut self, track: Name, at: Duration) -> Option<Turn<'a>> {
        if self.begun == self.mission.tracks.len() + MOST_CHANGES {
            self.note(at, Noted::NotBegun(track));
            return None;
        }
        self.begun += 1;
        let begins: Vec<_> = live::track_rules(self.mission, &track).collect();
        self.note(at, Noted::Track { track: track.clone(), to: OnOff::On });
        self.state.tracks.push(track);
        self.begin_rules(&begins, at)
    }

    /// Nothing for a track that is on already.
    fn switch_on(&mut self, track: &Name) {
        if !self.state.tracks.contains(track) && !self.to_begin.contains(track) {
            self.to_begin.push(track.clone());
        }
    }

    fn switch_off(&mut self, track: &Name, at: Duration) {
        self.to_begin.retain(|waiting| waiting != track);
        let Some(place) = self.state.tracks.iter().position(|running| running == track) else {
            return;
        };
        self.state.tracks.remove(place);
        let own = live::layer_of(self.mission, track);
        self.forget(|layer| layer == own);
        self.note(at, Noted::Track { track: track.clone(), to: OnOff::Off });
    }

    /// Drops the clocks of these layers and what their rules have fired.
    fn forget(&mut self, is_gone: impl Fn(Layer) -> bool) {
        self.state.clocks.retain(|_, clock| !is_gone(clock.of));
        self.state.fired.retain(|rule, _| !is_gone(rule.layer));
        self.state.held.retain(|rule| !is_gone(rule.layer));
    }

    /// Whether the track of this rule is still on. A stage and a chapter are left only when an event's rules are done.
    fn is_live(&self, live: &LiveRule) -> bool {
        match live.at.layer {
            Layer::Chapter | Layer::Stage => true,
            Layer::Track(_) => self.state.tracks.contains(live.within),
        }
    }

    fn has_owner(&self, layer: Layer) -> bool {
        match layer {
            Layer::Chapter | Layer::Stage => true,
            Layer::Track(_) => {
                let mut running = self.state.tracks.iter();
                running.any(|track| live::layer_of(self.mission, track) == layer)
            }
        }
    }

    /// The rules that have just become live: first those on "entered", then those that wait for what is already so.
    fn begin_rules(&mut self, begins: &[LiveRule<'a>], at: Duration) -> Option<Turn<'a>> {
        let entered = begins.iter().filter(|live| live.rule.on == Event::Entered);
        let turn = self.fire(entered.copied().collect(), Cause::Came, at);
        turn.or_else(|| self.look_back(begins, at))
    }

    /// The rules that have just become live and wait for what is already so. One that fires again and again counts each
    /// time from now on, but for a condition.
    fn look_back(&mut self, begins: &[LiveRule<'a>], at: Duration) -> Option<Turn<'a>> {
        let mut looked_at = Vec::new();
        for &live in begins {
            if !self.is_live(&live) {
                continue;
            }
            let rules = match &live.rule.on {
                Event::When(condition) => {
                    let holds = self.becomes_true(live.at, condition);
                    if holds && live.rule.fires != Fires::OnceFromNow {
                        vec![live]
                    } else {
                        continue;
                    }
                }
                Event::Happening(happening) if !looked_at.contains(&happening) => {
                    looked_at.push(happening);
                    if !(live.rule.on.lasts() && self.is_still_so(happening)) {
                        continue;
                    }
                    let same = begins.iter().filter(|other| other.rule.on == live.rule.on);
                    same.filter(|other| other.rule.fires == Fires::Once).copied().collect()
                }
                Event::Happening(_) | Event::Entered | Event::Timer(_) | Event::NoProgress(_) => {
                    continue;
                }
            };
            let turn = self.fire(rules, Cause::AlreadySo, at);
            if turn.is_some() {
                return turn;
            }
        }
        None
    }

    /// Whether what this lasting happening leaves is so. The talks are the story's own to know.
    fn is_still_so(&self, happening: &Happening) -> bool {
        match happening {
            Happening::Done(Played::Talk(talk)) => self.state.talked.contains(talk),
            Happening::Destroyed(target) => self.state.lives.get(target) == Some(&0),
            Happening::Killed(who) => self.world.number(&Reading::Killed(who.clone())) > 0.0,
            happening => self.world.is_so(happening),
        }
    }

    fn end(&mut self, end: End, at: Duration) {
        let verb = match end {
            End::Won => TaskVerb::Done,
            End::Lost(_) => TaskVerb::Failed,
        };
        if let Some(goal) = self.mission.goal_in(&self.state.stage) {
            self.tick(&goal.objective, verb, at);
        }
        self.state.end = Some(end.clone());
        self.note(at, Noted::End(end));
    }

    fn note(&mut self, at: Duration, what: Noted) {
        self.round.noted.push(Note { at, what });
    }

    /// Those that are live in the present stage.
    fn rules(&self) -> impl Iterator<Item = LiveRule<'a>> + use<'a> {
        live::rules(self.mission, &self.state.stage, &self.state.tracks)
    }

    fn rules_on(&self, event: &Event) -> Vec<LiveRule<'a>> {
        self.rules().filter(|live| live.rule.on == *event).collect()
    }

    fn asked(&self) -> Asked<'_> {
        Asked {
            mission: self.mission,
            state: self.state,
            world: self.world,
        }
    }
}
