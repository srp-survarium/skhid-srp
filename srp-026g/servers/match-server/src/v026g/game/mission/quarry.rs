//! The story's orders to go at somebody ([`Order::AttackThem`]): what a group is told of where they are, and whom such an
//! order names, who is a target like any other from then on.
//!
//! A group is told once where one of them is, as its order begins: the author's word, and no man's sense. What becomes of
//! them after that, its men learn as they learn anything else.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use ::mission::encounter::Task;
use ::mission::story::Order;
use ::mission::{Company, Name, Who};
use mapdata::Vec3;

use super::super::Game;
use super::{CarriedThing, People, Presence};
use crate::v026g::bots::side::Treated;
use crate::v026g::bots::view::MatchView;
use crate::v026g::bots::{Does, Haven, LastKnown, Quarry, Terms};
use crate::v026g::missions::bots;
use mission_run::run::Plan;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Quarries {
    /// Where each group was told one of those is whom it goes at, by the group and by whom.
    told: BTreeMap<(Name, Who), LastKnown>,
    /// The open tasks of each group of whose tasks one goes at somebody.
    plans: BTreeMap<Name, Vec<Task>>,
    /// The men whom an order names.
    named: BTreeSet<usize>,
}

impl Quarries {
    /// As a restart puts it back: the story's orders and plans stand, and where the others were is forgotten.
    pub(super) fn as_kept(&self) -> Quarries {
        Quarries { told: BTreeMap::new(), ..self.clone() }
    }

    #[cfg(test)]
    pub(super) fn told_where(&self, group: &Name, of: &Who) -> Option<Vec3> {
        self.told.get(&(group.clone(), of.clone())).map(|word| word.ground.middle())
    }

    /// A group has a new order: one to go at somebody tells it anew where they are.
    pub(super) fn is_ordered(&mut self, group: &Name, order: Option<&Order>) {
        if let Some(Order::AttackThem { target, area: _ }) = order {
            self.told.remove(&(group.clone(), target.clone()));
        }
    }

    /// What a group is to do by its plan from now on.
    pub(super) fn has_plan(&mut self, plan: &Plan) {
        if plan.tasks.iter().any(|task| matches!(task.order, Order::AttackThem { .. })) {
            self.plans.insert(plan.group.clone(), plan.tasks.clone());
        } else {
            self.plans.remove(&plan.group);
        }
    }
}

impl People {
    /// The places of the match that those have whom `who` names.
    fn places_of(&self, who: &Who) -> Vec<usize> {
        let cast = &self.mission.cast;
        let are_the_players = match who {
            Who::Humans => true,
            Who::Company(Company::Side(side)) => *side == cast.players,
            Who::Company(Company::Group(_)) | Who::Character(_) => false,
        };
        let players = self.men.players().filter(|_| are_the_players);
        players.chain(cast.of(who).into_iter().filter_map(|man| self.men.place_of(man))).collect()
    }

    /// What it is for a man of `group` to go at `target`, in this match and by now.
    fn goes_at(&self, group: &Name, target: &Who, area: Option<&Name>) -> Does {
        Does::GoesAt(Quarry {
            of: target.clone(),
            foes: self.places_of(target),
            told: self.standing.quarries.told.get(&(group.clone(), target.clone())).cloned(),
            otherwise: area.map(|area| bots::ground(&self.mission.map, area)),
        })
    }

    /// What the story's order to this man has him do in a fight. None: nothing of its own.
    pub(super) fn fights(&self, man: usize) -> Option<Does> {
        let group = self.mission.cast.men()[man].group;
        let order = self.standing.orders[man].order()?;
        bots::fight_of(&self.mission.map, order, &|target, area| self.goes_at(group, target, area))
    }

    /// What the men of `group` do in a fight by these tasks.
    pub(super) fn tasks_of(&self, group: &Name, tasks: &[Task]) -> Vec<crate::v026g::bots::Task> {
        bots::tasks(&self.mission.map, tasks, &|target, area| self.goes_at(group, target, area))
    }

    /// Where the group of this plan gives ground to.
    pub(super) fn haven_of(&self, plan: &Plan) -> Option<Haven> {
        let retreat = plan.retreat.as_ref()?;
        let boss = bots::boss_of(&self.mission, &plan.group).and_then(|man| self.men.place_of(man));
        Some(bots::haven(&self.mission, &plan.group, retreat, boss))
    }

    /// The order back that the camp of the group of this plan has; it goes where the group gives ground to.
    pub(super) fn order_back_of(&self, plan: &Plan) -> Option<Terms> {
        let order = plan.order_back.as_ref()?;
        Some(bots::order_back(&self.mission, &plan.group, order, plan.retreat.as_ref()?, self.haven_of(plan)?))
    }

    /// Whether he is in the match or still to come.
    fn is_to_be_reckoned_with(&self, man: usize) -> bool {
        matches!(self.presence(man), Presence::Alive | Presence::Coming)
    }

