//! Patch 428. HDR is chosen on launch. Render to FP16 only when the
//! display, swap chain, compiler and both draws succeeded. The interface
//! draws between the two passes, at the selected paper white.
//!
//! The output owns one pair of command lists at a time. Resize first
//! gives up both references to the buffers. The monitor can change even
//! when the buffers do not, so refresh its description during play.

#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, Lock, NoExit, Thread, ThreadBound};
use crate::vostok::hdr::{Id, Output, Passes, Peak};
use crate::vostok::log::{line, Piece::Text};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum White {
    Low,
    Standard,
    High,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Choice {
    Off,
    On(White),
}

impl White {
    fn nits(self) -> f32 {
        match self {
            Self::Low => 100.,
            Self::Standard => 200.,
            Self::High => 300.,
        }
    }

    fn expansion(self, peak: Peak) -> Option<(Expansion, [f32; 4])> {
        let scale = Expansion::for_peak(self, peak.nits())?;
        let amount = scale.amount();
        Some((scale, [self.nits() / 80., peak.nits() / 80., amount, 1. / amount]))
    }

    /// One scRGB unit is reference white on an SDR desktop. With no
    /// scene expansion, the final pass only has display codes to decode.
    fn flat(self, display: Option<Peak>) -> [f32; 4] {
        let paper = display.map_or(1., |peak| self.nits().min(peak.nits()) / 80.);
        [paper, paper, 0., 0.]
    }
}

/// The extra encoded range that fits above paper white. Between 1 and
/// 2 there are exactly 1024 FP16 steps. Use whole steps so white reaches
/// the panel peak even on a display with very little extra range.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Expansion(core::num::NonZeroU16);

impl Expansion {
    fn for_peak(white: White, peak: f32) -> Option<Self> {
        if peak <= white.nits() { return None }
        let extra = (peak / white.nits() - 1.).min(1.);
        let steps = ((extra * 1024. + 0.5) as u16).max(1);
        core::num::NonZeroU16::new(steps).map(Self)
    }

    fn amount(self) -> f32 {
        f32::from(self.0.get()) / 1024.
    }
}

struct Monitor {
    id: Id,
    panel: Option<Peak>,
    until_refresh: u8,
}

impl Monitor {
    fn new(id: Id, panel: Option<Peak>) -> Self {
        Self { id, panel, until_refresh: 0 }
    }

    fn presented(&mut self, output: &Output<'_>) {
        if self.until_refresh == 0 {
            self.panel = output.panel();
            self.until_refresh = 119;
        } else {
            self.until_refresh -= 1;
        }
    }
}

/// Which transfer is in the scRGB buffer before the final linearization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Image {
    Encoded,
    Expanded(Expansion),
}

enum Session {
    Closed,
    Sdr(Monitor),
    Active {
        monitor: Monitor,
        passes: ThreadBound<Passes>,
        white: White,
        image: Image,
    },
    Resizing { id: Id, white: White },
}

impl Session {
    fn active(thread: &Thread, monitor: Monitor, passes: Passes, white: White) -> Self {
        Self::Active { monitor, passes: ThreadBound::new(thread, passes), white, image: Image::Encoded }
    }

    fn id(&self) -> Option<Id> {
        match self {
            Self::Closed => None,
            Self::Sdr(monitor) | Self::Active { monitor, .. } => Some(monitor.id),
            Self::Resizing { id, .. } => Some(*id),
        }
    }

    fn targets(&mut self, thread: &Thread, output: Output<'_>) {
        let owner = output.id();
        if self.id().is_some_and(|id| id != owner) { return }
        match self {
            Self::Active { .. } => {} // already recorded at initial creation
            Self::Closed | Self::Sdr(_) => {
                *self = Self::Sdr(Monitor::new(owner, output.panel()));
            }
            Self::Resizing { white, .. } => {
                let monitor = Monitor::new(owner, output.panel());
                *self = match output.rebuild() {
                    Some(passes) => Self::active(thread, monitor, passes, *white),
                    None => Self::Sdr(monitor),
                };
            }
        }
    }

