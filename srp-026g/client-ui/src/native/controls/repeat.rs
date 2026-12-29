//! A button that keeps working while it is held.
use std::time::Duration;

/// Half a second of nothing, then five times a second.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Repeat {
    Waiting(Duration),
    Running(Duration),
}

impl Repeat {
    const DELAY: Duration = Duration::from_millis(500);
    const EVERY: Duration = Duration::from_millis(200);

    pub fn new(now: Duration) -> Self {
        Self::Waiting(now + Self::DELAY)
    }

    /// Whether another turn is due. Asked again until it is not, so a late
    /// frame takes all of them.
    pub fn due(&mut self, now: Duration) -> bool {
        if let Self::Waiting(at) = *self
            && at < now
        {
            *self = Self::Running(now + Self::EVERY);
        }
        match self {
            Self::Running(at) if *at < now => {
                *at += Self::EVERY;
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_button_waits_then_repeats() {
        let ms = Duration::from_millis;
        let mut repeat = Repeat::new(ms(100));
        assert!(!repeat.due(ms(600)));
        assert!(!repeat.due(ms(601)));
        assert!(!repeat.due(ms(801)));
        assert!(repeat.due(ms(802)));
        assert!(!repeat.due(ms(802)));
        assert!(repeat.due(ms(1300)));
        assert!(repeat.due(ms(1300)));
        assert!(!repeat.due(ms(1300)));
    }
}
