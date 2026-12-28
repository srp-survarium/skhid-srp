//! The story of a mission as it runs: its present stage, what the live rules have fired, the facts, clocks and tasks.
//!
//! The story knows no body and no map. What happens in the match comes to it as [`Happening`]s, what a condition asks of
//! the match it asks the [`World`], and what others are to do for it goes back to them as [`Deed`]s. Nothing in it is left
//! to chance: the same happenings in the same world give the same story.
//!
//! **A round**, ten times a second:
//!
//! 1. What came since the last round, in the order of its time: the clocks that ran out and the happenings. For each of
//!    them every rule of the stage that waits for it does its steps, from top to bottom, if its condition holds as its turn
//!    comes. So a rule sees the facts as the rules above it have left them.
//! 2. The rules that wait for a condition or for a standstill, each by itself.
//! 3. The characters whose death loses the mission, and its time limit.
//!
//! **The next stage** begins in the same round, when all rules of the event that led to it are done. First come its rules on
//! `entered`; then those that wait for what is already so, as if it had just come. What is left of the round goes to the
//! rules of the new stage; what the old one has seen does not come again.
//!
//! **A chapter** is what the stages of its folder share. Its rules are live in each of them and asked before theirs. From
//! stage to stage of it, what it has fired and its clocks stay; it is entered once.
//!
//! **A side track** runs beside the stages from when it is switched on until it is switched off; its rules are asked
//! after the stage's. One that is switched on begins when the rules of that event, and the stage they lead to, are done.
//! One that is switched off is gone at once, with its clocks and with what it has fired.

#![forbid(unsafe_code)]

#[cfg(test)]
mod chapter_tests;
#[cfg(test)]
mod choice_tests;
#[cfg(test)]
mod clock_tests;
#[cfg(test)]
mod pair_tests;
#[cfg(test)]
mod track_tests;
mod conditions;
mod departure;
#[cfg(test)]
mod departure_tests;
mod live;
mod played;
mod looks;
mod plans;
mod pressure;
mod remarks;
mod round;
mod search;
#[cfg(test)]
mod sequence_tests;
#[cfg(test)]
mod played_tests;
mod sequences;
mod shown;
mod staged;
pub use shown::{Camera, Gathered};
#[cfg(test)]
mod shown_tests;
mod sight;
mod state;
#[cfg(test)]
mod tests;
mod timeline;
mod uses;

pub use conditions::{WaveMen, World};
pub use live::ClockTime;
pub use looks::LookedFor;
pub use plans::Plan;
pub use remarks::Said;
pub(crate) use remarks::mixed;
pub use round::{Happened, Mark, Round};
pub use search::{Busy, Crowd, Early, MOST_SIDE_TASKS, MOST_STATES, Move, Pick, Report, Shut, Way, search};
pub use sight::Sight;
use sequences::Sequence;
pub use state::{End, Loss, Marked, State, Task};
pub use timeline::{Cause, Note, Noted};
pub use uses::{UseDoes, Use};

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use mission::encounter::OrderWay;
use mission::cast::Changed;
use mission::condition::Condition;
use mission::words::{Relation, WornThing};
use mission::story::{Goggled, Order, Step, Tally, Treats};
use mission::things::{Effect, Find, Found, Named, Target};
use mission::{Drawn, Name, Seconds, Spot};

use conditions::{Asked, has_radio};
use departure::Departure;
use round::Playing;
use state::Pardon;
use uses::PlayersThing;

/// A mission that is being played.
pub struct Run {
    mission: Arc<Drawn>,
    state: State,
    /// Where the use key mends each target that can be mended: its point.
    mended_at: BTreeMap<Name, Spot>,
    /// Everything of the mission that is found, as something to use, in the order of their names.
    finds: Vec<Spot>,
    /// Where each of the levers is taken hold of.
    lever_spots: BTreeMap<Name, Vec<Spot>>,
    /// The doors, as something to use, in the order of their names.
    doors: Vec<Spot>,
    /// The carried things that players may carry.
    players_things: Vec<PlayersThing>,
}

/// The mission has no stage to begin in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoStage;

