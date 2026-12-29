//! Fixed windows keep the profiler bounded on long sessions. Nearest
//! ranks match the standalone profile. Keep the slowest sample apart
//! from the 99th percentile so a single long frame stays visible.
#![forbid(unsafe_code)]

use std::time::Duration;

#[derive(Default)]
pub(crate) struct Samples<const N: usize>(Vec<Duration>);

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Report {
    pub mean: Duration,
    pub median: Duration,
    pub p95: Duration,
    pub p99: Duration,
    pub peak: Duration,
}

impl<const N: usize> Samples<N> {
    pub fn push(&mut self, elapsed: Duration) -> Option<Report> {
        const { assert!(N > 0 && N <= u32::MAX as usize / 100) }
        self.0.push(elapsed);
        if self.0.len() < N {
            return None;
        }
        self.0.sort_unstable();
        let rank = |percent: usize| self.0[(N * percent).div_ceil(100) - 1];
        let report = Report {
            mean: self.0.iter().sum::<Duration>() / N as u32,
            median: rank(50),
            p95: rank(95),
            p99: rank(99),
            peak: self.0[N - 1],
        };
        self.0.clear();
        Some(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Duration as D;

    #[test]
    fn report_once_per_window_and_distinguish_tail_from_peak() {
        let mut window = Samples::<128>::default();
        for n in (1..=127).rev() {
            assert!(window.push(D::from_micros(n)).is_none());
        }
        let sample = window.push(D::from_micros(128)).unwrap();
        assert_eq!(sample.mean, D::from_nanos(64_500));
        assert_eq!(sample.median, D::from_micros(64));
        assert_eq!(sample.p95, D::from_micros(122));
        assert_eq!(sample.p99, D::from_micros(127));
        assert_eq!(sample.peak, D::from_micros(128));
        for _ in 1..128 {
            assert!(window.push(D::ZERO).is_none());
        }
        assert_eq!(window.push(D::ZERO).unwrap().peak, D::ZERO);
    }
}