    fn release(&mut self, id: Id) {
        if self.id() == Some(id)
            && let Self::Active { white, .. } = self
        {
            *self = Self::Resizing { id, white: *white };
        }
    }

    fn scene(&mut self, thread: &Thread, output: Output<'_>) {
        if let Self::Active { monitor, passes, white, image } = self
            && matches!(image, Image::Encoded) && monitor.id == output.id()
            && let Some(peak) = monitor.panel
            && let Some((expansion, levels)) = white.expansion(peak)
            && let Some(passes) = passes.get(thread)
            && output.expand(passes, levels)
        {
            *image = Image::Expanded(expansion);
        }
    }

    fn present(&mut self, thread: &Thread, output: Output<'_>) {
        if self.id() != Some(output.id()) { return }
        match self {
            Self::Active { monitor, passes, white, image } => {
                if let Some(passes) = passes.get(thread) {
                    // The scene and output lists share the same constant
                    // buffer. Update it here only for a frame that skipped
                    // the first pass, for example on an SDR desktop.
                    let update = match *image {
                        Image::Expanded(_) => None,
                        Image::Encoded => Some(white.flat(monitor.panel)),
                    };
                    output.finish(passes, update);
                }
                *image = Image::Encoded;
                monitor.presented(&output);
            }
            Self::Sdr(monitor) => monitor.presented(&output),
            Self::Resizing { .. } | Self::Closed => {}
        }
    }
}

static DISPLAY: Lock<Session> = Lock::new(Session::Closed);

/// None means the monitor does not report HDR. The movie then hides
/// the row. The launch setting is retained across monitor changes.
pub(crate) fn offered(thread: &Thread) -> Option<Choice> {
    DISPLAY.with(thread, |session| match session {
        Session::Active { monitor, white, .. } => monitor.panel.map(|_| Choice::On(*white)),
        Session::Sdr(monitor) => monitor.panel.map(|_| Choice::Off),
        Session::Closed | Session::Resizing { .. } => None,
    })
}

pub(crate) fn capture(thread: &Thread, owner: Id) -> Option<Image> {
    DISPLAY.with(thread, |session| match session {
        Session::Active { monitor, image, .. } if monitor.id == owner => Some(*image),
        _ => None,
    })
}

/// Patch 275 owns the single CreateSwapChain decision and all Present
/// flags. A successful HDR chain is a windowed flip chain on both APIs.
pub(crate) fn create(ctx: &Context<'_>) -> bool {
    let thread = ctx.thread();
    let Choice::On(white) = crate::hud_options::hdr_choice(thread) else { return false };
    if DISPLAY.with(thread, |s| !matches!(s, Session::Closed)) {
        return false;
    }
    let Some((id, peak, passes)) = Output::create(ctx) else {
        line(&[Text("HDR unavailable, continuing with SDR")]);
        return false;
    };
    DISPLAY.with(thread, |s| *s = Session::active(thread, Monitor::new(id, Some(peak)), passes, white));
    line(&[Text("HDR enabled, FP16 scRGB flip model")]);
    true
}

pub fn on_targets(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(output) = Output::targets(ctx) {
        DISPLAY.with(ctx.thread(), |s| s.targets(ctx.thread(), output));
    }
    Flow::Continue
}

pub fn on_release_views(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(id) = Output::release_views(ctx) {
        DISPLAY.with(ctx.thread(), |s| s.release(id));
    }
    Flow::Continue
}

pub fn on_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(id) = Output::closing(ctx) {
        let owner = DISPLAY.with(ctx.thread(), |s| {
            if s.id() != Some(id) { return false }
            *s = Session::Closed;
            true
        });
        if owner { crate::borderless::closed(ctx.thread()); }
    }
    Flow::Continue
}

pub fn on_scene(ctx: &mut Context<'_>) -> Flow<NoExit> {
    DISPLAY.with(ctx.thread(), |s| {
        if matches!(s, Session::Active { .. }) && let Some(output) = Output::scene(ctx) {
            s.scene(ctx.thread(), output);
        }
    });
    Flow::Continue
}

