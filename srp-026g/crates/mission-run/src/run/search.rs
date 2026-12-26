//! Whether a mission can be finished: its rules are played without a world.
//!
//! What the story keeps itself is kept: the stage, the facts, the tasks, the clocks that run, the rules that have fired,
//! what was asked and talked, and the talk that is open. Of the world two things are kept too: which characters are dead,
//! and which have no body yet. Everything else is the world's, and the world is free: whatever a live rule waits for may
//! come at any moment, a character may die and a target be damaged at any moment, and whatever a condition asks of the match may be so or not.
//! The story is played by its own engine, so the search and a match cannot read a rule in two ways. From the start every
//! state that can be reached so is visited, and each is asked whether a win can still be reached from it. That is done for
//! every way to draw the mission, at every level it offers, with every number of players it takes.
//!
//! Only what something asks is kept, only answers that are told apart are tried, and side tracks that only ride along are
//! searched one at a time ([`reads`], [`world`], [`riders`]), so that a story of a mission's full size is searched to its
//! end. The ways are searched side by side.
//!
//! What can no longer turn the story is forgotten ([`matters`]): a fact that no condition and no scene that plays
//! something reads, what only the stages already left behind asked, a rule that is idle once it has fired, a count past
//! the highest number anybody asks for. Men the story does not name are told apart by how many of them are dead, not by
//! which. None of this joins two states from which different things can happen.
//!
//! The free world is kind, and this is not seen: places (a key behind a wall), sight and fights (a man nobody can reach or
//! kill), that unnamed men once dead stay dead (only characters do) and what a fight's plan has a man do. But for one
//! thing: a call for help comes, or does not, at any moment at which the plan's task is open.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mission::{Drawn, Mission, Name};

use super::Task;
use matters::{Matters, without_idle_ifs};
use play::{Going, Place, Search};
use riders::Rider;

mod busiest;
mod carry;
pub use carry::Early;
#[cfg(test)]
mod matters_tests;
mod matters;
mod men;
mod play;
mod reads;
#[cfg(test)]
mod reduction_tests;
mod riders;
#[cfg(test)]
mod tests;
mod told;
mod world;

/// The most states of one way to draw a mission. One that has more is not searched to its end.
pub const MOST_STATES: usize = 60_000;

/// The most ways searched at once. A way of [`MOST_STATES`] holds about half a gigabyte, so the cores are not the only bound.
const MOST_AT_ONCE: usize = 8;

/// The most tasks that may be open beside the goal: Tab's page has no room for more.
pub const MOST_SIDE_TASKS: usize = 4;

/// What the search found of a mission.
#[derive(Debug)]
pub struct Report {
    /// Of each way to draw it, at each level that it offers, with each number of players.
    pub ways: Vec<Way>,
    /// The rules that fire on no way through the mission, by the stage, chapter or track they stand in, and line.
    pub unfired: BTreeSet<(Name, u32)>,
    /// The rules that a delivery made before their stage can fire.
    pub early: BTreeSet<Early>,
}

/// What the search found of the mission drawn one way, at one level, with so many players.
#[derive(Debug)]
pub struct Way {
    pub level: Name,
    pub players: u8,
    /// The option of each variant.
    pub options: BTreeMap<Name, Name>,
    /// Of the story by itself and, once more, with each track that only rides along.
    pub states: usize,
    /// It stopped at [`MOST_STATES`], so a place with no way to a win may have been missed.
    pub cut_short: bool,
    /// Of a search that stopped: what multiplies its states the most.
    pub busiest: Vec<Busy>,
    /// The stages that some way reaches.
    pub stages: BTreeSet<Name>,
    pub shut: Option<Shut>,
    pub crowded: Option<Crowd>,
}

/// One thing that the story remembers, and how many times more states a search has for telling its values apart.
#[derive(Debug, PartialEq)]
pub struct Busy {
    /// What it is, in words: "fact 'x'", "'miller' is dead".
    pub what: String,
    pub times: f64,
}

/// More than [`MOST_SIDE_TASKS`] can be open beside the goal at once: these, while the story is in this stage.
#[derive(Debug, PartialEq)]
pub struct Crowd {
    pub stage: Name,
    pub tasks: BTreeSet<Name>,
}