    /// Who is gone at, and by which group: by the story's orders to men who are not gone, and by the open tasks.
    fn gone_at(&self) -> BTreeSet<(Name, Who)> {
        let men = self.mission.cast.men().into_iter().enumerate();
        let ordered = men.filter(|&(man, _)| self.is_to_be_reckoned_with(man)).filter_map(|(man, someone)| {
            match self.standing.orders[man].order()? {
                Order::AttackThem { target, area: _ } => Some((someone.group.clone(), target.clone())),
                _ => None,
            }
        });
        let planned = self.standing.quarries.plans.iter().flat_map(|(group, tasks)| {
            tasks.iter().filter_map(|task| match &task.order {
                Order::AttackThem { target, area: _ } => Some((group.clone(), target.clone())),
                _ => None,
            })
        });
        ordered.chain(planned).collect()
    }

    /// Tells each group that goes at somebody and has not been told where, once it has a man in the match and one of them is on his
    /// feet: where the one of them is who is nearest to its man. The groups that have been told now.
    fn tell_where(&mut self, gone_at: &BTreeSet<(Name, Who)>, view: &MatchView, ms: u32) -> BTreeSet<Name> {
        let stands = |place: usize| view.place(place).filter(|him| him.alive).map(|him| him.feet);
        let mut told = BTreeSet::new();
        for (group, target) in gone_at {
            let key = (group.clone(), target.clone());
            if self.standing.quarries.told.contains_key(&key) {
                continue;
            }
            let mut men = self.mission.cast.men().into_iter().enumerate().filter(|(_, man)| man.group == group);
            let Some(teller) = men.find_map(|(man, _)| stands(self.men.place_of(man)?)) else {
                continue;
            };
            let away = |at: &Vec3| at.distance_xz(teller);
            let theirs = self.places_of(target).into_iter().filter_map(stands);
            if let Some(at) = theirs.min_by(|one, other| away(one).total_cmp(&away(other))) {
                self.standing.quarries.told.insert(key, LastKnown::at(at, ms));
                told.insert(group.clone());
            }
        }
        told
    }

    /// How his enemies treat this man now: by his profile and what the story's steps have said since. One who carries the
    /// mission's thing is a target like any other, and one whom an order names is not the last that they pick.
    pub(super) fn treated(&self, man: usize) -> Treated {
        let place = self.men.place_of(man);
        let carries = place.is_some() && self.thing.as_ref().and_then(CarriedThing::holder) == place;
        let usual = bots::treated(&self.mission, man, &self.treats, carries);
        let held_dog = self.is_dog(man) && !self.is_free(man);
        Treated {
            chosen_last: usual.chosen_last && !self.standing.quarries.named.contains(&man),
            unnoticed: usual.unnoticed || held_dog,
        }
    }
}

impl Game {
    /// Keeps the orders to go at somebody: tells a group where they are once that can be said, gives its men the places that
    /// those have by now, and has their enemies treat whom an order names as any other.
    pub(in super::super) fn go_after_quarries(&mut self, now: Instant) {
        let time = self.clock(now);
        let clock = self.bots_clock(time);
        self.with_people(|game, people| {
            let gone_at = people.gone_at();
            if gone_at.is_empty() && people.standing.quarries.named.is_empty() {
                return;
            }
            let Some(walkers) = game.walkers.as_mut() else {
                return;
            };
            people.standing.quarries.told.retain(|key, _| gone_at.contains(key));
            let is_news_due = gone_at.iter().any(|key| !people.standing.quarries.told.contains_key(key));
            let told = if is_news_due { people.tell_where(&gone_at, &walkers.bots.view(&clock), time) } else { BTreeSet::new() };

            let named: BTreeSet<usize> = gone_at.iter().flat_map(|(_, target)| people.mission.cast.of(target)).collect();
            let was_named = std::mem::replace(&mut people.standing.quarries.named, named.clone());
            for &man in named.union(&was_named) {
                if let Some(place) = people.men.place_of(man) {
                    walkers.bots.treat(place, people.treated(man));
                }
            }

            let mut anew = Vec::new();
            for (man, someone) in people.mission.cast.men().into_iter().enumerate() {
                let is_ordered = matches!(people.standing.orders[man].order(), Some(Order::AttackThem { .. }));
                if let Some(place) = people.men.place_of(man).filter(|_| is_ordered) {
                    walkers.bots.is_told_to(place, people.fights(man));
                    if told.contains(someone.group) {
                        anew.push(man);
                    }
                }
            }
            for (group, tasks) in &people.standing.quarries.plans {
                let mut men = people.mission.cast.men().into_iter().enumerate().filter(|(_, man)| man.group == group);
                if let Some(place) = men.find_map(|(man, _)| people.men.place_of(man)) {
                    walkers.bots.plans(place, people.tasks_of(group, tasks));
                }
            }
            // Where he has his post goes by what he was told.
            for man in anew {
                if let Some(entry) = people.standing.bodies.entry_of(man).cloned() {
                    game.has_a_duty(people, man, &entry);
                }
            }
        });
    }
}
