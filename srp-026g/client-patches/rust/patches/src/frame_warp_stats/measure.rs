//! Patch 422's measure (docs/notes/frame-warp.md, "Measure"): each logic
//! frame's poll of the mouse paired with its frame's Present by the frame's
//! number (`by_frame`, the frame warp's one pairing: the frame the logic
//! ticked as n is the one the render ends as n; the render presents it
//! before it ends it), and every WINDOW frames the spans' statistics.

use crate::by_frame::{ByFrame, Frame};
use crate::low_latency::{Moment, Span};
use crate::vostok::clock::divide;

/// The frames a report counts.
pub const WINDOW: u32 = 1000;

/// The histograms' bins a second: each 0.1 ms.
const BINS_PER_SECOND: u64 = 10_000;

/// The bins: to 204.8 ms, the last one also every longer span.
const BINS: usize = 2048;

/// The counter's rate, and a bin in its ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scale {
    second: u64,
    bin: u32,
}

impl Scale {
    /// `second`: QueryPerformanceFrequency's ticks.
    pub fn of(second: u64) -> Scale {
        let bin = u32::try_from(divide(second, BINS_PER_SECOND)).unwrap_or(u32::MAX).max(1);
        Scale { second: second.max(1), bin }
    }

    fn micros(self, ticks: u64) -> u32 {
        u32::try_from(divide(ticks.saturating_mul(1000 * 1000), self.second)).unwrap_or(u32::MAX)
    }

    /// A gap between two Presents this long is a pause (a load, the game
    /// put away), no picture's time on screen: a second.
    fn pause(self) -> Span {
        Span(self.second)
    }
}

/// What a poll saw of the buttons, by the game's own two states of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buttons {
    /// None went down: each held now was held at the poll before too.
    Same,
    /// One went down: held now, up at the poll before.
    Pressed,
}

impl Buttons {
    /// `held` and `before`: a bit each, this poll's and the poll before's.
    pub fn of(held: u8, before: u8) -> Buttons {
        match held & !before {
            0 => Buttons::Same,
            _ => Buttons::Pressed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The logic thread's poll of the mouse during the tick of `frame`.
    Polled { frame: Frame, at: Moment, buttons: Buttons },
    /// The frame warp (patch 420) drew the picture turned to the stream's
    /// reading of this moment (its mark's stamp), before its Present.
    Turned { reading: Moment },
    /// A Present of the game's swap chain called (the last of the Present's
    /// chain), for `frame`: the one after the render's last ended frame.
    PresentCalled { frame: Frame, at: Moment },
    /// renderer::render's Present returned (not with the device removed).
    PresentReturned(Moment),
    /// renderer::render's wait for the GPU returned (r_gpu_sync): the frame
    /// it presented before this one is drawn.
    GpuWaited(Moment),
}

/// A frame's poll of the mouse, until the render presents the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Poll {
    /// The poll's moment (the newest, if the tick polled again).
    at: Moment,
    /// The moment of the poll that saw a button go down, if one did.
    press: Option<Moment>,
}

/// The render thread's Present, from its call to its return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Picture {
    /// No Present called since renderer::render's last one returned.
    None,
    /// `reading`: the moment of the mouse reading the frame warp turned the
    /// picture to, when it did.
    Called { frame: Frame, at: Moment, reading: Option<Moment> },
}

/// renderer::render's last Present that returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Presented {
    called: Moment,
    /// Its frame's poll, when the logic polled for it.
    poll: Option<Moment>,
}

/// The spans of a window, in 0.1 ms bins (`N` of them: the last also every
/// longer span). The frame warp's pictures keep theirs in fewer (patch 420).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Histogram<const N: usize = BINS> {
    bins: [u16; N],
    count: u32,
    sum: u64,
    worst: u64,
}

/// A histogram's numbers, in microseconds; the median and the 99th
/// percentile the upper edge of their bin (at most the worst).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub count: u32,
    pub mean: u32,
    pub median: u32,
    pub p99: u32,
    pub worst: u32,
}