impl Run {
    /// The mission in its first stage, and what came of beginning it.
    pub fn begin(mission: Arc<Drawn>, world: &dyn World) -> Result<(Run, Round), NoStage> {
        let first = mission.head.stages.first().ok_or(NoStage)?.clone();
        let facts = mission.head.facts.iter();
        let tasks = mission.objectives.keys();
        let departure = if mission.asks_ready() { Departure::NotAsked } else { Departure::SetOut(Duration::ZERO) };
        let state = State {
            marks: Vec::new(),
            revealed: BTreeMap::new(),
            time: Duration::ZERO,
            stage: first.clone(),
            tracks: Vec::new(),
            facts: facts.map(|fact| (fact.name.clone(), fact.start)).collect(),
            tasks: tasks.map(|task| (task.clone(), Task::Hidden)).collect(),
            why_failed: BTreeMap::new(),
            lives: mission.targets.iter().map(|(name, target)| (name.clone(), target.lives)).collect(),
            hurt: BTreeMap::new(),
            found: BTreeSet::new(),
            unlocked: BTreeSet::new(),
            sprung: BTreeSet::new(),
            spent: BTreeSet::new(),
            thrown: BTreeSet::new(),
            pulled: BTreeMap::new(),
            treats: BTreeMap::new(),
            relations: BTreeMap::new(),
            end: None,
            cut_radios: BTreeSet::new(),
            effects_on: mission.effects.iter().filter(|(_, effect)| effect.on).map(|(name, _)| name.clone()).collect(),
            night_vision: Goggled::default(),
            goggled: BTreeSet::new(),
            pushed_up: BTreeSet::new(),
            wearing: BTreeMap::new(),
            encounters: BTreeMap::new(),
            shaken: BTreeMap::new(),
            called: BTreeSet::new(),
            clocks: BTreeMap::new(),
            moved: Duration::ZERO,
            fired: BTreeMap::new(),
            held: BTreeSet::new(),
            asked: BTreeSet::new(),
            talked: BTreeSet::new(),
            begun: BTreeSet::new(),
            over: BTreeSet::new(),
            parts: BTreeMap::new(),
            answers: BTreeMap::new(),
            restarts_used: 0,
            departure,
            pardon: Pardon::None,
            fight_over: false,
            pressures: BTreeMap::new(),
            waiting: Vec::new(),
            goes_on: None,
            remarked: BTreeMap::new(),
            remarks_held: BTreeSet::new(),
            counted: BTreeMap::new(),
            sequences: Vec::new(),
        };
        let mut run = Run::resumed(mission, state);
        let round = run.playing(world).begin();
        Ok((run, round))
    }

    /// The mission as it stands in this state.
    fn resumed(mission: Arc<Drawn>, state: State) -> Run {
        let mendable = mission.targets.iter().filter(|(_, target)| target.mend.is_some());
        let mended_at = mendable.map(|(name, target)| (name.clone(), Spot::Point(target.at.clone()))).collect();
        let finds = mission.finds.keys().cloned().map(Spot::Thing).collect();
        let doors = mission.doors.keys().cloned().map(Spot::Door).collect();
        let players_things = PlayersThing::all(&mission);
        let spots = |at: &[Name]| at.iter().cloned().map(Spot::Point).collect();
        let lever_spots = mission.levers.iter().map(|(name, levers)| (name.clone(), spots(&levers.at))).collect();
        Run { mission, state, mended_at, finds, lever_spots, doors, players_things }
    }

    /// Takes the story on to this time, with what has happened since the last round. After the end nothing comes of it.
    pub fn round(&mut self, now: Duration, happened: Vec<Happened>, world: &dyn World) -> Round {
        self.playing(world).go_on(now, happened)
    }

