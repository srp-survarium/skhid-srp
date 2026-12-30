//! Match each profiled input to the first submitted image that includes
//! it. A paint may absorb many events and reuse the exact same pixels.
//! Keep no keys, coordinates or text. Both ends live inside the game.
#![forbid(unsafe_code)]

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

/// Number of sampled inputs applied to this movie, independent of the
/// number of frames painted, uploaded or submitted to D3D.
#[derive(Clone, Copy, Default, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Through(u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    Motion,
    Other,
}

const CAPACITY: usize = 1024;

#[derive(Default)]
pub(crate) struct Pending {
    last: Through,
    queue: VecDeque<(Through, Instant, Kind)>,
}

impl Pending {
    // A hidden window might never paint. Drop only the sample when
    // profiling is full. The game must still receive the input.
    pub(crate) fn sent(&mut self, now: Instant, kind: Kind) -> Option<Through> {
        if self.queue.len() == CAPACITY {
            return None;
        }
        self.last = Through(self.last.0.checked_add(1)?);
        self.queue.push_back((self.last, now, kind));
        Some(self.last)
    }

    pub(crate) fn submitted(
        &mut self,
        through: Through,
        now: Instant,
    ) -> impl Iterator<Item = (Kind, Duration)> + '_ {
        let count = self.queue.partition_point(|(id, ..)| *id <= through);
        self.queue
            .drain(..count)
            .map(move |(_, start, kind)| (kind, now.saturating_duration_since(start)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::*;

    #[test]
    fn only_a_submitted_paint_answers_inputs_and_each_only_once() {
        let mut pending = Pending::default();
        let start = Instant::now();
        let tick = Duration::from_millis(3);
        let first = pending.sent(start, Motion).unwrap();
        let second = pending.sent(start + tick, Other).unwrap();
        let third = pending.sent(start + 2 * tick, Motion).unwrap();
        assert_eq!(
            pending.submitted(Through::default(), start + tick).count(),
            0
        );
        // The intermediate image was skipped. The new one includes
        // both earlier inputs but was painted before the third.
        assert_eq!(
            pending
                .submitted(second, start + 3 * tick)
                .collect::<Vec<_>>(),
            [(Motion, 3 * tick), (Other, 2 * tick)]
        );
        assert_eq!(pending.submitted(second, start + 4 * tick).count(), 0);
        assert_eq!(pending.submitted(first, start + 4 * tick).count(), 0);
        assert_eq!(
            pending.submitted(third, start + 5 * tick).next(),
            Some((Motion, 3 * tick))
        );
    }

    #[test]
    fn a_hidden_view_cannot_grow_the_profile_queue_forever() {
        let mut pending = Pending::default();
        let now = Instant::now();
        for _ in 0..CAPACITY {
            pending.sent(now, Motion).unwrap();
        }
        assert!(pending.sent(now, Other).is_none());
        assert_eq!(pending.submitted(pending.last, now).count(), CAPACITY);
        assert!(pending.sent(now, Other).is_some());
    }
}
