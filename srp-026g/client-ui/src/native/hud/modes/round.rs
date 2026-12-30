//! The black over the screen between two rounds, Artifact Hunt's and Freeze
//! Tag's: it falls over the fade, at whose end everyone is taken to his
//! spawn, and lifts at the start of the countdown.
use super::values::{Millis, Span};
use crate::native::motion::Ease;

const LIFTS: Millis = Millis::new(500);

/// 0 to 1, through the fade.
pub(super) fn falling(fade: Span) -> f64 {
    if fade.whole() == Millis::default() {
        1.
    } else {
        eased(fade.gone().part_of(fade.whole()))
    }
}

/// 1 to 0, at the start of the round's countdown.
pub(super) fn lifting(countdown: Span) -> f64 {
    1. - eased(countdown.gone().part_of(LIFTS))
}

fn eased(part: f64) -> f64 {
    Ease::Smooth.at(part.clamp(0., 1.))
}
