//! What is live while a stage is the present one: its own rules and those of its chapter, and whose each rule and clock is.

use std::time::Duration;

use mission::story::Rule;
use mission::{Mission, Name};

/// Whose a rule or a clock is, and with that how long what the story remembers of it lasts. Of one event the chapter's
/// rules are asked first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Layer {
    Chapter,
    Stage,
}

/// The rule at this place among those of its layer: how the story knows a rule again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct RuleAt {
    pub layer: Layer,
    pub place: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Clock {
    /// When it runs out.
    pub ends: Duration,
    /// Of the rule that started it last.
    pub of: Layer,
}

#[derive(Clone, Copy)]
pub(super) struct LiveRule<'a> {
    pub at: RuleAt,
    /// The stage or the chapter in whose file it stands.
    pub within: &'a Name,
    pub rule: &'a Rule,
}

/// Every rule that is live in this stage, in the order in which they are asked.
pub(super) fn rules<'a>(mission: &'a Mission, stage: &Name) -> impl Iterator<Item = LiveRule<'a>> + use<'a> {
    let (name, own) = mission.stages.get_key_value(stage).expect("the story is in a stage of its mission");
    let chapter = own.chapter.as_ref().zip(mission.chapter_of(stage));
    let shared = chapter.into_iter().flat_map(|(name, chapter)| placed(Layer::Chapter, name, &chapter.rules));
    shared.chain(placed(Layer::Stage, name, &own.rules))
}

fn placed<'a>(layer: Layer, within: &'a Name, rules: &'a [Rule]) -> impl Iterator<Item = LiveRule<'a>> {
    let rules = rules.iter().enumerate();
    rules.map(move |(place, rule)| LiveRule {
        at: RuleAt { layer, place },
        within,
        rule,
    })
}