/// How a mission is shut.
#[derive(Debug, PartialEq)]
pub enum Shut {
    /// No way ends in a win.
    NoWin,
    /// These moves, from one of the places the story can be at as it begins, come to a place from which no win can be
    /// reached any more.
    DeadEnd(Vec<Move>),
}

/// Something that the world does, as the search tries it.
#[derive(Clone, Debug, PartialEq)]
pub enum Move {
    Comes(mission::story::Happening),
    /// The character dies, and stays dead.
    Dies(Name),
    RunsOut(Name),
    /// A man of this group calls for help, as his plan asks.
    Calls(Name),
    /// Time passes: a rule that waits for a condition looks.
    Passes,
    /// The story has not moved for so long.
    StandsStill(Duration),
    Picks { talk: Name, pick: Pick },
}

/// What can come of an open talk.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Asks(Name),
    Starts(Name),
    Leaves,
    /// It is cut before its end: the players walk away, or a fight begins.
    Cut,
}

/// The mission searched: every way to draw it, at every level that it offers, with every number of players.
pub fn search(mission: &Mission) -> Report {
    let story = story_of(mission);
    let riders = riders::of(&story);
    let mut parts = vec![riders::muted(&story, &riders, None)];
    parts.extend(riders.iter().map(|rider| riders::muted(&story, &riders, Some(&rider.track))));
    let humans = mission.head.humans;
    let counts = (humans.least..=humans.most).map(|count| u8::try_from(count).unwrap_or(u8::MAX));
    let mut jobs = Vec::new();
    for level in &mission.head.difficulties {
        for players in counts.clone() {
            let draws = |part: &Mission| part.clone().for_match(level, players).expect("a level that it offers").every_draw();
            // Every part has the mission's variants, so its draws come in the same order.
            let mut of_parts: Vec<_> = parts.iter().map(|part| draws(part).into_iter()).collect();
            loop {
                let drawn: Vec<Drawn> = of_parts.iter_mut().filter_map(Iterator::next).collect();
                if drawn.is_empty() {
                    break;
                }
                jobs.push((level.clone(), players, drawn));
            }
        }
    }
    let searched = side_by_side(jobs, |(level, players, drawn)| way(level, players, drawn, &riders));
    let mut fired = BTreeSet::new();
    let mut early = BTreeSet::new();
    let ways = searched.into_iter().map(|(way, mut its_fired, mut its_early)| {
        fired.append(&mut its_fired);
        early.append(&mut its_early);
        way
    });
    let ways = ways.collect();
    let rules = mission.every_rule().map(|(within, rule)| (within.clone(), rule.line));
    let unfired = rules.filter(|rule| !fired.contains(rule)).collect();
    Report { ways, unfired, early }
}

/// The mission without what the story never goes by: remarks take no step, when a group is broken only its plan asks, and
/// an "if" whose branches change nothing only chooses what is seen and heard. All would still ask the free world, and every
/// answer doubles what is played.
fn story_of(mission: &Mission) -> Mission {
    let mut story = mission.clone();
    story.remarks.clear();
    story.encounters.values_mut().for_each(|encounter| encounter.broken = None);
    let matters = Matters::of(&story);
    without_idle_ifs(&mut story, &matters);
    story
}

