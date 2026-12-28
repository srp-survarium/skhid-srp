//! The pins beside the goal's: of the places that steps have marked, of the things with lives that are to be kept, and of
//! the things whose place is known.

use mission::{Language, Spot, Whereabouts};

use super::goal::pin_at;
use super::line::{Line, Pin, SidePin};
use super::thing::{alarmed, guarded};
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
        (pin != Pin::Nowhere).then(|| SidePin {
            pin: alarmed(pin, moment),
            label: filled_in(&mark.label, language, moment),
            in_world: mark.in_world,
        })
    });
    let goal_spot = match goal {
        Some(Whereabouts::At(spot)) => Some(spot),
        Some(Whereabouts::NearestHuman) | None => None,
    };
    let pinned: Vec<&Spot> = state.marks.iter().map(|mark| &mark.at).chain(goal_spot).collect();
    // A place that the goal or a step pins has that pin alone.
    let taken: Vec<Pin> = pinned.iter().map(|spot| pin_at(spot, moment)).collect();
    let kept = guarded(moment).filter(|&at| !taken.contains(&Pin::At(at)));
    let kept = kept.map(|at| SidePin::of_a_thing(alarmed(Pin::At(at), moment)));
    // A thing's pin has no name: what lies there says it.
    let known = things::known(moment, &pinned).map(|at| SidePin::of_a_thing(Pin::At(at)));
    let pins = marked.chain(kept).chain(known).take(mission::story::MOST_PINS);
    Line::Pins(pins.collect()).to_string()
}

/// What a panel that knows of no such pin shows.
pub(super) fn no_pins() -> String {
    Line::Pins(Vec::new()).to_string()
}
