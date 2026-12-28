//! What the men of a group do in a fight by its plan ([`Task`]), and who of them does what ([`share_out`]).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use mapdata::Vec3;

use super::super::view::Place;
use super::outing::who_goes;
use super::{Ground, Hand, Quarry};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Does {
    /// He has his post, and goes from it to a trouble as his kind does.
    Keeps,
    /// He goes nowhere else while he fights, except for his own life.
    Holds(Arc<Ground>),
    /// He goes to the ground to fight there, wherever his post is, and holds it once he has been on it.
    Attacks(Arc<Ground>),
    /// He goes at these, to where one of them was last known to be, and holds the ground there until he knows better.
    GoesAt(Quarry),
    /// One man runs to the radio there and is on it for so long. Who runs is settled apart from the other tasks (`commander/runners.rs`).
    Calls { at: Vec3, takes: Duration },
}

impl Does {
    /// The ground that he holds or goes to as this begins. None: he has none, or does not know yet where to go.
    pub(crate) fn ground(&self) -> Option<&Arc<Ground>> {
        match self {
            Self::Holds(ground) | Self::Attacks(ground) => Some(ground),
            Self::GoesAt(quarry) => quarry.told.as_ref().map(|word| &word.ground).or(quarry.otherwise.as_ref()),
            Self::Keeps | Self::Calls { .. } => None,
        }
    }
}

/// Something for so many of the group.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Task {
    pub(crate) does: Does,
    /// None: for all who are left.
    pub(crate) most: Option<usize>,
}

/// Who does what of `men`, each of whom does something already or nothing. A task takes its men before the next one: first those who do it
/// already, then whoever has the shortest way (`way_m`; none: he cannot do it).
pub(crate) fn share_out(tasks: &[Task], men: &[(Place, Option<Does>)], way_m: impl Fn(&Does, Place) -> Option<f32>) -> BTreeMap<Place, Does> {
    let mut shared = BTreeMap::new();
    for Task { does, most } in tasks.iter().filter(|task| !matches!(task.does, Does::Calls { .. })) {
        let free = men.iter().filter(|(man, _)| !shared.contains_key(man));
        let hands = free.map(|(man, now)| Hand { man: *man, is_out: now.as_ref() == Some(does), way_m: way_m(does, *man), runs_to_alarm: true });
        let hands: Vec<Hand> = hands.collect();
        shared.extend(who_goes(most.unwrap_or(hands.len()), &hands).into_iter().map(|man| (man, does.clone())));
    }
    shared
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circle(reach_m: f32) -> Does {
        Does::Holds(Ground::round(Vec3::ZERO, reach_m).into())
    }

    /// Of four men the one at place 3 has no way to any ground, and the others have the longer a way the higher their place.
    fn shared(tasks: &[(&Does, Option<usize>)], now: &[(Place, &Does)]) -> [Option<Does>; 4] {
        let tasks: Vec<Task> = tasks.iter().map(|&(does, most)| Task { does: does.clone(), most }).collect();
        let men: Vec<_> = (0..4).map(|man| (man, now.iter().find(|(his, _)| *his == man).map(|&(_, does)| does.clone()))).collect();
        let way_m = |does: &Does, man: Place| if *does == Does::Keeps { Some(0.0) } else { (man != 3).then_some(10.0 * man as f32) };
        let shared = share_out(&tasks, &men, way_m);
        [0, 1, 2, 3].map(|man| shared.get(&man).cloned())
    }

    #[test]
    fn a_task_takes_its_men_before_the_next_and_keeps_those_who_do_it_already() {
        let (yard, gate, keeps) = (circle(20.0), circle(5.0), Does::Keeps);
        let [on_yard, at_gate, at_post] = [&yard, &gate, &keeps].map(|does| Some(does.clone()));
        assert_eq!(shared(&[(&yard, None), (&keeps, None)], &[]), [on_yard.clone(), on_yard.clone(), on_yard.clone(), at_post.clone()]);
        let one_at_the_gate = [(&gate, Some(1)), (&yard, None)];
        assert_eq!(shared(&one_at_the_gate, &[]), [at_gate.clone(), on_yard.clone(), on_yard.clone(), None]);
        assert_eq!(shared(&one_at_the_gate, &[(2, &gate), (0, &yard)]), [on_yard.clone(), on_yard, at_gate, None]);
        assert_eq!(shared(&[], &[(1, &yard)]), [None, None, None, None]);
    }
}