impl<const N: usize> Histogram<N> {
    pub(crate) const EMPTY: Self = Histogram { bins: [0; N], count: 0, sum: 0, worst: 0 };

    pub(crate) fn add(&mut self, span: Span, scale: Scale) {
        let bin = (u32::try_from(span.0).unwrap_or(u32::MAX) / scale.bin) as usize;
        let slot = &mut self.bins[bin.min(N - 1)];
        *slot = slot.saturating_add(1);
        self.count += 1;
        self.sum = self.sum.saturating_add(span.0);
        self.worst = self.worst.max(span.0);
    }

    pub(crate) fn summary(&self, scale: Scale) -> Option<Summary> {
        if self.count == 0 {
            return None;
        }
        let worst = scale.micros(self.worst);
        // the ranks (from 1) of the median and the 99th percentile
        let (half, high) = (self.count.div_ceil(2), self.count - self.count / 100);
        let (mut seen, mut median, mut p99) = (0u32, None, None);
        for (bin, &n) in self.bins.iter().enumerate() {
            seen += u32::from(n);
            // the last bin has no upper edge but the worst
            let edge = || {
                if bin == N - 1 { worst } else { scale.micros(u64::from(scale.bin) * (bin as u64 + 1)).min(worst) }
            };
            if median.is_none() && seen >= half {
                median = Some(edge());
            }
            if seen >= high {
                p99 = Some(edge());
                break;
            }
        }
        Some(Summary {
            count: self.count,
            mean: scale.micros(divide(self.sum, u64::from(self.count))),
            median: median.unwrap_or(worst),
            p99: p99.unwrap_or(worst),
            worst,
        })
    }
}

/// The presses of a window: from the poll that saw a button go down to the
/// Present called for its frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Clicks {
    count: u32,
    sum: u64,
    worst: u64,
}

/// The clicks' numbers, in microseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClickSummary {
    pub count: u32,
    pub mean: u32,
    pub worst: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Window {
    /// renderer::render's Presents that returned, and of them those whose
    /// frame had no poll of the mouse.
    frames: u32,
    unpaired: u32,
    /// From a Present called to the next.
    shown: Histogram,
    /// From the frame's poll to its Present called, and to its return.
    called: Histogram,
    returned: Histogram,
    /// From the frame's poll to the next frame's wait for the GPU.
    drawn: Histogram,
    /// From the mouse reading a turned picture showed to its Present called.
    turned: Histogram,
    clicks: Clicks,
}

impl Window {
    const EMPTY: Window = Window {
        frames: 0,
        unpaired: 0,
        shown: Histogram::EMPTY,
        called: Histogram::EMPTY,
        returned: Histogram::EMPTY,
        drawn: Histogram::EMPTY,
        turned: Histogram::EMPTY,
        clicks: Clicks { count: 0, sum: 0, worst: 0 },
    };

    fn report(&self, scale: Scale) -> Report {
        let clicks = (self.clicks.count > 0).then(|| ClickSummary {
            count: self.clicks.count,
            mean: scale.micros(divide(self.clicks.sum, u64::from(self.clicks.count))),
            worst: scale.micros(self.clicks.worst),
        });
        Report {
            frames: self.frames,
            unpaired: self.unpaired,
            shown: self.shown.summary(scale),
            called: self.called.summary(scale),
            returned: self.returned.summary(scale),
            drawn: self.drawn.summary(scale),
            turned: self.turned.summary(scale),
            clicks,
        }
    }
}

/// A window's line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub frames: u32,
    pub unpaired: u32,
    /// A picture's time on screen: from its Present called to the next's.
    pub shown: Option<Summary>,
    /// Poll to Present called.
    pub called: Option<Summary>,
    /// Poll to Present returned.
    pub returned: Option<Summary>,
    /// Poll to the GPU done with the frame, at the latest.
    pub drawn: Option<Summary>,
    /// The turned pictures' mouse reading to their Present called (the frame
    /// warp's pictures; none while it is off or turned none).
    pub turned: Option<Summary>,
    /// None with no click.
    pub clicks: Option<ClickSummary>,
}

