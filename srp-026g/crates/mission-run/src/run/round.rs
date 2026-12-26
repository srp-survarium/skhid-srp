//! A round of a story in work: what came, the rules that fire for it, and what their steps do.

use std::collections::BTreeSet;
use std::time::Duration;

use mission::cast::Cast;
use mission::condition::{Condition, Reading};
use mission::story::{Deed, Event, Fires, Happening, Objective, Order, Step, Timing};
use mission::words::{OnOff, TaskVerb};
use mission::{Company, DeadEnd, Drawn, Member, Name, Played, Seconds, Speaker, Spot, Text, Who};

use super::conditions::{Asked, World};
use super::departure::Departure;
use super::live::{self, Clock, ClockTime, Layer, LiveRule, RuleAt};
use super::remarks::Said;
use super::sequences::{Pace, Sequence};
use super::state::Pardon;
use super::{Cause, End, Loss, Marked, Note, Noted, State, Task};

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
    /// The remarks that are due. Whether there is room to say one only the panels know.
    pub remarks: Vec<Said>,
    /// What was found in it, in the order of finding.
    pub found: Vec<Name>,
    /// The lines among the deeds that only those near their speaker hear, each with who says it.
    pub near: Vec<(Speaker, Text)>,
    /// The waves of pressures of which one more man is to come.
    pub pressed: Vec<u16>,
    /// The waves of which whoever has not come yet never does.
    pub called_off: Vec<u16>,
    /// The players whose places are to be kept now: a short scene begins that may move them from far off.
    pub keep: Vec<usize>,
    /// The players who are to stand again where they stood when their places were kept.
    pub put_back: Vec<usize>,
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
        let Round { deeds, noted, checkpoint, restart, remarks, found, pressed, called_off, near, keep, put_back } = later;
        if let Some(mark) = checkpoint {
            let deeds_before = self.deeds.len() + mark.deeds_before;
            self.checkpoint = Some(Mark { deeds_before, ..mark });
        }
        self.restart = self.restart.take().or(restart);
        self.deeds.extend(deeds);
        self.noted.extend(noted);
        self.remarks.extend(remarks);
        self.found.extend(found);
        self.near.extend(near);
        self.pressed.extend(pressed);
        self.called_off.extend(called_off);
        self.keep.extend(keep);
        self.put_back.extend(put_back);
    }
}

/// A round in work.
pub(super) struct Playing<'a> {
    pub(super) mission: &'a Drawn,
    pub(super) world: &'a dyn World,
    pub(super) state: &'a mut State,
    pub(super) round: Round,
    /// How often the stage has changed in it.
    changes: usize,
    /// How many tracks have begun in it.
    begun: usize,
    /// What the step that is being taken is a part of, if that plays under its own name.
    pub(super) within: Option<Played>,
    /// The time at which that step is taken, by the clock that its sequence goes by.
    pub(super) said_at: Duration,
}

/// Something that rules wait for and that comes at its own time. Of two at one moment the lesser one counts as the first.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Came {
    RanOut(Name),
    Happening(Happening),
}

