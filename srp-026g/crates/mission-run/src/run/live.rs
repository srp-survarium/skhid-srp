//! What is live at a moment: the rules of the present stage and of its chapter, those of the side tracks that are switched
//! on, and whose each rule and clock is.

use std::time::Duration;

use mission::story::Rule;
use mission::{Mission, Name};

/// Whose a rule or a clock is, and with that how long what the story remembers of it lasts. Of one event the chapter's
/// rules are asked first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Layer {
    Chapter,
    Stage,
    /// The side track that stands at this place among the mission's.
    Track(usize),
}

/// The rule at this place among those of its layer: how the story knows a rule again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct RuleAt {
    pub layer: Layer,
    pub place: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Clock {
    pub time: ClockTime,
    /// Of the rule that started it last.
    pub of: Layer,
}

/// Where a clock is. Only one that runs while something holds ever stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockTime {
    /// It runs out at this time of the story.
    Runs(Duration),
    /// It stands, with this much left.
    Stands(Duration),
}

impl ClockTime {
    /// The clock as it is from `at` on, by whether what it runs while holds then.
    pub(super) fn from(self, at: Duration, holds: bool) -> ClockTime {
        match (self, holds) {
            (ClockTime::Runs(ends), false) => ClockTime::Stands(ends.saturating_sub(at)),
            (ClockTime::Stands(left), true) => ClockTime::Runs(at.saturating_add(left)),
            (ClockTime::Runs(_), true) | (ClockTime::Stands(_), false) => self,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct LiveRule<'a> {
    pub at: RuleAt,
    /// The stage, the chapter or the track in whose file it stands.
    pub within: &'a Name,
    pub rule: &'a Rule,
}

/// Every rule that is live in this stage with these tracks switched on, in the order in which they are asked: the
/// chapter's, the stage's, then the tracks' in the order in which they were switched on.
pub(super) fn rules<'a>(
    mission: &'a Mission,
    stage: &Name,
    running: &[Name],
) -> impl Iterator<Item = LiveRule<'a>> + use<'a> {
    let (name, own) = mission.stages.get_key_value(stage).expect("the story is in a stage of its mission");
    let chapter = own.chapter.as_ref().zip(mission.chapter_of(stage));
    let shared = chapter.into_iter().flat_map(|(name, chapter)| placed(Layer::Chapter, name, &chapter.rules));
    let tracks: Vec<_> = running.iter().map(|track| track_rules(mission, track)).collect();
    shared.chain(placed(Layer::Stage, name, &own.rules)).chain(tracks.into_iter().flatten())
}

/// The rules of this side track of the mission.
pub(super) fn track_rules<'a>(mission: &'a Mission, track: &Name) -> impl Iterator<Item = LiveRule<'a>> + use<'a> {
    let (name, own) = mission.tracks.get_key_value(track).expect("a track of the mission");
    placed(layer_of(mission, track), name, &own.rules)
}

pub(super) fn layer_of(mission: &Mission, track: &Name) -> Layer {
    let place = mission.tracks.keys().position(|name| name == track);
    Layer::Track(place.expect("a track of the mission"))
}

fn placed<'a>(layer: Layer, within: &'a Name, rules: &'a [Rule]) -> impl Iterator<Item = LiveRule<'a>> {
    let rules = rules.iter().enumerate();
    rules.map(move |(place, rule)| LiveRule {
        at: RuleAt { layer, place },
        within,
        rule,
    })
}