/// The measure while it runs: owned by its gate's lock, the logic thread's
/// polls in, the render thread's Presents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Collecting {
    scale: Scale,
    /// The polls of frames not presented yet, by their number.
    polls: ByFrame<Poll>,
    /// The reading of the picture the frame warp drew, until its Present is
    /// called.
    turned: Option<Moment>,
    picture: Picture,
    last: Option<Presented>,
    /// The poll of the frame presented before the last: the next wait for
    /// the GPU says when that frame was drawn.
    drawing: Option<Moment>,
    window: Window,
}

impl Collecting {
    pub fn new(scale: Scale) -> Collecting {
        Collecting {
            scale,
            polls: ByFrame::EMPTY,
            turned: None,
            picture: Picture::None,
            last: None,
            drawing: None,
            window: Window::EMPTY,
        }
    }

    /// The transition: the measure after `event`, and a full window's report.
    pub fn step(&mut self, event: Event) -> Option<Report> {
        match event {
            Event::Polled { frame, at, buttons } => {
                let press = match buttons {
                    Buttons::Pressed => Some(at),
                    Buttons::Same => None,
                };
                self.polls.update(frame, |earlier| Poll { at, press: earlier.and_then(|poll| poll.press).or(press) });
                None
            }
            Event::Turned { reading } => {
                self.turned = Some(reading);
                None
            }
            Event::PresentCalled { frame, at } => {
                self.picture = Picture::Called { frame, at, reading: self.turned.take() };
                None
            }
            Event::PresentReturned(returned) => {
                let Picture::Called { frame, at: called, reading } = self.picture else { return None };
                self.picture = Picture::None;
                if let Some(reading) = reading {
                    self.window.turned.add(called.since(reading), self.scale);
                }
                self.presented(frame, called, returned)
            }
            Event::GpuWaited(at) => {
                if let Some(poll) = self.drawing.take() {
                    self.window.drawn.add(at.since(poll), self.scale);
                }
                None
            }
        }
    }