/// The search of one way, and the rules that fired on it. `drawn`: the story by itself, then with each of the riders.
fn way(level: Name, players: u8, drawn: Vec<Drawn>, riders: &[Rider]) -> (Way, BTreeSet<(Name, u32)>, BTreeSet<Early>) {
    let mut drawn = drawn.into_iter();
    let story = drawn.next().expect("the story by itself");
    let options = story.options().clone();
    let mut search = Search::new(Arc::new(story), players);
    let Graph { places, next, mut cut_short } = Graph::of(&mut search);
    let mut states = places.len();
    let shut = shut(&places, &next);
    let mut busiest = if cut_short { busiest::of(places.iter().map(|(place, _)| &**place)) } else { Vec::new() };
    let is_the_storys = |task: &Name| !riders.iter().any(|rider| rider.tasks.contains(task));
    let mut open = most_open(search.mission(), &places, is_the_storys);
    let mut fired = std::mem::take(&mut search.found.fired);
    let riding: usize = riders.iter().map(|rider| rider.tasks.len()).sum();
    // The stages where the riders' tasks could be more than Tab has room for beside the story's.
    let crowdable: BTreeSet<Name> = open.iter().filter(|(_, tasks)| tasks.len() + riding > MOST_SIDE_TASKS).map(|(stage, _)| stage.clone()).collect();
    for (rider, with_it) in riders.iter().zip(drawn) {
        let mut wanted = Wanted::of(rider, &with_it, &crowdable);
        let mut search = Search::new(Arc::new(with_it), players);
        let graph = Graph::seeking(&mut search, Some(&mut wanted));
        states += graph.places.len();
        if graph.cut_short && busiest.is_empty() {
            busiest = busiest::of(graph.places.iter().map(|(place, _)| &**place));
        }
        cut_short |= graph.cut_short;
        fired.append(&mut search.found.fired);
        for (stage, tasks) in most_open(search.mission(), &graph.places, |task| rider.tasks.contains(task)) {
            open.entry(stage).or_default().extend(tasks);
        }
    }
    let crowded = open.into_iter().find(|(_, tasks)| tasks.len() > MOST_SIDE_TASKS);
    let crowded = crowded.map(|(stage, tasks)| Crowd { stage, tasks });
    let stages = std::mem::take(&mut search.found.stages);
    let early = std::mem::take(&mut search.found.early);
    (Way { level, players, options, states, cut_short, busiest, stages, shut, crowded }, fired, early)
}

/// What each job gives, in the order of the jobs, worked on by three of every four cores and at most [`MOST_AT_ONCE`]:
/// the machine stays usable, and its memory too.
fn side_by_side<Job: Send, Done: Send>(jobs: Vec<Job>, work: impl Fn(Job) -> Done + Sync) -> Vec<Done> {
    let cores = std::thread::available_parallelism().map_or(1, |cores| (cores.get() * 3).div_ceil(4).min(MOST_AT_ONCE));
    let waiting = Mutex::new(jobs.into_iter().enumerate());
    let done = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..cores {
            scope.spawn(|| {
                loop {
                    let next = waiting.lock().expect("no searcher panics with it").next();
                    let Some((place, job)) = next else { break };
                    let result = work(job);
                    done.lock().expect("no searcher panics with it").push((place, result));
                }
            });
        }
    });
    let mut done = done.into_inner().expect("no searcher panics with it");
    done.sort_by_key(|&(place, _)| place);
    done.into_iter().map(|(_, result)| result).collect()
}

/// A place, and the place and the move that first led to it; None: it is a start.
type Found = (Rc<Place>, Option<(usize, Move)>);

/// The places that can be reached, in the order of the fewest moves that lead to them, and where each leads.
struct Graph {
    places: Vec<Found>,
    /// Of the places that were gone on from; the rest were left when the search stopped.
    next: Vec<Vec<usize>>,
    cut_short: bool,
}

impl Graph {
    fn of(search: &mut Search) -> Graph {
        Graph::seeking(search, None)
    }

    /// [`Graph::of`], but for a rider: no further than until all that it is searched for is `wanted` no more. Such a
    /// graph says nothing of whether the mission can be won.
    fn seeking(search: &mut Search, mut wanted: Option<&mut Wanted>) -> Graph {
        let mut seen = 0;
        let mut places: Vec<Found> = Vec::new();
        // Each place is held once, here and in the list.
        let mut number: BTreeMap<Rc<Place>, usize> = BTreeMap::new();
        let mut next: Vec<Vec<usize>> = Vec::new();
        let mut cut_short = false;
        let mut note = |places: &mut Vec<Found>, place: Place, from: Option<(usize, Move)>| {
            *number.entry(Rc::new(place)).or_insert_with_key(|place| {
                places.push((place.clone(), from));
                places.len() - 1
            })
        };
        for start in search.starts() {
            note(&mut places, start, None);
        }
        let mut at = 0;
        while at < places.len() {
            let mut leads = Vec::new();
            if let Place::Going(going) = &*places[at].0.clone()
                && !wanted.as_ref().is_some_and(|wanted| wanted.is_past(going, &search.found.fired))
            {
                if places.len() >= MOST_STATES {
                    cut_short = true;
                    break;
                }
                for one in search.moves(going) {
                    for place in search.after(going, &one) {
                        leads.push(note(&mut places, place, Some((at, one.clone()))));
                    }
                }
            }
            next.push(leads);
            at += 1;
            if wanted.as_mut().is_some_and(|wanted| wanted.are_found(search.mission(), &places[seen..], &search.found.fired)) {
                break;
            }
            seen = places.len();
        }
        Graph { places, next, cut_short }
    }
}

