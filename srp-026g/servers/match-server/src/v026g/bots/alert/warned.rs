//! When a friend of the players says that they have come to a hazard: once as they come to it, and not soon again.

/// He says it no sooner again, milliseconds (a choice: the line is short and a field is walked round in less).
const AGAIN_MS: u32 = 30_000;

/// What a man has said of hazards.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Warned {
    /// The hazard that somebody is by now.
    by: Option<usize>,
    said_ms: Option<u32>,
}

impl Warned {
    /// Somebody is by this hazard now, or by none. Whether he says so.
    pub(crate) fn comes_by(&mut self, hazard: Option<usize>, now: u32) -> bool {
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
        let steps = [(0, None), (1_000, Some(0)), (1_100, Some(0)), (5_000, None), (6_000, Some(0)), (40_000, Some(1)), (41_000, Some(1))];
        assert_eq!(steps.map(|(now, hazard)| warned.comes_by(hazard, now)), [false, true, false, false, false, true, false]);
    }
}