/// Where the steps of an event's rules take the story.
pub(super) enum Turn<'a> {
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
            begun: 0,
            within: None,
            said_at: Duration::ZERO,
        }
    }

    /// The first stage begins. The mission's start is a checkpoint like any other.
    pub fn begin(mut self) -> Round {
        let mission = self.mission;
        self.state.waiting = mission.head.tracks.clone();
        self.mark_checkpoint(&mission.head.start, None, Duration::ZERO);
        self.begin_the_stage_again()
    }

    /// The present stage begins at the story's present time.
    pub fn begin_the_stage_again(mut self) -> Round {
        let (stage, at) = (self.state.stage.clone(), self.state.time);
        let goes_on = self.state.goes_on.take();
        let turn = self.enter(&stage, goes_on.as_ref(), at);
        let turn = turn.or_else(|| self.look_back_at_the_chapter(goes_on.as_ref(), at));
        self.settle(turn, at);
        self.run_sequences(at, Pace::Waits);
        self.keep_clocks(at);
        self.round
    }

    fn mark_checkpoint(&mut self, group: &Name, goes_on: Option<Name>, at: Duration) {
        self.round.checkpoint = Some(Mark {
            kept: self.state.as_kept(at, goes_on),
            deeds_before: self.round.deeds.len(),
            group: group.clone(),
        });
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
        self.run_sequences(now, Pace::Waits);
        self.keep_clocks(now);
        self.round
    }

    pub fn go_on(mut self, now: Duration, happened: Vec<Happened>) -> Round {
        self.keep_pressures(now);
        // What a clock runs while may hang on the world, which no happening tells of.
        self.keep_clocks(now);
        self.take_what_came(now, happened);
        self.count_the_losses(now);
        self.tick_the_counted(now);
        self.look_round(now);
        self.break_groups(now);
        self.remark_on_what_lasts(now);
        self.lose_with_the_dead(now);
        self.lose_with_the_squad(now);
        self.keep_the_time_limit(now);
        self.run_sequences(now, Pace::Waits);
        self.sets_out_unasked(now);
        self.keep_clocks(now);
        self.state.time = now;
        self.round
    }

    /// A clock that runs only while something holds stands from when that ceases, and goes on from when it holds again.
    fn keep_clocks(&mut self, at: Duration) {
        if self.state.end.is_some() {
            return;
        }
        let kept = self.state.clocks.iter().filter_map(|(name, clock)| {
            let runs = self.mission.clocks.get(name)?;
            Some((name.clone(), clock.time.from(at, self.asked().holds(&runs.condition))))
        });
        let kept: Vec<(Name, ClockTime)> = kept.collect();
        for (name, time) in kept {
            if let Some(clock) = self.state.clocks.get_mut(&name) {
                clock.time = time;
            }
        }
    }

    /// A group whose plan's `broken` has begun to hold does not attack for as long as that says.
    fn break_groups(&mut self, now: Duration) {
        let with_broken = self.state.encounters.iter().filter_map(|(group, encounter)| {
            let broken = self.mission.encounters[encounter].broken.as_ref()?;
            Some((group.clone(), self.asked().holds(&broken.when), broken.lasts.duration()))
        });
        let looked: Vec<(Name, bool, Duration)> = with_broken.collect();
        for (group, holds, lasts) in looked {
            let shaken = self.state.shaken.entry(group).or_default();
            if holds && !shaken.held {
                shaken.until = now.saturating_add(lasts);
            }
            shaken.held = holds;
        }
    }

    fn take_what_came(&mut self, now: Duration, happened: Vec<Happened>) {
        for (at, came) in self.in_order(now, happened) {
            if self.state.end.is_some() {
                return;
            }
            self.take_one(came, at);
            self.keep_clocks(at);
        }
    }

    fn take_one(&mut self, came: Came, at: Duration) {
        let event = match came {
            Came::RanOut(clock) if self.state.clock(&clock) == Some(ClockTime::Runs(at)) => {
                self.state.clocks.remove(&clock);
                Event::Timer(clock)
            }
            // This round has stopped it, halted it, started it anew or left its stage.
            Came::RanOut(_) => return,
            // The use that takes what is found is the story's own: it is found once, and the rules hear of that.
            Came::Happening(Happening::Use { spot: Spot::Thing(thing), .. }) if self.mission.finds.contains_key(&thing) => {
                if !self.state.found.insert(thing.clone()) {
                    return;
                }
                self.round.found.push(thing.clone());
                self.note(at, Noted::Found(thing.clone()));
                Event::Happening(Happening::Found(thing))
            }
            // An ambush is sprung once.
            Came::Happening(Happening::Sprung(ambush)) if !self.state.sprung.insert(ambush.clone()) => return,
            Came::Happening(Happening::Pulled { levers, at: point, by, standing }) => {
                if !self.pull(levers.clone(), point, by, standing, at) {
                    return;
                }
                self.note(at, Noted::Thrown(levers.clone()));
                Event::Happening(Happening::Thrown(levers))
            }
            Came::Happening(happening) if !self.changes_a_target(&happening) => Event::Happening(happening),
            Came::Happening(Happening::Damaged(target)) => {
                self.damage(target, at);
                return;
            }
            Came::Happening(happening) => {
                if !self.mend(&happening) {
                    return;
                }
                Event::Happening(happening)
            }
        };
        let turn = self.fire(self.rules_on(&event), Cause::Came, at);
        self.settle(turn, at);
        self.remark_on(&event, at);
    }

    /// A group that counts fewer men than at the last round, one of whom has died, loses one. Only those are counted whose
    /// losses a remark waits for: the rules cannot, and the search for a way to win drops the remarks.
    fn count_the_losses(&mut self, now: Duration) {
        let mission = self.mission;
        let watched: BTreeSet<&Name> = mission.remarks.values().filter_map(|remark| match &remark.on {
            Event::Happening(Happening::Loses(group)) => Some(group),
            _ => None,
        }).collect();
        for group in watched {
            if self.state.end.is_some() {
                return;
            }
            let counts = self.world.number(&Reading::Counted(Member::Group(group.clone()))) as u32;
            let was = self.state.counted.insert(group.clone(), counts);
            let dead = || self.world.number(&Reading::Killed(Who::Company(Company::Group(group.clone())))) > 0.0;
            if was.is_some_and(|was| counts < was) && dead() {
                self.happens_of_itself(Happening::Loses(group.clone()), now);
            }
        }
    }

    /// What has happened that the story finds by itself, and the match does not say.
    pub(super) fn happens_of_itself(&mut self, happening: Happening, at: Duration) {
        let event = Event::Happening(happening);
        let turn = self.fire(self.rules_on(&event), Cause::Came, at);
        self.settle(turn, at);
        self.remark_on(&event, at);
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
        let ran_out = self.state.clocks.iter().filter_map(|(name, clock)| match clock.time {
            ClockTime::Runs(ends) if ends <= now => Some((ends, Came::RanOut(name.clone()))),
            ClockTime::Runs(_) | ClockTime::Stands(_) => None,
        });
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
    pub(super) fn stands_still(&self, apart: Seconds, now: Duration) -> Option<Duration> {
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
            if may_restart && self.state.pardon == Pardon::Waits(character.name.clone()) {
                self.state.pardon = Pardon::Due;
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
    ///
    /// A pardoned restart is owed until the squad is put back, so that the rounds before that lose nothing.
    fn restart_or_lose(&mut self, why: Loss, now: Duration) {
        let is_owed = self.state.pardon == Pardon::Due;
        if !is_owed && i64::from(self.state.restarts_used) >= self.mission.head.restarts {
            self.end(End::Lost(why), now);
        } else {
            self.ask_restart(why, now);
        }
    }

    fn ask_restart(&mut self, why: Loss, now: Duration) {
        if self.round.restart.is_none() {
            self.note(now, Noted::Restart(why.clone()));
            self.round.restart = Some(why);
        }
    }

    /// The squad is down when no player stands. In a mission without restarts one player alone never makes it so: his only
    /// way back is the game's respawn, and his death must not end the mission.
    ///
    /// A player who lies when the fight is ended counts as saved.
    fn lose_with_the_squad(&mut self, now: Duration) {
        let fewest = if self.mission.head.restarts > 0 { 1.0 } else { 2.0 };
        let is_down = self.state.end.is_none()
            && !self.state.fight_over
            && self.world.number(&Reading::Humans) >= fewest
            && self.world.number(&Reading::HumansStanding) == 0.0;
        if is_down {
            self.restart_or_lose(Loss::SquadDown, now);
        }
    }

    /// The mission's time runs from when the squad has set out.
    fn keep_the_time_limit(&mut self, now: Duration) {
        let Departure::SetOut(since) = self.state.departure else {
            return;
        };
        if self.state.end.is_none() && now.saturating_sub(since) >= self.mission.head.time_limit.duration() {
            self.end(End::Lost(Loss::TimeLimit), now);
        }
    }

    /// One event for these rules: each that may fire does its steps. Of two that lead somewhere the last one counts.
    pub(super) fn fire(&mut self, rules: Vec<LiveRule<'a>>, cause: Cause, at: Duration) -> Option<Turn<'a>> {
        let mut turn = None;
        for live in rules {
            if !self.is_live(&live) || !self.asked().may_fire(&live, at) {
                continue;
            }
            self.state.fired.insert(live.at, at);
            if live.rule.needs.is_some() {
                self.state.unlocked.insert((live.within.clone(), live.rule.line));
            }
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
    fn take_all<'s>(&mut self, steps: &'s [Step], of: Layer, at: Duration) -> Option<Turn<'s>> {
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
    pub(super) fn take<'s>(&mut self, step: &'s Step, of: Layer, at: Duration) -> Option<Turn<'s>> {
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
                let time = ClockTime::Runs(at.saturating_add(runs.duration()));
                self.state.clocks.insert(clock.clone(), Clock { time, of });
            }
            Step::Cancel(clock) => {
                self.state.clocks.remove(clock);
            }
            Step::Mark { at, label, in_world } => self.mark(at, label, *in_world),
            Step::Unmark(spot) => self.state.marks.retain(|mark| mark.at != *spot),
            Step::Reveal { thing, how, within } => self.reveal(thing, *how, *within),
            Step::Objective { objective, verb, why } => {
                let is_ticked = self.tick(objective, *verb, at);
                if let Some(why) = why
                    && is_ticked
                    && *verb == TaskVerb::Failed
                {
                    self.state.why_failed.insert(objective.clone(), why.clone());
                }
            }
            Step::Switch { effect, to } => {
                match to {
                    OnOff::On => self.state.effects_on.insert(effect.clone()),
                    OnOff::Off => self.state.effects_on.remove(effect),
                };
            }
            Step::Deed(Deed::NightVision(word)) => self.state.night_vision = *word,
            Step::Deed(Deed::Goggles { man, up: false }) => {
                self.state.goggled.insert(man.clone());
                self.state.pushed_up.remove(man);
            }
            Step::Deed(Deed::Goggles { man, up: true }) => {
                self.state.pushed_up.insert(man.clone());
            }
            Step::Deed(Deed::Wear { man, thing }) => {
                match thing {
                    Some(thing) => self.state.wearing.insert(man.clone(), *thing),
                    None => self.state.wearing.remove(man),
                };
            }
            Step::CutRadio(site) => {
                if self.state.cut_radios.insert(site.clone()) {
                    self.note(at, Noted::RadioCut(site.clone()));
                }
            }
            Step::Relation { sides: [one, other], to } => {
                self.state.relations.insert(Cast::pair(one, other), *to);
            }
            Step::Treat { who, treats } => {
                let told = self.state.treats.entry(who.clone()).or_default();
                *told = told.then(*treats);
            }
            Step::Encounter(encounter) => {
                let group = self.mission.encounters[encounter].group.clone();
                // What broke it in another plan says nothing of this one.
                self.state.shaken.remove(&group);
                self.state.encounters.insert(group, encounter.clone());
                self.note(at, Noted::Encounter(encounter.clone()));
            }
            Step::Checkpoint { name, group } => {
                // The chapter's own checkpoint begins the chapter again; a stage's leaves what its chapter has done.
                let goes_on = match of {
                    Layer::Stage => self.mission.stages[&self.state.stage].chapter.clone(),
                    Layer::Chapter | Layer::Track(_) => None,
                };
                self.mark_checkpoint(group, goes_on, at);
                self.note(at, Noted::Checkpoint(name.clone()));
            }
            Step::Track { track, to: OnOff::On } => self.switch_on(track),
            Step::Track { track, to: OnOff::Off } => self.switch_off(track, at),
            // A clock that still runs may send a wave after the fight is over, or order a thing to be wrecked: none
            // comes any more, and nothing is wrecked.
            Step::Deed(Deed::Wave { .. } | Deed::Order { order: Order::Wreck { .. }, .. }) if self.state.fight_over => {}
            Step::Deed(deed @ Deed::Wave { wave, timing: Timing::Pressure(pressure), .. }) => {
                // One that runs already goes on as it did.
                if self.start_pressure(*wave, pressure, of, at) {
                    self.round.deeds.push(deed.clone());
                }
            }
            Step::Deed(deed) => {
                if *deed == Deed::EndFight {
                    self.state.fight_over = true;
                    // The match calls off every wave that is still to come by the deed itself.
                    self.state.pressures.clear();
                }
                if let Deed::Say { line, shares, .. } = deed {
                    self.run_beside_line(line, shares, of);
                }
                self.round.deeds.push(deed.clone());
            }
            Step::If { only_if, then, otherwise } => {
                let steps = if self.asked().holds(only_if) { then } else { otherwise };
                return self.take_all(steps, of, at);
            }
            Step::Sequence(steps) => {
                let sequence = Sequence::new(steps, of, at).of_play(self.within.clone());
                self.state.sequences.push(sequence);
            }
            Step::Play(scene) => self.play_scene(scene, of, at),
            Step::Show(cutscene) => self.show_cutscene(cutscene, of, at),
            // Only a short scene's shots have steps beside theirs, and they run in its sequences.
            Step::Beside { after: _, steps } => return self.take_all(steps, of, at),
            // The wait is the sequence's or the talk's; what has him walk is for the match.
            Step::Go { who, to, pace, .. } => {
                let (who, to) = (who.clone(), to.clone());
                self.round.deeds.push(Deed::Go { who, to, pace: *pace });
            }
            // Only a sequence waits; outside one there is nothing to wait with.
            Step::Wait(_) | Step::Ask(_) | Step::Ready(_) => {}
        }
        None
    }

    /// A place has one pin: marked again, it keeps its turn and takes the new label.
    fn mark(&mut self, at: &Spot, label: &Text, in_world: bool) {
        let marked = Marked { at: at.clone(), label: label.clone(), in_world };
        match self.state.marks.iter_mut().find(|mark| mark.at == *at) {
            Some(mark) => *mark = marked,
            None => self.state.marks.push(marked),
        }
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

    /// Goes where the rules of an event lead, and on from there while the first rules of a stage lead further; then
    /// begins the tracks that were switched on, which may lead on again.
    pub(super) fn settle(&mut self, turn: Option<Turn<'_>>, at: Duration) {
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
                None if self.state.end.is_some() || self.state.waiting.is_empty() => return,
                None => {
                    let track = self.state.waiting.remove(0);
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
        self.forget(begins_anew, at);
        self.note(at, Noted::Stage(stage.clone()));
        if let Some(goal) = self.mission.goal_in(stage) {
            self.tick(&goal.objective, TaskVerb::Show, at);
        }
        self.remark_on(&Event::Entered, at);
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
        if !self.state.tracks.contains(track) && !self.state.waiting.contains(track) {
            self.state.waiting.push(track.clone());
        }
    }

    fn switch_off(&mut self, track: &Name, at: Duration) {
        self.state.waiting.retain(|waiting| waiting != track);
        let Some(place) = self.state.tracks.iter().position(|running| running == track) else {
            return;
        };
        self.state.tracks.remove(place);
        let own = live::layer_of(self.mission, track);
        self.forget(|layer| layer == own, at);
        self.note(at, Noted::Track { track: track.clone(), to: OnOff::Off });
    }

    /// Drops the clocks of these layers and what their rules have fired, and cuts their sequences.
    fn forget(&mut self, is_gone: impl Fn(Layer) -> bool, at: Duration) {
        self.state.clocks.retain(|_, clock| !is_gone(clock.of));
        self.state.fired.retain(|rule, _| !is_gone(rule.layer));
        self.state.held.retain(|rule| !is_gone(rule.layer));
        let sequences = std::mem::take(&mut self.state.sequences);
        let (cut, kept): (Vec<_>, Vec<_>) = sequences.into_iter().partition(|one| is_gone(one.of));
        self.state.sequences = kept;
        let mut plays: Vec<_> = cut.iter().filter_map(Sequence::play).collect();
        plays.sort_unstable();
        plays.dedup();
        for play in plays {
            // The stage is changing as it is: a step that would change it says nothing here.
            for step in self.cut_play(play) {
                self.take(step, Layer::Stage, at);
            }
        }
        let ends: Vec<u16> = self.state.pressures.iter().filter(|(_, running)| is_gone(running.of)).map(|(&wave, _)| wave).collect();
        ends.into_iter().for_each(|wave| self.end_pressure(wave));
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

    /// What the chapter had not looked back at when its stage's checkpoint was met. What it has done stays done: only a
    /// rule that has not fired yet and waits for what is so fires.
    fn look_back_at_the_chapter(&mut self, goes_on: Option<&Name>, at: Duration) -> Option<Turn<'a>> {
        goes_on?;
        let rules: Vec<_> = self.rules().filter(|live| live.at.layer == Layer::Chapter).collect();
        self.look_back(&rules, at)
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

    /// Whether what a happening that lasts leaves is so: what the story knows itself, or else the match.
    fn is_still_so(&self, happening: &Happening) -> bool {
        match happening {
            Happening::Done(Played::Talk(talk)) => self.state.talked.contains(talk),
            Happening::Done(played) => self.state.over.contains(played),
            Happening::Destroyed(target) => self.state.lives.get(target) == Some(&0),
            Happening::Killed(who) => self.world.number(&Reading::Killed(who.clone())) > 0.0,
            Happening::Found(thing) => self.state.found.contains(thing),
            Happening::Sprung(ambush) => self.state.sprung.contains(ambush),
            Happening::Spent(pressure) => self.state.spent.contains(pressure),
            Happening::Thrown(thing) => self.state.thrown.contains(thing),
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
        if let Some(goal) = self.mission.goal_in(&self.state.stage) {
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

    pub(super) fn note(&mut self, at: Duration, what: Noted) {
        self.round.noted.push(Note { at, what });
    }

    /// Those that are live in the present stage.
    fn rules(&self) -> impl Iterator<Item = LiveRule<'a>> + use<'a> {
        live::rules(self.mission, &self.state.stage, &self.state.tracks)
    }

    pub(super) fn rules_on(&self, event: &Event) -> Vec<LiveRule<'a>> {
        self.rules().filter(|live| self.answers(&live.rule.on, event)).collect()
    }

    /// Whether what waits for one event is called by the one that came. A thing changes hands for all at once, also for
    /// those that ask whose hands: the world says it of whoever has it now.
    pub(super) fn answers(&self, waited: &Event, came: &Event) -> bool {
        let (Event::Happening(waits_for), Event::Happening(happening)) = (waited, came) else {
            return waited == came;
        };
        match (waits_for, happening) {
            // A player who comes in comes as one of the players' side too.
            (Happening::Enter { area, who: Who::Company(Company::Side(side)) }, Happening::Enter { area: came, who: Who::Humans }) => {
                area == came && *side == self.mission.cast.players
            }
            (Happening::Taken { thing, by: Some(_) }, Happening::Taken { thing: taken, by: None }) => {
                thing == taken && self.world.is_so(waits_for)
            }
            (Happening::Delivered { thing, by: Some(_) }, Happening::Delivered { thing: delivered, by: None }) => {
                thing == delivered && self.world.is_so(waits_for)
            }
            (Happening::Opened { door, by }, Happening::Opened { door: opened, by: opener }) => {
                door == opened && by.as_ref().is_none_or(|by| self.is_among(opener.as_ref(), by))
            }
            _ => waits_for == happening,
        }
    }

    /// Whether whoever did it, the players or a man of the mission, is one of these.
    fn is_among(&self, doer: Option<&Who>, these: &Who) -> bool {
        let cast = &self.mission.cast;
        match doer {
            None => false,
            Some(Who::Humans) => cast.has_players(these),
            Some(doer) => {
                let (doers, meant) = (cast.of(doer), cast.of(these));
                !doers.is_empty() && doers.iter().all(|man| meant.contains(man))
            }
        }
    }

    pub(super) fn asked(&self) -> Asked<'_> {
        Asked {
            mission: self.mission,
            state: self.state,
            world: self.world,
        }
    }
}
