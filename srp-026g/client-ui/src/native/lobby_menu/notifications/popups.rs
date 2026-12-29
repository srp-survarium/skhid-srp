//! The lines that come up by themselves. The newest stands at the bottom
//! and pushes the ones before it up. Each goes when its time has run out, at
//! its cross, or with all others at a press elsewhere.
use super::notice::LineId;
use std::time::Duration;

/// A popup fades in this long after it came, and for so long. Its time runs
/// from its coming.
pub(crate) const FADES_IN_AFTER: Duration = Duration::from_millis(500);
pub(crate) const FADES_IN: Duration = Duration::from_millis(200);
pub(crate) const FADES_OUT: Duration = Duration::from_millis(500);

/// How high the popups that stay may stand together, in the lobby's units.
pub(crate) const ROOM: f64 = 1020.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Life {
    /// It came then: it fades in, and stays.
    Here { since: Duration },
    /// It fades out from then on, and is gone. The others close up at once.
    Going { since: Duration },
}

#[derive(Clone, Copy, Debug)]
struct Popup {
    line: LineId,
    stays: Duration,
    life: Life,
}

/// A match's results lie over the popups. No time runs under them.
#[derive(Clone, Copy, Debug)]
enum Results {
    Open,
    /// Every popup there then has its whole time again.
    Closed {
        since: Duration,
    },
}

#[derive(Debug)]
pub(super) struct Popups {
    /// The oldest first.
    list: Vec<Popup>,
    results: Results,
}

impl Popups {
    pub fn new() -> Self {
        Self {
            list: Vec::new(),
            results: Results::Closed {
                since: Duration::ZERO,
            },
        }
    }

    pub fn come(&mut self, line: LineId, stays: Duration, now: Duration) {
        let life = Life::Here { since: now };
        self.list.push(Popup { line, stays, life });
    }

    pub fn results_opened(&mut self) {
        self.results = Results::Open;
    }

    pub fn results_closed(&mut self, now: Duration) {
        if let Results::Open = self.results {
            self.results = Results::Closed { since: now };
        }
    }

    pub fn clock(&mut self, now: Duration) {
        self.list.retain(|popup| match popup.life {
            Life::Here { .. } => true,
            Life::Going { since } => now <= since + FADES_OUT,
        });
        if let Results::Closed { since: closed } = self.results {
            let ran_out = |popup: &Popup, came: Duration| now > came.max(closed) + popup.stays;
            self.retire(ran_out, now);
        }
    }

    /// Of those that are here, the ones meant go. Each is asked for with the
    /// time it came.
    fn retire(&mut self, is_meant: impl Fn(&Popup, Duration) -> bool, now: Duration) {
        for popup in &mut self.list {
            if let Life::Here { since } = popup.life
                && is_meant(popup, since)
            {
                popup.life = Life::Going { since: now };
            }
        }
    }

    pub fn dismiss(&mut self, line: LineId, now: Duration) {
        self.retire(|popup, _| popup.line == line, now);
    }

    /// The results are looked at first: a press on them leaves the popups.
    pub fn pressed_elsewhere(&mut self, now: Duration) {
        if let Results::Closed { .. } = self.results {
            self.retire(|_, _| true, now);
        }
    }

    /// The oldest makes room.
    pub fn crowded(&mut self, now: Duration) {
        let mut here = self.list.iter_mut();
        if let Some(oldest) = here.find(|popup| matches!(popup.life, Life::Here { .. })) {
            oldest.life = Life::Going { since: now };
        }
    }

    /// History has their lines. Those on their way out go on.
    pub fn history_opened(&mut self) {
        self.list
            .retain(|popup| matches!(popup.life, Life::Going { .. }));
    }

    pub fn iter(&self) -> impl Iterator<Item = (LineId, Life)> {
        self.list.iter().map(|popup| (popup.line, popup.life))
    }
}