/// What a rider is searched for: each of its rules fired, and all its tasks open at once wherever that could be more than
/// Tab has room for. Nothing else of its search is used, so it ends when all of that is found.
struct Wanted {
    tasks: BTreeSet<Name>,
    rules: BTreeSet<(Name, u32)>,
    stages: BTreeSet<Name>,
}

impl Wanted {
    fn of(rider: &Rider, with_it: &Drawn, crowdable: &BTreeSet<Name>) -> Wanted {
        let rules = with_it.tracks[&rider.track].rules.iter().map(|rule| (rider.track.clone(), rule.line)).collect();
        let stages = if rider.tasks.is_empty() { BTreeSet::new() } else { crowdable.clone() };
        Wanted { tasks: rider.tasks.clone(), rules, stages }
    }

    /// Whether nothing more can be found from here: all rules have fired, and every task has ended, which it stays.
    fn is_past(&self, going: &Going, fired: &BTreeSet<(Name, u32)>) -> bool {
        let has_ended = |task: &Name| matches!(going.tasks.get(task), Some(Task::Done | Task::Failed));
        !self.tasks.is_empty() && self.tasks.iter().all(has_ended) && self.rules.is_subset(fired)
    }

    fn are_found(&mut self, mission: &Drawn, places: &[Found], fired: &BTreeSet<(Name, u32)>) -> bool {
        for (place, _) in places {
            let Place::Going(going) = &**place else {
                continue;
            };
            let goal = mission.goal_in(&going.stage).map(|goal| &goal.objective);
            let mut beside = self.tasks.iter().filter(|task| Some(*task) != goal);
            if beside.all(|task| going.tasks.get(task) == Some(&Task::Open)) {
                self.stages.remove(&going.stage);
            }
        }
        self.stages.is_empty() && self.rules.is_subset(fired)
    }
}

/// Whether a win can be reached from every place. Of the places that were not gone on from, nothing is known.
fn shut(places: &[Found], next: &[Vec<usize>]) -> Option<Shut> {
    let mut before = vec![Vec::new(); places.len()];
    for (from, leads) in next.iter().enumerate() {
        for &to in leads {
            before[to].push(from);
        }
    }
    let mut can_win: Vec<bool> = places.iter().map(|(place, _)| **place == Place::Won).collect();
    can_win.iter_mut().skip(next.len()).for_each(|unknown| *unknown = true);
    let mut to_tell: VecDeque<usize> = (0..places.len()).filter(|&place| can_win[place]).collect();
    while let Some(place) = to_tell.pop_front() {
        for &from in &before[place] {
            if !can_win[from] {
                can_win[from] = true;
                to_tell.push_back(from);
            }
        }
    }
    let is_won = places.iter().any(|(place, _)| **place == Place::Won);
    let whole = next.len() == places.len();
    if !is_won && whole {
        return Some(Shut::NoWin);
    }
    let dead = (0..next.len()).find(|&place| !can_win[place] && *places[place].0 != Place::Lost)?;
    Some(Shut::DeadEnd(way_to(places, dead)))
}

/// The moves that first led to this place.
fn way_to(places: &[Found], mut at: usize) -> Vec<Move> {
    let mut moves = Vec::new();
    while let Some((from, one)) = &places[at].1 {
        moves.push(one.clone());
        at = *from;
    }
    moves.reverse();
    moves
}

/// Of each stage, the most tasks that one place has open beside the goal, of those that `counted` takes.
fn most_open(mission: &Drawn, places: &[Found], counted: impl Fn(&Name) -> bool) -> BTreeMap<Name, BTreeSet<Name>> {
    let mut most: BTreeMap<Name, BTreeSet<Name>> = BTreeMap::new();
    for (place, _) in places {
        let Place::Going(going) = &**place else {
            continue;
        };
        let goal = mission.goal_in(&going.stage).map(|goal| &goal.objective);
        let beside = going.tasks.iter().filter(|(task, is)| **is == Task::Open && Some(*task) != goal && counted(task));
        let beside: BTreeSet<Name> = beside.map(|(task, _)| task.clone()).collect();
        let kept = most.entry(going.stage.clone()).or_default();
        if beside.len() > kept.len() {
            *kept = beside;
        }
    }
    most
}
