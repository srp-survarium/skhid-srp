//! Whether a mission can leave the players in a darkness below moonlight without night vision, on any way through its
//! stages: a sky that turns dark before the squad is given it, and a darkness that still stands when it is taken away.
//!
//! Only the question: what a mission's lines say of its sky, its night vision and its ways is the caller's to tell.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

/// What a step of a rule changes of what the players can see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change<L> {
    /// The sky turns to this light, which is darker than moonlight; none for a light that the players see by.
    Sky(Option<L>),
    /// The squad is given night vision, or it is taken away.
    NightVision(bool),
}

#[derive(Clone, Debug)]
pub struct Stage<L> {
    /// What each rule that can fire here changes, in the order of its steps.
    pub rules: Vec<Vec<Change<L>>>,
    /// The stages that the story can go to from here, by their places in the list.
    pub ways: Vec<usize>,
}

/// A darkness that the players can stand in without night vision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unseen<L> {
    pub stage: usize,
    pub light: L,
}

/// How the story can stand.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct At<L> {
    stage: usize,
    night_vision: bool,
    /// The sky, if it is darker than moonlight.
    dark: Option<L>,
}

/// Every darkness without night vision that the story can reach from the stage `first`, under the sky that the mission
/// `begins` with (none for one that the players see by).
///
/// The rules of a stage may fire in any order, each more than once. A stage that gives night vision and takes none away
/// is not left without it: what gives it is taken to be on the story's way out.
pub fn unseen<L: Clone + Ord>(stages: &[Stage<L>], first: usize, begins: Option<L>) -> BTreeSet<Unseen<L>> {
    let mut found = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut ahead = vec![At { stage: first, night_vision: false, dark: begins }];
    while let Some(at) = ahead.pop() {
        let Some(stage) = stages.get(at.stage) else { continue };
        if !seen.insert(at.clone()) {
            continue;
        }
        note(&mut found, &at);
        for rule in &stage.rules {
            let mut after = at.clone();
            for change in rule {
                match change {
                    Change::Sky(dark) => after.dark = dark.clone(),
                    Change::NightVision(given) => after.night_vision = *given,
                }
                note(&mut found, &after);
            }
            ahead.push(after);
        }
        let changes = || stage.rules.iter().flatten();
        let gives = changes().any(|change| matches!(change, Change::NightVision(true)));
        let takes = changes().any(|change| matches!(change, Change::NightVision(false)));
        if at.night_vision || !gives || takes {
            ahead.extend(stage.ways.iter().map(|&stage| At { stage, ..at.clone() }));
        }
    }
    found
}

fn note<L: Clone + Ord>(found: &mut BTreeSet<Unseen<L>>, at: &At<L>) {
    if let Some(light) = at.dark.as_ref().filter(|_| !at.night_vision) {
        found.insert(Unseen { stage: at.stage, light: light.clone() });
    }
}
