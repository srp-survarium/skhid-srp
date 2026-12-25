//! The pins beside the goal's: of the places that steps have marked, and of the things whose place is known.

use mission::{Language, Spot, Whereabouts};

use super::goal::pin_at;
use super::line::{Line, Pin};
use super::{Moment, filled_in, things};

/// The line that shows the pins beside the goal's as they are now, for a player of this language.
pub(super) fn pins_line(language: Option<Language>, moment: Moment) -> String {
    let (mission, state) = (moment.run.mission(), moment.run.state());
    let goal = mission.goal_in(&state.stage).and_then(|goal| goal.marker.as_ref());
    // The goal's own pin stands for a place that is marked too.
    let marks = state.marks.iter().filter(|mark| goal != Some(&Whereabouts::At(mark.at.clone())));
    let marked = marks.filter_map(|mark| {
        let pin = pin_at(&mark.at, moment);
        // A man without a body has no place yet.
        (pin != Pin::Nowhere).then(|| (pin, filled_in(&mark.label, language, moment)))
    });
    let goal_spot = match goal {
        Some(Whereabouts::At(spot)) => Some(spot),
        Some(Whereabouts::NearestHuman) | None => None,
    };
    let pinned: Vec<&Spot> = state.marks.iter().map(|mark| &mark.at).chain(goal_spot).collect();
    // A thing's pin has no name: what lies there says it.
    let known = things::known(moment, &pinned).map(|at| (Pin::At(at), String::new()));
    let pins = marked.chain(known).take(mission::story::MOST_PINS);
    Line::Pins(pins.collect()).to_string()
}

/// What a panel that knows of no such pin shows.
pub(super) fn no_pins() -> String {
    Line::Pins(Vec::new()).to_string()
}
