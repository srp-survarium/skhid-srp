//! Timings from the game's side of the view queue. Draw requests can
//! coalesce, but none of the input or game calls ahead of them can.
#![forbid(unsafe_code)]

use super::{LOG, cost};
use crate::{
    Input, Movie, ViewId,
    screen::{
        metrics::Samples,
        response::{Kind, Pending, Through},
    },
};
use std::{
    cell::RefCell,
    collections::HashMap,
    io::Write,
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const WINDOW: usize = 128;

/// Count changed uploads to one texture. Identical frames already skip
/// the transfer and are excluded from both byte totals.
#[derive(Default)]
pub(crate) struct Transfers {
    count: usize,
    partial: usize,
    bytes: u64,
}

impl Transfers {
    pub fn record(&mut self, (width, height): (u32, u32), area: crate::render::Region) {
        if !cost::enabled() {
            return;
        }
        let total = u64::from(width) * u64::from(height) * 4;
        let bytes = ((area.right - area.left) * (area.bottom - area.top) * 4) as u64;
        self.bytes += bytes;
        self.count += 1;
        self.partial += usize::from(bytes < total);
        if self.count == WINDOW {
            if let Some(log) = LOG.as_ref()
                && let Ok(mut f) = log.try_lock()
            {
                let _ = writeln!(
                    f,
                    "Texture {width}x{height} {} partial of {WINDOW} updates, {} of {} bytes",
                    self.partial,
                    self.bytes,
                    total * WINDOW as u64
                );
            }
            *self = Self::default();
        }
    }
}

#[derive(Default)]
struct Times<const N: usize = WINDOW>(Samples<N>);

impl<const N: usize> Times<N> {
    /// Returns true at each window boundary, even if logging is busy.
    fn push(&mut self, duration: Duration, kind: Movie, metric: &str) -> bool {
        let Some(report) = self.0.push(duration) else {
            return false;
        };
        if let Some(log) = LOG.as_ref()
            && let Ok(mut f) = log.try_lock()
        {
            let _ = writeln!(
                f,
                "{kind:?} {metric} {N} samples, mean {} us, p50 {} us, p95 {} us, p99 {} us, peak {} us",
                report.mean.as_micros(),
                report.median.as_micros(),
                report.p95.as_micros(),
                report.p99.as_micros(),
                report.peak.as_micros()
            );
        }
        true
    }
}

#[derive(Default)]
struct Cadence {
    previous: Option<Instant>,
    intervals: Times,
}

impl Cadence {
    fn record(&mut self, movie: Movie, metric: &str) {
        let now = Instant::now();
        if let Some(previous) = self.previous.replace(now) {
            self.intervals.push(now - previous, movie, metric);
        }
    }
}

pub(super) fn displayed(movie: Movie) {
    if !cost::enabled() || movie == Movie::Cursor {
        return;
    }
    thread_local! {
        static DRAWS:RefCell<HashMap<Movie,Cadence>>=RefCell::default();
    }
    DRAWS.with_borrow_mut(|all| {
        all.entry(movie).or_default().record(movie, "draw interval");
    });
}

// In cursor mode the other views are still drawn by Scaleform. Time
// successive visits to their draw site without creating a Rust player or
// reading the target back. A reused movie address starts a fresh series.
static ORIGINAL: LazyLock<Mutex<HashMap<ViewId, (Movie, Cadence)>>> = LazyLock::new(Mutex::default);

pub(crate) fn original(id: ViewId, movie: Option<Movie>) {
    if cost::enabled()
        && let Ok(mut views) = ORIGINAL.lock()
    {
        if let Some(movie) = movie.filter(|movie| *movie != Movie::Cursor) {
            views.insert(id, (movie, Cadence::default()));
        } else {
            views.remove(&id);
        }
    }
}

pub(crate) fn original_draw(id: ViewId) {
    if cost::enabled()
        && let Ok(mut views) = ORIGINAL.try_lock()
        && let Some((movie, cadence)) = views.get_mut(&id)
    {
        cadence.record(*movie, "original interval");
    }
}

pub(crate) enum Sample {
    Draw(Instant),
    Advance(Arc<AtomicBool>),
    Input(Through),
}

#[derive(Default)]
struct Inputs {
    pending: Pending,
    motion: Times<32>,
    other: Times<16>,
    all: Times,
}

/// One marker per Advance, shared between the game and its worker.
/// Coalescing draws can discard older markers without ambiguity.
#[derive(Default)]
pub(crate) struct Freshness {
    latest: Option<(Instant, Arc<AtomicBool>)>,
    since_tick: Times,
    ready: usize,
    inputs: Option<Box<Inputs>>,
}

impl Freshness {
    pub fn input(&mut self, input: &Input) -> Option<Sample> {
        if !cost::enabled() {
            return None;
        }
        let inputs = self.inputs.get_or_insert_default();
        let kind = if input.is_movement() {
            Kind::Motion
        } else {
            Kind::Other
        };
        let sample = inputs.pending.sent(Instant::now(), kind);
        if sample.is_none() {
            super::TIMING_FULL.record();
        }
        sample.map(Sample::Input)
    }

    // Called after the GPU commands for the chosen layer have been
    // submitted. This excludes the swap chain and physical display.
    pub fn submitted(&mut self, movie: Movie, through: Through) {
        let Some(inputs) = self.inputs.as_deref_mut() else {
            return;
        };
        for (kind, elapsed) in inputs.pending.submitted(through, Instant::now()) {
            // Short windows show individual interactions. Retain the
            // combined window too so p99 has a rank below the peak.
            inputs.all.push(elapsed, movie, "any input to submission");
            match kind {
                Kind::Motion => inputs.motion.push(elapsed, movie, "motion to submission"),
                Kind::Other => inputs.other.push(elapsed, movie, "input to submission"),
            };
        }
    }

    pub fn draw() -> Option<Sample> {
        cost::enabled().then(|| Sample::Draw(Instant::now()))
    }

    pub fn advance(&mut self) -> Option<Sample> {
        if !cost::enabled() {
            return None;
        }
        let marker = Arc::new(AtomicBool::new(false));
        self.latest = Some((Instant::now(), marker.clone()));
        Some(Sample::Advance(marker))
    }

    /// Sample before asking for this frame, including an image left
    /// unchanged by a completed paint. The display never waits for it.
    pub fn display(&mut self, movie: Movie) {
        let Some((sent, done)) = &self.latest else {
            return;
        };
        self.ready += usize::from(done.load(Ordering::Acquire));
        if self
            .since_tick
            .push(sent.elapsed(), movie, "advance to draw")
        {
            if let Some(log) = LOG.as_ref()
                && let Ok(mut f) = log.try_lock()
            {
                let _ = writeln!(
                    f,
                    "{movie:?} latest advance ready {} of {WINDOW} draws",
                    self.ready
                );
            }
            self.ready = 0;
        }
    }
}

#[derive(Default)]
pub(crate) struct Requests {
    pending: Option<Instant>,
    advance: Option<Arc<AtomicBool>>,
    through: Through,
    queue: Times,
    completion: Times,
}

impl Requests {
    pub fn through(&self) -> Through {
        self.through
    }

    /// Time the oldest draw request answered by this batch. The queue
    /// includes any earlier commands applied before reaching it.
    pub fn receive(&mut self, sample: &Option<Sample>, movie: Movie) {
        match sample {
            Some(Sample::Draw(sent)) if self.pending.is_none() => {
                self.pending = Some(*sent);
                self.queue.push(sent.elapsed(), movie, "draw queue");
            }
            Some(Sample::Advance(marker)) => self.advance = Some(marker.clone()),
            Some(Sample::Input(through)) => self.through = *through,
            _ => (),
        }
    }

    pub fn finish(&mut self, movie: Movie) {
        if let Some(sent) = self.pending.take() {
            if let Some(marker) = self.advance.take() {
                marker.store(true, Ordering::Release);
            }
            self.completion
                .push(sent.elapsed(), movie, "draw completion");
        }
    }
}
