//! Parts of a short scene that may go without a man (`if-nobody=without`): the scene plays, and whatever names such a
//! part has to have asked first whether anybody has it, by a shot's own word or by an `if` that reads `there(part)`.

use std::collections::BTreeSet;

use crate::condition::{Condition, Quantity, Reading};
use crate::cutscene::{Cutscene, PartShot, Shot};
use crate::name::Name;
use crate::names::{Asks, NameKind};
use crate::story::Step;

impl Cutscene {
    /// The optional parts that something names without having asked whether anybody has them.
    pub fn unasked_parts(&self) -> BTreeSet<Name> {
        let mut walk = Walk { optional: &self.may_miss, unasked: BTreeSet::new() };
        let shots = self.shots.iter().chain(self.asked.iter().flat_map(|talk| talk.shots.iter().map(|one| &one.shot)));
        for shot in shots {
            walk.shot(shot);
        }
        walk.steps(&self.after, &BTreeSet::new());
        walk.steps(&self.captions_only, &BTreeSet::new());
        walk.unasked
    }
}

struct Walk<'a> {
    optional: &'a BTreeSet<Name>,
    unasked: BTreeSet<Name>,
}

impl Walk<'_> {
    fn named(&mut self, what: &mut dyn Asks, there: &BTreeSet<Name>) {
        what.asks(&mut |kind, name| {
            if kind == NameKind::Character && self.optional.contains(name) && !there.contains(name) {
                self.unasked.insert(name.clone());
            }
        });
    }

    fn shot(&mut self, shot: &Shot) {
        let there: BTreeSet<Name> = match &shot.part {
            Some(PartShot::There(part)) => BTreeSet::from([part.clone()]),
            Some(PartShot::Missing(_)) | None => BTreeSet::new(),
        };
        let mut camera = shot.clone();
        camera.steps = Vec::new();
        camera.part = None;
        self.named(&mut camera, &there);
        self.steps(&shot.steps, &there);
    }

    fn steps(&mut self, steps: &[Step], there: &BTreeSet<Name>) {
        for step in steps {
            match step {
                Step::If { only_if, then, otherwise } => {
                    let with = |more: BTreeSet<Name>| there.union(&more).cloned().collect::<BTreeSet<Name>>();
                    self.steps(then, &with(surely_there(only_if)));
                    self.steps(otherwise, &with(surely_there_if_not(only_if)));
                }
                Step::Sequence(steps) | Step::Beside { steps, .. } => self.steps(steps, there),
                other => self.named(&mut other.clone(), there),
            }
        }
    }
}

/// The part that the condition reads, and whether it asks that somebody has it (true) or that nobody has.
fn read_part(condition: &Condition) -> Option<(&Name, bool)> {
    let Condition::Numbers { left: Quantity::Reading(Reading::There(part)), is, right: Quantity::Number(number) } =
        condition
    else {
        return None;
    };
    let holds = |count: f64| is.holds(count.partial_cmp(number));
    match (holds(0.0), holds(1.0)) {
        (false, true) => Some((part, true)),
        (true, false) => Some((part, false)),
        _ => None,
    }
}

/// The parts somebody has whenever the condition holds.
fn surely_there(condition: &Condition) -> BTreeSet<Name> {
    match condition {
        Condition::All(all) => all.iter().flat_map(surely_there).collect(),
        Condition::Not(one) => surely_there_if_not(one),
        other => read_part(other).filter(|(_, is_there)| *is_there).map(|(part, _)| part.clone()).into_iter().collect(),
    }
}

/// The parts somebody has whenever the condition does not hold.
fn surely_there_if_not(condition: &Condition) -> BTreeSet<Name> {
    match condition {
        Condition::Any(any) => any.iter().flat_map(surely_there_if_not).collect(),
        Condition::Not(one) => surely_there(one),
        other => read_part(other).filter(|(_, is_there)| !*is_there).map(|(part, _)| part.clone()).into_iter().collect(),
    }
}

