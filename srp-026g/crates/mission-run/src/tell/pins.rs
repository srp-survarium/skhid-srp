//! The pins beside the goal's: of the places that steps have marked.

use mission::{Language, Whereabouts};

use super::goal::pin_at;
use super::line::{Line, Pin};
use super::{Moment, filled_in};

/// The line that shows the pins beside the goal's as they are now, for a player of this language.
pub(super) fn pins_line(language: Option<Language>, moment: Moment) -> String {
    let (mission, state) = (moment.run.mission(), moment.run.state());
    let goal = mission.goal_in(&state.stage).and_then(|goal| goal.marker.as_ref());
    // The goal's own pin stands for a place that is marked too.
    let marks = state.marks.iter().filter(|mark| goal != Some(&Whereabouts::At(mark.at.clone())));
    let pins = marks.filter_map(|mark| {
        let pin = pin_at(&mark.at, moment);
        // A man without a body has no place yet.
        (pin != Pin::Nowhere).then(|| (pin, filled_in(&mark.label, language, moment)))
    });
    Line::Pins(pins.collect()).to_string()
}

/// What a panel that knows of no such pin shows.
pub(super) fn no_pins() -> String {
    Line::Pins(Vec::new()).to_string()
}
