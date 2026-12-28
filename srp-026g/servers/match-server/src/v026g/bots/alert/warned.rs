//! When a friend of the players says that they have come to a hazard: once as they come to it, and not soon again.

use crate::v026g::bots::live_zones::FieldId;

/// He says it no sooner again, milliseconds (a choice: the line is short and a field is walked round in less).
const AGAIN_MS: u32 = 30_000;

/// A hazard that one can come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::v026g::bots) enum Hazard {
    /// A damage zone of the map that is always there, by its place among them.
    Lasting(usize),
    /// A field that the match switches on and off, by its own number: the others of its kind come and go.
    Timed(FieldId),
}

/// What a man has said of hazards.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Warned {
    /// The hazard that somebody is by now.
    by: Option<Hazard>,
    said_ms: Option<u32>,
}

impl Warned {
    /// Somebody is by this hazard now, or by none. Whether he says so.
    pub(in crate::v026g::bots) fn comes_by(&mut self, hazard: Option<Hazard>, now: u32) -> bool {
        let was = std::mem::replace(&mut self.by, hazard);
        let is_news = hazard.is_some() && hazard != was;
        let says = is_news && self.said_ms.is_none_or(|said| now >= said.saturating_add(AGAIN_MS));
        if says {
            self.said_ms = Some(now);
        }
        says
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hazard_is_told_of_as_it_is_come_to_and_not_at_every_step_nor_soon_again() {
        let mut warned = Warned::default();
        let (pool, field) = (Some(Hazard::Lasting(0)), Some(Hazard::Timed(FieldId(0))));
        let steps = [(0, None), (1_000, pool), (1_100, pool), (5_000, None), (6_000, pool), (40_000, field), (41_000, field)];
        assert_eq!(steps.map(|(now, hazard)| warned.comes_by(hazard, now)), [false, true, false, false, false, true, false]);
    }
}