    fn presented(&mut self, frame: Frame, called: Moment, returned: Moment) -> Option<Report> {
        let scale = self.scale;
        let window = &mut self.window;
        window.frames += 1;
        if let Some(last) = self.last {
            let gap = called.since(last.called);
            if gap < scale.pause() {
                window.shown.add(gap, scale);
            }
        }
        let poll = self.polls.take(frame);
        match poll {
            Some(poll) => {
                window.called.add(called.since(poll.at), scale);
                window.returned.add(returned.since(poll.at), scale);
                if let Some(press) = poll.press {
                    let span = called.since(press);
                    window.clicks.count += 1;
                    window.clicks.sum = window.clicks.sum.saturating_add(span.0);
                    window.clicks.worst = window.clicks.worst.max(span.0);
                }
            }
            None => window.unpaired += 1,
        }
        self.drawing = self.last.and_then(|last| last.poll);
        self.last = Some(Presented { called, poll: poll.map(|poll| poll.at) });
        if window.frames < WINDOW {
            return None;
        }
        let report = window.report(scale);
        *window = Window::EMPTY;
        Some(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1 tick = 1 us: a millisecond is 1000.
    const MS: u64 = 1000;

    fn scale() -> Scale {
        Scale::of(1_000_000)
    }

    fn polled(frame: u32, at: u64, buttons: Buttons) -> Event {
        Event::Polled { frame: Frame(frame), at: Moment(at), buttons }
    }

    /// A frame presented: Present called at `called`, returned `took` later,
    /// then the wait for the GPU at `waited`.
    fn present(c: &mut Collecting, frame: u32, called: u64, took: u64, waited: u64) -> Option<Report> {
        assert_eq!(c.step(Event::PresentCalled { frame: Frame(frame), at: Moment(called) }), None);
        let report = c.step(Event::PresentReturned(Moment(called + took)));
        assert_eq!(c.step(Event::GpuWaited(Moment(waited))), None);
        report
    }

    #[test]
    fn a_poll_is_paired_with_its_frames_present() {
        let mut c = Collecting::new(scale());
        // the logic polls frames 7 and 8 before the render presents 7 (the lead of one)
        c.step(polled(7, 10 * MS, Buttons::Same));
        c.step(polled(8, 26 * MS, Buttons::Same));
        present(&mut c, 7, 30 * MS, 2 * MS, 33 * MS);
        present(&mut c, 8, 47 * MS, MS, 60 * MS);
        // a frame the logic never polled for (no game tick)
        present(&mut c, 9, 64 * MS, MS, 70 * MS);
        let w = c.window;
        assert_eq!((w.frames, w.unpaired), (3, 1));
        assert_eq!((w.called.count, w.called.sum, w.called.worst), (2, 20 * MS + 21 * MS, 21 * MS));
        assert_eq!(w.returned.sum, 22 * MS + 22 * MS);
        // frame 7 drawn by the wait after 8's Present, 8 by the one after 9's
        assert_eq!((w.drawn.count, w.drawn.sum), (2, 50 * MS + 44 * MS));
        assert_eq!((w.shown.count, w.shown.sum), (2, 17 * MS + 17 * MS));
    }

    #[test]
    fn only_the_present_that_returned_counts() {
        let mut c = Collecting::new(scale());
        c.step(polled(3, 0, Buttons::Same));
        // a loading screen's Present (never renderer::render's), then the renderer's
        c.step(Event::PresentCalled { frame: Frame(3), at: Moment(5 * MS) });
        present(&mut c, 3, 9 * MS, MS, 10 * MS);
        // a return with no Present called seen counts nothing
        assert_eq!(c.step(Event::PresentReturned(Moment(20 * MS))), None);
        assert_eq!((c.window.frames, c.window.called.sum), (1, 9 * MS));
    }

    #[test]
    fn a_pause_is_no_pictures_time() {
        let mut c = Collecting::new(scale());
        present(&mut c, 1, 0, MS, MS);
        present(&mut c, 2, 16 * MS, MS, 17 * MS);
        present(&mut c, 3, 3000 * MS, MS, 3001 * MS);
        assert_eq!((c.window.shown.count, c.window.shown.worst), (1, 16 * MS));
    }

    #[test]
    fn a_click_is_timed_from_the_poll_that_saw_it() {
        assert_eq!(Buttons::of(0b01, 0b00), Buttons::Pressed);
        assert_eq!(Buttons::of(0b01, 0b01), Buttons::Same);
        assert_eq!(Buttons::of(0b00, 0b01), Buttons::Same);
        assert_eq!(Buttons::of(0b11, 0b01), Buttons::Pressed);
        let mut c = Collecting::new(scale());
        c.step(polled(4, 10 * MS, Buttons::Pressed));
        // the same frame polled again: the newest poll for the frame, the press kept at its own
        c.step(polled(4, 12 * MS, Buttons::Same));
        c.step(polled(5, 30 * MS, Buttons::Same));
        present(&mut c, 4, 40 * MS, MS, 41 * MS);
        present(&mut c, 5, 56 * MS, MS, 57 * MS);
        let w = c.window;
        assert_eq!((w.clicks.count, w.clicks.sum, w.clicks.worst), (1, 30 * MS, 30 * MS));
        assert_eq!(w.called.sum, 28 * MS + 26 * MS);
        // an earlier frame's slot is not this frame's: frame 8 in 4's slot
        c.step(polled(8, 60 * MS, Buttons::Pressed));
        c.step(polled(12, 70 * MS, Buttons::Same));
        present(&mut c, 12, 80 * MS, MS, 81 * MS);
        assert_eq!(c.window.clicks.count, 1);
    }

    #[test]
    fn percentiles_are_their_bins_upper_edges() {
        let mut h = Histogram::<BINS>::EMPTY;
        // 1000 spans: 1.00, 1.01, ... 10.99 ms
        for i in 0..1000u64 {
            h.add(Span(MS + i * 10), scale());
        }
        let s = h.summary(scale()).unwrap();
        assert_eq!((s.count, s.mean, s.worst), (1000, 5995, 10_990));
        // the 500th is 5.99 ms (bin 5.9..6.0), the 990th 10.89 (bin 10.8..10.9)
        assert_eq!((s.median, s.p99), (6000, 10_900));
        // one span past the bins: the last bin, the worst exact
        let mut h = Histogram::<BINS>::EMPTY;
        h.add(Span(900 * MS), scale());
        let s = h.summary(scale()).unwrap();
        assert_eq!((s.median, s.p99, s.worst), (900_000, 900_000, 900_000));
        assert_eq!(Histogram::<BINS>::EMPTY.summary(scale()), None);
        // a counter of another rate: the same spans in its ticks
        let ticks = Scale::of(3_579_545);
        let mut h = Histogram::<BINS>::EMPTY;
        h.add(Span(3_579_545 / 100), ticks);
        let s = h.summary(ticks).unwrap();
        assert_eq!((s.mean, s.median, s.worst), (9999, 9999, 9999));
    }

    #[test]
    fn a_window_reports_then_starts_again() {
        let mut c = Collecting::new(scale());
        let mut reports = 0;
        for f in 0..2 * WINDOW + 5 {
            let at = u64::from(f) * 16 * MS;
            c.step(polled(f, at, if f % 100 == 0 { Buttons::Pressed } else { Buttons::Same }));
            if let Some(report) = present(&mut c, f, at + 20 * MS, 3 * MS, at + 30 * MS) {
                reports += 1;
                assert_eq!((report.frames, report.unpaired), (WINDOW, 0));
                let called = report.called.unwrap();
                assert_eq!((called.count, called.mean, called.median, called.p99, called.worst),
                           (WINDOW, 20_000, 20_000, 20_000, 20_000));
                assert_eq!(report.returned.unwrap().mean, 23_000);
                assert_eq!(report.shown.unwrap().median, 16_000);
                assert_eq!(report.clicks, Some(ClickSummary { count: 10, mean: 20_000, worst: 20_000 }));
                // the poll before the last to this frame's wait: 16 + 30 ms
                assert_eq!(report.drawn.unwrap().worst, 46_000);
            }
        }
        assert_eq!((reports, c.window.frames), (2, 5));
    }

    /// A turned picture's reading is timed to its own Present called; an
    /// unturned one (and a loading screen's Present) counts none.
    #[test]
    fn a_turned_pictures_reading_is_timed_to_its_present() {
        let mut c = Collecting::new(scale());
        c.step(polled(1, 0, Buttons::Same));
        c.step(Event::Turned { reading: Moment(9 * MS) });
        present(&mut c, 1, 10 * MS, MS, 11 * MS);
        present(&mut c, 2, 26 * MS, MS, 27 * MS);
        c.step(Event::Turned { reading: Moment(41 * MS + 500) });
        present(&mut c, 3, 42 * MS, MS, 43 * MS);
        let w = c.window;
        assert_eq!((w.turned.count, w.turned.sum, w.turned.worst), (2, MS + MS / 2, MS));
        assert_eq!(w.report(scale()).turned.map(|s| (s.count, s.mean)), Some((2, 750)));
        assert_eq!(Window::EMPTY.report(scale()).turned, None);
    }

    #[test]
    fn frame_numbers_wrap() {
        let mut c = Collecting::new(scale());
        c.step(polled(u32::MAX, 0, Buttons::Same));
        c.step(polled(0, 10 * MS, Buttons::Same));
        present(&mut c, u32::MAX, 20 * MS, MS, 21 * MS);
        present(&mut c, 0, 36 * MS, MS, 37 * MS);
        assert_eq!((c.window.unpaired, c.window.called.sum), (0, 20 * MS + 26 * MS));
    }
}
