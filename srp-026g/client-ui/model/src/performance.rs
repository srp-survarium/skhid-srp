//! Patch 285 reports one second at a time. Keep that second together
//! when the graph scrolls, including its limit and its worst frame.
#![forbid(unsafe_code)]

use std::collections::VecDeque;
use std::num::NonZeroU32;

pub const SECONDS: usize = 60;

/// Codes from client-patches' perf_readout::Limit::hud. New codes from
/// the game have the same treatment as an unidentified bottleneck.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Limit {
    FrameCap,
    VideoMemory,
    Gpu,
    GpuOrVsync,
    GameThread,
    RenderThread,
    Unknown,
    Vsync,
    Outside,
}

impl From<u32> for Limit {
    fn from(code: u32) -> Self {
        match code {
            1 => Self::FrameCap,
            2 => Self::VideoMemory,
            3 => Self::Gpu,
            4 => Self::GpuOrVsync,
            5 => Self::GameThread,
            6 => Self::RenderThread,
            8 => Self::Vsync,
            9 => Self::Outside,
            _ => Self::Unknown,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sample {
    pub fps: u32,
    pub worst_ms: u32,
    pub limit: Limit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct VideoMemory {
    pub used_mib: u32,
    pub budget_mib: NonZeroU32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reading {
    pub sample: Sample,
    pub frame_tenths: u32,
    pub render: u32,
    pub game: u32,
    pub gpu_wait: u32,
    pub present: u32,
    pub memory: Option<VideoMemory>,
}

impl Reading {
    /// An empty packet switches the overlay off. No video memory line
    /// is shown when the OS did not report a budget.
    pub fn parse(words: &[u32]) -> Option<Self> {
        let &[
            fps,
            frame_tenths,
            worst_ms,
            render,
            game,
            gpu_wait,
            present,
            code,
            ref tail @ ..,
        ] = words
        else {
            return None;
        };
        let memory = match tail {
            &[used_mib, budget, ..] => NonZeroU32::new(budget).map(|budget_mib| VideoMemory {
                used_mib,
                budget_mib,
            }),
            _ => None,
        };
        Some(Self {
            sample: Sample {
                fps,
                worst_ms,
                limit: code.into(),
            },
            frame_tenths,
            render,
            game,
            gpu_wait,
            present,
            memory,
        })
    }
}

/// A snapshot for drawing. No widget borrow can span a localization
/// callback or other reentrant operation.
pub struct Chart {
    pub live: Reading,
    pub worst: Sample,
    pub bars: Vec<Sample>,
}

/// The last seconds, the newest at the end. Empty while the readout is off.
#[derive(Default)]
pub struct History(VecDeque<Sample>);

impl History {
    /// Another second and what to draw then, or the readout goes off.
    pub fn update(&mut self, reading: Option<Reading>) -> Option<Chart> {
        let Some(live) = reading else {
            self.0.clear();
            return None;
        };
        if self.0.len() == SECONDS {
            self.0.pop_front();
        }
        self.0.push_back(live.sample);
        // Oldest to newest. max_by_key takes the newest on a tie.
        let worst = self
            .0
            .iter()
            .max_by_key(|s| s.worst_ms)
            .copied()
            .unwrap_or(live.sample);
        Some(Chart {
            live,
            worst,
            bars: self.0.iter().copied().collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_known_budget_adds_the_memory_row() {
        let mut words = [60, 167, 32, 1, 2, 3, 4, 0, 2970, 4096];
        assert_eq!(Reading::parse(&[]), None);
        assert_eq!(Reading::parse(&words[..7]), None);
        assert_eq!(Reading::parse(&words[..8]).unwrap().memory, None);
        assert_eq!(Reading::parse(&words[..9]).unwrap().memory, None);
        let sample = Reading::parse(&words).unwrap();
        assert_eq!(sample.sample.limit, Limit::Unknown);
        let memory = sample.memory.unwrap();
        assert_eq!((memory.used_mib, memory.budget_mib.get()), (2970, 4096));
        words[9] = 0;
        assert_eq!(Reading::parse(&words).unwrap().memory, None);
    }

    #[test]
    fn newest_tie_and_the_sixtieth_second_survive_until_they_roll_off() {
        let a = Reading::parse(&[38, 263, 85, 40, 99, 2, 1, 5]).unwrap();
        let b = Reading::parse(&[42, 238, 85, 40, 50, 45, 1, 3]).unwrap();
        let c = Reading::parse(&[150, 67, 12, 48, 60, 3, 70, 9]).unwrap();
        let mut history = History::default();
        assert_eq!(history.update(Some(a)).unwrap().worst, a.sample);
        assert_eq!(history.update(Some(b)).unwrap().worst, b.sample);
        for _ in 1..SECONDS {
            assert_eq!(history.update(Some(c)).unwrap().worst, b.sample);
        }
        let next = history.update(Some(c)).unwrap();
        assert_eq!(next.bars.len(), SECONDS);
        assert_eq!(next.worst, c.sample);
        history.update(Some(a));
        assert!(history.update(None).is_none());
        let next = history.update(Some(c)).unwrap();
        assert_eq!(next.bars, [c.sample]);
        assert_eq!(next.worst, c.sample);
    }
}