pub fn on_present(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(output) = Output::present(ctx) {
        DISPLAY.with(ctx.thread(), |s| s.present(ctx.thread(), output));
    }
    Flow::Continue
}

// Screenshots are taken before the scRGB transfer. Undo the scene's
// quadratic expansion in gamma space. The extended grey ramp 0..2
// maps back to 0..1. Movie highlights share this SDR shoulder.
fn half(word: u16) -> f32 {
    // All negative, subnormal and non-finite inputs round to black or are
    // invalid here. All other inputs are display codes up to 2.
    if !(0x0400..0x7c00).contains(&word) { return 0. }
    f32::from_bits((u32::from(word.min(0x4000)) << 13) + (112 << 23))
}

fn compressed(m: f32, expansion: Expansion) -> f32 {
    if m <= 0.75 { return 1. }
    // m = x + gain * (4*x - 3)^2 for x > 0.75. Its inverse needs the
    // square root of a value between 1 and 81. Six Newton steps
    // starting at 5 are sufficient even at both ends.
    let v = 1. + 64. * expansion.amount() * (m - 0.75);
    let mut root = 5.;
    for _ in 0..6 {
        root = (root + v / root) * 0.5;
    }
    // Rationalise the root difference to avoid subtracting
    // nearly equal numbers on a display close to paper white.
    (0.75 + 2. * (m - 0.75) / (root + 1.)) / m
}

impl Image {
    /// Compact a mapped staging row in place. Every destination ends
    /// before the next source pixel begins. Leave driver padding alone.
    pub(crate) fn sdr(self, row: &mut [u8]) {
        for x in 0..row.len() / 8 {
            let channel = |at| half(u16::from_le_bytes([row[x * 8 + at], row[x * 8 + at + 1]]));
            let (r, g, b) = (channel(0), channel(2), channel(4));
            let scale = match self {
                Self::Encoded => 1.,
                Self::Expanded(scale) => compressed(r.max(g).max(b), scale),
            };
            let byte = |v: f32| (v * scale * 255. + 0.5) as u8;
            row[x * 4..x * 4 + 4].copy_from_slice(&[byte(r), byte(g), byte(b), 255]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headroom_uses_representable_whites() {
        for white in [White::Low, White::Standard, White::High] {
            let paper = white.nits();
            assert_eq!(Expansion::for_peak(white, paper - 1.), None);
            assert_eq!(Expansion::for_peak(white, paper), None);
            assert_eq!(Expansion::for_peak(white, paper + 0.01).unwrap().amount(), 1. / 1024.);
            assert_eq!(Expansion::for_peak(white, 1.5 * paper).unwrap().amount(), 0.5);
            assert_eq!(Expansion::for_peak(white, 2. * paper).unwrap().amount(), 1.);
            assert_eq!(Expansion::for_peak(white, 10000.).unwrap().amount(), 1.);
        }
    }

    #[test]
    fn capture_inverts_the_complete_scene_shoulder() {
        for peak in [300.01, 301., 325., 450., 599., 600., 1000.] {
            let gain = Expansion::for_peak(White::High, peak).unwrap();
            for code in 0..=65535 {
                let x = code as f32 / 65535.;
                let a = (4. * x - 3.).max(0.);
                let m = x + a * a * gain.amount();
                assert!((m * compressed(m, gain) - x).abs() < 0.000001);
            }
        }
    }

    #[test]
    fn fp16_capture_is_in_place_and_drops_bad_input() {
        let mut row = [0x00,0x38, 0x00,0x34, 0x00,0x30, 0x00,0x3c,
                       0x00,0x40, 0x00,0x3c, 0x00,0x38, 0x00,0x3c,
                       0x00,0x7c, 0x01,0x7c, 0x00,0xbc, 0x00,0x3c];
        let full = Expansion::for_peak(White::Standard, 1000.).unwrap();
        Image::Expanded(full).sdr(&mut row);
        assert_eq!(&row[..12], &[128,64,32,255,255,128,64,255,0,0,0,255]);
        assert_eq!(White::Standard.flat(None), [1., 1., 0., 0.]);
    }
}