    /// Takes these steps outside any rule, as a talk comes to them.
    pub fn take<'a>(&'a mut self, steps: &'a [Step], now: Duration, world: &'a dyn World) -> Round {
        self.playing(world).take_steps(steps, now)
    }

    /// Whether a man of `group` may call for help now: its plan has a call left, and that call's task is open.
    pub(crate) fn may_call(&self, group: &Name, world: &dyn World) -> bool {
        let Some(encounter) = self.state.encounters.get(group) else {
            return false;
        };
        let call = self.open_call(encounter);
        call.is_some_and(|task| task.only_while.as_ref().is_none_or(|holds| self.holds(holds, world)))
    }

    /// The first call for help of this encounter that nobody has made yet.
    fn open_call(&self, encounter: &Name) -> Option<&mission::encounter::Task> {
        self.mission.encounters[encounter].tasks.iter().find(|task| {
            matches!(task.order, Order::CallHelp { .. }) && !self.state.called.contains(&(encounter.clone(), task.name.clone()))
        })
    }

    /// A man of `group` has called for help, as its plan asked: that task is closed for the rest of the run, and what it says is done.
    pub fn help_called(&mut self, group: &Name, now: Duration, world: &dyn World) -> Round {
        let mission = self.mission.clone();
        let Some(encounter) = self.state.encounters.get(group) else {
            return Round::default();
        };
        let Some(name) = self.open_call(encounter).map(|task| task.name.clone()) else {
            return Round::default();
        };
        let made = (encounter.clone(), name.clone());
        let task = mission.encounters[encounter].tasks.iter().find(|task| task.name == name);
        self.state.called.insert(made);
        self.playing(world).take_steps(&task.expect("the one just found").done, now)
    }

    /// The camp of `group` has been ordered back this way: what its order says of that is done. The server says so once in a run.
    pub fn ordered_back(&mut self, group: &Name, way: OrderWay, now: Duration, world: &dyn World) -> Round {
        let mission = self.mission.clone();
        let encounter = self.state.encounters.get(group);
        let order = encounter.and_then(|encounter| mission.encounters[encounter].order_back.as_ref());
        let order = order.filter(|order| order.done_by.is_none_or(|by| by == way));
        order.map_or_else(Round::default, |order| self.playing(world).take_steps(&order.done, now))
    }

    /// A player has picked this question of a talk.
    pub fn ask(&mut self, question: &Name) {
        self.state.asked.insert(question.clone());
    }

    pub fn was_asked(&self, question: &Name) -> bool {
        self.state.asked.contains(question)
    }

    /// The talk was held to its end.
    pub fn talk_ends(&mut self, talk: &Name) {
        self.state.talked.insert(talk.clone());
    }

    /// `points` of damage of shots and blasts have reached `target`. How many lives that takes, with what had reached
    /// it before: none of a thing that fire does not hurt, that is destroyed, or once the fight is over.
    pub fn take_fire(&mut self, target: &Name, points: u32) -> u8 {
        let per_life = self.mission.targets.get(target).and_then(Target::fire_per_life);
        let left = self.state.lives.get(target).copied().unwrap_or(0);
        let Some(per_life) = per_life.map(u32::from).filter(|_| left > 0 && !self.state.fight_over) else {
            return 0;
        };
        let reached = points.saturating_add(self.state.hurt.get(target).copied().map_or(0, u32::from));
        self.state.hurt.insert(target.clone(), (reached % per_life) as u16);
        (reached / per_life).min(u32::from(left)) as u8
    }

    /// The mission by itself, for whoever takes the story on while he reads it.
    pub fn shared_mission(&self) -> Arc<Drawn> {
        self.mission.clone()
    }

    pub fn mission(&self) -> &Drawn {
        &self.mission
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// How sides stand to each other where steps have changed it.
    pub fn relations(&self) -> &Changed {
        &self.state.relations
    }

    /// How these two sides stand to each other now.
    pub fn relation(&self, one: &Name, other: &Name) -> Relation {
        self.mission.cast.relation_since(&self.state.relations, one, other)
    }

    /// How steps have said so far that enemies treat friends of the players.
    pub fn treats(&self) -> &BTreeMap<Name, Treats> {
        &self.state.treats
    }

    /// [`Mission::corpses_in`] the present stage.
    pub fn corpses_fade(&self) -> Option<Seconds> {
        self.mission.corpses_in(&self.state.stage)
    }

    /// Everything of the mission that is found, in the order of their names, and whether the squad has found it. Until then
    /// it lies at its place ([`Find::place`]).
    pub fn finds(&self) -> impl Iterator<Item = (&Name, &Find, bool)> {
        self.mission.finds.iter().map(|(name, find)| (name, find, self.state.found.contains(name)))
    }

    /// The keys that the squad has and that some use of the mission which has not happened yet needs, in the order of their
    /// names.
    pub fn keys_still_needed(&self) -> impl Iterator<Item = &Named> {
        let locked = self.mission.every_rule().filter(|&(within, rule)| {
            !self.state.unlocked.contains(&(within.clone(), rule.line))
        });
        let needed: BTreeSet<&Name> = locked.filter_map(|(_, rule)| rule.needs.as_ref()).collect();
        needed.into_iter().filter(|key| self.state.found.contains(*key)).filter_map(|key| {
            match &self.mission.finds.get(key)?.what {
                Found::Key(named) => Some(named),
                Found::Stash { .. } | Found::Document { .. } => None,
            }
        })
    }

    /// Every lamp, fire and smoke of the mission, in the order of their names, and whether it is on.
    pub fn effects(&self) -> impl Iterator<Item = (&Name, &Effect, bool)> {
        self.mission.effects.iter().map(|(name, effect)| (name, effect, self.state.effects_on.contains(name)))
    }

    /// Whether the squad has night vision, as the story last said.
    pub fn night_vision(&self) -> Goggled {
        self.state.night_vision
    }

    /// Whether this man, by his place among [`mission::cast::Cast::men`], sees in the dark and has the goggles on his
    /// head: a step put them on him, or his group has them.
    pub fn has_night_vision(&self, man: usize) -> bool {
        let cast = &self.mission.cast;
        cast.men().get(man).is_some_and(|man| {
            let goggled = man.character.is_some_and(|character| self.state.goggled.contains(&character.name));
            goggled || cast.groups[man.group].night_vision
        })
    }

    /// Whether this man's goggles are pushed up on his brow by the story's word: he wears them and sees without them.
    pub fn has_goggles_up(&self, man: usize) -> bool {
        let character = self.mission.cast.men()[man].character;
        character.is_some_and(|character| self.state.pushed_up.contains(&character.name))
    }

    /// What this man, by his place among [`mission::cast::Cast::men`], wears on his back.
    pub fn wears(&self, man: usize) -> Option<WornThing> {
        let character = self.mission.cast.men().get(man)?.character?;
        self.state.wearing.get(&character.name).copied()
    }

    /// Each stash of the mission, in the order of their names, and whether the squad has found it.
    pub fn stashes(&self) -> impl Iterator<Item = (&Name, bool)> {
        let stashes = self.finds().filter(|(_, find, _)| find.is_stash());
        stashes.map(|(name, _, is_found)| (name, is_found))
    }

    /// The death of this friend has put a player out: if a restart follows it, the mission's first such one is not
    /// counted, and is given though none is left.
    pub fn pardon(&mut self, friend: Name) {
        if self.state.pardon == Pardon::None {
            self.state.pardon = Pardon::Waits(friend);
        }
    }

    /// Takes the story back to a checkpoint ([`State::as_kept`]): one restart more is used, unless it was pardoned.
    /// [`Run::resume`] goes on from there.
    pub fn put_back(&mut self, kept: State) {
        let (restarts_used, pardon) = match &self.state.pardon {
            Pardon::Due => (self.state.restarts_used, Pardon::Spent),
            other => (self.state.restarts_used + 1, other.clone()),
        };
        let departure = self.state.departure.after_going_back(kept.departure, kept.time);
        // What was said once is not said again, although the run goes back to before it.
        let remarked = std::mem::take(&mut self.state.remarked);
        self.state = State { restarts_used, departure, pardon, ..kept };
        for (name, made) in remarked.into_iter().filter(|(_, made)| !made.said.is_empty()) {
            // One that the checkpoint does not know is as if it were never made: the clock goes back before it was.
            let never = state::Remarked { at: Duration::ZERO, line: made.line, said: BTreeSet::new() };
            self.state.remarked.entry(name).or_insert(never).said.extend(made.said);
        }
        self.state.sequences.iter_mut().for_each(Sequence::begins_its_pair_again);
        if self.state.has_set_out() {
            self.state.sequences.iter_mut().for_each(|one| one.passes_the_ready(Duration::ZERO));
        }
    }

    /// The stage of the checkpoint begins again, so what stands behind the `checkpoint` is done as it was.
    pub fn resume(&mut self, world: &dyn World) -> Round {
        self.playing(world).begin_the_stage_again()
    }

    pub fn holds(&self, condition: &Condition, world: &dyn World) -> bool {
        self.asked(world).holds(condition)
    }

    /// Whether this site has a radio, and the story has not cut it.
    pub fn has_radio(&self, site: &Name) -> bool {
        has_radio(&self.mission, &self.state, site)
    }

    /// How much there is now of what a task counts.
    pub fn count_of(&self, tally: &Tally, world: &dyn World) -> i64 {
        self.asked(world).number(&tally.counts) as i64
    }

    /// Whether a group that is against the players fights somebody.
    pub fn is_fight(&self, world: &dyn World) -> bool {
        self.asked(world).is_fight()
    }

    fn asked<'a>(&'a self, world: &'a dyn World) -> Asked<'a> {
        Asked {
            mission: &self.mission,
            state: &self.state,
            world,
        }
    }

    fn playing<'a>(&'a mut self, world: &'a dyn World) -> Playing<'a> {
        Playing::new(&self.mission, world, &mut self.state)
    }
}

impl std::error::Error for NoStage {}

impl fmt::Display for NoStage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the mission has no stage")
    }
}
